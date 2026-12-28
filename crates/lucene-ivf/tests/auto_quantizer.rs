//! Picking a field's quantizer per segment from its own vectors.
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use lucene_ivf::{
    merge_field, AutoQuantizer, FieldVectors, IvfParams, IvfReader, IvfWriter, MergeSource,
    SearchParams, Similarity, AUTO_MIN_VECTORS,
};
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::rabitq::ExRabitqFactory;
use lucene_vector_quant::{QuantizerFactory, QuantizerRegistry};

const ID: [u8; 16] = [3; 16];

/// `n` vectors of `dim` around 40 centres.
fn dataset(n: usize, dim: usize, seed: u64) -> Vec<f32> {
    let mut s = seed;
    let mut next = move || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((s >> 40) as f32 / (1u64 << 24) as f32) - 0.5
    };
    let centres: Vec<Vec<f32>> = (0..40)
        .map(|_| (0..dim).map(|_| next() * 4.0).collect())
        .collect();
    (0..n)
        .flat_map(|i| {
            centres[i % centres.len()]
                .iter()
                .map(|x| x + next())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The quantizer name `auto` wrote for an `n`-vector field, and the reader.
fn written(n: usize, read_bytes: usize) -> (String, IvfReader, Vec<f32>) {
    let dim = 128;
    let data = dataset(n, dim, 5);
    let docs: Vec<i32> = (0..n as i32).collect();
    let auto = two_candidates();
    let mut w = IvfWriter::new(&ID, "");
    w.add_field(
        &FieldVectors {
            number: 1,
            similarity: Similarity::Euclidean,
            dimension: dim,
            docs: &docs,
            vectors: &data,
        },
        &auto,
        &params(read_bytes),
    )
    .unwrap();
    let reader = open(w);
    let name = reader.field(1).unwrap().quantizer().name().to_string();
    (name, reader, data)
}

/// BBQ first, then 4-bit Extended RaBitQ.
fn two_candidates() -> AutoQuantizer {
    AutoQuantizer::new(vec![
        Box::new(OsqFactory::bbq()),
        Box::new(ExRabitqFactory::new(4)),
    ])
}

fn params(read_bytes: usize) -> IvfParams {
    IvfParams {
        target_cluster_size: 128,
        calibration_recall: Some(0.9),
        auto_rerank_read_bytes: read_bytes,
        ..IvfParams::default()
    }
}

fn open(w: IvfWriter) -> IvfReader {
    let files = w.finish();
    IvfReader::open(
        &files.meta,
        Arc::new(files.postings.clone()),
        Arc::new(files.vectors.clone()),
        &ID,
        "",
        &QuantizerRegistry::with_builtins(),
    )
    .unwrap()
}

#[test]
fn auto_records_the_quantizer_it_picked() {
    let auto = AutoQuantizer::with_defaults();
    assert_eq!(auto.name(), "auto");
    let candidates = auto.candidates().unwrap();
    assert_eq!(candidates.len(), 9);
    let lengths: Vec<_> = candidates
        .iter()
        .filter(|f| f.name() == "pq4")
        .map(|f| {
            f.train(768, Similarity::Euclidean, &[0.; 768])
                .unwrap()
                .code_len()
        })
        .collect();
    assert_eq!(lengths, [64, 96, 48, 192]);
    // A reader must see concrete codes, never the selector itself.
    assert!(matches!(
        auto.read(128, Similarity::Euclidean, &[]),
        Err(lucene_vector_quant::Error::CorruptState(_))
    ));
    let small_default = auto.train(128, Similarity::Euclidean, &[0.; 128]).unwrap();
    let erq2 = ExRabitqFactory::new(2)
        .train(128, Similarity::Euclidean, &[0.; 128])
        .unwrap();
    assert_eq!(small_default.name(), erq2.name());
    assert_eq!(small_default.state(), erq2.state());
    // A custom list still uses its own first candidate below the threshold.
    let (small, _, _) = written(AUTO_MIN_VECTORS - 1, 4096);
    assert_eq!(small, "osq");
}

#[test]
fn disk_probes_are_checked_against_the_requested_recall() {
    let n = AUTO_MIN_VECTORS;
    let dim = 64;
    let docs: Vec<_> = (0..n as i32).collect();
    // Independent coordinates spread neighbours across the probe boundary.
    let mut seed = 5u64;
    let data: Vec<_> = (0..n * dim)
        .map(|_| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 40) as f32 / (1u64 << 24) as f32
        })
        .collect();
    let probes = |disk, goal| {
        let mut w = IvfWriter::new(&ID, "");
        w.set_disk_auto(disk);
        w.add_field(
            &FieldVectors {
                number: 1,
                similarity: Similarity::Euclidean,
                dimension: dim,
                docs: &docs,
                vectors: &data,
            },
            &two_candidates(),
            &IvfParams {
                calibration_recall: Some(goal),
                ..params(16384)
            },
        )
        .unwrap();
        open(w).field(1).unwrap().auto_nprobe()
    };
    let full = probes(false, 0.97);
    assert!(full >= 4);
    assert_eq!(probes(true, 0.90), full - full / 4);
    assert_eq!(probes(true, 1.0), probes(false, 1.0));
}

/// Each eight-coordinate group has just two possible values, so compact
/// PQ4 can preserve the ranking with very few bytes per candidate.
#[test]
fn defaults_can_select_and_reopen_pq4() {
    let n = AUTO_MIN_VECTORS;
    let dim = 128;
    let docs: Vec<_> = (0..n as i32).collect();
    let data: Vec<_> = (0..n)
        .flat_map(|i| {
            (0..dim).map(move |j| {
                let group = j / 8;
                if (i >> group) & 1 == 0 {
                    0.
                } else {
                    1. + group as f32 / 16.
                }
            })
        })
        .collect();
    for disk in [false, true] {
        let mut w = IvfWriter::new(&ID, "");
        w.set_disk_auto(disk);
        w.add_field(
            &FieldVectors {
                number: 1,
                similarity: Similarity::Euclidean,
                dimension: dim,
                docs: &docs,
                vectors: &data,
            },
            &AutoQuantizer::with_defaults(),
            &params(4096),
        )
        .unwrap();
        let reader = open(w);
        let q = reader.field(1).unwrap().quantizer();
        assert_eq!(q.name(), "pq4");
        assert_eq!(q.code_len(), 8);
        let hits = reader
            .search(1, &data[..dim], &SearchParams::new(10, 16, 50), None)
            .unwrap();
        assert_eq!(hits[0].doc, 0);
    }
}

#[test]
fn disabling_training_keeps_auto_usable_but_explicit_pq4_requires_rows() {
    let n = AUTO_MIN_VECTORS;
    let docs: Vec<_> = (0..n as i32).collect();
    let data = dataset(n, 16, 5);
    let field = FieldVectors {
        number: 1,
        similarity: Similarity::Euclidean,
        dimension: 16,
        docs: &docs,
        vectors: &data,
    };
    let params = IvfParams {
        training_sample: 0,
        ..params(4096)
    };
    let mut w = IvfWriter::new(&ID, "");
    w.add_field(&field, &AutoQuantizer::with_defaults(), &params)
        .unwrap();
    let reader = open(w);
    assert!(matches!(
        reader.field(1).unwrap().quantizer().name(),
        "osq" | "erq"
    ));
    let mut w = IvfWriter::new(&ID, "");
    assert!(w
        .add_field(
            &field,
            &lucene_vector_quant::pq4::Pq4Factory::Balanced,
            &params
        )
        .is_err());
}

/// Where a reranked vector costs a disk page, the codes that need the
/// fewest reranks win; where it costs nothing, the smallest codes do.
#[test]
fn the_pick_follows_the_cost_of_a_rerank() {
    let n = AUTO_MIN_VECTORS + 2000;
    let (disk, reader, data) = written(n, 1 << 20);
    assert_eq!(disk, "erq");
    let (memory, _, _) = written(n, 0);
    assert_eq!(memory, "osq");
    // The picked codes search as any other.
    let mut found = 0;
    for q in data.as_chunks::<128>().0.iter().step_by(997).take(10) {
        let truth = reader.exact_search(1, q, 10, None).unwrap();
        let hits = reader
            .search(1, q, &SearchParams::new(10, 16, 50), None)
            .unwrap();
        found += hits
            .iter()
            .filter(|h| truth.iter().any(|t| t.doc == h.doc))
            .count();
    }
    assert!(found >= 90, "{found} of 100");
}

/// A merge picks again from the merged vectors, whatever its sources hold,
/// and records the picked codes' calibration.
#[test]
fn a_merge_picks_again() {
    let n = AUTO_MIN_VECTORS + 2000;
    let (disk, a, _) = written(n, 1 << 20);
    let (memory, b, _) = written(n, 0);
    assert_eq!((disk.as_str(), memory.as_str()), ("erq", "osq"));
    let map_a = |d: i32| Some(d);
    let map_b = move |d: i32| Some(n as i32 + d);
    let sources = [
        MergeSource {
            reader: &a,
            doc_map: &map_a,
        },
        MergeSource {
            reader: &b,
            doc_map: &map_b,
        },
    ];
    for (read_bytes, want) in [(1 << 20, "erq"), (0, "osq")] {
        let mut w = IvfWriter::new(&ID, "");
        merge_field(&mut w, 1, &sources, &two_candidates(), &params(read_bytes)).unwrap();
        let merged = open(w);
        let field = merged.field(1).unwrap();
        assert_eq!(field.count(), 2 * n);
        assert_eq!(field.quantizer().name(), want, "read bytes {read_bytes}");
        assert!(field.calibration().is_some());
    }
}
