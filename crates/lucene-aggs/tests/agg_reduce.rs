#![allow(clippy::arithmetic_side_effects)]
//! `reduce` merges the per-slice results of `aggregate_tree` into the
//! one-slice result: metrics, `histogram`, `date_histogram`, `range` and
//! `filters` with sub-aggregations, over every slicing of a many-segment
//! index and several queries; refuses trees with `terms`; enforces the
//! bucket limit on the merged result.

use std::collections::HashMap;

use lucene_aggs::agg_reduce::{is_reducible, reduce};
use lucene_aggs::bucket_aggs::{
    aggregate_tree, AggNode, AggResult, DateRounding, Globals, RoundingKind, TermsOrder,
};
use lucene_aggs::metric_aggs::{self, Source, ValueKind};
use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::index_writer::{
    ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerm,
};
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::multi_segment::OpenSegment;
use lucene_search::query::{ConstantScoreQuery, MatchAllDocsQuery, PointsRangeQuery};
use lucene_search::{BooleanQuery, Clause, TermQuery};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

const HOST: i32 = 0;
const TS: i32 = 1;
const DUR: i32 = 2;
const BODY: i32 = 3;
const ID: i32 = 4;

fn term(t: &[u8]) -> InvertedTerm {
    InvertedTerm {
        term: t.to_vec(),
        freq: 1,
        positions: Vec::new(),
        offsets: Vec::new(),
        payloads: Vec::new(),
    }
}

/// Document `i`: a host among a growing set (later segments bring new
/// terms, which move the global ordinals of the earlier ones), a time that
/// grows with `i`, a duration (every 9th has none) and a body word.
fn doc(i: usize, big: bool) -> ExplicitDocument {
    // New hosts sort first: the earlier hosts' global ordinals move up.
    let host = format!("h{:02}", 50 - (i * 7) % (3 + i / 150));
    let ts = 1_000 + i as i64 * 10;
    let mut doc_values = vec![
        StoredField {
            field_number: HOST,
            value: FieldValue::Binary(host.clone().into_bytes()),
        },
        StoredField {
            field_number: TS,
            value: FieldValue::Long(ts),
        },
    ];
    if i % 9 != 8 {
        doc_values.push(StoredField {
            field_number: DUR,
            value: FieldValue::Long(((i * 31) % 97) as i64 - 20 + if big { 1 << 51 } else { 0 }),
        });
    }
    let mut packed = vec![0u8; 8];
    lucene_util::numeric_utils::long_to_sortable_bytes(ts, &mut packed, 0);
    ExplicitDocument {
        stored: Vec::new(),
        fields: ExplicitFields {
            inverted: vec![
                InvertedField {
                    field_number: HOST,
                    terms: vec![term(host.as_bytes())].into(),
                    norm: None,
                },
                InvertedField {
                    field_number: BODY,
                    terms: vec![term(format!("w{}", i % 4).as_bytes())].into(),
                    norm: None,
                },
                InvertedField {
                    field_number: ID,
                    terms: vec![term(format!("{i}").as_bytes())].into(),
                    norm: None,
                },
            ],
            doc_values,
            points: vec![StoredField {
                field_number: TS,
                value: FieldValue::Binary(packed),
            }],
            ..ExplicitFields::default()
        },
    }
}

fn writer(dir: &FsDirectory) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    let docs = |name: &str, number| {
        FieldInfo::new(name, number)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true)
    };
    w.register_field(docs("host", HOST).with_doc_values(
        DocValuesType::SortedSet,
        DocValuesSkipIndexType::None,
        -1,
    ))
    .unwrap();
    w.register_field(
        FieldInfo::new("ts", TS)
            .with_points(1, 1, 8)
            .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1),
    )
    .unwrap();
    w.register_field(FieldInfo::new("dur", DUR).with_doc_values(
        DocValuesType::Numeric,
        DocValuesSkipIndexType::None,
        -1,
    ))
    .unwrap();
    w.register_field(docs("body", BODY)).unwrap();
    w.register_field(docs("id", ID)).unwrap();
    w
}

fn add(w: &mut IndexWriter<'_>, from: usize, to: usize, every: usize) {
    add_docs(w, from, to, every, false);
}

fn add_docs(w: &mut IndexWriter<'_>, from: usize, to: usize, every: usize, big: bool) {
    for i in from..to {
        w.add_explicit_documents(vec![doc(i, big)]).unwrap();
        if i % every == every - 1 {
            w.commit().unwrap();
        }
    }
    w.commit().unwrap();
}

fn metric(field: &str, needs: u8) -> AggNode {
    AggNode::Metric {
        field: field.to_string(),
        missing: None,
        kind: ValueKind::Long,
        source: Source::DocValues,
        needs,
        script: None,
    }
}

fn terms(field: &str, shard_size: usize, order: TermsOrder, subs: Vec<AggNode>) -> AggNode {
    AggNode::Terms {
        field: field.to_string(),
        missing: None,
        accepted: None,
        shard_size,
        order,
        zero_buckets: false,
        subs,
    }
}

fn date_histogram(interval: i64, subs: Vec<AggNode>) -> AggNode {
    AggNode::DateHistogram {
        script: None,
        field: "ts".to_string(),
        missing: None,
        rounding: DateRounding {
            kind: RoundingKind::Interval(interval),
            zone_ms: 0,
            region: None,
            offset: 0,
        },
        hard_bounds: (None, None),
        subs,
    }
}

fn t(field: &str, value: &str) -> Clause {
    Clause::Term(TermQuery::new(field, value.as_bytes()))
}

fn range(min: i64, max: i64) -> Clause {
    Clause::PointsRange(PointsRangeQuery::new("ts", min, max))
}

fn filtered(clauses: Vec<Clause>) -> BooleanQuery {
    let mut q = BooleanQuery::new();
    q.filter = clauses;
    q
}

fn reducible_trees() -> Vec<Vec<AggNode>> {
    vec![
        vec![date_histogram(
            700,
            vec![metric("dur", metric_aggs::NEED_ALL)],
        )],
        vec![
            metric(
                "dur",
                metric_aggs::NEED_COUNT
                    | metric_aggs::NEED_SUM
                    | metric_aggs::NEED_MIN_MAX
                    | metric_aggs::NEED_SQ,
            ),
            date_histogram(1_000, Vec::new()),
        ],
        vec![AggNode::Histogram {
            script: None,
            field: "dur".to_string(),
            missing: None,
            kind: ValueKind::Long,
            interval: 7.0,
            offset: 1.0,
            hard_bounds: (None, None),
            subs: vec![
                date_histogram(2_000, vec![metric("dur", metric_aggs::NEED_COUNT)]),
                metric("ts", metric_aggs::NEED_MIN_MAX),
            ],
        }],
        vec![AggNode::Range {
            script: None,
            field: "dur".to_string(),
            missing: Some(0),
            kind: ValueKind::Long,
            ranges: vec![(f64::NEG_INFINITY, 0.0), (0.0, 30.0), (30.0, f64::INFINITY)],
            subs: vec![AggNode::Filters {
                filters: vec![
                    filtered(vec![t("body", "w1")]),
                    filtered(vec![t("body", "w2")]),
                ],
                other: true,
                subs: vec![date_histogram(
                    3_000,
                    vec![metric("dur", metric_aggs::NEED_SUM)],
                )],
            }],
        }],
    ]
}

fn queries(end: i64) -> Vec<BooleanQuery> {
    let mut all = BooleanQuery::new();
    all.must
        .push(Clause::MatchAllDocs(MatchAllDocsQuery::new(i32::MAX)));
    vec![
        all,
        filtered(vec![range(end - 2_500, end)]),
        filtered(vec![t("body", "w3"), range(end - 5_000, end)]),
        filtered(vec![Clause::ConstantScore(Box::new(
            ConstantScoreQuery::new(range(end - 4_000, end + 50), 1.0),
        ))]),
        filtered(vec![t("body", "nothing")]),
    ]
}

fn built() -> (TempDir, FsDirectory) {
    let tmp = TempDir::new("agg-reduce");
    let dir = FsDirectory::open(tmp.path());
    {
        let mut w = writer(&dir);
        add(&mut w, 0, 900, 100);
    }
    (tmp, dir)
}

#[test]
fn reduced_slices_equal_the_one_slice_result() {
    let (_tmp, dir) = built();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments: Vec<OpenSegment<'_>> = opened.as_open_segments();
    let readers = reader.segment_readers();
    let n = segments.len();
    assert!(n >= 8, "{n} segments");
    let ords = HashMap::new();
    let globals = Globals::new(&ords);
    let slicings: Vec<Vec<Vec<usize>>> = vec![
        vec![(0..n / 2).collect(), (n / 2..n).collect()],
        vec![
            (0..n).filter(|i| i % 3 == 0).collect(),
            (0..n).filter(|i| i % 3 == 1).collect(),
            (0..n).filter(|i| i % 3 == 2).collect(),
        ],
        (0..n).map(|i| vec![i]).collect(),
    ];
    let end = 1_000 + 900 * 10;
    for (ti, nodes) in reducible_trees().iter().enumerate() {
        assert!(is_reducible(nodes));
        for (qi, q) in queries(end).iter().enumerate() {
            let whole: Vec<usize> = (0..n).collect();
            let one = aggregate_tree(&segments, readers, q, nodes, &globals, &[whole], None)
                .unwrap()
                .remove(0);
            for slices in &slicings {
                let parts =
                    aggregate_tree(&segments, readers, q, nodes, &globals, slices, None).unwrap();
                let merged = reduce(nodes, parts.clone(), usize::MAX).unwrap();
                assert_eq!(
                    format!("{merged:?}"),
                    format!("{one:?}"),
                    "tree {ti} query {qi} slices {slices:?}"
                );
                // The same parts merge to the same bytes.
                let again = reduce(nodes, parts, usize::MAX).unwrap();
                assert_eq!(format!("{again:?}"), format!("{merged:?}"));
            }
        }
    }
}

#[test]
fn trees_with_terms_are_not_reducible() {
    let t = terms("host", 3, TermsOrder::CountDesc, Vec::new());
    assert!(!is_reducible(std::slice::from_ref(&t)));
    assert!(!is_reducible(&[date_histogram(1_000, vec![t])]));
}

#[test]
fn the_merged_buckets_are_held_to_the_limit() {
    let (_tmp, dir) = built();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    let n = segments.len();
    let ords = HashMap::new();
    let globals = Globals::new(&ords);
    let nodes = vec![date_histogram(100, Vec::new())];
    let slices = vec![(0..n / 2).collect(), (n / 2..n).collect()];
    let mut all = BooleanQuery::new();
    all.must
        .push(Clause::MatchAllDocs(MatchAllDocsQuery::new(i32::MAX)));
    let parts = aggregate_tree(&segments, readers, &all, &nodes, &globals, &slices, None).unwrap();
    let AggResult::DateHistogram { buckets, .. } = &parts[0][0] else {
        panic!("not a date histogram");
    };
    let each = buckets[0].len();
    assert!(each > 10);
    assert_eq!(
        reduce(&nodes, vec![parts[0].clone()], each).unwrap(),
        parts[0]
    );
    assert!(matches!(
        reduce(&nodes, vec![parts[0].clone(), vec![]], usize::MAX),
        Err(lucene_search::Error::TermsAggType(_))
    ));
    assert!(matches!(
        reduce(
            &[metric("ts", metric_aggs::NEED_COUNT)],
            parts.clone(),
            usize::MAX
        ),
        Err(lucene_search::Error::TermsAggType(_))
    ));
    assert!(reduce(&nodes, parts.clone(), each).is_err());
    assert!(reduce(&nodes, parts, usize::MAX).is_ok());
}
