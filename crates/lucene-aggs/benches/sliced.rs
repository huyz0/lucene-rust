//! Terms and metrics over the same four leaves. Run with
//! `cargo bench -p lucene-aggs --bench sliced`.
#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;
use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use lucene_aggs::agg_reduce::reduce;
use lucene_aggs::bucket_aggs::{aggregate_tree, AggNode, AggResult, Globals};
use lucene_aggs::metric_aggs::{
    aggregate_sliced_counting, MetricSpec, MetricState, Source, ValueKind, NEED_ALL,
};
use lucene_aggs::terms_agg::{TermsResult, TermsSpec};
use lucene_index::document::{
    Document, NumericDocValuesField, SortedDocValuesField, Store, StringField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::{BooleanQuery, Clause, TermQuery};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const LEAVES: usize = 4;
const SHARD_SIZE: usize = 25;
const DOCS: usize = 65 * 128;

/// Each local ordinal maps to four different keys. In global byte order
/// those keys interleave, with the last leaf's key first.
fn key(leaf: usize, ord: usize) -> String {
    format!("k{ord:02}-{}", LEAVES - 1 - leaf)
}

fn build(dir: &FsDirectory) {
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut writer = IndexWriter::open(dir, Vec::new(), "Lucene104", version).unwrap();
    for leaf in 0..LEAVES {
        let mut docs = Vec::with_capacity(DOCS);
        for d in 0..DOCS {
            let mut doc = Document::new();
            let filter = if d % 64 == 0 { "sparse" } else { "dense" };
            doc.add(StringField::new("body", filter, Store::No));
            doc.add(SortedDocValuesField::new(
                "key",
                key(leaf, (d % 65).min(63)),
            ));
            doc.add(NumericDocValuesField::new(
                "value",
                (leaf * DOCS + d) as i64,
            ));
            docs.push(doc);
        }
        writer.add_fields_documents(&docs).unwrap();
        writer.commit().unwrap();
    }
}

/// The values are small integers, so even the sum is exactly representable.
fn expected_stats(leaves: &[usize], sparse: bool) -> MetricState {
    let mut state = MetricState::default();
    for &leaf in leaves {
        for d in 0..DOCS {
            if (d % 64 == 0) == sparse {
                let value = (leaf * DOCS + d) as f64;
                state.count += 1;
                state.sum += value;
                state.min = state.min.min(value);
                state.max = state.max.max(value);
            }
        }
    }
    state.min_of_mins = state.min;
    state.max_of_maxes = state.max;
    state
}

/// A stride of 64 visits all 65 slots twice. Slot 64 repeats key 63,
/// giving each leaf a high-count winner and 63 tied candidates for the cut.
fn expected_terms(leaves: &[usize], sparse: bool) -> TermsResult {
    let per_slot: u64 = if sparse { 2 } else { 126 };
    let mut buckets = Vec::new();
    for &leaf in leaves {
        for ord in 0..64 {
            let count = if ord == 63 { 2 * per_slot } else { per_slot };
            buckets.push((key(leaf, ord).into_bytes(), count));
        }
    }
    // Select by descending count and ascending key, then emit in key order.
    buckets.sort_unstable_by(|(a, n), (b, m)| m.cmp(n).then_with(|| a.cmp(b)));
    assert_eq!(buckets[SHARD_SIZE - 1].1, buckets[SHARD_SIZE].1);
    let other_doc_count = buckets.drain(SHARD_SIZE..).map(|(_, n)| n).sum();
    buckets.sort_unstable();
    TermsResult {
        buckets,
        other_doc_count,
    }
}

fn bench_sliced(c: &mut Criterion) {
    let tmp = TempDir::new("agg-sliced-bench");
    let dir = FsDirectory::open(tmp.path());
    build(&dir);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    assert_eq!(segments.len(), LEAVES);
    let ords = [reader.global_ords("key").unwrap()];
    assert_eq!(ords[0].value_count(), LEAVES * 64);
    let terms = [TermsSpec {
        field: "key".into(),
        shard_size: SHARD_SIZE,
    }];
    let metrics = [MetricSpec {
        field: "value".into(),
        kind: ValueKind::Long,
        source: Source::DocValues,
        needs: NEED_ALL,
    }];
    let nodes = [AggNode::Metric {
        field: "value".into(),
        missing: None,
        kind: ValueKind::Long,
        source: Source::DocValues,
        needs: NEED_ALL,
        script: None,
    }];
    let empty = HashMap::new();
    let globals = Globals::new(&empty);
    let whole = vec![(0..LEAVES).collect::<Vec<_>>()];
    let split = vec![vec![0, 2], vec![1, 3]];
    let by_leaf: Vec<_> = (0..LEAVES).map(|leaf| vec![leaf]).collect();

    for filter in ["sparse", "dense"] {
        let mut group = c.benchmark_group(format!("aggs/{filter}"));
        let sparse = filter == "sparse";
        let query = BooleanQuery {
            filter: vec![Clause::Term(TermQuery::new("body", filter.as_bytes()))],
            ..Default::default()
        };
        let per_leaf = if sparse { DOCS / 64 } else { DOCS - DOCS / 64 };
        for (name, slices) in [("terms25_stats_one", &whole), ("terms25_stats_two", &split)] {
            let collect = || {
                aggregate_sliced_counting(
                    &segments, readers, &query, &metrics, &terms, &ords, slices, None,
                )
                .unwrap()
            };
            let (parts, hits) = collect();
            assert_eq!(hits, vec![Some(per_leaf as u64); LEAVES]);
            assert_eq!(parts.len(), slices.len());
            for ((stats, buckets), leaves) in parts.iter().zip(slices) {
                assert_eq!(stats, &[expected_stats(leaves, sparse)]);
                assert_eq!(buckets, &[expected_terms(leaves, sparse)]);
            }
            group.bench_function(name, |b| b.iter(collect));
        }

        // Truncated terms cannot be reduced exactly. Benchmark the production
        // metric reducer separately, with cloning outside the timed region.
        let collect = || {
            aggregate_tree(&segments, readers, &query, &nodes, &globals, &by_leaf, None).unwrap()
        };
        let parts = collect();
        assert_eq!(parts.len(), LEAVES);
        for (part, leaves) in parts.iter().zip(&by_leaf) {
            assert_eq!(
                part,
                &[AggResult::Metric(vec![expected_stats(leaves, sparse)])]
            );
        }
        let merge = |parts| reduce(&nodes, parts, usize::MAX).unwrap();
        assert_eq!(
            merge(parts.clone()),
            vec![AggResult::Metric(vec![expected_stats(&whole[0], sparse)])]
        );
        group.bench_function("stats_collect_four", |b| b.iter(collect));
        group.bench_function("stats_reduce_four", |b| {
            b.iter_batched(
                || parts.clone(),
                |input| merge(black_box(input)),
                BatchSize::SmallInput,
            )
        });
        group.finish();
    }
}

criterion_group!(benches, bench_sliced);
criterion_main!(benches);
