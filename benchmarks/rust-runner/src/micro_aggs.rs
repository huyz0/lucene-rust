//! The plugin's `terms` aggregation behind a filter, in process: the shape
//! OpenSearch sends (`size: 0`, a filter, `terms` on a keyword field), run
//! through `aggs::aggregate_sliced_counting` -- the call
//! `ffi_jvm_reader_aggregate` makes -- over the benchmark corpus
//! (`benchmarks/.corpus/merged`: `keyword` is `SORTED`, `cat`
//! `SORTED_SET`, `num` a `LongPoint`). The Java side,
//! `benchmarks/micro/java/AggsMicro.java`, runs OpenSearch's collector for
//! the same request over Lucene (Lucene has no terms aggregation):
//! `scripts/bench-micro.sh --bench aggs`. Each case prints a `#check`
//! digest of its buckets.

use std::hint::black_box;
use std::time::Duration;

use lucene_aggs::metric_aggs::{
    aggregate_sliced_counting, metric_states_sliced, MetricSpec, Source, ValueKind, NEED_COUNT,
    NEED_SUM,
};
use lucene_aggs::terms_agg::{TermsResult, TermsSpec};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::query::{BooleanQuery, Clause, PointsRangeQuery, TermQuery};
use lucene_store::FsDirectory;

use super::measure;

/// The untimed check reads every key byte. The timed loop only needs a sink.
fn fold_buckets(mut h: u64, r: &TermsResult, check: bool) -> u64 {
    h = h.wrapping_mul(31).wrapping_add(r.other_doc_count);
    h = h.wrapping_mul(31).wrapping_add(r.buckets.len() as u64);
    for (t, c) in &r.buckets {
        h = h
            .wrapping_mul(31)
            .wrapping_add(*c)
            .wrapping_mul(31)
            .wrapping_add(t.len() as u64);
        if check {
            for &b in t {
                h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}

pub fn bench_aggs(w: Duration, m: Duration, dir: &str) {
    let reader = DirectoryReader::open(&FsDirectory::open(std::path::Path::new(dir))).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    let slices = vec![(0..segments.len()).collect::<Vec<_>>()];
    let filter = |c: Clause| BooleanQuery {
        filter: vec![c],
        ..Default::default()
    };
    let term = |t: &str| Clause::Term(TermQuery::new("body", t.as_bytes().to_vec()));
    let cases: Vec<(&str, BooleanQuery)> = vec![
        ("aggs_terms_dense_term", filter(term("t0"))),
        ("aggs_terms_mid_term", filter(term("t5"))),
        (
            "aggs_terms_dense_range",
            filter(Clause::PointsRange(PointsRangeQuery::new(
                "num", 0, 700_000,
            ))),
        ),
        ("aggs_stats_dense_term", filter(term("t0"))),
        ("aggs_stats_sparse_term", filter(term("t2s"))),
    ];
    let metrics = [MetricSpec {
        field: "num".into(),
        kind: ValueKind::Long,
        source: Source::DocValues,
        needs: NEED_SUM | NEED_COUNT,
    }];
    // A slice per leaf on the segmented corpus, reduced to the same
    // count and sum as one collector. GenCorpus uses small integers.
    let by_leaf: Vec<_> = (0..segments.len()).map(|i| vec![i]).collect();
    for (label, t) in [("dense", "t0"), ("sparse", "t2s")] {
        let name = format!("aggs_reduce_{label}");
        if std::env::var("MICRO_CASE").is_ok_and(|only| only != name) {
            continue;
        }
        let q = filter(term(t));
        let reduce = |slices: &[Vec<usize>]| {
            let states = metric_states_sliced(&segments, readers, &q, &metrics, slices).unwrap();
            assert_eq!(states.len(), slices.len());
            let (mut count, mut sum) = (0u64, 0.0_f64);
            for slice in states {
                assert_eq!(slice.len(), 1);
                count += slice[0].count;
                sum += slice[0].sum;
            }
            count.wrapping_mul(31).wrapping_add(sum.to_bits())
        };
        let digest = reduce(&by_leaf);
        assert_eq!(digest, reduce(&slices));
        println!("#check\t{name}\t{digest:016x}\t1");
        measure(&name, w, m, || {
            black_box(reduce(&by_leaf));
            1
        });
    }
    for field in ["keyword", "cat"] {
        let terms = [TermsSpec {
            field: field.to_string(),
            shard_size: 25,
        }];
        let globals = [reader.global_ords(field).unwrap()];
        for (name, q) in &cases {
            let specs = if name.starts_with("aggs_stats_") {
                &metrics[..]
            } else {
                &[]
            };
            let name = format!("{name}_{field}");
            let run = |check: bool| {
                let (sliced, _) = aggregate_sliced_counting(
                    &segments, readers, q, specs, &terms, &globals, &slices, None,
                )
                .unwrap();
                let mut h = 0u64;
                for (states, results) in &sliced {
                    if check {
                        assert_eq!(states.len(), specs.len());
                        assert_eq!(results.len(), 1);
                    }
                    for state in states {
                        h = h.wrapping_mul(31).wrapping_add(state.count);
                        h = h.wrapping_mul(31).wrapping_add(state.sum.to_bits());
                    }
                    for result in results {
                        h = fold_buckets(h, result, check);
                    }
                }
                h
            };
            if std::env::var("MICRO_CASE").is_ok_and(|only| only != name) {
                continue;
            }
            println!("#check\t{name}\t{:016x}\t1", run(true));
            measure(&name, w, m, || {
                black_box(run(false));
                1
            });
        }
    }
}

#[test]
fn equal_length_tied_keys_change_the_result_check() {
    let mut terms = TermsResult {
        buckets: (0..25)
            .map(|i| (format!("{i:02}").into_bytes(), 1))
            .collect(),
        other_doc_count: 1,
    };
    let before = fold_buckets(0, &terms, true);
    terms.buckets[24].0 = b"25".to_vec();
    assert_ne!(fold_buckets(0, &terms, true), before);
    let before = fold_buckets(0, &terms, true);
    terms.buckets.swap(0, 1);
    assert_ne!(fold_buckets(0, &terms, true), before);
}
