//! `TopTermsRewrite` keeps the best terms of the whole reader
//! (`TermCollectingRewrite.collectTerms` walks every leaf with one
//! collector), so what a fuzzy or top-terms query matches in a segment
//! depends on the others -- in a filter, a sorted search, a count, a join's
//! parent filter, a KNN filter and `Matches` as much as in a scored clause.
//!
//! Each index holds one document per segment unless a test says otherwise.

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use lucene_analysis::core_analysis::WhitespaceAnalyzer;
use lucene_analysis::Analyzer;
use lucene_codecs::field_infos::VectorSimilarityFunction;
use lucene_index::document::{
    Document, KnnFloatVectorField, NumericDocValuesField, Store, StringField, TextField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{MultiTermQuery, MultiTermSource, RewriteMethod};
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::join::{BitSetProducer, QueryBitSetProducer};
use lucene_search::knn_search::{knn_top_hits, KnnTarget};
use lucene_search::matches::matches;
use lucene_search::query::{
    BooleanQuery, Clause, ConstantScoreQuery, FuzzyQuery, PrefixQuery, TermQuery,
};
use lucene_search::spans::SpanNode;
use lucene_search::terminate::search_sorted_until;
use lucene_search::top_field::{search_sorted, ChildConvert, NestedSort, SortField, SortType};
use lucene_store::ByteBuffersDirectory;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// One segment per value of `f`; every document has `g:t` and one vector.
fn index(values: &[&str]) -> ByteBuffersDirectory {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_analyzer(Some(Arc::new(Analyzer::new(WhitespaceAnalyzer::default()))));
    for v in values {
        let mut doc = Document::new();
        doc.add(TextField::new("f", *v, Store::No));
        doc.add(StringField::new("g", "t", Store::No));
        doc.add(
            KnnFloatVectorField::new("v", vec![1.0, 0.0], VectorSimilarityFunction::Euclidean)
                .unwrap(),
        );
        w.add_fields_document(&doc).unwrap();
        w.commit().unwrap();
    }
    w.close().unwrap();
    dir
}

/// The fuzzy query for `lake` that keeps one term.
fn lake() -> Clause {
    Clause::Fuzzy(
        FuzzyQuery::new("f", "lake")
            .with_max_edits(1)
            .with_max_expansions(1),
    )
}

fn top_prefix(n: usize) -> MultiTermQuery {
    MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("f", "a")),
        RewriteMethod::TopTermsScoringBoolean(n),
    )
}

/// The prefix query for `a` that keeps one term.
fn a_star() -> Clause {
    top_prefix(1).into()
}

fn must(c: Clause) -> BooleanQuery {
    BooleanQuery::new().with_must([c])
}

/// `(values of f, the query that keeps one term, the one document it matches)`.
fn cases() -> Vec<([&'static str; 2], Clause, i32)> {
    vec![
        (["lake", "lane"], lake(), 0),
        (["lane", "lake"], lake(), 1),
        (["aa", "ab"], a_star(), 0),
        (["ab", "aa"], a_star(), 1),
    ]
}

/// `c` in each place a query can sit, over documents that all match `g:t`.
fn placements(c: &Clause) -> Vec<BooleanQuery> {
    let t = || Clause::Term(TermQuery::new("g", "t"));
    vec![
        must(c.clone()),
        BooleanQuery::new().with_filter([c.clone()]),
        BooleanQuery::new()
            .with_must([t()])
            .with_filter([c.clone()]),
        must(ConstantScoreQuery::new(c.clone(), 1.0).into()).with_should([t()]),
    ]
}

#[test]
fn every_search_matches_the_readers_terms() {
    for (values, clause, doc) in cases() {
        let dir = index(&values);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        assert_eq!(segments.len(), 2);
        let norms = vec![None; segments.len()];
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        for q in placements(&clause) {
            let hits = searcher.search(&q, 10).unwrap();
            let docs: Vec<i32> = hits.score_docs.iter().map(|h| h.doc).collect();
            assert_eq!(docs, [doc], "scored {values:?} {q:?}");
            assert_eq!(searcher.count(&q).unwrap(), 1, "count {values:?} {q:?}");
            let sorted = searcher
                .search_sorted_counting_all(
                    reader.segment_readers(),
                    &q,
                    2,
                    &[SortField::doc()],
                    None,
                )
                .unwrap();
            let docs: Vec<i32> = sorted.hits.iter().map(|h| h.doc).collect();
            assert_eq!(docs, [doc], "sorted {values:?} {q:?}");
            assert_eq!(sorted.total.value, 1);
            for sort in [SortField::doc(), SortField::score()] {
                let (top, cut) = search_sorted_until(
                    &segments,
                    reader.segment_readers(),
                    &q,
                    &norms,
                    &[sort],
                    1,
                    None,
                    false,
                    1,
                )
                .unwrap();
                let docs: Vec<i32> = top.hits.iter().map(|h| h.doc).collect();
                assert_eq!((docs, cut.collected), (vec![doc], 1), "{values:?} {q:?}");
            }
        }
        // Prohibited, it removes that one document.
        let q = must(Clause::Term(TermQuery::new("g", "t"))).with_must_not([clause.clone()]);
        let hits = searcher.search(&q, 10).unwrap();
        let docs: Vec<i32> = hits.score_docs.iter().map(|h| h.doc).collect();
        assert_eq!(docs, [1 - doc], "prohibited {values:?}");
    }
}

#[test]
fn a_parent_filter_marks_the_readers_terms() {
    for (values, clause, doc) in cases() {
        let dir = index(&values);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let producer = QueryBitSetProducer::new(must(clause));
        assert!(producer.reads_whole_reader());
        producer.prepare(&segments).unwrap();
        for (i, seg) in segments.iter().enumerate() {
            let marked = producer
                .bit_set(seg)
                .unwrap()
                .map_or(0, |bits| bits.cardinality());
            assert_eq!(marked, usize::from(i as i32 == doc), "{values:?} leaf {i}");
        }
    }
    let plain = QueryBitSetProducer::new(must(Clause::Term(TermQuery::new("g", "t"))));
    assert!(!plain.reads_whole_reader());
}

#[test]
fn a_vector_filter_admits_the_readers_terms() {
    for (values, clause, doc) in cases() {
        let dir = index(&values);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let target = KnnTarget::Float(vec![1.0, 0.0]);
        let hits = knn_top_hits(&segments, "v", &target, 2, 2, Some(&clause)).unwrap();
        let docs: Vec<i32> = hits.iter().map(|h| h.doc_id).collect();
        assert_eq!(docs, [doc], "{values:?}");
    }
}

#[test]
fn matches_report_only_what_the_reader_matches() {
    let span: Clause = SpanNode::MultiTerm(top_prefix(1)).into();
    let mut all = cases();
    all.push((["aa", "ab"], span.clone(), 0));
    all.push((["ab", "aa"], span, 1));
    for (values, clause, doc) in all {
        let dir = index(&values);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = vec![None; segments.len()];
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        for d in 0..2 {
            let found = matches(&searcher, &clause, d).unwrap().is_some();
            assert_eq!(found, d == doc, "{values:?} doc {d} {clause:?}");
        }
    }
}

/// A segment outlives its reader and its query cache with it: once a refresh
/// adds a better term, what the cache kept for the old one is not an answer.
#[test]
fn a_refresh_that_changes_the_kept_term_is_not_answered_from_the_cache() {
    for (old, new, clause) in [("lane", "lake", lake()), ("ab", "aa", a_star())] {
        // With a second small segment the first reader already spells its
        // terms out in the cache key.
        for alone in [true, false] {
            let dir = ByteBuffersDirectory::new();
            let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
            let doc = |v: &str| {
                let mut doc = Document::new();
                doc.add(StringField::new("f", v, Store::No));
                doc.add(StringField::new("g", "t", Store::No));
                doc
            };
            // The cache takes no segment under 10,000 documents.
            for i in 0..12_000 {
                w.add_fields_document(&doc(if i % 3 == 0 { old } else { "zz" }))
                    .unwrap();
            }
            w.commit().unwrap();
            if !alone {
                w.add_fields_document(&doc("zz")).unwrap();
                w.commit().unwrap();
            }
            let q = BooleanQuery::new()
                .with_must([Clause::Term(TermQuery::new("g", "t"))])
                .with_filter([clause.clone()]);
            let ask = |reader: &DirectoryReader, expected: u64| {
                let opened = reader.open_segments().unwrap();
                let segments = opened.as_open_segments();
                let norms = vec![None; segments.len()];
                let searcher = IndexSearcher::new(&segments, &norms).unwrap();
                for _ in 0..8 {
                    assert_eq!(searcher.count(&q).unwrap(), expected, "{clause:?}");
                    let top = searcher.search(&q, 1).unwrap();
                    assert_eq!(top.total_hits.value.min(2), expected.min(2), "{clause:?}");
                }
            };
            let reader = DirectoryReader::open(&dir).unwrap();
            ask(&reader, 4_000);
            w.add_fields_document(&doc(new)).unwrap();
            w.commit().unwrap();
            let reader = reader.open_if_changed(&dir).unwrap().unwrap();
            ask(&reader, 1);
        }
    }
}

/// A nested sort picks among the children its filter matches, which the
/// searcher rewrites: a child only its own segment would keep has no say.
#[test]
fn a_nested_sort_filter_admits_the_readers_terms() {
    for (values, clause, doc) in cases() {
        let dir = ByteBuffersDirectory::new();
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        for v in values {
            let mut child = Document::new();
            child.add(StringField::new("f", v, Store::No));
            child.add(NumericDocValuesField::new("n", 5));
            let mut root = Document::new();
            root.add(StringField::new("g", "root", Store::No));
            w.add_fields_document(&child).unwrap();
            w.add_fields_document(&root).unwrap();
            w.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let roots = must(Clause::Term(TermQuery::new("g", "root")));
        let nested = NestedSort {
            convert: ChildConvert::None,
            parents: roots.clone(),
            children: must(clause),
            max_children: i32::MAX,
        };
        let key = SortField {
            nested: Some(Arc::new(nested)),
            missing: 9,
            ..SortField::numeric("n", SortType::Long, false)
        };
        let norms = [None, None];
        let readers = reader.segment_readers();
        let top = search_sorted(&segments, readers, &roots, &norms, &[key], 2, 10, None).unwrap();
        let docs: Vec<i32> = top.hits.iter().map(|h| h.doc).collect();
        let first = doc * 2 + 1;
        assert_eq!(docs, [first, 4 - first], "{values:?}");
        assert_ne!(top.hits[0].values, top.hits[1].values, "{values:?}");
    }
}
