//! The document queries' own edges: argument checks, schema mismatches,
//! rewrites, the collectors they drive -- over small indexes this port
//! writes. Their agreement with Lucene is `tests/document_fields_fixtures.rs`.

use std::net::IpAddr;
use std::sync::Arc;

use lucene_index::document::{self as d, Document, IndexableField, Store};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

use super::*;
use crate::collector::TopDocsCollector;
use crate::directory_reader::DirectoryReader;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// Writes `docs` (one segment per inner list) and opens the index.
fn index(tmp: &TempDir, segments: Vec<Vec<Vec<Box<dyn IndexableField>>>>) -> DirectoryReader {
    let dir = FsDirectory::open(tmp.path());
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    for seg in segments {
        for fields in seg {
            let mut doc = Document::new();
            for f in fields {
                doc.add_boxed(f);
            }
            w.add_fields_document(&doc).unwrap();
        }
        w.commit().unwrap();
    }
    drop(w);
    DirectoryReader::open(&dir).unwrap()
}

fn docs(leaves: &[OpenSegment<'_>], q: &dyn DocumentQuery) -> Vec<i32> {
    search_all(leaves, q)
        .unwrap()
        .into_iter()
        .map(|h| h.doc_id)
        .collect()
}

fn err(leaves: &[OpenSegment<'_>], q: &dyn DocumentQuery) -> String {
    search_all(leaves, q).unwrap_err().to_string()
}

fn b(f: impl IndexableField + 'static) -> Box<dyn IndexableField> {
    Box::new(f)
}

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap()
}

#[test]
fn point_queries_check_their_arguments_and_the_fields_shape() {
    assert!(PointRangeQuery::new("f", 0, vec![1], vec![2]).is_err());
    assert!(PointRangeQuery::new("f", 1, vec![], vec![]).is_err());
    assert!(PointRangeQuery::new("f", 2, vec![1, 2, 3], vec![1, 2, 3]).is_err());
    assert!(PointRangeQuery::new("f", 1, vec![1, 2], vec![1]).is_err());
    assert!(PointInSetQuery::new("f", 1, 0, vec![]).is_err());
    assert!(PointInSetQuery::new("f", 1, 17, vec![]).is_err());
    assert!(PointInSetQuery::new("f", 0, 4, vec![]).is_err());
    assert!(PointInSetQuery::new("f", 1, 4, vec![vec![1]]).is_err());
    assert!(int_point::new_range_query_nd("f", &[1, 2], &[3]).is_err());
    assert!(int_point::new_range_query_nd("f", &[], &[]).is_err());
    assert!(binary_point::new_range_query_nd("f", &[], &[]).is_err());
    assert!(binary_point::new_range_query_nd("f", &[b"a"], &[b""]).is_err());
    assert!(binary_point::new_set_query("f", &[b"a", b"bc"]).is_err());
    assert!(inet_address_point::new_prefix_query("f", ip("1.1.1.1"), 40).is_err());

    let tmp = TempDir::new("doc-points-shape");
    let r = index(
        &tmp,
        vec![vec![
            vec![
                b(d::IntPoint::new("p", &[1, 2]).unwrap()),
                b(d::IntField::new("i", 5, Store::No)),
            ],
            vec![b(d::LongPoint::new("lp", &[7]).unwrap())],
        ]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert!(err(&leaves, &int_point::new_range_query("p", 0, 9).unwrap()).contains("numDims=1"));
    assert!(err(
        &leaves,
        &long_point::new_range_query_nd("p", &[0, 0], &[9, 9]).unwrap()
    )
    .contains("bytesPerDim"));
    assert!(err(&leaves, &int_point::new_set_query("p", &[1]).unwrap()).contains("numIndexDims"));
    assert_eq!(
        docs(
            &leaves,
            &int_point::new_range_query_nd("p", &[0, 0], &[9, 9]).unwrap()
        ),
        vec![0]
    );
    assert!(docs(&leaves, &int_point::new_range_query("nope", 0, 9).unwrap()).is_empty());
    assert!(docs(&leaves, &int_point::new_range_query("i", 9, 10).unwrap()).is_empty());
    assert!(docs(
        &leaves,
        binary_point::new_set_query("f", &[]).unwrap().as_ref()
    )
    .is_empty());
    // Points without doc values: the `IndexOrDocValuesQuery` has no
    // doc-values side and matches nothing, as Java's does.
    assert!(docs(&leaves, &long_field::new_range_query("lp", 0, 9).unwrap()).is_empty());
    assert_eq!(
        docs(&leaves, &int_field::new_exact_query("i", 5).unwrap()),
        vec![0]
    );
    assert!(docs(&leaves, &int_field::new_exact_query("zz", 5).unwrap()).is_empty());
    let dv_only = IndexOrDocValuesQuery::new("i", Box::new(MatchNoDocs), Box::new(MatchAllDocs));
    assert!(format!("{dv_only:?}").contains("IndexOrDocValuesQuery"));
    let s = int_field::new_sort_field_with_missing("i", true, NumericSelector::Max, 3);
    assert_eq!((s.missing, s.reverse), (3, true));
    let s = keyword_field::new_sort_field("k", false, SortedSetSelector::Max);
    assert_eq!(s.selector, crate::top_field::Selector::Max);
}

#[test]
fn doc_values_queries_refuse_the_wrong_doc_values_type() {
    let tmp = TempDir::new("doc-dv-types");
    let r = index(
        &tmp,
        vec![vec![vec![
            b(d::SortedDocValuesField::new("s", "a")),
            b(d::NumericDocValuesField::new("n", 1)),
            b(d::KeywordField::new("k", "a", Store::No)),
        ]]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert!(err(
        &leaves,
        &numeric_doc_values_field::new_slow_range_query("s", 0, 1)
    )
    .contains("unexpected docvalues type"));
    assert!(err(
        &leaves,
        &numeric_doc_values_field::new_slow_set_query("s", &[1])
    )
    .contains("unexpected"));
    assert!(err(
        &leaves,
        &sorted_doc_values_field::new_slow_exact_query("n", b"a")
    )
    .contains("unexpected"));
    assert!(err(
        &leaves,
        &sorted_doc_values_field::new_slow_set_query("n", &[b"a"])
    )
    .contains("unexpected"));
    assert!(err(
        &leaves,
        &int_range_doc_values_field::new_slow_intersects_query("n", &[1], &[2]).unwrap()
    )
    .contains("expected=BINARY"));
    // Absent fields and fields without doc values match nothing.
    for q in [
        Box::new(numeric_doc_values_field::new_slow_range_query("zz", 0, 1))
            as Box<dyn DocumentQuery>,
        Box::new(numeric_doc_values_field::new_slow_set_query("zz", &[1])),
        Box::new(sorted_doc_values_field::new_slow_exact_query("zz", b"a")),
        Box::new(sorted_doc_values_field::new_slow_set_query("zz", &[b"a"])),
        Box::new(int_range_doc_values_field::new_slow_intersects_query("zz", &[1], &[2]).unwrap()),
        Box::new(keyword_field::new_set_query("zz", &[b"a"])),
        Box::new(sorted_doc_values_field::new_slow_set_query("s", &[b"zz"])),
    ] {
        assert!(docs(&leaves, q.as_ref()).is_empty(), "{q:?}");
    }
    assert!(docs(&leaves, &keyword_field::new_set_query("k", &[])).is_empty());
    assert_eq!(
        docs(&leaves, &keyword_field::new_set_query("k", &[b"a", b"a"])),
        vec![0]
    );
    assert!(docs(
        &leaves,
        &numeric_doc_values_field::new_slow_set_query("n", &[])
    )
    .is_empty());
    assert!(docs(
        &leaves,
        &sorted_set_doc_values_field::new_slow_set_query("s", &[])
    )
    .is_empty());
}

#[test]
fn range_queries_check_their_arguments() {
    assert!(RangeFieldQuery::new("f", vec![1; 8], 5, d::RangeQueryType::Within).is_err());
    assert!(RangeFieldQuery::new("f", vec![], 1, d::RangeQueryType::Within).is_err());
    assert!(RangeFieldQuery::new("f", vec![1], 0, d::RangeQueryType::Within).is_err());
    assert!(int_range::new_intersects_query("f", &[], &[]).is_err());
    assert!(int_range::new_intersects_query("f", &[1], &[1, 2]).is_err());
    assert!(int_range::new_intersects_query("f", &[5], &[1]).is_err());
    assert!(int_range_doc_values_field::new_slow_intersects_query("f", &[5], &[1]).is_err());
    assert!(int_range_doc_values_field::new_slow_intersects_query("f", &[], &[]).is_err());
    assert!(inet_address_range::new_within_query("f", ip("1.1.1.2"), ip("1.1.1.1")).is_err());
    assert!(BinaryRangeFieldRangeQuery::new("f", vec![], 4, 1, d::RangeQueryType::Within).is_err());

    let tmp = TempDir::new("doc-ranges");
    let r = index(
        &tmp,
        vec![vec![
            vec![b(d::IntRange::new("r", &[1, 1], &[5, 5]).unwrap())],
            vec![b(d::IntRange::new("r", &[2, 2], &[3, 3]).unwrap())],
        ]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert!(err(
        &leaves,
        &int_range::new_intersects_query("r", &[1], &[2]).unwrap()
    )
    .contains("numDims=2"));
    // Every document has a box and the field's bounds are inside the query:
    // all match without walking the tree.
    assert_eq!(
        docs(
            &leaves,
            &int_range::new_within_query("r", &[0, 0], &[9, 9]).unwrap()
        ),
        vec![0, 1]
    );
    assert!(docs(
        &leaves,
        &int_range::new_crosses_query("zz", &[0, 0], &[9, 9]).unwrap()
    )
    .is_empty());
}

#[test]
fn feature_factories_check_their_arguments() {
    use feature_field::*;
    assert!(new_linear_query("f", "x", 0.0).is_err());
    assert!(new_linear_query("f", "x", 65.0).is_err());
    assert!(new_linear_query("f", "x", f32::NAN).is_err());
    assert!(new_log_query("f", "x", 1.0, 0.5).is_err());
    assert!(new_log_query("f", "x", 1.0, f32::INFINITY).is_err());
    assert!(new_saturation_query("f", "x", 1.0, 0.0).is_err());
    assert!(new_saturation_query("f", "x", 1.0, f32::NAN).is_err());
    assert!(new_sigmoid_query("f", "x", 1.0, 0.0, 1.0).is_err());
    assert!(new_sigmoid_query("f", "x", 1.0, 1.0, 0.0).is_err());
    assert!(new_sigmoid_query("f", "x", 0.0, 1.0, 1.0).is_err());
    assert!(FeatureFunction::Saturation { pivot: None }
        .score(1.0, 5.0)
        .is_err());
    let mut s = new_feature_sort("f", "x");
    assert!(s.set_missing_value().is_err());
    assert_eq!(s.feature, "x");
}

#[test]
fn feature_values_are_forward_only() {
    let tmp = TempDir::new("doc-features");
    let r = index(
        &tmp,
        vec![vec![
            vec![b(d::FeatureField::new("f", "x", 2.0).unwrap())],
            vec![b(d::StringField::new("id", "1", Store::No))],
            vec![b(d::FeatureField::new("f", "x", 8.0).unwrap())],
        ]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let mut v = feature_field::new_double_values("f", "x")
        .get_values(&leaves[0])
        .unwrap();
    assert!(v.advance_exact(0).unwrap());
    assert_eq!(v.double_value(), 2.0);
    assert!(!v.advance_exact(1).unwrap());
    assert!(v.advance_exact(2).unwrap());
    assert!(!v.advance_exact(1).unwrap(), "backwards");
    assert!(!v.advance_exact(3).unwrap());
    assert_eq!(v.value_for_doc(5).unwrap(), 0.0);
    let mut none = feature_field::new_double_values("zz", "x")
        .get_values(&leaves[0])
        .unwrap();
    assert_eq!(none.value_for_doc(0).unwrap(), 0.0);
    let mut missing = feature_field::new_double_values("f", "zz")
        .get_values(&leaves[0])
        .unwrap();
    assert_eq!(missing.value_for_doc(0).unwrap(), 0.0);
    // The sort over a query's hits: highest value first.
    let top = feature_field::new_feature_sort("f", "x")
        .search(&leaves, &MatchAllDocs, 2)
        .unwrap();
    assert_eq!(top, vec![(2, 8.0), (0, 2.0)]);
    assert!(docs(
        &leaves,
        feature_field::new_linear_query("zz", "x", 1.0)
            .unwrap()
            .as_ref()
    )
    .is_empty());
    assert_eq!(
        compute_pivot_for_test(&leaves),
        d::FeatureField::decode_feature_value(
            ((2.0f32.to_bits() >> 15) as f32 + (8.0f32.to_bits() >> 15) as f32) / 2.0
        )
    );
}

/// The best hits by feature value over several segments, the second's single
/// posting also read without a `.doc` file: every length of the list is a
/// prefix of the whole order, ties by document.
#[test]
fn a_feature_sort_keeps_the_best_hits() {
    let tmp = TempDir::new("doc-feature-sort");
    let feature = |v: f32| vec![b(d::FeatureField::new("f", "x", v).unwrap())];
    let plain = || vec![b(d::NumericDocValuesField::new("n", 1))];
    let r = index(
        &tmp,
        vec![
            [4.0, 2.0, 16.0, 4.0, 8.0, 2.0, 32.0].map(feature).into(),
            vec![plain(), feature(8.0), plain()],
        ],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let mut without_doc = opened.as_open_segments();
    without_doc[1].doc_in = None;
    let want = [
        (6, 32.0),
        (2, 16.0),
        (4, 8.0),
        (8, 8.0),
        (0, 4.0),
        (3, 4.0),
        (1, 2.0),
        (5, 2.0),
        (7, 0.0),
        (9, 0.0),
    ];
    let sort = feature_field::new_feature_sort("f", "x");
    for n in 0..=12 {
        for leaves in [&leaves, &without_doc] {
            let got = sort.search(leaves, &MatchAllDocs, n).unwrap();
            assert_eq!(got, want[..n.min(want.len())], "{n}");
        }
    }
}

fn compute_pivot_for_test(leaves: &[OpenSegment<'_>]) -> f32 {
    feature::compute_pivot_feature_value(leaves, "f", "x").unwrap()
}

#[test]
fn generic_queries_and_the_search_loop() {
    let tmp = TempDir::new("doc-generic");
    let r = index(
        &tmp,
        vec![
            vec![
                vec![b(d::TextField::new("t", "a b", Store::No))],
                vec![b(d::NumericDocValuesField::new("n", 3))],
            ],
            vec![vec![b(d::TextField::new("t", "c", Store::No))]],
        ],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert_eq!(docs(&leaves, &MatchAllDocs), vec![0, 1, 2]);
    assert!(docs(&leaves, &MatchNoDocs).is_empty());
    assert_eq!(
        docs(&leaves, &FieldExists { field: "t".into() }),
        vec![0, 2]
    );
    assert_eq!(docs(&leaves, &FieldExists { field: "n".into() }), vec![1]);
    let boosted = Boosted::new(Box::new(MatchAllDocs), 2.5).unwrap();
    let top = search_top_docs(&leaves, &boosted, 2).unwrap();
    assert_eq!(top.total_hits.value, 3);
    assert_eq!(top.score_docs.len(), 2);
    assert_eq!(top.score_docs[0].score, 2.5);
    // A boosted query rewrites its inner query and keeps the boost.
    let q = Boosted::new(
        Box::new(numeric_doc_values_field::new_slow_range_query(
            "n",
            i64::MIN,
            i64::MAX,
        )),
        2.0,
    )
    .unwrap();
    let hits = search_all(&leaves, &q).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].score, 2.0);
    // A leaf without its reader cannot be searched.
    let bare = OpenSegment {
        reader: None,
        ..leaves[0]
    };
    assert!(MatchAllDocs
        .score_leaf(&bare, 1.0, &mut TopDocsCollector::new(1))
        .is_err());
}

#[test]
fn the_long_hash_set_is_lucenes() {
    let s = DocValuesLongHashSet::new(&[i64::MIN, -5, 3, 3, 1 << 40]);
    assert_eq!(s.size(), 4);
    assert!(s.contains(i64::MIN) && s.contains(-5) && s.contains(1 << 40));
    assert!(!s.contains(4));
    assert_eq!(s.min_value, i64::MIN);
    assert_eq!(s.max_value, 1 << 40);
    let mut v: Vec<i64> = s.values().collect();
    v.sort_unstable();
    assert_eq!(v, vec![i64::MIN, -5, 3, 1 << 40]);
    let empty = DocValuesLongHashSet::new(&[]);
    assert_eq!(empty.size(), 0);
    assert!(!empty.contains(0));
    assert!(!empty.contains(i64::MIN));
    assert_eq!((empty.min_value, empty.max_value), (i64::MAX, i64::MIN));
    // Many values: the table grows to a power of two past 3/2 of them.
    let many: Vec<i64> = (0..1000).map(|i| i * 7919).collect();
    let s = DocValuesLongHashSet::new(&many);
    assert!(many.iter().all(|&x| s.contains(x)));
    assert!(!s.contains(1));
}

/// Built twice from the same arguments, a query equals its twin and not one
/// over another field or other values.
#[test]
fn queries_of_the_same_field_and_values_are_equal() {
    type Make = fn(&str, i32) -> Box<dyn DocumentQuery>;
    let makes: [Make; 5] = [
        |f, v| Box::new(int_point::new_set_query(f, &[1, v]).unwrap()),
        |f, v| Box::new(int_field::new_set_query(f, &[1, v]).unwrap()),
        |f, v| Box::new(int_field::new_range_query(f, 1, v).unwrap()),
        |f, v| Box::new(int_range::new_intersects_query(f, &[1], &[v]).unwrap()),
        |f, v| Box::new(SortedNumericDocValuesRangeQuery::new(f, 1, i64::from(v))),
    ];
    for make in makes {
        let q = make("f", 2);
        assert!(q.equals(&*make("f", 2)), "{q:?}");
        assert!(!q.equals(&*make("f", 3)), "{q:?}");
        assert!(!q.equals(&*make("g", 2)), "{q:?}");
    }
    assert!(!makes[0]("f", 2).equals(&*makes[1]("f", 2)));
    assert!(MatchAllDocs.equals(&MatchAllDocs));
    assert!(!MatchAllDocs.equals(&MatchNoDocs));
}

/// A collector that takes runs of documents is given them: the whole range
/// without deletions, the live runs with some.
#[test]
fn the_range_bulk_scorer_collects_by_run() {
    struct Runs(Vec<(i32, i32)>);
    impl ScoringCollector for Runs {
        fn collect(&mut self, _doc: i32, _score: f32) {
            unreachable!("a run is collected as one");
        }
        fn collect_range(&mut self, min: i32, max: i32, _score: f32) {
            self.0.push((min, max));
        }
    }
    let runs = |live: Option<&lucene_util::fixed_bit_set::FixedBitSet>, min, max| {
        let mut c = Runs(Vec::new());
        let s = RangeBulkScorer::new(2, 9, 1.0).unwrap();
        s.score(&mut c, live, min, max);
        c.0
    };
    assert_eq!(runs(None, 0, 100), [(2, 9)]);
    assert_eq!(runs(None, 4, 6), [(4, 6)]);
    assert_eq!(runs(None, 4, 4), []);
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(10);
    for doc in [1, 3, 4, 7, 8, 9] {
        // FBS: every document is under the set's ten.
        live.set(doc);
    }
    assert_eq!(runs(Some(&live), 0, 100), [(3, 5), (7, 9)]);
    assert_eq!(runs(Some(&live), 5, 7), []);
}

#[test]
fn the_range_bulk_scorer_collects_its_window() {
    assert!(RangeBulkScorer::new(3, 3, 1.0).is_err());
    let s = RangeBulkScorer::new(2, 6, 1.5).unwrap();
    assert_eq!(s.cost(), 4);
    let mut all = TopDocsCollector::new(10);
    assert_eq!(s.score(&mut all, None, 0, 2), 2, "window before the range");
    assert_eq!(s.score(&mut all, None, 6, 9), NO_MORE, "window after it");
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(10);
    for doc in [2, 4, 5] {
        // FBS: constant indexes below the bitset's length of 10.
        live.set(doc);
    }
    assert_eq!(s.score(&mut all, Some(&live), 3, 5), 5);
    assert_eq!(s.score(&mut all, Some(&live), 5, 100), NO_MORE);
    let got: Vec<i32> = all.top_docs().iter().map(|d| d.doc_id).collect();
    assert_eq!(got, vec![4, 5]);
    // An empty range scores nothing.
    let mut none = TopDocsCollector::new(10);
    RangeBulkScorer::score_range((4, 4), None, 1.0, &mut none);
    assert!(none.top_docs().is_empty());
    // Lucene 10.6's `testEmptyScoringWindowInsideRange` (branch_10_6,
    // #16547): an empty window inside the range collects nothing and
    // returns where it stands.
    let s = RangeBulkScorer::new(20, 80, 1.0).unwrap();
    let mut none = TopDocsCollector::new(10);
    assert_eq!(s.score(&mut none, None, 40, 40), 40);
    assert!(none.top_docs().is_empty());
}

const NO_MORE: i32 = i32::MAX;

#[test]
fn the_skipper_supplier_finds_the_run() {
    use lucene_codecs::doc_values::{
        DocValuesSkipIndex, SkipIndexInterval, SkipIndexLevelInterval,
    };
    // Values ascending by doc: doc d has value d / 2, over 8 docs, in two
    // intervals of 4.
    // doc d has value d / 2 (ascending) or 3 - d / 2 (descending), over 8
    // docs in two intervals of 4.
    let value = |doc: i32, reverse: bool| {
        let v = i64::from(doc / 2);
        if reverse {
            3 - v
        } else {
            v
        }
    };
    let index_of = |reverse: bool| {
        let level = |min_doc: i32, max_doc: i32| {
            let (a, b) = (value(min_doc, reverse), value(max_doc, reverse));
            SkipIndexLevelInterval {
                max_doc_id: max_doc,
                min_doc_id: min_doc,
                max_value: a.max(b),
                min_value: a.min(b),
                doc_count: max_doc - min_doc + 1,
            }
        };
        DocValuesSkipIndex {
            min_value: 0,
            max_value: 3,
            doc_count: 8,
            max_doc_id: 7,
            max_value_count: 1,
            intervals: vec![
                SkipIndexInterval {
                    levels: vec![level(0, 3)],
                },
                SkipIndexInterval {
                    levels: vec![level(4, 7)],
                },
            ],
        }
    };
    let (asc, desc) = (index_of(false), index_of(true));
    let run = |lo: i64, hi: i64, reverse: bool| {
        let index = if reverse { &desc } else { &asc };
        let mut s = SortedSkipperScorerSupplier::new(index, reverse, lo, hi);
        let cost = s.cost();
        let mut cursor = -1i32;
        let range = s
            .range(|start, pred| {
                if start > cursor {
                    cursor = start;
                }
                while cursor < 8 {
                    if pred(value(cursor, reverse)) {
                        return Ok(cursor);
                    }
                    cursor += 1;
                }
                Ok(NO_MORE)
            })
            .unwrap();
        (range, cost)
    };
    assert_eq!(run(0, 3, false).0, (0, 8), "everything");
    assert_eq!(run(5, 9, false).0, (NO_MORE, NO_MORE), "nothing");
    assert_eq!(run(2, 1, false).0, (NO_MORE, NO_MORE), "empty range");
    assert_eq!(run(1, 2, false).0, (2, 6));
    assert_eq!(run(2, 3, false).0, (4, 8));
    assert_eq!(run(0, 0, false).0, (0, 2));
    assert!(run(1, 2, false).1 > 0);
    assert_eq!(run(0, 3, true).0, (0, 8));
    assert_eq!(run(1, 2, true).0, (2, 6));
    assert_eq!(run(0, 1, true).0, (4, 8));
    assert_eq!(run(3, 3, true).0, (0, 2));
    assert_eq!(run(2, 3, true).0, (0, 4));
}

#[test]
fn distance_feature_prunes_without_changing_the_top_hits() {
    let tmp = TempDir::new("doc-distance");
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..3000i64)
        .map(|i| vec![b(d::LongField::new("l", (i * 37) % 3001, Store::No))])
        .collect();
    let mut with_multi = seg;
    with_multi.push(vec![
        b(d::LongField::new("l", -50, Store::No)),
        b(d::LongField::new("l", 40, Store::No)),
    ]);
    with_multi.push(vec![b(d::StringField::new("id", "x", Store::No))]);
    let r = index(&tmp, vec![with_multi]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let q = long_field::new_distance_feature_query("l", 2.0, 1500, 100).unwrap();
    let mut all = search_all(&leaves, q.as_ref()).unwrap();
    all.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.doc_id.cmp(&b.doc_id)));
    for n in [1, 3, 10] {
        let mut top = TopDocsCollector::new(n);
        q.score_leaf(&leaves[0], 1.0, &mut top).unwrap();
        assert_eq!(top.top_docs(), &all[..n], "top {n}");
    }
    assert!(LongDistanceFeatureQuery::new("l", 0, 0).is_err());
    assert!(docs(&leaves, &LongDistanceFeatureQuery::new("id", 0, 1).unwrap()).is_empty());
    assert!(docs(&leaves, &LongDistanceFeatureQuery::new("zz", 0, 1).unwrap()).is_empty());
}

#[test]
fn fields_missing_a_structure_match_nothing() {
    let tmp = TempDir::new("doc-missing-structures");
    // Every name below exists only as a stored field, so each query finds its
    // field in the infos without the structure it reads.
    let stored = |name: &str| b(d::Field::stored(name, d::StoredValue::Int(1)));
    let r = index(
        &tmp,
        vec![vec![vec![
            stored("n"),
            stored("r"),
            stored("s"),
            b(d::StringField::new("k", "a", Store::No)),
            b(d::LongPoint::new("lp", &[1]).unwrap()),
        ]]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let queries: Vec<Box<dyn DocumentQuery>> = vec![
        Box::new(numeric_doc_values_field::new_slow_range_query(
            "absent", 0, 1,
        )),
        Box::new(numeric_doc_values_field::new_slow_set_query("absent", &[1])),
        Box::new(sorted_doc_values_field::new_slow_exact_query(
            "absent", b"a",
        )),
        Box::new(sorted_set_doc_values_field::new_slow_set_query(
            "absent",
            &[b"a"],
        )),
        Box::new(keyword_field::new_set_query("k", &[b"a"])),
        Box::new(int_range::new_intersects_query("r", &[0], &[1]).unwrap()),
        Box::new(int_point::new_range_query("n", 0, 1).unwrap()),
        Box::new(int_field::new_range_query("n", 0, 1).unwrap()),
        Box::new(LongDistanceFeatureQuery::new("lp", 0, 1).unwrap()),
    ];
    for q in &queries {
        assert!(docs(&leaves, q.as_ref()).is_empty(), "{q:?}");
    }
    // `DocValues.checkField` refuses a field that is there without the doc
    // values a query was asked to read.
    let refused: Vec<Box<dyn DocumentQuery>> = vec![
        Box::new(numeric_doc_values_field::new_slow_range_query("n", 0, 1)),
        Box::new(numeric_doc_values_field::new_slow_set_query("n", &[1])),
        Box::new(sorted_doc_values_field::new_slow_exact_query("s", b"a")),
        Box::new(sorted_set_doc_values_field::new_slow_set_query(
            "s",
            &[b"a"],
        )),
        Box::new(int_range_doc_values_field::new_slow_intersects_query("r", &[0], &[1]).unwrap()),
    ];
    for q in &refused {
        let e = err(&leaves, q.as_ref());
        assert!(e.contains("unexpected docvalues type NONE"), "{q:?}: {e}");
    }
    assert_eq!(
        docs(&leaves, &keyword_field::new_exact_query("k", b"a")),
        vec![0]
    );
}

#[test]
fn skip_indexes_answer_whole_segments() {
    let tmp = TempDir::new("doc-skip-whole");
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..40i64)
        .map(|i| {
            vec![
                b(d::NumericDocValuesField::indexed_field("n", i)),
                b(d::SortedSetDocValuesField::indexed_field(
                    "s",
                    format!("v{:02}", i % 7),
                )),
                b(d::SortedNumericDocValuesField::new("m", i)),
                b(d::SortedNumericDocValuesField::new("m", i + 100)),
                b(d::SortedSetDocValuesField::new(
                    "one",
                    format!("o{}", i % 3),
                )),
            ]
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let all: Vec<i32> = (0..40).collect();
    assert_eq!(
        docs(
            &leaves,
            &numeric_doc_values_field::new_slow_range_query("n", -5, 100)
        ),
        all
    );
    assert!(docs(
        &leaves,
        &numeric_doc_values_field::new_slow_range_query("n", 50, 60)
    )
    .is_empty());
    assert_eq!(
        docs(
            &leaves,
            &numeric_doc_values_field::new_slow_range_query("n", 3, 4)
        ),
        vec![3, 4]
    );
    assert_eq!(
        docs(
            &leaves,
            &sorted_set_doc_values_field::new_slow_range_query(
                "s",
                Some(b"a"),
                Some(b"z"),
                true,
                true
            )
        ),
        all
    );
    assert!(docs(
        &leaves,
        &sorted_set_doc_values_field::new_slow_range_query("s", Some(b"x"), Some(b"z"), true, true)
    )
    .is_empty());
    assert!(docs(
        &leaves,
        &sorted_set_doc_values_field::new_slow_range_query(
            "s",
            Some(b"v03"),
            Some(b"v02"),
            true,
            true
        )
    )
    .is_empty());
    // Multi-valued sets: values below the set's minimum are skipped, one
    // above its maximum ends the document.
    assert_eq!(
        docs(
            &leaves,
            &sorted_numeric_doc_values_field::new_slow_set_query("m", &[5, 6])
        ),
        vec![5, 6]
    );
    assert_eq!(
        docs(
            &leaves,
            &sorted_numeric_doc_values_field::new_slow_set_query("m", &[105, 1000])
        ),
        vec![5]
    );
    // A single-valued SORTED_SET field.
    assert_eq!(
        docs(
            &leaves,
            &sorted_set_doc_values_field::new_slow_exact_query("one", b"o1")
        )
        .len(),
        13
    );
    // `advance_until` past the last document.
    let mut cursor = -1;
    assert_eq!(
        doc_values_queries::advance_until(0, &mut cursor, 3, |_| Ok(false)).unwrap(),
        NO_MORE
    );
    assert_eq!(cursor, NO_MORE);
    let mut cursor = 5;
    assert_eq!(
        doc_values_queries::advance_until(2, &mut cursor, 9, |d| Ok(d == 7)).unwrap(),
        7,
        "starts where the cursor already is"
    );
}

#[test]
fn range_trees_with_inside_cells() {
    let tmp = TempDir::new("doc-range-tree");
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..3000i32)
        .map(|i| {
            vec![
                b(d::IntRange::new("r", &[i], &[i + 5]).unwrap()),
                b(d::IntRangeDocValuesField::new("rdv", &[i], &[i + 5]).unwrap()),
            ]
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    for (q, want) in [
        (
            int_range::new_within_query("r", &[100], &[2000]).unwrap(),
            1896,
        ),
        (
            int_range::new_intersects_query("r", &[100], &[2000]).unwrap(),
            1906,
        ),
        (
            int_range::new_contains_query("r", &[100], &[101]).unwrap(),
            5,
        ),
        (
            int_range::new_crosses_query("r", &[100], &[2000]).unwrap(),
            10,
        ),
    ] {
        assert_eq!(docs(&leaves, &q).len(), want, "{q:?}");
    }
    let dv = int_range_doc_values_field::new_slow_intersects_query("rdv", &[100], &[2000]).unwrap();
    assert_eq!(docs(&leaves, &dv).len(), 1906);
    let r0 = leaves[0].reader.unwrap();
    let info = r0
        .field_infos()
        .fields
        .iter()
        .find(|f| f.name == "rdv")
        .unwrap();
    let (meta, data) = r0.doc_values_for_field(info.number).unwrap();
    let mut values = BinaryRangeDocValues::new(
        lucene_codecs::doc_values::BinaryReader::new(data, meta.binary_entry(info.number).unwrap()),
        1,
        4,
    );
    assert!(format!("{values:?}").contains("packed_len"));
    assert_eq!(values.packed_value(0).unwrap().unwrap().len(), 8);
    let mut too_wide = BinaryRangeDocValues::new(
        lucene_codecs::doc_values::BinaryReader::new(data, meta.binary_entry(info.number).unwrap()),
        2,
        4,
    );
    assert!(too_wide.packed_value(0).is_err());
}

#[test]
fn distance_feature_over_numeric_values_and_edge_origins() {
    let tmp = TempDir::new("doc-distance-edges");
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..2000i64)
        .map(|i| {
            vec![
                b(d::LongPoint::new("x", &[i]).unwrap()),
                b(d::NumericDocValuesField::new("x", i)),
                b(d::LongPoint::new("s", &[i]).unwrap()),
                b(d::SortedDocValuesField::new("s", "v")),
                b(d::LongField::new("up", i - 1000, Store::No)),
            ]
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert!(
        err(&leaves, &LongDistanceFeatureQuery::new("s", 0, 1).unwrap())
            .contains("unexpected docvalues")
    );
    // Every document scores closer to the origin than the one before, so the
    // collector's threshold rises on every hit and the scorer keeps pruning.
    for (origin, pivot) in [
        (2000, 10),
        (i64::MIN + 3, 1_000_000),
        (i64::MAX - 3, 1_000_000),
    ] {
        for field in ["x", "up"] {
            let q = LongDistanceFeatureQuery::new(field, origin, pivot).unwrap();
            let mut all = search_all(&leaves, &q).unwrap();
            all.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.doc_id.cmp(&b.doc_id)));
            for n in [1, 4] {
                let mut top = TopDocsCollector::new(n);
                q.score_leaf(&leaves[0], 1.0, &mut top).unwrap();
                assert_eq!(top.top_docs(), &all[..n], "{field} {origin} top {n}");
            }
        }
    }
}

#[test]
fn point_fields_without_points_or_doc_values() {
    let tmp = TempDir::new("doc-point-shapes");
    let r = index(
        &tmp,
        vec![vec![vec![
            b(d::Field::stored("n", d::StoredValue::Int(1))),
            b(d::NumericDocValuesField::new("dvonly", 1)),
        ]]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    assert!(docs(&leaves, &int_point::new_set_query("n", &[1]).unwrap()).is_empty());
    assert!(docs(&leaves, &int_field::new_set_query("n", &[1]).unwrap()).is_empty());
    assert!(docs(&leaves, &int_field::new_set_query("dvonly", &[1]).unwrap()).is_empty());
    assert!(docs(
        &leaves,
        &double_field::new_exact_query("absent", 1.0).unwrap()
    )
    .is_empty());
}

/// `TestSkipBlockRangeIterator`/`TestDocValuesRangeIterator`'s run ends
/// (Lucene 10.5.2, #16450): over real 4096-document skip blocks -- one
/// `YES`, one `MAYBE`, one `YES_IF_PRESENT` -- the approximation's run is
/// the block, and the two-phase iterator's (`match_run_end`) is the empty
/// run `doc` everywhere but in the `YES` block.
#[test]
fn skip_block_run_ends_follow_the_block_match() {
    let tmp = TempDir::new("doc-skip-run-end");
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..3 * 4096i64)
        .map(|i| match i / 4096 {
            0 => vec![b(d::NumericDocValuesField::indexed_field("n", 5))],
            1 => vec![b(d::NumericDocValuesField::indexed_field(
                "n",
                if i % 2 == 0 { 50 } else { 5 },
            ))],
            _ if i % 2 == 0 => vec![b(d::NumericDocValuesField::indexed_field("n", 6))],
            _ => vec![b(d::StringField::new("other", "x", Store::No))],
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let leaf = &leaves[0];
    let info = field_info(leaf, "n").unwrap().unwrap();
    let s = doc_values_queries::skip_index(leaf, info).unwrap().unwrap();
    let mut it = dense_bulk::SkipBlocks::new(s, 0, 10);
    // YES: the block (and no further, the level above holds a MAYBE block).
    assert_eq!(it.next_doc(), 0);
    assert_eq!(it.doc_id_run_end(), 4096);
    assert_eq!(it.match_run_end(), 4096);
    // MAYBE: the approximation's run is the block, the match run empty.
    it.skip_to(4095);
    assert_eq!(it.next_doc(), 4096);
    assert_eq!(it.block().0, 8191);
    assert_eq!(it.doc_id_run_end(), 8192);
    assert_eq!(it.match_run_end(), 4096);
    assert_eq!(it.next_doc(), 4097);
    assert_eq!(it.doc_id_run_end(), 8192);
    assert_eq!(it.match_run_end(), 4097);
    // YES_IF_PRESENT: likewise.
    it.skip_to(8191);
    assert_eq!(it.next_doc(), 8192);
    // (the block ends at its last document with a value, 12286)
    assert_eq!(it.doc_id_run_end(), 3 * 4096 - 1);
    assert_eq!(it.match_run_end(), 8192);
    assert_eq!(it.next_doc(), 8193);
    assert_eq!(it.match_run_end(), 8193);
    // The queries over those blocks still confirm each candidate.
    let want: Vec<i32> = (0..3 * 4096)
        .filter(|&i| i < 4096 || (i % 2 == 1) == (i < 8192))
        .collect();
    assert_eq!(
        docs(
            &leaves,
            &numeric_doc_values_field::new_slow_range_query("n", 0, 10)
        ),
        want
    );
}

/// `TestDocValuesOrdinalSetIterator.testOrdinalSetDocIDRunEndFalsePositive`
/// (Lucene 10.5.2, #16450): in a `WINDOW_SIZE + 1`-document segment whose
/// last document holds an ordinal inside the set's bounds but not in it,
/// that document is no match, though a range over the bounds takes it.
#[test]
fn ordinal_set_gap_in_the_trailing_window_is_no_match() {
    let tmp = TempDir::new("doc-ord-set-trailing");
    let max_doc = 4096 + 1;
    let seg: Vec<Vec<Box<dyn IndexableField>>> = (0..max_doc)
        .map(|i| {
            let v = if i == max_doc - 1 {
                "bbb"
            } else if i % 100 == 0 {
                "ccc"
            } else {
                "aaa"
            };
            vec![b(d::SortedDocValuesField::indexed_field("field", v))]
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let set = sorted_doc_values_field::new_slow_set_query("field", &[b"aaa", b"ccc"]);
    let all: Vec<i32> = (0..max_doc).collect();
    assert_eq!(docs(&leaves, &set), all[..all.len() - 1].to_vec());
    let range = sorted_doc_values_field::new_slow_range_query(
        "field",
        Some(b"aaa"),
        Some(b"ccc"),
        true,
        true,
    );
    assert_eq!(docs(&leaves, &range), all);
}

/// `TestDocValuesQueries.testDocValueQueryWhenFieldNameIsAlsoUsedForPoints`
/// (Lucene 10.5.2, #16629): a field holding both a `DoublePoint` and the
/// double's bits as numeric doc values must not let the points' (sortable)
/// range decide the doc-values range -- each exact-value query finds its one
/// document, with or without a skip index.
#[test]
fn doc_values_range_ignores_points_of_the_same_field() {
    let tmp = TempDir::new("doc-dv-points-same-field");
    let values = [
        f64::from_bits(1), // Double.MIN_VALUE
        f64::MAX,
        f64::NEG_INFINITY,
        f64::INFINITY,
        -f64::from_bits(1),
        -f64::MAX,
    ];
    let seg: Vec<Vec<Box<dyn IndexableField>>> = values
        .iter()
        .map(|&v| {
            let bits = v.to_bits() as i64;
            vec![
                b(d::DoublePoint::new("plain", &[v]).unwrap()),
                b(d::NumericDocValuesField::new("plain", bits)),
                b(d::DoublePoint::new("skip", &[v]).unwrap()),
                b(d::NumericDocValuesField::indexed_field("skip", bits)),
            ]
        })
        .collect();
    let r = index(&tmp, vec![seg]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    for (doc, &v) in values.iter().enumerate() {
        let bits = v.to_bits() as i64;
        for field in ["plain", "skip"] {
            let q = numeric_doc_values_field::new_slow_range_query(field, bits, bits);
            assert_eq!(docs(&leaves, &q), vec![doc as i32], "{field} {v}");
        }
    }
}

/// Lucene 10.6's `TestDocValuesQueries.testRangeQueryDenseSkipperPrimarySortWithBlocks*`
/// (branch_10_6, #16893): with a parent field only the blocks are sorted, by
/// their parent's key, so the dense-skipper primary-sort shortcut must not
/// derive a contiguous doc-ID range, though every document has a value.
#[test]
fn a_dense_skipper_primary_sort_with_blocks_is_not_a_doc_id_range() {
    use lucene_index::segment_info::{
        IndexSortField, IndexSortKind, NumericSortKey, SortedNumericSelector, SortedSetSelector,
        StringMissingValue,
    };
    type Field = fn(i64) -> Box<dyn IndexableField>;
    type Query = fn(i64, i64) -> Box<dyn DocumentQuery>;
    fn ords(lo: i64, hi: i64, sorted_set: bool) -> Box<dyn DocumentQuery> {
        let (lo, hi) = ([lo as u8], [hi as u8]);
        Box::new(if sorted_set {
            sorted_set_doc_values_field::new_slow_range_query(
                "field",
                Some(&lo),
                Some(&hi),
                true,
                true,
            )
        } else {
            sorted_doc_values_field::new_slow_range_query("field", Some(&lo), Some(&hi), true, true)
        })
    }
    let shapes: [(&str, IndexSortKind, Field, Query); 4] = [
        (
            "sorted-numeric",
            IndexSortKind::SortedNumeric {
                key: NumericSortKey::Long(None),
                selector: SortedNumericSelector::Min,
            },
            |v| b(d::SortedNumericDocValuesField::indexed_field("field", v)),
            |lo, hi| {
                Box::new(sorted_numeric_doc_values_field::new_slow_range_query(
                    "field", lo, hi,
                ))
            },
        ),
        (
            "numeric",
            IndexSortKind::Numeric(NumericSortKey::Long(None)),
            |v| b(d::NumericDocValuesField::indexed_field("field", v)),
            |lo, hi| {
                Box::new(numeric_doc_values_field::new_slow_range_query(
                    "field", lo, hi,
                ))
            },
        ),
        (
            "sorted-set",
            IndexSortKind::SortedSet {
                selector: SortedSetSelector::Min,
                missing: StringMissingValue::None,
            },
            |v| {
                b(d::SortedSetDocValuesField::indexed_field(
                    "field",
                    vec![v as u8],
                ))
            },
            |lo, hi| ords(lo, hi, true),
        ),
        (
            "sorted",
            IndexSortKind::String(StringMissingValue::None),
            |v| {
                b(d::SortedDocValuesField::indexed_field(
                    "field",
                    vec![v as u8],
                ))
            },
            |lo, hi| ords(lo, hi, false),
        ),
    ];
    for (name, kind, field, query) in shapes {
        for reverse in [false, true] {
            let tmp = TempDir::new(&format!("doc-blocks-{name}-{reverse}"));
            let dir = FsDirectory::open(tmp.path());
            {
                let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
                w.set_parent_field(Some("parent")).unwrap();
                w.set_index_sort(Some(&[IndexSortField {
                    field: "field".to_string(),
                    reverse,
                    kind: kind.clone(),
                }]))
                .unwrap();
                // Blocks [child 2, parent 1] and [child 0, parent 0].
                for (child, parent) in [(2, 1), (0, 0)] {
                    let mut c = Document::new();
                    c.add_boxed(field(child));
                    let mut p = Document::new();
                    p.add_boxed(field(parent));
                    w.add_fields_documents(&[c, p]).unwrap();
                }
                w.commit().unwrap();
            }
            let r = DirectoryReader::open(&dir).unwrap();
            assert!(r.segment_readers()[0].has_blocks());
            let opened = r.open_segments().unwrap();
            let leaves = opened.as_open_segments();
            // The blocks in parent order: the values by doc ID.
            let values: [i64; 4] = if reverse { [2, 1, 0, 0] } else { [0, 0, 2, 1] };
            for lo in 0..=2 {
                for hi in lo..=2 {
                    let want: Vec<i32> = (0..4)
                        .filter(|&d| (lo..=hi).contains(&values[d as usize]))
                        .collect();
                    let mut got = docs(&leaves, query(lo, hi).as_ref());
                    got.sort_unstable();
                    assert_eq!(got, want, "{name} reverse={reverse} [{lo}, {hi}]");
                }
            }
        }
    }
}

/// A distance feature inside a boolean query scores the documents it is asked
/// for, and leaves out only those that cannot make the top hits.
#[test]
fn distance_features_score_alike_in_a_boolean_query() {
    use crate::extended_query::DocumentClause;
    use crate::index_searcher::{IndexSearcher, SegmentNorms};
    use crate::query::{BooleanQuery, Clause, TermQuery};
    use lucene_index::buffered_updates::Term;
    use std::sync::Arc;

    let tmp = TempDir::new("doc-clause-distance");
    let doc = |i: i64| {
        let mut doc = vec![b(d::StringField::new(
            "tag",
            if i % 97 == 0 { "rare" } else { "often" },
            Store::No,
        ))];
        if i % 11 == 0 {
            doc.push(b(d::StringField::new("gone", "yes", Store::No)));
        }
        if i % 5 != 0 {
            let v = (i * 7919) % 10_007;
            let (lat, lon) = ((v % 170) as f64 - 85.0, (v % 350) as f64 - 175.0);
            doc.push(b(d::LongField::new("n", v, Store::No)));
            doc.push(b(d::LatLonPoint::new("g", lat, lon).unwrap()));
            doc.push(b(d::LatLonDocValuesField::new("g", lat, lon).unwrap()));
        }
        doc
    };
    index(
        &tmp,
        vec![
            (0..4_000).map(doc).collect(),
            (4_000..4_100).map(doc).collect(),
        ],
    );
    let dir = FsDirectory::open(tmp.path());
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.delete_documents_by_term(&[Term::new("gone", "yes")])
        .unwrap();
    w.commit().unwrap();
    let r = DirectoryReader::open(&dir).unwrap();
    assert_eq!(r.num_docs(), 3_727);
    let mut opened = r.open_segments().unwrap();
    opened.open_points().unwrap();
    let leaves = opened.as_open_segments();
    let norms: Vec<SegmentNorms<'_, '_>> = leaves.iter().map(|_| None).collect();
    let searcher = IndexSearcher::new(&leaves, &norms).unwrap();
    let queries: [Arc<dyn DocumentQuery>; 2] = [
        long_field::new_distance_feature_query("n", 3.0, 5_000, 100)
            .unwrap()
            .into(),
        geo::lat_lon_point::new_distance_feature_query("g", 3.0, 10.0, 10.0, 1e5)
            .unwrap()
            .into(),
    ];
    for (i, query) in queries.into_iter().enumerate() {
        let scores: std::collections::HashMap<i32, f32> = search_all(&leaves, query.as_ref())
            .unwrap()
            .into_iter()
            .map(|h| (h.doc_id, h.score))
            .collect();
        let near = || Clause::from(DocumentClause::new(format!("near{i}"), Arc::clone(&query)));
        let tag = |t: &str| Clause::from(TermQuery::new("tag", t.as_bytes().to_vec()));
        for (must, should) in [
            (vec![near()], vec![]),
            (vec![tag("rare")], vec![near()]),
            (vec![tag("often")], vec![near()]),
            (vec![tag("often"), near()], vec![]),
            (vec![], vec![tag("rare"), near()]),
        ] {
            let mut query = BooleanQuery::new();
            (query.must, query.should) = (must, should);
            let hits = |n: usize| -> Vec<(i32, f32)> {
                let top = searcher.search(&query, n).unwrap();
                top.score_docs.iter().map(|h| (h.doc, h.score)).collect()
            };
            let (all, top) = (hits(5_000), hits(10));
            assert_eq!(top, all[..10], "{query:?}");
            if query.must.len() + query.should.len() == 1 {
                assert_eq!(all.len(), scores.len());
                assert!(all.iter().all(|(doc, score)| scores[doc] == *score));
            }
        }
    }
}

/// Scores the feature only on segments of at least two documents.
#[derive(Debug)]
struct LargeSegmentsOnly(FeatureQuery);

impl DocumentQuery for LargeSegmentsOnly {
    fn scores_leaf(&self, leaf: &OpenSegment<'_>) -> Result<bool> {
        Ok(leaf.max_doc.is_some_and(|n| n >= 2))
    }

    fn constant_score(&self) -> bool {
        self.0.constant_score()
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.0.score_leaf(leaf, boost, collector)
    }
}

/// A document clause's filter restricts its matches (a filter matching
/// nothing leaves the query unfiltered), and its fallback runs on the
/// segments the query does not score.
#[test]
fn document_clause_filter_and_fallback() {
    use crate::extended_query::DocumentClause;
    use crate::index_searcher::{IndexSearcher, SegmentNorms};
    use crate::query::{BooleanQuery, Clause, ConstantScoreQuery, TermQuery};
    use std::sync::Arc;

    let tmp = TempDir::new("doc-clause-filter");
    let doc = |tag: &str, x: f32| {
        vec![
            b(d::StringField::new("tag", tag, Store::No)),
            b(d::FeatureField::new("f", "x", x).unwrap()),
        ]
    };
    let r = index(
        &tmp,
        vec![
            vec![doc("a", 2.0), doc("b", 4.0), doc("a", 8.0)],
            vec![doc("a", 3.0)],
        ],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms: Vec<SegmentNorms<'_, '_>> = leaves.iter().map(|_| None).collect();
    let searcher = IndexSearcher::new(&leaves, &norms).unwrap();
    let feature = || {
        Arc::new(LargeSegmentsOnly(FeatureQuery::new(
            "f",
            "x",
            FeatureFunction::Linear,
        )))
    };
    let tag = |t: &str| Clause::from(TermQuery::new("tag", t.as_bytes().to_vec()));
    let run = |clause: DocumentClause| {
        let mut top = BooleanQuery::new();
        top.must.push(clause.into());
        searcher
            .search(&top, 10)
            .unwrap()
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score))
            .collect::<Vec<_>>()
    };
    let value = |x: f32| d::FeatureField::decode_feature_value((x.to_bits() >> 15) as f32);

    // No fallback: the small segment scores the feature too.
    assert_eq!(
        run(DocumentClause::new("all", feature())),
        vec![
            (2, value(8.0)),
            (1, value(4.0)),
            (3, value(3.0)),
            (0, value(2.0))
        ]
    );
    let fallback = Clause::from(ConstantScoreQuery::new(tag("a"), 0.5));
    assert_eq!(
        run(DocumentClause::new("filtered", feature())
            .with_filter(tag("a"))
            .with_fallback(fallback.clone())),
        vec![(2, value(8.0)), (0, value(2.0)), (3, 0.5)]
    );
    assert_eq!(
        run(DocumentClause::new("unfiltered", feature())
            .with_filter(tag("zz"))
            .with_fallback(fallback.clone())),
        vec![(2, value(8.0)), (1, value(4.0)), (0, value(2.0)), (3, 0.5)]
    );
    let a = DocumentClause::new("k", feature()).with_filter(tag("a"));
    assert_ne!(a, DocumentClause::new("k", feature()));
    assert_ne!(a, a.clone().with_fallback(fallback.clone()));
    assert_eq!(
        format!("{:?}", a.with_fallback(fallback)),
        r#"DocumentClause(k, filter Term(TermQuery { field: "tag", term: [97], doc_freq: None, total_term_freq: None }), fallback ConstantScore(ConstantScoreQuery { inner: Term(TermQuery { field: "tag", term: [97], doc_freq: None, total_term_freq: None }), score: 0.5 }))"#
    );
}

/// Every match with its score, in collection order.
#[derive(Default)]
struct Hits(Vec<(i32, f32)>);

impl ScoringCollector for Hits {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.0.push((doc_id, score));
    }
}

/// A feature query runs as a term with impacts, alone or as boolean clauses,
/// and keeps the scores and top hits of scoring every posting.
#[test]
// ARITH: the generator's arithmetic is wrapping, and doc ids stay under 3000.
#[allow(clippy::arithmetic_side_effects)]
fn feature_queries_prune_by_impacts() {
    use crate::extended_query::DocumentClause;
    use crate::index_searcher::{IndexSearcher, SegmentNorms};
    use crate::query::{BooleanQuery, Clause};
    use std::collections::HashMap;
    use std::sync::Arc;

    let tmp = TempDir::new("feature-impacts");
    let mut state = 0x9e37_79b9_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    let docs: Vec<Vec<Box<dyn IndexableField>>> = (0..3000)
        .map(|_| {
            let mut fields = Vec::new();
            for name in ["x", "y"] {
                let r = next();
                if r % 4 != 0 {
                    let value = 0.01 + (r >> 8) as f32 / (1u32 << 24) as f32 * 50.0;
                    fields.push(b(d::FeatureField::new("f", name, value).unwrap()));
                }
            }
            fields
        })
        .collect();
    let r = index(&tmp, vec![docs]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms: Vec<SegmentNorms<'_, '_>> = leaves.iter().map(|_| None).collect();
    let searcher = IndexSearcher::new(&leaves, &norms).unwrap();
    let clause = |q: Box<dyn DocumentQuery>, boost: f32| -> Clause {
        let q: Arc<dyn DocumentQuery> = Arc::new(Boosted::new(q, boost).unwrap());
        DocumentClause::new(format!("{q:?}"), q).into()
    };
    let functions = [
        FeatureFunction::Linear,
        FeatureFunction::Log {
            scaling_factor: 1.5,
        },
        FeatureFunction::Saturation { pivot: Some(7.0) },
        FeatureFunction::Sigmoid { pivot: 7.0, a: 0.6 },
    ];
    for (i, function) in functions.into_iter().enumerate() {
        let x = || Box::new(FeatureQuery::new("f", "x", function)) as Box<dyn DocumentQuery>;
        let y = || {
            Box::new(FeatureQuery::new("f", "y", FeatureFunction::Linear)) as Box<dyn DocumentQuery>
        };
        // Every posting scored, summed per document.
        let mut want: HashMap<i32, f32> = HashMap::new();
        for (q, boost) in [(x(), 2.0f32), (y(), 0.5)] {
            let mut hits = Hits::default();
            Boosted::new(q, boost)
                .unwrap()
                .score_leaf(&leaves[0], 1.0, &mut hits)
                .unwrap();
            for (doc, score) in hits.0 {
                *want.entry(doc).or_default() += score;
            }
        }
        let mut want: Vec<(i32, f32)> = want.into_iter().collect();
        want.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut both = BooleanQuery::new();
        both.should.push(clause(x(), 2.0));
        both.should.push(clause(y(), 0.5));
        let got = searcher.search(&both, 10).unwrap();
        let got: Vec<(i32, f32)> = got.score_docs.iter().map(|h| (h.doc, h.score)).collect();
        assert_eq!(got.len(), 10, "function {i}");
        for ((gd, gs), (wd, ws)) in got.iter().zip(&want) {
            assert_eq!(gd, wd, "function {i}");
            assert!(
                (gs - ws).abs() <= ws.abs() * 1e-6,
                "function {i}: {gs} vs {ws}"
            );
        }
        // Alone: the exact scores, and every match counted without scores.
        let mut alone = BooleanQuery::new();
        alone.must.push(clause(x(), 2.0));
        let mut hits = Hits::default();
        Boosted::new(x(), 2.0)
            .unwrap()
            .score_leaf(&leaves[0], 1.0, &mut hits)
            .unwrap();
        let mut each = hits.0;
        each.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let got = searcher.search(&alone, 10).unwrap();
        let got: Vec<(i32, f32)> = got.score_docs.iter().map(|h| (h.doc, h.score)).collect();
        assert_eq!(got, each[..10].to_vec(), "function {i}");
        assert_eq!(searcher.count(&alone).unwrap(), each.len() as u64);
    }
    // A missing feature or field matches nothing; an unrewritten saturation
    // function keeps scoring every posting itself.
    let mut none = BooleanQuery::new();
    none.should.push(clause(
        Box::new(FeatureQuery::new("f", "zz", FeatureFunction::Linear)),
        1.0,
    ));
    none.should.push(clause(
        Box::new(FeatureQuery::new("g", "x", FeatureFunction::Linear)),
        1.0,
    ));
    assert!(searcher.search(&none, 10).unwrap().score_docs.is_empty());
    let unrewritten = FeatureQuery::new("f", "x", FeatureFunction::Saturation { pivot: None });
    assert!(unrewritten.sim_term(1.0).is_none());
}

/// A saturation feature query without a pivot is rewritten by the searcher's
/// search against the whole reader: its pivot the feature's mean value over
/// every segment, wherever the clause sits.
#[test]
fn a_saturation_query_without_a_pivot_is_rewritten_by_the_search() {
    use crate::extended_query::DocumentClause;
    use crate::index_searcher::{IndexSearcher, SegmentNorms};
    use crate::query::{BooleanQuery, Clause};
    use std::sync::Arc;

    let tmp = TempDir::new("feature-auto-pivot");
    let doc = |x: f32| vec![b(d::FeatureField::new("f", "x", x).unwrap())];
    let r = index(&tmp, vec![vec![doc(2.0), doc(4.0)], vec![doc(8.0)]]);
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms: Vec<SegmentNorms<'_, '_>> = leaves.iter().map(|_| None).collect();
    let searcher = IndexSearcher::new(&leaves, &norms).unwrap();
    let auto = feature_field::new_saturation_query_auto("f", "x").unwrap();
    assert!(auto.needs_rewrite());
    let freq = |x: f32| (x.to_bits() >> 15) as f32;
    let mean = (freq(2.0) + freq(4.0) + freq(8.0)) / 3.0;
    let pivot = d::FeatureField::decode_feature_value(mean);
    assert_eq!(
        feature::compute_pivot_feature_value(&leaves, "f", "x").unwrap(),
        pivot
    );
    let value = |x: f32| d::FeatureField::decode_feature_value(freq(x));
    let want: Vec<(i32, f32)> = [(2, 8.0f32), (1, 4.0), (0, 2.0)]
        .iter()
        .map(|&(doc, x)| (doc, 1.0 - pivot / (value(x) + pivot)))
        .collect();
    let clause = Clause::from(DocumentClause::new("auto", Arc::from(auto)));
    let mut top = BooleanQuery::new();
    top.must.push(clause.clone());
    let got = searcher.search(&top, 10).unwrap();
    let got: Vec<(i32, f32)> = got.score_docs.iter().map(|h| (h.doc, h.score)).collect();
    assert_eq!(got, want);
    // Inside a nested boolean too.
    let mut inner = BooleanQuery::new();
    inner.should.push(clause);
    let mut outer = BooleanQuery::new();
    outer.must.push(Clause::Boolean(Box::new(inner)));
    let got = searcher.search(&outer, 10).unwrap();
    let got: Vec<(i32, f32)> = got.score_docs.iter().map(|h| (h.doc, h.score)).collect();
    assert_eq!(got, want);
    let with = feature_field::new_saturation_query("f", "x", 1.0, 3.0).unwrap();
    assert!(!with.needs_rewrite());
}

#[test]
fn boosting_keeps_a_fieldless_query_constant_across_the_leaf() {
    let tmp = TempDir::new("boost-fieldless");
    let r = index(
        &tmp,
        vec![vec![vec![b(d::NumericDocValuesField::new("n", 3))]]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let boosted = Boosted::new(Box::new(MatchAllDocs), 3.0).unwrap();
    assert_eq!(boosted.field(), None);
    assert!(boosted.scores_leaf(&leaves[0]).unwrap());
    assert!(boosted.constant_score());
    assert_eq!(boosted.reads_no_terms(), MatchAllDocs.reads_no_terms());
    let top = search_top_docs(&leaves, &boosted, 1).unwrap();
    assert_eq!(top.score_docs[0].score, 3.0);
}

/// The hits of the clause `q` required on its own.
fn clause_hits(r: &DirectoryReader, q: crate::extended_query::DocumentClause) -> Vec<(i32, f32)> {
    use crate::query::{BooleanQuery, Clause};
    let opened = r.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms: Vec<crate::index_searcher::SegmentNorms<'_, '_>> =
        segments.iter().map(|_| None).collect();
    let s = crate::index_searcher::IndexSearcher::new(&segments, &norms).unwrap();
    let q = BooleanQuery::new().with_must([Clause::from(q)]);
    let top = s.search(&q, 10).unwrap();
    top.score_docs.iter().map(|h| (h.doc, h.score)).collect()
}

#[test]
fn a_clause_keeps_a_boost_inside_its_query() {
    use crate::extended_query::DocumentClause;
    let tmp = TempDir::new("document-boost");
    let r = index(
        &tmp,
        vec![vec![vec![b(d::StringField::new("id", "0", Store::No))]]],
    );
    let boosted = |q| Box::new(Boosted::new(q, 3.0).unwrap()) as Box<dyn DocumentQuery>;
    let q = |q: Box<dyn DocumentQuery>| DocumentClause::new("q", Arc::from(q));
    assert_eq!(
        clause_hits(&r, q(boosted(Box::new(MatchAllDocs)))),
        [(0, 3.0)]
    );
    let twice = boosted(boosted(Box::new(MatchAllDocs)));
    assert_eq!(clause_hits(&r, q(twice)), [(0, 9.0)]);
}

#[test]
fn a_boosted_vector_search_looks_among_the_eligible_documents() {
    use crate::extended_query::DocumentClause;
    use crate::knn_search::{KnnLeafKind, KnnLeafQuery, KnnTarget};
    use crate::query::{Clause, TermQuery};
    let tmp = TempDir::new("document-boost-knn");
    let euclidean = lucene_codecs::field_infos::VectorSimilarityFunction::Euclidean;
    let row = |id: &str, v: f32| {
        vec![
            b(d::StringField::new("id", id, Store::No)),
            b(d::KnnFloatVectorField::new("v", vec![v], euclidean).unwrap()),
        ]
    };
    let r = index(&tmp, vec![vec![row("0", 0.0), row("1", 1.0)]]);
    let kind = KnnLeafKind::TopK { k: 1, ef_search: 1 };
    let knn = || KnnLeafQuery::new("v", KnnTarget::Float(vec![0.0]), kind).unwrap();
    let nearest = |q: Box<dyn DocumentQuery>, id: &str| {
        let filter = Clause::Term(TermQuery::new("id", id));
        clause_hits(
            &r,
            DocumentClause::new("q", Arc::from(q)).with_filter(filter),
        )
    };
    assert_eq!(nearest(Box::new(knn()), "1"), [(1, 0.5)]);
    let boosted = || Box::new(Boosted::new(Box::new(knn()), 2.0).unwrap());
    assert_eq!(nearest(boosted(), "1"), [(1, 1.0)]);
    // A filter without documents leaves nothing to search.
    assert_eq!(nearest(boosted(), "2"), []);
    let all = DocumentClause::new("q", Arc::from(boosted() as Box<dyn DocumentQuery>));
    assert_eq!(clause_hits(&r, all), [(0, 2.0)]);
}

#[test]
fn a_range_of_every_long_matches_a_field_with_doc_values_alone() {
    let tmp = TempDir::new("document-full-range");
    let r = index(
        &tmp,
        vec![vec![
            vec![b(d::SortedNumericDocValuesField::new("f", 7))],
            vec![b(d::StringField::new("id", "1", Store::No))],
        ]],
    );
    let opened = r.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let range = |f: &str, lo, hi| docs(&leaves, &long_field::new_range_query(f, lo, hi).unwrap());
    assert_eq!(range("f", i64::MIN, i64::MAX), [0]);
    assert!(range("none", i64::MIN, i64::MAX).is_empty());
    // A bounded range needs both structures.
    assert!(range("f", 0, i64::MAX).is_empty());
}

#[test]
fn keyword_sets_collect_each_live_document_once() {
    // Enough documents that a small union is a list and a large one a set.
    let tmp = TempDir::new("keyword-union");
    let doc = |i: usize| {
        let mut fields = vec![b(d::KeywordField::new(
            "k",
            format!("v{:02}", i % 40),
            Store::No,
        ))];
        if i % 3 == 0 {
            fields.push(b(d::KeywordField::new("k", "third", Store::No)));
        }
        fields.push(b(d::KeywordField::new("all", "every", Store::No)));
        fields.push(b(d::KeywordField::new("all", format!("o{i}"), Store::No)));
        fields
    };
    let r = index(&tmp, vec![(0..4000).map(doc).collect()]);
    let mut opened = r.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(4000);
    live.set_range(0, 4000);
    // FBS: 4000 documents, set above.
    live.clear(3);
    // FBS: as above.
    live.clear(41);
    for deleted in [false, true] {
        let mut leaves = opened.as_open_segments();
        if deleted {
            leaves[0].live_docs = Some(&live);
        }
        let want = |f: &dyn Fn(usize) -> bool| -> Vec<i32> {
            (0..4000)
                .filter(|&i| f(i) && !(deleted && (i == 3 || i == 41)))
                .map(|i| i as i32)
                .collect()
        };
        let set =
            |field, terms: &[&[u8]]| docs(&leaves, &keyword_field::new_set_query(field, terms));
        assert_eq!(set("k", &[b"third"]), want(&|i| i % 3 == 0));
        assert_eq!(
            docs(&leaves, &keyword_field::new_exact_query("k", b"v01")),
            want(&|i| i % 40 == 1)
        );
        // Overlapping terms, past the size a list is kept at.
        assert_eq!(
            set("k", &[b"third", b"v01", b"v03", b"absent"]),
            want(&|i| i % 3 == 0 || i % 40 == 1 || i % 40 == 3)
        );
        // A handful of documents.
        assert_eq!(
            set("all", &[b"o41", b"o7", b"o3999"]),
            want(&|i| matches!(i, 7 | 41 | 3999))
        );
        // A term on every document is the only one read.
        assert_eq!(set("all", &[b"every", b"o1", b"o2"]), want(&|_| true));
        assert_eq!(crate::exec::multi_term::STREAMED_TERMS.with(|c| c.get()), 1);
    }
}

/// `BoostQuery`'s constructor: `-0.0`, a negative and a non-finite boost are
/// refused, by the distance queries that take one as their weight too.
#[test]
fn a_boost_must_be_a_positive_float() {
    use crate::document::geo::lat_lon_point;
    use crate::document::point_queries::long_field;
    for weight in [-1.0, -0.0, f32::NAN, f32::INFINITY] {
        for got in [
            Boosted::new(Box::new(MatchAllDocs), weight).map(|q| Box::new(q) as Box<_>),
            lat_lon_point::new_distance_feature_query("f", weight, 0.0, 0.0, 1.0),
            long_field::new_distance_feature_query("f", weight, 0, 1),
        ] {
            let got: Result<Box<dyn DocumentQuery>> = got;
            let e = got.unwrap_err().to_string();
            assert!(e.contains("boost must be a positive float, got "), "{e}");
        }
    }
    assert!(Boosted::new(Box::new(MatchAllDocs), 0.0).is_ok());
}
