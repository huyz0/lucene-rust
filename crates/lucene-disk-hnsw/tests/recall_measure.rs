//! Measurements (ignored) and one mixed-quantizer check: recall of a disk HNSW field by candidate list
//! length and quantizer, beside Lucene's own HNSW search over the same graph
//! at the same `ef`. Run with `--ignored --nocapture`; sizes come from
//! `DISK_HNSW_N`, `DISK_HNSW_DIM` and `DISK_HNSW_CENTERS` (1 centre is
//! structureless data).
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use lucene_codecs::hnsw::{HnswGraphView, OnHeapHnswGraph, VectorScorer};
use lucene_disk_hnsw::{
    build_graph, DiskHnswParams, DiskHnswReader, DiskHnswWriter, FieldVectors, GraphParams,
    OpenOptions, SearchParams, Similarity,
};
use lucene_util::quantization::ScalarEncoding;
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::rabitq::ExRabitqFactory;
use lucene_vector_quant::rotation::RotatedFactory;
use lucene_vector_quant::scalar::ScalarFactory;
use lucene_vector_quant::{QuantizerFactory, QuantizerRegistry};

const ID: [u8; 16] = *b"disk-hnsw-tests!";
const SIM: Similarity = Similarity::Euclidean;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32 - 0.5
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

/// The server's cost test vectors: every coordinate is one 16-bit value of
/// the id xor a per-coordinate constant, so the data is one-dimensional.
fn hash_vectors(ids: impl Iterator<Item = usize>, dim: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for id in ids {
        for d in 0..dim {
            let mixed =
                (id as u32).wrapping_mul(2_654_435_761) ^ (d as u32).wrapping_mul(2_246_822_519);
            out.push(f32::from((mixed >> 16) as u16) / 65_536.0);
        }
    }
    out
}

/// Vectors of `latent` independent coordinates mapped into `dim` by a fixed
/// random matrix, plus a little noise: low intrinsic dimension, as embeddings
/// of a narrow domain have.
fn low_rank(n: usize, dim: usize, latent: usize, seed: u64) -> Vec<f32> {
    let mut basis = Rng(99);
    let matrix: Vec<f32> = (0..latent * dim).map(|_| basis.next() * 2.0).collect();
    let mut rng = Rng(seed);
    let mut out = Vec::with_capacity(n * dim);
    for _ in 0..n {
        let z: Vec<f32> = (0..latent).map(|_| rng.next() * 4.0).collect();
        for d in 0..dim {
            let x: f32 = (0..latent).map(|l| z[l] * matrix[l * dim + d]).sum();
            out.push(x + rng.next() * 0.02);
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

struct Flat<'a> {
    v: &'a [f32],
    dim: usize,
    q: &'a [f32],
}

impl VectorScorer for Flat<'_> {
    fn score(&mut self, node: i32) -> lucene_codecs::vectors::Result<f32> {
        Ok(SIM.score(self.q, &self.v[node as usize * self.dim..][..self.dim]))
    }

    fn max_ord(&self) -> i32 {
        (self.v.len() / self.dim) as i32
    }
}

fn reader(vectors: &[f32], dim: usize, factory: &dyn QuantizerFactory) -> DiskHnswReader {
    let docs: Vec<i32> = (0..(vectors.len() / dim) as i32).collect();
    let mut w = DiskHnswWriter::new(&ID, "");
    w.add_field(
        &FieldVectors {
            number: 7,
            similarity: SIM,
            dimension: dim,
            docs: &docs,
            vectors,
        },
        factory,
        &DiskHnswParams::default(),
    )
    .unwrap();
    let files = w.finish();
    DiskHnswReader::open(
        &files.meta,
        Arc::new(files.codes.clone()),
        Arc::new(files.nodes.clone()),
        &ID,
        "",
        &QuantizerRegistry::with_builtins(),
        OpenOptions::default(),
    )
    .unwrap()
}

#[test]
#[ignore = "measurement"]
fn recall_by_list_length_and_quantizer() {
    let (n, dim, centers) = (
        env("DISK_HNSW_N", 30_000),
        env("DISK_HNSW_DIM", 32),
        env("DISK_HNSW_CENTERS", 1),
    );
    let kind = std::env::var("DISK_HNSW_DATA").unwrap_or_default();
    let (vectors, queries) = match kind.as_str() {
        "hash" => (
            hash_vectors(0..n, dim),
            hash_vectors((0..50).map(|i| i * 997 + 7), dim),
        ),
        "lowrank" => (
            low_rank(n, dim, env("DISK_HNSW_LATENT", 4), 5),
            low_rank(50, dim, env("DISK_HNSW_LATENT", 4), 77),
        ),
        _ => (dataset(n, dim, centers, 5), dataset(50, dim, centers, 77)),
    };
    let truth: Vec<Vec<i32>> = queries
        .chunks_exact(dim)
        .map(|q| exact_top(dim, &vectors, q, 10))
        .collect();
    let factories: Vec<(&str, Box<dyn QuantizerFactory>)> = vec![
        ("bbq", Box::new(OsqFactory::bbq())),
        (
            "nibble",
            Box::new(OsqFactory::new(ScalarEncoding::PackedNibble)),
        ),
        ("int7", Box::new(ScalarFactory::int7())),
        ("osq7", Box::new(OsqFactory::new(ScalarEncoding::SevenBit))),
        (
            "rotated-bbq",
            Box::new(RotatedFactory::new(Arc::new(OsqFactory::bbq()))),
        ),
        ("exrabitq4", Box::new(ExRabitqFactory::new(4))),
    ];
    for (name, factory) in &factories {
        let reader = reader(&vectors, dim, factory.as_ref());
        for list_len in [10, 40, 100, 400, 1600] {
            let params = SearchParams {
                k: 10,
                list_len,
                beam_width: 4,
            };
            let found: usize = queries
                .chunks_exact(dim)
                .zip(&truth)
                .map(|(q, t)| {
                    let out = reader.search(7, q, &params, None).unwrap();
                    out.hits.iter().filter(|h| t.contains(&h.doc)).count()
                })
                .sum();
            println!(
                "{name} n={n} dim={dim} centers={centers} list={list_len} recall={:.3}",
                found as f64 / (truth.len() * 10) as f64
            );
        }
    }
}

#[test]
#[ignore = "measurement"]
fn lucene_hnsw_recall_by_ef() {
    let (n, dim, centers) = (
        env("DISK_HNSW_N", 30_000),
        env("DISK_HNSW_DIM", 32),
        env("DISK_HNSW_CENTERS", 1),
    );
    let kind = std::env::var("DISK_HNSW_DATA").unwrap_or_default();
    let (vectors, queries) = match kind.as_str() {
        "hash" => (
            hash_vectors(0..n, dim),
            hash_vectors((0..50).map(|i| i * 997 + 7), dim),
        ),
        "lowrank" => (
            low_rank(n, dim, env("DISK_HNSW_LATENT", 4), 5),
            low_rank(50, dim, env("DISK_HNSW_LATENT", 4), 77),
        ),
        _ => (dataset(n, dim, centers, 5), dataset(50, dim, centers, 77)),
    };
    let graph: OnHeapHnswGraph = build_graph(&vectors, dim, SIM, &GraphParams::default()).unwrap();
    assert!(graph.max_node_id() >= 0);
    for ef in [10usize, 40, 100, 400] {
        let (mut found, mut total) = (0, 0);
        for q in queries.chunks_exact(dim) {
            let truth = exact_top(dim, &vectors, q, 10);
            let mut scorer = Flat {
                v: &vectors,
                dim,
                q,
            };
            let (hits, _) = lucene_codecs::hnsw_vectors::search(
                &mut scorer,
                Some(&graph),
                ef,
                u64::MAX,
                Default::default(),
            )
            .unwrap();
            found += hits
                .iter()
                .take(10)
                .filter(|h| truth.contains(&h.0))
                .count();
            total += truth.len();
        }
        println!(
            "lucene n={n} dim={dim} centers={centers} ef={ef} recall={:.3}",
            found as f64 / total as f64
        );
    }
}

/// The same vectors split over `DISK_HNSW_SEGMENTS` segments, each searched
/// with the candidate list and the hits merged, as a multi-segment shard is.
#[test]
#[ignore = "measurement"]
fn recall_over_several_segments() {
    let (n, dim, centers, segments) = (
        env("DISK_HNSW_N", 60_000),
        env("DISK_HNSW_DIM", 32),
        env("DISK_HNSW_CENTERS", 30),
        env("DISK_HNSW_SEGMENTS", 4),
    );
    let kind = std::env::var("DISK_HNSW_DATA").unwrap_or_default();
    let (vectors, queries) = match kind.as_str() {
        "hash" => (
            hash_vectors(0..n, dim),
            hash_vectors((0..50).map(|i| i * 997 + 7), dim),
        ),
        "lowrank" => (
            low_rank(n, dim, env("DISK_HNSW_LATENT", 4), 5),
            low_rank(50, dim, env("DISK_HNSW_LATENT", 4), 77),
        ),
        _ => (dataset(n, dim, centers, 5), dataset(50, dim, centers, 77)),
    };
    let truth: Vec<Vec<i32>> = queries
        .chunks_exact(dim)
        .map(|q| exact_top(dim, &vectors, q, 10))
        .collect();
    let per = n / segments;
    for (name, factory) in [
        (
            "bbq",
            Box::new(OsqFactory::bbq()) as Box<dyn QuantizerFactory>,
        ),
        (
            "nibble",
            Box::new(OsqFactory::new(ScalarEncoding::PackedNibble)),
        ),
    ] {
        let readers: Vec<DiskHnswReader> = (0..segments)
            .map(|s| {
                reader(
                    &vectors[s * per * dim..(s + 1) * per * dim],
                    dim,
                    factory.as_ref(),
                )
            })
            .collect();
        for list_len in [10, 40, 100] {
            let params = SearchParams {
                k: 10,
                list_len,
                beam_width: 4,
            };
            let mut found = 0;
            for (q, t) in queries.chunks_exact(dim).zip(&truth) {
                let mut hits: Vec<(f32, i32)> = Vec::new();
                for (s, r) in readers.iter().enumerate() {
                    let out = r.search(7, q, &params, None).unwrap();
                    hits.extend(out.hits.iter().map(|h| (h.score, h.doc + (s * per) as i32)));
                }
                hits.sort_by(|a, b| b.0.total_cmp(&a.0));
                found += hits.iter().take(10).filter(|h| t.contains(&h.1)).count();
            }
            println!(
                "{name} n={n} dim={dim} segments={segments} list={list_len} recall={:.3}",
                found as f64 / (truth.len() * 10) as f64
            );
        }
    }
}

/// A shard whose segments were written with different quantizers (older
/// 1-bit ones beside newer 4-bit ones) answers like one written with a
/// single quantizer: every hit scored exactly and the merged top 10 as
/// good as the weaker of the two uniform shards.
#[test]
fn segments_written_with_different_quantizers_merge_like_uniform_ones() {
    let (n, dim, segments) = (4_000, 32, 4);
    let vectors = dataset(n, dim, 8, 5);
    let queries = dataset(30, dim, 8, 77);
    let per = n / segments;
    let search = SearchParams {
        k: 10,
        list_len: 200,
        beam_width: 4,
    };
    let recall_of = |factories: [&dyn QuantizerFactory; 4]| {
        let readers: Vec<DiskHnswReader> = factories
            .iter()
            .enumerate()
            .map(|(s, f)| reader(&vectors[s * per * dim..(s + 1) * per * dim], dim, *f))
            .collect();
        let mut found = 0;
        for q in queries.chunks_exact(dim) {
            let truth = exact_top(dim, &vectors, q, 10);
            let mut hits: Vec<(f32, i32)> = Vec::new();
            for (s, r) in readers.iter().enumerate() {
                for h in r.search(7, q, &search, None).unwrap().hits {
                    let doc = h.doc + (s * per) as i32;
                    let exact = SIM.score(q, &vectors[doc as usize * dim..][..dim]);
                    assert!((exact - h.score).abs() <= 1e-3 * exact.abs().max(1.0));
                    hits.push((h.score, doc));
                }
            }
            hits.sort_by(|a, b| b.0.total_cmp(&a.0));
            found += hits
                .iter()
                .take(10)
                .filter(|h| truth.contains(&h.1))
                .count();
        }
        found as f64 / (queries.len() / dim * 10) as f64
    };
    let one = OsqFactory::bbq();
    let four = OsqFactory::new(ScalarEncoding::PackedNibble);
    let low = recall_of([&one; 4]);
    let high = recall_of([&four; 4]);
    let mixed = recall_of([&one, &four, &one, &four]);
    assert!(high >= low - 0.02, "{high} {low}");
    assert!(mixed >= low - 0.02, "mixed {mixed} against 1-bit {low}");
    assert!(mixed >= 0.8, "mixed {mixed}");
}
