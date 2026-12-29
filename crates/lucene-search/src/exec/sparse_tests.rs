#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
//! Queries over columns and terms few documents have: the documents they
//! match, and how many they look at to find them.

use std::cell::Cell;

use lucene_index::buffered_updates::Term;
use lucene_index::document::{
    Document, LongPoint, NumericDocValuesField, SortedDocValuesField, SortedNumericDocValuesField,
    Store, StringField, TextField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_store::ByteBuffersDirectory;

use crate::bulk_scorer::OPT_BATCHES;
use crate::collector::ScoringCollector;
use crate::directory_reader::DirectoryReader;
use crate::extended_query::{
    MultiTermQuery, MultiTermSource, NumericDocValuesRangeQuery, RewriteMethod,
};
use crate::index_searcher::IndexSearcher;
use crate::query::{
    BooleanQuery, Clause, PhraseQuery, PointsRangeQuery, PrefixQuery, SpanQuery, TermQuery,
};
use crate::similarities::ClassicSimilarity;

thread_local! {
    /// Documents a column's two-phase scorer moved to.
    pub(super) static VISITED: Cell<usize> = const { Cell::new(0) };
}

const DOCS: i64 = 20_000;

fn sparse(i: i64) -> bool {
    i % 1_000 == 77
}

fn index(deletes: bool) -> ByteBuffersDirectory {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    w.enable_explicit_documents().unwrap();
    for i in 0..DOCS {
        let mut d = Document::new();
        d.add(StringField::new("all", "x", Store::No));
        d.add(LongPoint::new("p", &[i]).unwrap());
        if i % 3 == 0 {
            d.add(StringField::new("third", "x", Store::No));
        }
        if i % 5 == 0 {
            d.add(StringField::new("dead", "x", Store::No));
        }
        if i % 500 == 0 {
            d.add(StringField::new("rare", "x", Store::No));
        }
        if i % 10 != 0 {
            d.add(NumericDocValuesField::new("most", i % 100));
        }
        if sparse(i) {
            d.add(NumericDocValuesField::new("num", i));
            d.add(SortedNumericDocValuesField::new("multi", i));
            d.add(SortedNumericDocValuesField::new("multi", i + 1));
            d.add(SortedDocValuesField::new(
                "kw",
                format!("a{i}").into_bytes(),
            ));
            d.add(StringField::new("opt", format!("{i}"), Store::No));
        }
        w.add_fields_document(&d).unwrap();
    }
    w.force_merge(1).unwrap();
    if deletes {
        w.delete_documents_by_term(&[Term::new("dead", "x")])
            .unwrap();
    }
    w.commit().unwrap();
    drop(w);
    dir
}

#[derive(Default)]
struct Hits(Vec<(i32, f32)>);
impl ScoringCollector for Hits {
    fn collect(&mut self, doc: i32, score: f32) {
        self.0.push((doc, score));
    }
}

fn term(field: &str) -> Clause {
    Clause::Term(TermQuery::new(field, "x"))
}

fn range(field: &str, lower: i64, upper: i64) -> Clause {
    Clause::from(NumericDocValuesRangeQuery::new(field, lower, upper))
}

/// Checks every query's hits and counts against `matches`, with and without
/// deletions.
fn check(query: &BooleanQuery, matches: impl Fn(i64) -> bool) {
    for deletes in [false, true] {
        let dir = index(deletes);
        let reader = DirectoryReader::open(&dir).unwrap();
        reader.disable_query_caching();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segs = opened.as_open_segments();
        let searcher = IndexSearcher::new(&segs, &[None]).unwrap();
        let want: Vec<i32> = (0..DOCS)
            .filter(|&i| matches(i) && !(deletes && i % 5 == 0))
            .map(|i| i as i32)
            .collect();
        let query = searcher.rewrite(query).unwrap();
        let mut hits = Hits::default();
        searcher.search_collector(&query, &mut hits).unwrap();
        let got: Vec<i32> = hits.0.iter().map(|h| h.0).collect();
        assert_eq!(got, want, "deletes {deletes}: {query:?}");
        assert_eq!(searcher.count(&query).unwrap(), want.len() as u64);
    }
}

fn must(clauses: Vec<Clause>) -> BooleanQuery {
    BooleanQuery {
        must: clauses,
        ..Default::default()
    }
}

#[test]
fn a_filter_on_a_sparse_column_looks_at_its_documents() {
    let prefix = Clause::from(MultiTermQuery {
        source: MultiTermSource::Prefix(PrefixQuery {
            field: "kw".into(),
            prefix: b"a1".to_vec(),
        }),
        rewrite: RewriteMethod::DocValues,
    });
    VISITED.set(0);
    check(&must(vec![range("num", 5_000, 9_000)]), |i| {
        sparse(i) && (5_000..=9_000).contains(&i)
    });
    check(&must(vec![range("multi", 5_078, 9_000)]), |i| {
        sparse(i) && (5_077..=9_000).contains(&i)
    });
    check(&must(vec![prefix]), |i| {
        sparse(i) && i.to_string().starts_with('1')
    });
    check(&must(vec![term("third"), range("num", 0, DOCS)]), |i| {
        sparse(i) && i % 3 == 0
    });
    // Sixteen searches of a column of 20 documents.
    assert!((16..=16 * 21).contains(&VISITED.get()), "{}", VISITED.get());
}

#[test]
fn a_filter_on_a_column_most_documents_have_matches_the_same() {
    check(&must(vec![range("most", 20, 55)]), |i| {
        i % 10 != 0 && (20..=55).contains(&(i % 100))
    });
    check(&must(vec![term("rare"), range("most", 0, 100)]), |_| false);
    check(&must(vec![term("third"), range("most", 7, 7)]), |i| {
        i % 100 == 7 && i % 3 == 0
    });
}

#[test]
fn a_rare_list_leads_a_frequent_term() {
    let points = |lo, hi| Clause::PointsRange(PointsRangeQuery::new("p", lo, hi));
    for (lo, hi) in [(3, 9), (700, 900), (0, 15_000)] {
        let q = BooleanQuery {
            must: vec![term("third")],
            filter: vec![points(lo, hi)],
            ..Default::default()
        };
        check(&q, |i| i % 3 == 0 && (lo..=hi).contains(&i));
    }
}

#[test]
fn two_terms_are_counted_through_the_rarer_one() {
    check(&must(vec![term("rare"), term("third")]), |i| {
        i % 500 == 0 && i % 3 == 0
    });
    let or = BooleanQuery {
        should: vec![term("rare"), term("opt"), term("third")],
        ..Default::default()
    };
    check(&or, |i| i % 500 == 0 || i % 3 == 0);
    for (keep, drop) in [("rare", "third"), ("third", "rare"), ("rare", "rare")] {
        let q = BooleanQuery {
            must: vec![term(keep)],
            must_not: vec![term(drop)],
            ..Default::default()
        };
        let has = |field: &str, i: i64| i % if field == "rare" { 500 } else { 3 } == 0;
        check(&q, |i| has(keep, i) && !has(drop, i));
    }
}

/// Twenty optional terms of one document each are walked in the batches
/// their documents fall in, not in all of them.
#[test]
fn optional_terms_cost_the_batches_they_match_in() {
    let opt = |i: i64| Clause::Term(TermQuery::new("opt", format!("{i}")));
    let q = BooleanQuery {
        must: vec![term("all")],
        should: (0..DOCS).filter(|&i| sparse(i)).map(opt).collect(),
        ..Default::default()
    };
    OPT_BATCHES.set(0);
    check(&q, |_| true);
    assert!(
        (1..=2 * 2 * 20).contains(&OPT_BATCHES.get()),
        "{}",
        OPT_BATCHES.get()
    );
}

/// Twelve terms, so the scorers over them keep a heap: each document needs
/// as many of them as its own column says.
#[test]
fn a_covering_query_counts_the_terms_of_each_document() {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    w.enable_explicit_documents().unwrap();
    let has = |k: i64, i: i64| (i * 31 + k * k) % (k + 2) == 0;
    let needs = |i: i64| 1 + i % 5;
    for i in 0..3_000 {
        let mut d = Document::new();
        for k in (0..12).filter(|&k| has(k, i)) {
            d.add(StringField::new("t", format!("{k}"), Store::No));
        }
        if i % 7 != 0 {
            d.add(NumericDocValuesField::new("needs", needs(i)));
        }
        w.add_fields_document(&d).unwrap();
    }
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let searcher = IndexSearcher::new(&segs, &[None]).unwrap();
    let covering = crate::sandbox::search::covering::CoveringQuery::new(
        (0..12).map(|k| Clause::Term(TermQuery::new("t", format!("{k}")))),
        crate::values_source::long_from_long_field("needs"),
    )
    .unwrap();
    let mut hits = Hits::default();
    let query = must(vec![Clause::from(covering)]);
    searcher.search_collector(&query, &mut hits).unwrap();
    // One term's score in every document: the field has no norms.
    let mut score_of = [0f32; 12];
    for (k, s) in score_of.iter_mut().enumerate() {
        let mut one = Hits::default();
        let q = must(vec![Clause::Term(TermQuery::new("t", format!("{k}")))]);
        searcher.search_collector(&q, &mut one).unwrap();
        *s = one.0[0].1;
    }
    let want: Vec<(i32, f32)> = (0..3_000)
        .filter(|i| i % 7 != 0)
        .filter_map(|i| {
            let on: Vec<i64> = (0..12).filter(|&k| has(k, i)).collect();
            let score: f64 = on.iter().map(|&k| f64::from(score_of[k as usize])).sum();
            (on.len() as i64 >= needs(i)).then_some((i as i32, score as f32))
        })
        .collect();
    assert!(want.len() > 100);
    assert_eq!(hits.0, want);
}

/// `segment_of` over segments given out of order answers as over ordered ones.
#[test]
fn a_document_is_found_in_its_segment_whatever_their_order() {
    let dir = index(false);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let segment = |doc_base, max_doc| crate::OpenSegment {
        doc_base,
        max_doc: Some(max_doc),
        ..leaves[0]
    };
    let ordered = [segment(0, 4), segment(4, 0), segment(4, 6), segment(10, 1)];
    let shuffled = [segment(10, 1), segment(0, 4), segment(4, 6)];
    let norms = [None; 4];
    let a = IndexSearcher::new(&ordered, &norms).unwrap();
    let b = IndexSearcher::new(&shuffled, &norms[..3]).unwrap();
    let of = |s: &IndexSearcher<'_, '_>| (-1..13).map(|d| s.segment_of(d)).collect::<Vec<_>>();
    let at = |a: usize, n| std::iter::repeat_n(Some(a), n);
    let none = || std::iter::once(None);
    let want = |f, s, l| -> Vec<Option<usize>> {
        let known = at(f, 4).chain(at(s, 6)).chain(at(l, 1));
        none().chain(known).chain(none()).chain(none()).collect()
    };
    assert_eq!(of(&a), want(0, 2, 3));
    assert_eq!(of(&b), want(1, 2, 0));
}

/// The few matches of a rare term are listed as they are collected: no bit
/// set of the segment is cleared for them, counted and walked.
#[test]
fn few_matches_are_listed_without_a_bit_set() {
    use crate::segment_match::{lone_clause, plain_context, segment_match_read, ColumnRead};
    for deletes in [false, true] {
        let dir = index(deletes);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segs = opened.as_open_segments();
        let seg = &segs[0];
        for (field, listed) in [("rare", true), ("third", false)] {
            let query = must(vec![term(field)]);
            let (mut words, mut docs) = (Vec::new(), Vec::new());
            let (read, count) = segment_match_read(
                &plain_context(seg),
                &query,
                &lone_clause(&query),
                seg.live_docs,
                DOCS as i32,
                &mut words,
                &mut docs,
            )
            .unwrap()
            .unwrap();
            let every = if listed { 500 } else { 3 };
            let want: Vec<i32> = (0..DOCS as i32)
                .filter(|i| i % every == 0 && !(deletes && i % 5 == 0))
                .collect();
            assert_eq!(count, want.len() as u64);
            match read {
                ColumnRead::Seek(got) => assert_eq!(got, want),
                ColumnRead::Stream(accept) => {
                    let got: Vec<i32> = (0..DOCS as i32).filter(|&d| accept.test(d)).collect();
                    assert_eq!(got, want);
                }
            }
            assert_eq!(words.is_empty(), listed, "{field}, deletes {deletes}");
        }
    }
}

/// A term found in one document leads a phrase or a span as any other does:
/// its positions, several blocks of them, come from the cursor, and the
/// frequent term beside it is read in that document alone.
#[test]
fn a_term_in_one_document_leads_a_phrase() {
    const N: usize = 3_000;
    const HOME: usize = 1_234;
    const REPEATS: usize = 700;
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    w.enable_explicit_documents().unwrap();
    for i in 0..N {
        let text = if i == HOME {
            "once common gap common ".repeat(REPEATS)
        } else {
            "common filler common".to_string()
        };
        let mut d = Document::new();
        d.add(TextField::new("t", text, Store::No));
        w.add_fields_document(&d).unwrap();
    }
    w.commit().unwrap();
    drop(w);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let classic = ClassicSimilarity::default();
    let run = |clause: Clause, other: bool| {
        let mut searcher = IndexSearcher::new(&segs, &[None]).unwrap();
        if other {
            searcher.set_similarity(&classic);
        }
        let mut hits = Hits::default();
        searcher
            .search_collector(&must(vec![clause]), &mut hits)
            .unwrap();
        hits.0
    };
    let phrase = |terms: &[&str]| Clause::Phrase(PhraseQuery::new("t", terms.iter().copied()));
    for other in [false, true] {
        for (clause, matches) in [
            (phrase(&["once", "common"]), true),
            (phrase(&["common", "gap"]), true),
            (phrase(&["once", "gap"]), false),
            (phrase(&["gap", "once"]), false),
            (
                Clause::Phrase(PhraseQuery::new("t", ["once", "gap"]).with_slop(1)),
                true,
            ),
            (
                Clause::Phrase(
                    PhraseQuery::with_positions("t", [("once", 0), ("gap", 2)]).unwrap(),
                ),
                true,
            ),
            (
                Clause::from(SpanQuery::span_near(
                    ["once", "common"].map(|t| SpanQuery::span_term("t", t)),
                    0,
                    true,
                )),
                true,
            ),
        ] {
            let hits = run(clause.clone(), other);
            let docs: Vec<i32> = hits.iter().map(|h| h.0).collect();
            let want: &[i32] = if matches { &[HOME as i32] } else { &[] };
            assert_eq!(docs, want, "{clause:?}");
            assert!(hits.iter().all(|h| h.1 > 0.0));
        }
    }
}
