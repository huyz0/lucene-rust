//! Tests of OpenSearch's `MoreLikeThisQuery` rewrite over the
//! more-like-this fixture index (four segments, with deletions).

// Test arithmetic on small counts -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::directory_reader::DirectoryReader;

fn reader() -> DirectoryReader {
    let dir = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mlt/index"
    ));
    DirectoryReader::open(&lucene_store::FsDirectory::open(dir)).unwrap()
}

fn search() -> MoreLikeThisSearch {
    MoreLikeThisSearch {
        parts: Vec::new(),
        min_term_freq: 1,
        min_doc_freq: 1,
        max_doc_freq: i32::MAX,
        max_query_terms: 25,
        boost: false,
        boost_factor: 1.0,
    }
}

fn words(fields: &[&str], words: &[(&str, i32)]) -> MoreLikeThisWords {
    MoreLikeThisWords {
        fields: fields.iter().map(|f| (*f).to_owned()).collect(),
        words: words.iter().map(|(w, n)| ((*w).to_owned(), *n)).collect(),
    }
}

/// The parts of a rewritten query: each its minimum and its clauses as
/// `field:word^boost`.
fn shape(c: &Clause) -> Vec<(usize, Vec<String>)> {
    let Clause::Boolean(outer) = c else {
        panic!("{c:?}")
    };
    outer
        .should
        .iter()
        .map(|p| {
            let Clause::Boolean(b) = p else {
                panic!("{p:?}")
            };
            let terms = b
                .should
                .iter()
                .map(|t| match t {
                    Clause::Term(t) => format!("{}:{}", t.field, String::from_utf8_lossy(&t.term)),
                    Clause::Boost(b) => match &*b.inner {
                        Clause::Term(t) => format!(
                            "{}:{}^{}",
                            t.field,
                            String::from_utf8_lossy(&t.term),
                            b.boost
                        ),
                        other => panic!("{other:?}"),
                    },
                    other => panic!("{other:?}"),
                })
                .collect();
            (b.minimum_should_match, terms)
        })
        .collect()
}

/// The words' scores as `XMoreLikeThis.createQueue` computes them, by
/// brute force over the reader: highest document frequency of the
/// fields, `tf * idf` over the live documents.
fn oracle(r: &DirectoryReader, fields: &[&str], tf: i32, word: &str) -> (String, f32) {
    let mut top = fields[0];
    let mut df = 0;
    for f in fields {
        let d = TermStatsReader::doc_freq(r, f, word.as_bytes()).unwrap();
        if d > df {
            top = f;
            df = d;
        }
    }
    let n = i64::from(r.num_docs());
    (top.to_owned(), tf as f32 * ClassicSimilarity::idf(df, n))
}

#[test]
fn the_most_interesting_words_are_kept_least_first_with_their_top_field() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    assert_eq!(live_docs(&searcher), i64::from(r.num_docs()));
    assert!(r.num_docs() < r.max_doc(), "the fixture has deletions");
    let candidates = [("river", 1), ("stone", 3), ("nosuch", 9), ("the", 1)];
    let mut q = search();
    q.max_query_terms = 2;
    q.parts = vec![MoreLikeThisPart {
        groups: vec![words(&["body", "tv"], &candidates)],
        minimum_should_match: Vec::new(),
    }];
    let got = shape(&q.rewrite(&searcher).unwrap());
    // The two best by the oracle, popped lowest score first.
    let mut scored: Vec<(String, String, f32)> = candidates
        .iter()
        .filter(|(w, _)| {
            ["body", "tv"]
                .iter()
                .any(|f| TermStatsReader::doc_freq(&r, f, w.as_bytes()).unwrap() > 0)
        })
        .map(|(w, tf)| {
            let (f, s) = oracle(&r, &["body", "tv"], *tf, w);
            (f, (*w).to_owned(), s)
        })
        .collect();
    scored.sort_by(|a, b| b.2.total_cmp(&a.2));
    let want: Vec<String> = scored
        .iter()
        .take(2)
        .rev()
        .map(|(f, w, _)| format!("{f}:{w}"))
        .collect();
    assert_eq!(got, vec![(0, want)]);
}

#[test]
fn the_filters_drop_words_before_they_are_scored() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let df = |w: &str| TermStatsReader::doc_freq(&r, "body", w.as_bytes()).unwrap();
    let run = |q: &MoreLikeThisSearch| shape(&q.rewrite(&searcher).unwrap())[0].1.clone();
    let group = |ws: &[(&str, i32)]| MoreLikeThisPart {
        groups: vec![words(&["body"], ws)],
        minimum_should_match: Vec::new(),
    };
    let mut q = search();
    q.parts = vec![group(&[("river", 1), ("stone", 2)])];
    assert_eq!(run(&q).len(), 2);
    // Too rare in the source.
    q.min_term_freq = 2;
    assert_eq!(run(&q), ["body:stone"]);
    q.min_term_freq = 0;
    // Too rare, then too common, in the index.
    q.min_doc_freq = i32::try_from(df("river").max(df("stone"))).unwrap() + 1;
    assert!(run(&q).is_empty());
    q.min_doc_freq = 0;
    q.max_doc_freq = i32::try_from(df("river").min(df("stone"))).unwrap() - 1;
    assert!(run(&q).is_empty());
    q.max_doc_freq = i32::MAX;
    // In no document of these fields.
    q.parts = vec![group(&[("nosuch", 5)])];
    assert!(run(&q).is_empty());
}

#[test]
fn equal_scores_keep_the_first_word_in_iteration_order() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    // The same word in two spellings of one field cannot tie; two fields
    // holding one word can: the same word twice ties with itself.
    let mut q = search();
    q.max_query_terms = 1;
    q.parts = vec![MoreLikeThisPart {
        groups: vec![words(&["body"], &[("river", 1), ("river", 1)])],
        minimum_should_match: Vec::new(),
    }];
    assert_eq!(shape(&q.rewrite(&searcher).unwrap())[0].1, ["body:river"]);
}

#[test]
fn boosts_scale_by_the_best_and_minimums_come_from_the_table() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut q = search();
    q.boost = true;
    q.boost_factor = 2.0;
    q.parts = vec![
        MoreLikeThisPart {
            groups: vec![words(&["body"], &[("river", 1), ("stone", 4)])],
            minimum_should_match: vec![0, 0, 1],
        },
        MoreLikeThisPart {
            groups: vec![
                words(&["body"], &[("stone", 1)]),
                words(&["tv"], &[("stone", 1)]),
            ],
            minimum_should_match: vec![0, 0, 0],
        },
    ];
    let got = shape(&q.rewrite(&searcher).unwrap());
    let (_, river) = oracle(&r, &["body"], 1, "river");
    let (_, stone) = oracle(&r, &["body"], 4, "stone");
    let (lo, hi, lo_w, hi_w) = if river < stone {
        (river, stone, "river", "stone")
    } else {
        (stone, river, "stone", "river")
    };
    // Popped lowest first: the first popped is the best for the ratio.
    assert_eq!(got[0].0, 1);
    assert_eq!(
        got[0].1,
        [
            format!("body:{lo_w}^{}", 2.0),
            format!("body:{hi_w}^{}", 2.0 * hi / lo)
        ]
    );
    // Groups append to one disjunction; a minimum of 0 sets none.
    assert_eq!(got[1].0, 0);
    assert_eq!(got[1].1.len(), 2);
}

#[test]
fn a_group_without_a_field_is_refused_and_a_query_prints_its_words() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut q = search();
    q.parts = vec![MoreLikeThisPart {
        groups: vec![words(&[], &[("river", 1)])],
        minimum_should_match: Vec::new(),
    }];
    assert!(q.rewrite(&searcher).is_err());
    q.parts[0].groups[0].fields = vec!["body".into()];
    q.parts[0].groups[0].words.push(("stone".into(), 1));
    assert_eq!(q.to_string(), "like:[river, stone]");
    let c: Clause = q.clone().into();
    assert!(
        matches!(&c, Clause::Extended(e) if matches!(**e, crate::extended_query::ExtendedQuery::MoreLikeThisSearch(_)))
    );
}

#[test]
fn a_search_rewrites_the_query_against_its_reader() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut q = search();
    q.parts = vec![MoreLikeThisPart {
        groups: vec![words(&["body"], &[("river", 1)])],
        minimum_should_match: Vec::new(),
    }];
    let direct = BooleanQuery::new().with_should(vec![Clause::Term(TermQuery::new(
        "body".to_owned(),
        b"river".to_vec(),
    ))]);
    let wrapped = BooleanQuery::new().with_should(vec![Clause::from(q)]);
    let a = searcher.search(&wrapped, 100).unwrap();
    let b = searcher.search(&direct, 100).unwrap();
    assert_eq!(a.total_hits.value, b.total_hits.value);
    assert!(a.total_hits.value > 0);
    let docs =
        |t: &Vec<crate::top_docs::ShardScoreDoc>| t.iter().map(|d| d.doc).collect::<Vec<_>>();
    assert_eq!(docs(&a.score_docs), docs(&b.score_docs));
}

#[test]
fn a_part_stops_taking_terms_at_the_clause_limit() {
    let r = reader();
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut q = search();
    q.parts = vec![MoreLikeThisPart {
        groups: vec![words(&["body"], &[("river", 1)]); MAX_CLAUSE_COUNT + 3],
        minimum_should_match: Vec::new(),
    }];
    assert_eq!(
        shape(&q.rewrite(&searcher).unwrap())[0].1.len(),
        MAX_CLAUSE_COUNT
    );
}
