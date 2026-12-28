//! Calibrating a field's search depth when it is written.
//!
//! A sample of the field's own vectors serves as queries. Each one's exact
//! `k` nearest neighbours among the other vectors come from a brute-force
//! scan; then:
//!
//! 1. **nprobe**: the fewest clusters, from 1 doubling up to all of them,
//!    whose clusters hold at least `(1 + target) / 2` of those neighbours.
//!    This is the recall a full rerank of the probed clusters would reach,
//!    kept halfway between the target and 1 so a short rerank can reach the
//!    target.
//! 2. **rerank**: a cap on the candidates per hit, from [`MULTIPLES`], for
//!    a rerank with early stop at that nprobe (as `Rerank::Bounded`, which
//!    `Rerank::Auto` searches with). The smallest cap reaching `target`
//!    recall over the sample (the largest when none does) is raised to the
//!    largest cap whose rerank work, after the early stop, stays within a
//!    quarter more: a generous cap costs little where the quantizer's error
//!    bounds are tight, and keeps the recall the early stop would find.
//!
//! Both are recorded relative to the field, nprobe as a fraction of its
//! clusters and rerank as a multiple of `k`, so they carry over to any `k`
//! and to [`crate::reader::Probes::Auto`] searches of segments of other
//! sizes. The sample, the scans and the choice are deterministic.

use rayon::prelude::*;

use crate::kmeans::{self, SplitMix64};
use crate::reader::{reach, Candidate, IvfField, Order, RangeSource, SearchStats};
use crate::{Result, Similarity};

/// A field's calibrated search depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    /// The share of the field's clusters to probe, in `(0, 1]`.
    pub probe_fraction: f32,
    /// The candidates to rerank per hit, at least 1.
    pub rerank_multiple: f32,
}

impl Calibration {
    /// Whether both values are in range.
    pub(crate) fn is_valid(&self) -> bool {
        self.probe_fraction > 0.0
            && self.probe_fraction <= 1.0
            && self.rerank_multiple >= 1.0
            && self.rerank_multiple.is_finite()
    }
}

/// The recall [`crate::IvfParams::calibration_recall`] targets by default.
pub const DEFAULT_CALIBRATION_RECALL: f32 = 0.95;

/// Sampled queries, fewer in a smaller field.
pub(crate) const QUERIES: usize = 64;
/// A larger shared sample limits optimistic picks when comparing PQ4 widths.
pub(crate) const PQ4_AUTO_QUERIES: usize = 128;

/// Hits per calibration query.
pub(crate) const K: usize = 10;

/// The rerank multiples tried, ascending.
pub const MULTIPLES: [f32; 16] = [
    1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0,
];

/// `ceil(multiple * k)` candidates.
fn depth(multiple: f32, k: usize) -> usize {
    (f64::from(multiple) * k as f64).ceil() as usize
}

/// One sampled query and its exact neighbours.
struct Truth {
    query: usize,
    neighbours: Vec<u32>,
}

/// The sampled queries of a field and their exact `k` nearest neighbours
/// among the field's other vectors: what calibration measures recall
/// against, the same whatever the field's quantizer.
pub(crate) struct Truths {
    truths: Vec<Truth>,
    k: usize,
}

impl Truths {
    /// Up to `query_count` of the `n` vectors of `vectors` (as indexed: `Cosine`
    /// vectors unit-normalized), picked by `seed`, with their neighbours by
    /// a brute-force scan; `None` for fewer than two vectors.
    // ARITH: indices are below the vector count.
    #[allow(clippy::arithmetic_side_effects)]
    pub(crate) fn sample(
        vectors: &[f32],
        dim: usize,
        similarity: Similarity,
        seed: u64,
        query_count: usize,
    ) -> Option<Self> {
        let n = vectors.len().checked_div(dim)?;
        if n < 2 {
            return None;
        }
        let k = K.min(n - 1);
        let queries = kmeans::sample_indices(n, query_count, &mut SplitMix64::new(seed));
        let truths = queries
            .par_iter()
            .map(|&qi| {
                let q = kmeans::row(vectors, dim, qi);
                // The best `k` so far, best first: a bounded list rather
                // than a score for every vector, whose buffer a `Vec` kept
                // after truncating would stay as large as the field.
                let by_score =
                    |a: &(f32, u32), b: &(f32, u32)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
                let mut best: Vec<(f32, u32)> = Vec::with_capacity(k + 1);
                for j in (0..n).filter(|&j| j != qi) {
                    let entry = (similarity.score(q, kmeans::row(vectors, dim, j)), j as u32);
                    if best.len() == k && by_score(&entry, &best[k - 1]).is_ge() {
                        continue;
                    }
                    let at = best.partition_point(|b| by_score(b, &entry).is_lt());
                    best.insert(at, entry);
                    best.truncate(k);
                }
                Truth {
                    query: qi,
                    neighbours: best.into_iter().map(|(_, j)| j).collect(),
                }
            })
            .collect();
        Some(Truths { truths, k })
    }

    fn total(&self) -> usize {
        self.truths.iter().map(|t| t.neighbours.len()).sum()
    }
}

impl Truths {
    /// Try three quarters of the selected probe count at the same rerank cap.
    /// Keep the full depth unless the smaller scan still meets the caller's
    /// recall goal on the same self-excluded calibration queries.
    pub(crate) fn disk_depth(
        &self,
        field: &IvfField,
        postings: &dyn RangeSource,
        vectors: &[f32],
        mut selected: Calibration,
        goal: f32,
    ) -> Result<Calibration> {
        let clusters = field.clusters();
        let full = crate::reader::probes_for(selected.probe_fraction, clusters);
        let reduced = full.saturating_sub(full / 4);
        if reduced == full {
            return Ok(selected);
        }
        let cap = depth(selected.rerank_multiple, self.k);
        let hits: usize = self
            .truths
            .par_iter()
            .map(|t| -> Result<usize> {
                let q = kmeans::row(vectors, field.dimension(), t.query);
                let probes = field.probe_order(q, reduced);
                let accept = |doc: i32| doc != t.query as i32;
                let candidates = field.scan(
                    postings,
                    q,
                    &probes,
                    (probes.len(), 0),
                    cap,
                    Some(&accept),
                    true,
                    false,
                    None,
                    Order::Score,
                    &mut SearchStats::default(),
                )?;
                let exact: Vec<_> = candidates
                    .iter()
                    .map(|c| {
                        field
                            .similarity()
                            .score(q, kmeans::row(vectors, field.dimension(), c.doc as usize))
                    })
                    .collect();
                Ok(bounded(&candidates, &exact, self.k, &t.neighbours).0)
            })
            .sum::<Result<usize>>()?;
        if hits as f64 >= f64::from(goal) * self.total() as f64 {
            selected.probe_fraction = reduced as f32 / clusters as f32;
        }
        Ok(selected)
    }
}

/// What a field's quantizer reaches at its calibrated depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Evaluation {
    /// The depth calibrated for the target.
    pub(crate) calibration: Calibration,
    /// Whether the shallowest rerank cap tried reaches the target.
    pub(crate) reached: bool,
    /// The recall at that cap (the deepest cap's when none reaches it).
    pub(crate) recall: f64,
    /// The candidates reranked per query at that cap: the shallowest that
    /// reaches the target, which ranks quantizers by their codes alone (the
    /// recorded calibration may rerank up to `GENEROUS` times more, a slack
    /// every candidate gets alike).
    pub(crate) reranked: f64,
    /// The cluster entries scanned per query at the calibrated nprobe.
    pub(crate) scanned: f64,
}

/// The calibrated depth of `field`, written in memory with its postings in
/// `postings`, each slot's document being its vector's index in `vectors`
/// (as indexed: `Cosine` vectors unit-normalized). `clusters_of[i]` holds
/// vector `i`'s primary cluster and its spilled one (`u32::MAX` for none).
/// `None` for a field of fewer than two vectors.
pub(crate) fn calibrate(
    field: &IvfField,
    postings: &dyn RangeSource,
    vectors: &[f32],
    clusters_of: &[[u32; 2]],
    target: f32,
    seed: u64,
) -> Result<Option<Calibration>> {
    let Some(truths) = Truths::sample(
        vectors,
        field.dimension(),
        field.similarity(),
        seed,
        QUERIES,
    ) else {
        return Ok(None);
    };
    Ok(evaluate(field, postings, vectors, clusters_of, target, &truths)?.map(|e| e.calibration))
}

/// [`calibrate`] against `truths`, with what the chosen depth reaches.
// ARITH: indices are below the vector or cluster counts; counts are sums of
// at most `PQ4_AUTO_QUERIES * K` hits.
#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn evaluate(
    field: &IvfField,
    postings: &dyn RangeSource,
    vectors: &[f32],
    clusters_of: &[[u32; 2]],
    target: f32,
    truths: &Truths,
) -> Result<Option<Evaluation>> {
    let n = field.count();
    let nlist = field.clusters();
    if n < 2 || nlist == 0 || truths.truths.is_empty() {
        return Ok(None);
    }
    let dim = field.dimension();
    let similarity = field.similarity();
    let k = truths.k;
    let total = truths.total();
    let truths = &truths.truths;

    // nprobe: the first of 1, 2, 4, ..., nlist whose clusters hold enough
    // neighbours. All clusters hold every one.
    let needed = f64::from((1.0 + target) / 2.0) * total as f64;
    let mut nprobe = 1usize;
    loop {
        // Probed as searches probe (through the field's routing tree, if
        // any), not by exact centroid rank.
        let held: usize = truths
            .par_iter()
            .map(|t| {
                let mut probed = vec![false; nlist];
                for c in field.probe_order(kmeans::row(vectors, dim, t.query), nprobe) {
                    probed[c] = true;
                }
                t.neighbours
                    .iter()
                    .filter(|&&j| {
                        clusters_of[j as usize]
                            .iter()
                            .any(|&c| probed.get(c as usize).copied().unwrap_or(false))
                    })
                    .count()
            })
            .sum();
        if nprobe >= nlist || held as f64 >= needed {
            break;
        }
        nprobe = (nprobe * 2).min(nlist);
    }

    // rerank: per cap, the hits and the candidates reranked of a bounded
    // rerank (as `Rerank::Bounded`), summed over the queries, and the
    // entries each query's probes scan.
    let longest = depth(MULTIPLES[MULTIPLES.len() - 1], k);
    let per_query: Vec<(Vec<(usize, usize)>, usize)> = truths
        .par_iter()
        .map(|t| -> Result<(Vec<(usize, usize)>, usize)> {
            let q = kmeans::row(vectors, dim, t.query);
            let probes = field.probe_order(q, nprobe);
            let scanned = probes.iter().map(|&c| field.cluster_size(c)).sum();
            let own = t.query as i32;
            let accept = move |doc: i32| doc != own;
            let candidates = field.scan(
                postings,
                q,
                &probes,
                (probes.len(), 0),
                longest,
                Some(&accept),
                true,
                false,
                None,
                Order::Score,
                &mut SearchStats::default(),
            )?;
            let exact: Vec<f32> = candidates
                .iter()
                .map(|c| similarity.score(q, kmeans::row(vectors, dim, c.doc as usize)))
                .collect();
            let caps = MULTIPLES
                .iter()
                .map(|&m| {
                    let cap = depth(m, k).min(candidates.len());
                    bounded(&candidates[..cap], &exact, k, &t.neighbours)
                })
                .collect();
            Ok((caps, scanned))
        })
        .collect::<Result<_>>()?;
    let sums: Vec<(usize, usize)> = (0..MULTIPLES.len())
        .map(|m| {
            per_query
                .iter()
                .fold((0, 0), |(h, w), q| (h + q.0[m].0, w + q.0[m].1))
        })
        .collect();
    let scanned: usize = per_query.iter().map(|q| q.1).sum();
    let goal = f64::from(target) * total as f64;
    let first = sums.iter().position(|&(hits, _)| hits as f64 >= goal);
    let reached = first.unwrap_or(MULTIPLES.len() - 1);
    // A deeper cap costs only what the early stop lets through: take the
    // deepest whose work stays within `GENEROUS` of the first that reaches
    // the target.
    let budget = sums[reached].1 as f64 * GENEROUS;
    let chosen = (reached..MULTIPLES.len())
        .take_while(|&m| sums[m].1 as f64 <= budget)
        .last()
        .unwrap_or(reached);
    let queries = truths.len() as f64;
    Ok(Some(Evaluation {
        calibration: Calibration {
            probe_fraction: nprobe as f32 / nlist as f32,
            rerank_multiple: MULTIPLES[chosen],
        },
        reached: first.is_some(),
        recall: sums[reached].0 as f64 / total.max(1) as f64,
        reranked: sums[reached].1 as f64 / queries,
        scanned: scanned as f64 / queries,
    }))
}

/// How much more rerank work than the shallowest cap reaching the target a
/// deeper cap may cost and still be chosen.
const GENEROUS: f64 = 1.25;

/// The hits among `neighbours` and the candidates reranked of a bounded
/// rerank of `candidates` (best estimate first, `exact` their exact scores)
/// for `k` hits: in order, stopping once the `k`-th exact score beats every
/// remaining estimate plus margin, skipping a candidate whose own cannot.
// ARITH: indices are below `candidates.len()`.
#[allow(clippy::arithmetic_side_effects)]
fn bounded(
    candidates: &[Candidate],
    exact: &[f32],
    k: usize,
    neighbours: &[u32],
) -> (usize, usize) {
    let reach = reach(candidates);
    let mut best: Vec<(f32, u32)> = Vec::with_capacity(k + 1);
    let mut reranked = 0;
    for (i, c) in candidates.iter().enumerate() {
        if best.len() == k {
            let floor = best[k - 1].0;
            if reach[i] < floor {
                break;
            }
            if c.score + c.bound < floor {
                continue;
            }
        }
        reranked += 1;
        let s = exact[i];
        let pos = best.partition_point(|b| b.0 >= s);
        if pos < k {
            best.insert(pos, (s, c.doc as u32));
            best.truncate(k);
        }
    }
    let hits = best.iter().filter(|b| neighbours.contains(&b.1)).count();
    (hits, reranked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truths_are_the_exact_nearest_and_keep_no_scan_buffer() {
        let (n, dim) = (500usize, 4usize);
        let mut rng = SplitMix64::new(3);
        let vectors: Vec<f32> = (0..n * dim)
            .map(|_| rng.below(10_000) as f32 / 100.0)
            .collect();
        let truths = Truths::sample(&vectors, dim, Similarity::Euclidean, 9, QUERIES).unwrap();
        assert_eq!(truths.truths.len(), QUERIES);
        for t in &truths.truths {
            let q = kmeans::row(&vectors, dim, t.query);
            let mut all: Vec<(f32, u32)> = (0..n)
                .filter(|&j| j != t.query)
                .map(|j| {
                    (
                        Similarity::Euclidean.score(q, kmeans::row(&vectors, dim, j)),
                        j as u32,
                    )
                })
                .collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut want: Vec<u32> = all[..truths.k].iter().map(|e| e.1).collect();
            let mut got = t.neighbours.clone();
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want);
            // A score per vector must not outlive the scan.
            assert!(t.neighbours.capacity() <= 4 * truths.k);
        }
    }

    #[test]
    fn validity() {
        let ok = Calibration {
            probe_fraction: 0.25,
            rerank_multiple: 3.0,
        };
        assert!(ok.is_valid());
        for bad in [
            Calibration {
                probe_fraction: 0.0,
                ..ok
            },
            Calibration {
                probe_fraction: 1.5,
                ..ok
            },
            Calibration {
                probe_fraction: f32::NAN,
                ..ok
            },
            Calibration {
                rerank_multiple: 0.5,
                ..ok
            },
            Calibration {
                rerank_multiple: f32::INFINITY,
                ..ok
            },
        ] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
    }

    #[test]
    fn depths_round_up() {
        assert_eq!(depth(1.5, 3), 5);
        assert_eq!(depth(50.0, 10), 500);
    }
}
