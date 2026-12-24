//! [`Probes::Growing`]: a search scans clusters in rounds until they bring
//! next to none of the hits it is about.
#![allow(clippy::arithmetic_side_effects)]

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use lucene_ivf::{
    FieldVectors, IvfParams, IvfReader, IvfWriter, Probes, RangeSource, Rerank, SearchOutput,
    SearchParams, Similarity,
};
use lucene_vector_quant::flat::FlatFactory;
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::{QuantizerFactory, QuantizerRegistry};

const ID: [u8; 16] = [3; 16];
const DIM: usize = 16;
const N: usize = 6000;

/// Vectors around 4 centres that lie into one another.
fn dataset() -> Vec<f32> {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((x >> 40) as f32 / (1u64 << 24) as f32) - 0.5
    };
    let centres: Vec<f32> = (0..4 * DIM).map(|_| next()).collect();
    (0..N * DIM)
        .map(|i| centres[(i / DIM % 4) * DIM + i % DIM] + next())
        .collect()
}

/// A file that keeps the ranges it is asked for ahead, and refuses to read
/// any other.
struct Rounds {
    bytes: Vec<u8>,
    asked: Mutex<Vec<Vec<(usize, usize)>>>,
}

impl RangeSource for Rounds {
    fn len(&self) -> usize {
        self.bytes.len()
    }
    fn read(&self, offset: usize, len: usize) -> lucene_ivf::Result<Cow<'_, [u8]>> {
        let asked = self.asked.lock().unwrap();
        let within = |r: &(usize, usize)| r.0 <= offset && offset + len <= r.0 + r.1;
        assert!(asked.is_empty() || asked.iter().flatten().any(within));
        Ok(Cow::Borrowed(&self.bytes[offset..offset + len]))
    }
    fn prefetch_ranges(&self, ranges: &[(usize, usize)]) {
        self.asked.lock().unwrap().push(ranges.to_vec());
    }
}

fn open(data: &[f32], quantizer: &dyn QuantizerFactory) -> (IvfReader, Arc<Rounds>) {
    let docs: Vec<i32> = (0..N as i32).collect();
    let mut w = IvfWriter::new(&ID, "");
    let params = IvfParams {
        target_cluster_size: 50,
        ..IvfParams::default()
    };
    let field = FieldVectors {
        number: 1,
        similarity: Similarity::Euclidean,
        dimension: DIM,
        docs: &docs,
        vectors: data,
    };
    w.add_field(&field, quantizer, &params).unwrap();
    let files = w.finish();
    let postings = Arc::new(Rounds {
        bytes: files.postings.clone(),
        asked: Mutex::default(),
    });
    let reader = IvfReader::open(
        &files.meta,
        postings.clone(),
        Arc::new(files.vectors.clone()),
        &ID,
        "",
        &QuantizerRegistry::with_builtins(),
    );
    (reader.unwrap(), postings)
}

fn growing(k: usize, least: usize, most: usize, hits: usize) -> SearchParams {
    SearchParams {
        k,
        nprobe: Probes::Growing { least, most, hits },
        rerank: Rerank::Fixed(4 * k),
    }
}

/// The share of the `k` vectors nearest to `q` that were found.
fn recall(data: &[f32], q: &[f32], k: usize, found: &SearchOutput) -> f64 {
    let far = |v: &[f32]| -> f32 { v.iter().zip(q).map(|(a, b)| (a - b) * (a - b)).sum() };
    let mut near: Vec<(f32, i32)> = data.chunks(DIM).map(far).zip(0..).collect();
    near.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let near: HashSet<i32> = near[..k].iter().map(|n| n.1).collect();
    let hits = found.hits.iter().filter(|h| near.contains(&h.doc));
    hits.count() as f64 / k as f64
}

#[test]
fn a_search_goes_on_until_a_round_brings_next_to_nothing() {
    let data = dataset();
    let (r, postings) = open(&data, &OsqFactory::bbq());
    let clusters = r.field(1).unwrap().clusters();
    let calibrated = r.field(1).unwrap().auto_nprobe();
    let mut sum = [0.0; 2];
    for id in 0..20 {
        let q = &data[id * DIM..][..DIM];
        // Many hits lie in more clusters than the few of a calibration.
        let few = SearchParams {
            nprobe: Probes::Auto,
            ..growing(1000, 0, 0, 0)
        };
        let few = r.search_with(1, q, &few, None, None).unwrap();
        assert_eq!(few.stats.clusters_scanned, calibrated);
        postings.asked.lock().unwrap().clear();
        let grown = growing(1000, calibrated + 3, usize::MAX, 1000);
        let grown = r.search_with(1, q, &grown, None, None).unwrap();
        assert!(grown.stats.clusters_scanned > calibrated + 3);
        assert!(grown.stats.clusters_scanned < clusters);
        // Each round is asked for as one, before it is read.
        let rounds = std::mem::take(&mut *postings.asked.lock().unwrap());
        let mut end = calibrated + 3;
        assert_eq!(rounds[0].len(), end);
        assert!(rounds.len() > 2);
        for round in &rounds[1..] {
            assert_eq!(round.len(), (end / 4).max(8).min(clusters - end));
            end += round.len();
        }
        assert_eq!(end, grown.stats.clusters_scanned);
        sum[0] += recall(&data, q, 1000, &few) / 20.0;
        sum[1] += recall(&data, q, 1000, &grown) / 20.0;
    }
    assert!(sum[1] > 0.93 && sum[1] > sum[0] + 0.05, "{sum:?}");
}

#[test]
fn a_search_about_fewer_hits_ends_sooner() {
    let data = dataset();
    let (r, _) = open(&data, &OsqFactory::bbq());
    let scanned = |hits| -> usize {
        let of = |id: usize| {
            let params = growing(1000, 1, usize::MAX, hits);
            let q = &data[id * DIM..][..DIM];
            let found = r.search_with(1, q, &params, None, None).unwrap();
            assert_eq!(found.hits.len(), 1000);
            found.stats.clusters_scanned
        };
        (0..20).map(of).sum()
    };
    let (one, hundred, all) = (scanned(1), scanned(100), scanned(1000));
    assert!(one < hundred && hundred < all, "{one} {hundred} {all}");
    // None is one, and more than are asked for are those.
    assert_eq!(scanned(0), one);
    assert_eq!(scanned(9999), all);
}

#[test]
fn a_search_scans_at_least_and_at_most_what_it_is_told() {
    let data = dataset();
    let (r, _) = open(&data, &OsqFactory::bbq());
    let f = r.field(1).unwrap();
    let (clusters, calibrated) = (f.clusters(), f.auto_nprobe());
    let q = &data[..DIM];
    let of = |params: &SearchParams, accept: Option<&dyn Fn(i32) -> bool>| {
        r.search_with(1, q, params, accept, None).unwrap()
    };
    let scanned = |least, most| of(&growing(1000, least, most, 1000), None).stats;
    assert_eq!(scanned(0, 0).clusters_scanned, calibrated);
    assert_eq!(scanned(calibrated + 5, 1).clusters_scanned, calibrated + 5);
    let most = calibrated + 13;
    assert_eq!(scanned(0, most).clusters_scanned, most);
    assert_eq!(scanned(usize::MAX, 0).clusters_scanned, clusters);
    // Too few of what a filter accepts never end a search.
    let rare: &dyn Fn(i32) -> bool = &|doc| doc % 1000 == 7;
    let found = of(&growing(10, 0, usize::MAX, 10), Some(rare));
    assert_eq!(found.hits.len(), N / 1000);
    assert_eq!(found.stats.accepted, N / 1000);
    assert!(of(&growing(0, 0, usize::MAX, 10), None).hits.is_empty());
}

#[test]
fn a_field_without_codes_does_not_grow() {
    let data = dataset();
    let (r, _) = open(&data, &FlatFactory);
    let least = r.field(1).unwrap().auto_nprobe() + 2;
    let q = &data[..DIM];
    let search = |nprobe| {
        let params = SearchParams {
            nprobe,
            ..growing(500, 0, 0, 0)
        };
        r.search_with(1, q, &params, None, None).unwrap()
    };
    let grown = search(Probes::Growing {
        least,
        most: usize::MAX,
        hits: 500,
    });
    assert_eq!(grown, search(Probes::Fixed(least)));
}
