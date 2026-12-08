//! Measurement (ignored): recall, work, bytes and build time of an IVF field
//! by quantizer, on clustered and low-rank vectors, at the field's calibrated
//! search depth and at fixed depths. Sizes come from `IVF_N`, `IVF_DIM`,
//! `IVF_CENTERS` and `IVF_SEEDS`. Run with `--release --ignored --nocapture`.
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;
use std::time::Instant;

use lucene_ivf::{FieldVectors, IvfParams, IvfReader, IvfWriter, SearchParams, Similarity};
use lucene_util::quantization::ScalarEncoding;
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::rabitq::ExRabitqFactory;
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

/// `n` vectors around `centers` centres, noise in every dimension.
fn clustered(n: usize, dim: usize, centers: usize, seed: u64) -> Vec<f32> {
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

/// `n` vectors on an 8-dimensional subspace of `dim` dimensions, plus a
/// little noise: low intrinsic dimension, as dense embeddings often have.
fn low_rank(n: usize, dim: usize, seed: u64) -> Vec<f32> {
    let mut rng = Rng(seed ^ 0xabc);
    let basis: Vec<Vec<f32>> = (0..8)
        .map(|_| (0..dim).map(|_| rng.next() * 2.0).collect())
        .collect();
    let mut out = Vec::with_capacity(n * dim);
    for _ in 0..n {
        let w: Vec<f32> = (0..8).map(|_| rng.next() * 4.0).collect();
        for d in 0..dim {
            let v: f32 = w.iter().zip(&basis).map(|(w, b)| w * b[d]).sum();
            out.push(v + rng.next() * 0.05);
        }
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
fn ivf_quantizers_on_clustered_and_low_rank_vectors() {
    let (n, dim, centers, seeds) = (
        env("IVF_N", 100_000),
        env("IVF_DIM", 32),
        env("IVF_CENTERS", 100),
        env("IVF_SEEDS", 3),
    );
    let factories: Vec<(&str, Box<dyn QuantizerFactory>)> = vec![
        ("bbq", Box::new(OsqFactory::bbq())),
        (
            "osq4",
            Box::new(OsqFactory::new(ScalarEncoding::PackedNibble)),
        ),
        ("erq2", Box::new(ExRabitqFactory::new(2))),
        ("erq3", Box::new(ExRabitqFactory::new(3))),
        ("erq4", Box::new(ExRabitqFactory::new(4))),
        ("auto", Box::new(lucene_ivf::AutoQuantizer::with_defaults())),
    ];
    let depths: [(&str, Option<(usize, usize)>); 3] = [
        ("auto", None),
        ("p16r20", Some((16, 20))),
        ("p16r100", Some((16, 100))),
    ];
    for shape in ["clustered", "low_rank"] {
        for (name, factory) in &factories {
            // recall by depth, summed over seeds; work and bytes averaged.
            let mut found = [0usize; 3];
            let mut total = 0usize;
            let (mut build, mut postings, mut vectors_bytes, mut picked) =
                (0f64, 0usize, 0usize, String::new());
            let mut work = [(0usize, 0usize); 3];
            for seed in 0..seeds as u64 {
                let vectors = if shape == "clustered" {
                    clustered(n, dim, centers, 5 + seed)
                } else {
                    low_rank(n, dim, 5 + seed)
                };
                let queries = if shape == "clustered" {
                    clustered(50, dim, centers, 77 + seed)
                } else {
                    low_rank(50, dim, 77 + seed)
                };
                let truth: Vec<Vec<i32>> = queries
                    .chunks_exact(dim)
                    .map(|q| exact_top(dim, &vectors, q, 10))
                    .collect();
                let docs: Vec<i32> = (0..n as i32).collect();
                let started = Instant::now();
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
                build += started.elapsed().as_secs_f64();
                postings += files.postings.len();
                vectors_bytes += files.vectors.len();
                let reader = IvfReader::open(
                    &files.meta,
                    Arc::new(files.postings.clone()),
                    Arc::new(files.vectors.clone()),
                    &ID,
                    "",
                    &QuantizerRegistry::with_builtins(),
                )
                .unwrap();
                if let Some(field) = reader.field(7) {
                    picked = field.quantizer().name().to_owned();
                }
                total += truth.len() * 10;
                for (slot, (_, fixed)) in depths.iter().enumerate() {
                    let params = match fixed {
                        None => SearchParams::auto(10),
                        Some((p, r)) => SearchParams::new(10, *p, *r),
                    };
                    for (q, t) in queries.chunks_exact(dim).zip(&truth) {
                        let out = reader.search_with(7, q, &params, None, None).unwrap();
                        found[slot] += out.hits.iter().filter(|h| t.contains(&h.doc)).count();
                        work[slot].0 += out.stats.clusters_scanned;
                        work[slot].1 += out.stats.reranked;
                    }
                }
            }
            let s = seeds as f64;
            let queries = (seeds * 50) as f64;
            for (slot, (label, _)) in depths.iter().enumerate() {
                println!(
                    "ivf {shape} n={n} dim={dim} q={name}({picked}) depth={label} recall={:.3} clusters={:.1} reranked={:.1} build_s={:.2} codes_mb={:.2} vectors_mb={:.2}",
                    found[slot] as f64 / total as f64,
                    work[slot].0 as f64 / queries,
                    work[slot].1 as f64 / queries,
                    build / s,
                    postings as f64 / s / 1e6,
                    vectors_bytes as f64 / s / 1e6,
                );
            }
        }
    }
}
