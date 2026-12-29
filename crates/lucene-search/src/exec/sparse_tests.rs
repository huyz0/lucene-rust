#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
//! Queries over columns and terms few documents have: the documents they
//! match, and how many they look at to find them.

use std::cell::Cell;

use lucene_index::buffered_updates::Term;
use lucene_index::document::{
    Document, LongPoint, NumericDocValuesField, SortedDocValuesField, SortedNumericDocValuesField,
    Store, StringField,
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
use crate::query::{BooleanQuery, Clause, PointsRangeQuery, PrefixQuery, TermQuery};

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
