//! Measurement (ignored): recall of an IVF field by quantizer, probes and
//! rerank shortlist on clustered vectors. Sizes come from `IVF_N`,
//! `IVF_DIM` and `IVF_CENTERS`. Run with `--ignored --nocapture`.
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use lucene_ivf::{FieldVectors, IvfParams, IvfReader, IvfWriter, SearchParams, Similarity};
use lucene_util::quantization::ScalarEncoding;
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::{QuantizerFactory, QuantizerRegistry};

const ID: [u8; 16] = [9; 16];
const SIM: Similarity = Similarity::Euclidean;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) - 0.5
    }
}

fn dataset(n: usize, dim: usize, centers: usize, seed: u64) -> Vec<f32> {
    let mut rng = Rng(seed);
    let cs: Vec<Vec<f32>> = (0..centers)
        .map(|_| (0..dim).map(|_| rng.next() * 4.0).collect())
        .collect();
    let mut out = Vec::with_capacity(n * dim);
    for i in 0..n {
        out.extend(cs[i % centers].iter().map(|x| x + rng.next()));
    }
    out
}

fn env(key: &str, default: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn exact_top(dim: usize, vectors: &[f32], q: &[f32], k: usize) -> Vec<i32> {
    let mut all: Vec<(f32, i32)> = vectors
        .chunks_exact(dim)
        .enumerate()
        .map(|(i, v)| (SIM.score(q, v), i as i32))
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter().take(k).map(|(_, d)| d).collect()
}

#[test]
#[ignore = "measurement"]
fn recall_by_quantizer_probes_and_rerank() {
    let (n, dim, centers) = (
        env("IVF_N", 30_000),
        env("IVF_DIM", 32),
        env("IVF_CENTERS", 30),
    );
    let vectors = dataset(n, dim, centers, 5);
    let queries = dataset(50, dim, centers, 77);
    let truth: Vec<Vec<i32>> = queries
        .chunks_exact(dim)
        .map(|q| exact_top(dim, &vectors, q, 10))
        .collect();
    let docs: Vec<i32> = (0..n as i32).collect();
    let factories: Vec<(&str, Box<dyn QuantizerFactory>)> = vec![
        ("bbq", Box::new(OsqFactory::bbq())),
        (
            "nibble",
            Box::new(OsqFactory::new(ScalarEncoding::PackedNibble)),
        ),
    ];
    for (name, factory) in &factories {
        let mut w = IvfWriter::new(&ID, "");
        w.add_field(
            &FieldVectors {
                number: 7,
                similarity: SIM,
                dimension: dim,
                docs: &docs,
                vectors: &vectors,
            },
            factory.as_ref(),
            &IvfParams {
                target_cluster_size: 128,
                ..IvfParams::default()
            },
        )
        .unwrap();
        let files = w.finish();
        let reader = IvfReader::open(
            &files.meta,
            Arc::new(files.postings.clone()),
            Arc::new(files.vectors.clone()),
            &ID,
            "",
            &QuantizerRegistry::with_builtins(),
        )
        .unwrap();
        for (nprobe, rerank) in [(1, 20), (4, 20), (16, 20), (4, 100), (16, 100)] {
            let params = SearchParams::new(10, nprobe, rerank);
            let found: usize = queries
                .chunks_exact(dim)
                .zip(&truth)
                .map(|(q, t)| {
                    reader
                        .search(7, q, &params, None)
                        .unwrap()
                        .iter()
                        .filter(|h| t.contains(&h.doc))
                        .count()
                })
                .sum();
            println!(
                "ivf {name} n={n} dim={dim} nprobe={nprobe} rerank={rerank} recall={:.3}",
                found as f64 / (truth.len() * 10) as f64
            );
        }
    }
}
