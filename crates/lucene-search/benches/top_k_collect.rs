//! `TopDocsCollector` filling and updating its queue at several `top_n`
//! values, fed 1M hits with scores in random order (every hit competes while
//! the queue fills; after that about `k * ln(N/k)` do). Large `top_n` is the
//! OpenSearch `size=1000..10000` and rescoring-window case.
//!
//! The paging group varies score ties and the count threshold. All candidates
//! reach the collector, including those a scorer could skip after pruning.
//!
//! Run with `cargo bench -p lucene-search --bench top_k_collect`.

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use lucene_search::collector::{ScoreDoc, ScoringCollector, TopDocsCollector};

fn scores(n: usize) -> Vec<f32> {
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 40) as f32 / 1024.0
        })
        .collect()
}

fn collect(scores: &[f32], k: usize, threshold: u64, after: Option<ScoreDoc>) -> TopDocsCollector {
    let mut collector = TopDocsCollector::with_total_hits_threshold(k, threshold);
    if let Some(cursor) = after {
        collector = collector.with_after(cursor);
    }
    for (doc, &score) in scores.iter().enumerate() {
        collector.collect(doc as i32, score);
    }
    collector
}

fn reference(scores: &[f32]) -> Vec<ScoreDoc> {
    let mut sorted: Vec<_> = scores
        .iter()
        .enumerate()
        .map(|(i, &score)| ScoreDoc {
            doc_id: i as i32,
            score,
        })
        .collect();
    sorted.sort_unstable_by(|a, b| b.score.total_cmp(&a.score).then(a.doc_id.cmp(&b.doc_id)));
    sorted
}

fn bench(c: &mut Criterion) {
    let s = scores(1_000_000);
    let expected = reference(&s);
    let mut g = c.benchmark_group("top_k_collect");
    g.sample_size(10);
    for &k in &[10usize, 100, 1000, 10_000] {
        assert_eq!(collect(&s, k, 1000, None).top_docs(), &expected[..k]);
        g.bench_with_input(BenchmarkId::from_parameter(k), &k, |b, &k| {
            b.iter(|| {
                let collector = collect(black_box(&s), k, 1000, None);
                black_box(collector.top_docs());
            })
        });
    }
    g.finish();
}

fn pages(c: &mut Criterion) {
    const N: usize = 16_384;
    const K: usize = 10;
    let mut group = c.benchmark_group("top_k_pages");
    group.throughput(criterion::Throughput::Elements(N as u64));
    for (shape, scores) in [
        ("tied", vec![1.0; N]),
        ("ascending", (1..=N).map(|i| i as f32).collect()),
        ("descending", (1..=N).rev().map(|i| i as f32).collect()),
        (
            "repeated",
            (0..N).map(|i| (1 + i * 13 % 17) as f32).collect(),
        ),
    ] {
        let expected = reference(&scores);
        for threshold in [0, 1000, i32::MAX as u64] {
            for (page, after) in [(0, None), (1, Some(expected[K - 1]))] {
                let run = || collect(black_box(&scores), K, threshold, after);
                let got = run();
                assert_eq!(got.top_docs(), &expected[page * K..(page + 1) * K]);
                assert_eq!(got.total_hits().value, N as u64);
                group.bench_function(format!("{shape}/threshold{threshold}/page{page}"), |b| {
                    b.iter(|| {
                        let collector = run();
                        black_box((collector.top_docs(), collector.total_hits()));
                    })
                });
            }
        }
    }
    group.finish();
}

criterion_group!(benches, bench, pages);
criterion_main!(benches);
