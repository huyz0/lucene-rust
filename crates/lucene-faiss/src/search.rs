//! Searching the indexes of [`crate::format`] the way Faiss does
//! (`IndexFlat`, `IndexHNSW`, `IndexIVFFlat`, `IndexIDMap`): same traversal,
//! same heaps, same tie order, with an optional id filter that applies to
//! the ids the caller sees, as `SearchParameters::sel` does.

use crate::distance::distance;
use crate::error::{Error, Result};
use crate::format::{Flat, Hnsw, Index, IvfFlat, IvfSq, Metric, SqFlat};
use crate::heap::{Max, Min, Minimax, Order, TopK};
use crate::store::VectorStore;
use crate::visited::VISITED;

/// Search settings Faiss takes as `SearchParameters`; `None` keeps what the
/// index holds (`efSearch`, `nprobe`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SearchParams {
    /// `SearchParametersHNSW::efSearch`.
    pub ef_search: Option<usize>,
    /// `SearchParametersIVF::nprobe`.
    pub nprobe: Option<usize>,
}

/// A predicate over ids: `SearchParameters::sel`.
pub type Selector<'a> = &'a dyn Fn(i64) -> bool;

impl Index {
    /// The `k` nearest vectors to `query`, nearest first, as `(id, distance)`
    /// with Faiss's distances (squared L2, or the inner product). `filter`
    /// restricts the results to ids it accepts; a graph is still walked
    /// through the rejected ones.
    ///
    /// # Errors
    /// [`Error::Invalid`] when `query` is not `d` floats long.
    pub fn search(
        &self,
        query: &[f32],
        k: usize,
        params: &SearchParams,
        filter: Option<Selector<'_>>,
    ) -> Result<Vec<(i64, f32)>> {
        if query.len() != self.d() {
            return Err(Error::Invalid(format!(
                "query of {} floats for an index of {} dimensions",
                query.len(),
                self.d()
            )));
        }
        match self {
            Index::IdMap { sub, ids } => {
                let translate =
                    |ord: i64| usize::try_from(ord).ok().and_then(|o| ids.get(o).copied());
                let accept = |ord: i64| match (filter, translate(ord)) {
                    (Some(f), Some(id)) => f(id),
                    (None, Some(_)) => true,
                    (_, None) => false,
                };
                let found = sub.search_inner(query, k, params, Some(&accept), filter.is_some())?;
                Ok(found
                    .into_iter()
                    .filter_map(|(ord, d)| translate(ord).map(|id| (id, d)))
                    .collect())
            }
            other => other.search_inner(query, k, params, filter, filter.is_some()),
        }
    }

    /// Faiss's `range_search` over an HNSW graph of float vectors
    /// (`IndexHNSWFlat`, alone or under an id map): every vector the walk of
    /// `efSearch` reaches whose distance `within` accepts, with the ids and
    /// distances of [`Self::search`], in the order the walk reaches them.
    /// Like Faiss's, the walk is approximate: a match it does not reach is
    /// not returned. `None` for any other kind of index.
    ///
    /// # Errors
    /// [`Error::Invalid`] when `query` is not `d` floats long.
    pub fn range_search(
        &self,
        query: &[f32],
        within: &dyn Fn(f32) -> bool,
        params: &SearchParams,
        filter: Option<Selector<'_>>,
    ) -> Result<Option<Vec<(i64, f32)>>> {
        if query.len() != self.d() {
            return Err(Error::Invalid(format!(
                "query of {} floats for an index of {} dimensions",
                query.len(),
                self.d()
            )));
        }
        let (hnsw, storage, ids) = match self {
            Index::Hnsw { hnsw, storage } => (hnsw, storage, None),
            Index::IdMap { sub, ids } => match sub.as_ref() {
                Index::Hnsw { hnsw, storage } => (hnsw, storage, Some(ids)),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let translate = |ord: i64| match ids {
            Some(ids) => usize::try_from(ord).ok().and_then(|o| ids.get(o).copied()),
            None => Some(ord),
        };
        let accept = |ord: i64| translate(ord).is_some_and(|id| filter.is_none_or(|f| f(id)));
        let sign = walk_sign(storage.metric);
        let mut res = Within {
            within,
            sign,
            hits: Vec::new(),
        };
        walk_hnsw(hnsw, storage, query, 1, params, Some(&accept), &mut res);
        Ok(Some(
            res.hits
                .into_iter()
                .filter_map(|(ord, d)| translate(ord).map(|id| (id, sign * d)))
                .collect(),
        ))
    }

    /// `prefilter`: the caller passed a filter (a query filter or only its
    /// live documents), so an IVF scan tests `filter` before computing a
    /// distance, as Faiss's scanners do with a selector (`use_sel`). Without
    /// one, an id map's own translation check is asked only for a vector the
    /// heap would take, as before.
    fn search_inner(
        &self,
        query: &[f32],
        k: usize,
        params: &SearchParams,
        filter: Option<Selector<'_>>,
        prefilter: bool,
    ) -> Result<Vec<(i64, f32)>> {
        Ok(match self {
            Index::Flat(f) => search_flat(f, query, k, filter),
            Index::Hnsw { hnsw, storage } => search_hnsw(hnsw, storage, query, k, params, filter),
            Index::IvfFlat(ivf) => search_ivf(ivf, query, k, params, filter, prefilter),
            Index::Pq(p) => {
                let scan = (0..p.len()).map(|i| (i as i64, p.dis_query(query, i)));
                match p.metric {
                    Metric::L2 => collect::<Max>(scan, k, filter),
                    Metric::InnerProduct => collect::<Min>(scan, k, filter),
                }
            }
            Index::HnswPq { hnsw, storage } => search_hnsw(hnsw, storage, query, k, params, filter),
            Index::IvfPq(ivf) => search_ivf_pq(ivf, query, k, params, filter, prefilter),
            Index::Sq(f) => search_sq(f, query, k, filter),
            Index::HnswSq { hnsw, storage } => search_hnsw(hnsw, storage, query, k, params, filter),
            Index::IvfSq(ivf) => search_ivf_sq(ivf, query, k, params, filter, prefilter),
            Index::IdMap { .. } => {
                return Err(Error::Unsupported("an id map inside an id map".into()))
            }
        })
    }
}

fn collect<C: Order>(
    metric_scan: impl Iterator<Item = (i64, f32)>,
    k: usize,
    filter: Option<Selector<'_>>,
) -> Vec<(i64, f32)> {
    let mut top = TopK::<C>::new(k);
    for (id, d) in metric_scan {
        if filter.is_none_or(|f| f(id)) {
            top.add(d, id);
        }
    }
    top.finish()
}

fn search_flat(f: &Flat, q: &[f32], k: usize, filter: Option<Selector<'_>>) -> Vec<(i64, f32)> {
    let scan = (0..f.len()).map(|i| (i as i64, distance(f.metric, q, f.vector(i))));
    match f.metric {
        Metric::L2 => collect::<Max>(scan, k, filter),
        Metric::InnerProduct => collect::<Min>(scan, k, filter),
    }
}

fn search_ivf(
    ivf: &IvfFlat,
    q: &[f32],
    k: usize,
    params: &SearchParams,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let nprobe = params
        .nprobe
        .unwrap_or(ivf.nprobe)
        .clamp(1, ivf.lists.len().max(1));
    let probes: Vec<usize> = search_flat(&ivf.quantizer, q, nprobe, None)
        .into_iter()
        .filter_map(|(l, _)| usize::try_from(l).ok())
        .collect();
    match ivf.metric {
        Metric::L2 => scan_lists::<Max>(ivf, &probes, q, k, filter, prefilter),
        Metric::InnerProduct => scan_lists::<Min>(ivf, &probes, q, k, filter, prefilter),
    }
}

/// Scans the probed lists in order, skipping the heap for any vector no
/// nearer than the current `k`-th, and prefetching the next list's start.
/// With `prefilter`, as Faiss's scanners do (`use_sel`), a vector the filter
/// rejects is skipped before its distance is computed; otherwise `filter`
/// (an id map's translation check) is asked only for a vector the heap
/// would take.
fn scan_lists<C: Order>(
    ivf: &IvfFlat,
    probes: &[usize],
    q: &[f32],
    k: usize,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let mut top = TopK::<C>::new(k);
    for (at, &l) in probes.iter().enumerate() {
        if let Some(&next) = probes.get(at + 1) {
            let codes = &ivf.lists[next].codes;
            for line in 0..4 {
                lucene_util::simd::prefetch(codes, line * 16);
            }
        }
        let list = &ivf.lists[l];
        for (code, &id) in list.codes.chunks_exact(ivf.d).zip(&list.ids) {
            if prefilter && filter.is_some_and(|f| !f(id)) {
                continue;
            }
            let d = distance(ivf.metric, q, code);
            if C::worse(top.threshold(), d) && (prefilter || filter.is_none_or(|f| f(id))) {
                top.add(d, id);
            }
        }
    }
    top.finish()
}

fn search_sq(f: &SqFlat, q: &[f32], k: usize, filter: Option<Selector<'_>>) -> Vec<(i64, f32)> {
    let d = f.sq.d();
    let scan = f
        .codes
        .chunks_exact(d.max(1))
        .enumerate()
        .map(|(i, code)| (i as i64, f.sq.distance(f.metric, q, code)));
    match f.metric {
        Metric::L2 => collect::<Max>(scan, k, filter),
        Metric::InnerProduct => collect::<Min>(scan, k, filter),
    }
}

fn search_ivf_sq(
    ivf: &IvfSq,
    q: &[f32],
    k: usize,
    params: &SearchParams,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let nprobe = params
        .nprobe
        .unwrap_or(ivf.nprobe)
        .clamp(1, ivf.lists.len().max(1));
    let probes: Vec<(usize, f32)> = search_flat(&ivf.quantizer, q, nprobe, None)
        .into_iter()
        .filter_map(|(l, coarse)| usize::try_from(l).ok().map(|l| (l, coarse)))
        .collect();
    match ivf.metric {
        Metric::L2 => scan_sq_lists::<Max>(ivf, &probes, q, k, filter, prefilter),
        Metric::InnerProduct => scan_sq_lists::<Min>(ivf, &probes, q, k, filter, prefilter),
    }
}

/// `IndexIVFScalarQuantizer`'s scan: with residual codes Euclidean measures
/// from the query's residual to the list's centroid, and the inner product
/// adds the query's product with the centroid (the coarse distance) to the
/// product with the decoded residual.
fn scan_sq_lists<C: Order>(
    ivf: &IvfSq,
    probes: &[(usize, f32)],
    q: &[f32],
    k: usize,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let mut top = TopK::<C>::new(k);
    let mut residual = vec![0f32; q.len()];
    for &(l, coarse) in probes {
        let list = &ivf.lists[l];
        let (query, base) = match (ivf.by_residual, ivf.metric) {
            (true, Metric::L2) => {
                for ((r, &x), &c) in residual.iter_mut().zip(q).zip(ivf.quantizer.vector(l)) {
                    *r = x - c;
                }
                (&residual[..], 0.0)
            }
            (true, Metric::InnerProduct) => (q, coarse),
            (false, _) => (q, 0.0),
        };
        for (code, &id) in list.codes.chunks_exact(ivf.d).zip(&list.ids) {
            if prefilter && filter.is_some_and(|f| !f(id)) {
                continue;
            }
            let d = base + ivf.sq.distance(ivf.metric, query, code);
            if C::worse(top.threshold(), d) && (prefilter || filter.is_none_or(|f| f(id))) {
                top.add(d, id);
            }
        }
    }
    top.finish()
}

fn search_ivf_pq(
    ivf: &crate::pq::IvfPq,
    q: &[f32],
    k: usize,
    params: &SearchParams,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let nprobe = params
        .nprobe
        .unwrap_or(ivf.nprobe)
        .clamp(1, ivf.lists.len().max(1));
    let probes: Vec<(usize, f32)> = search_flat(&ivf.quantizer, q, nprobe, None)
        .into_iter()
        .filter_map(|(l, coarse)| usize::try_from(l).ok().map(|l| (l, coarse)))
        .collect();
    match ivf.metric {
        Metric::L2 => scan_pq_lists::<Max>(ivf, &probes, q, k, filter, prefilter),
        Metric::InnerProduct => scan_pq_lists::<Min>(ivf, &probes, q, k, filter, prefilter),
    }
}

/// `IndexIVFPQ`'s scan: with residual codes Euclidean measures
/// from the query's residual to the list's centroid, and the inner product
/// adds the query's product with the centroid (the coarse distance) to the
/// product with the decoded residual.
fn scan_pq_lists<C: Order>(
    ivf: &crate::pq::IvfPq,
    probes: &[(usize, f32)],
    q: &[f32],
    k: usize,
    filter: Option<Selector<'_>>,
    prefilter: bool,
) -> Vec<(i64, f32)> {
    let mut top = TopK::<C>::new(k);
    let mut residual = vec![0f32; q.len()];
    // Only residual L2 needs a different query for each probed list.
    let shared = (!ivf.by_residual || ivf.metric == Metric::InnerProduct)
        .then(|| ivf.pq.table(ivf.metric, q));
    for &(l, coarse) in probes {
        let list = &ivf.lists[l];
        let (query, base) = match (ivf.by_residual, ivf.metric) {
            (true, Metric::L2) => {
                for ((r, &x), &c) in residual.iter_mut().zip(q).zip(ivf.quantizer.vector(l)) {
                    *r = x - c;
                }
                (&residual[..], 0.0)
            }
            (true, Metric::InnerProduct) => (q, coarse),
            (false, _) => (q, 0.0),
        };
        let table = shared.as_deref();
        let local;
        let table = if table.is_none() && list.ids.len() >= 1 << ivf.pq.bits {
            local = ivf.pq.table(ivf.metric, query);
            Some(local.as_slice())
        } else {
            table
        };
        for (code, &id) in list.codes.chunks_exact(ivf.pq.width()).zip(&list.ids) {
            if prefilter && filter.is_some_and(|f| !f(id)) {
                continue;
            }
            let d = base
                + match table {
                    Some(t) => ivf.pq.lookup(t, code),
                    None => ivf.pq.score(ivf.metric, query, code),
                };
            if C::worse(top.threshold(), d) && (prefilter || filter.is_none_or(|f| f(id))) {
                top.add(d, id);
            }
        }
    }
    top.finish()
}

fn neighbor_range(h: &Hnsw, no: usize, level: usize) -> std::ops::Range<usize> {
    if level >= h.levels[no] as usize {
        return 0..0;
    }
    let offset = h.offsets[no] as usize;
    offset + h.cum_nneighbor_per_level[level] as usize
        ..offset + h.cum_nneighbor_per_level[level + 1] as usize
}

/// Where an HNSW walk sends what it finds (Faiss's `ResultHandler`): the
/// `k`-best heap of a search, or the hits of a range search.
trait Found {
    /// The distance a result must be under to be offered.
    fn threshold(&self) -> f32;
    fn add(&mut self, d: f32, id: i64);
}

impl Found for TopK<Max> {
    fn threshold(&self) -> f32 {
        TopK::threshold(self)
    }

    fn add(&mut self, d: f32, id: i64) {
        TopK::add(self, d, id);
    }
}

/// `RangeSearchBlockResultHandler`: every offered result `within` accepts,
/// in the order the walk reaches them. Distances are the walk's (negated for
/// the inner product); `within` takes the metric's own.
struct Within<'a> {
    within: &'a dyn Fn(f32) -> bool,
    sign: f32,
    hits: Vec<(i64, f32)>,
}

impl Found for Within<'_> {
    fn threshold(&self) -> f32 {
        f32::INFINITY
    }

    fn add(&mut self, d: f32, id: i64) {
        if (self.within)(self.sign * d) {
            self.hits.push((id, d));
        }
    }
}

/// Faiss's metric sign: it searches on distances to minimise, so a
/// similarity metric is negated through the walk and back after it.
fn walk_sign(metric: Metric) -> f32 {
    if metric == Metric::InnerProduct {
        -1.0
    } else {
        1.0
    }
}

fn search_hnsw<S: VectorStore>(
    h: &Hnsw,
    storage: &S,
    q: &[f32],
    k: usize,
    params: &SearchParams,
    filter: Option<Selector<'_>>,
) -> Vec<(i64, f32)> {
    let sign = walk_sign(storage.metric());
    let mut res = TopK::<Max>::new(k);
    walk_hnsw(h, storage, q, k, params, filter, &mut res);
    res.finish()
        .into_iter()
        .map(|(id, d)| (id, sign * d))
        .collect()
}

/// `HNSW::search`: the greedy descent through the upper levels, then
/// `search_from_candidates` on level 0 with a pool of `max(efSearch, k)`
/// (`k` is 1 for a range search), offering each reached vector to `res`.
fn walk_hnsw<S: VectorStore, R: Found>(
    h: &Hnsw,
    storage: &S,
    q: &[f32],
    k: usize,
    params: &SearchParams,
    filter: Option<Selector<'_>>,
    res: &mut R,
) {
    if h.entry_point < 0 || storage.len() == 0 {
        return;
    }
    let sign = walk_sign(storage.metric());
    let scorer = storage.scorer(q);
    let dis = |i: usize| sign * scorer(i);
    let ef_search = params
        .ef_search
        .unwrap_or_else(|| usize::try_from(h.ef_search).unwrap_or(16));
    let mut nearest = h.entry_point as usize;
    let mut d_nearest = dis(nearest);
    for level in (1..=h.max_level.max(0) as usize).rev() {
        loop {
            let prev = nearest;
            for slot in neighbor_range(h, nearest, level) {
                let v = h.neighbors[slot];
                if v < 0 {
                    break;
                }
                let d = dis(v as usize);
                if d < d_nearest {
                    nearest = v as usize;
                    d_nearest = d;
                }
            }
            if nearest == prev {
                break;
            }
        }
    }
    let ef = ef_search.max(k);
    let mut candidates = Minimax::new(ef);
    candidates.push(nearest as i64, d_nearest);
    let mut visited = VISITED.with(|v| v.take());
    visited.begin(storage.len());
    let member = |id: usize| filter.is_none_or(|f| f(id as i64));

    let mut seed = vec![(nearest, d_nearest)];
    for &(v, d) in &seed {
        if member(v) && d < res.threshold() {
            res.add(d, v as i64);
        }
        visited.set(v);
    }
    seed.clear();
    let mut nstep = 0usize;
    while candidates.size() > 0 {
        let Some((v0, d0)) = candidates.pop_min() else {
            break;
        };
        // More than `efSearch` processed distances are already below `d0`.
        if candidates.count_below(d0) >= ef_search {
            break;
        }
        let slots = neighbor_range(h, v0 as usize, 0);
        for chunk in h.neighbors[slots].chunks(64) {
            let mut batch = [0usize; 64];
            let mut count = 0usize;
            for &n in chunk {
                if n < 0 {
                    break;
                }
                let n = n as usize;
                if !visited.seen(n) {
                    visited.set(n);
                    batch[count] = n;
                    count += 1;
                    storage.prefetch(n);
                }
            }
            for &n in &batch[..count] {
                let d = dis(n);
                if member(n) && d < res.threshold() {
                    res.add(d, n as i64);
                }
                candidates.push(n as i64, d);
            }
            if chunk.last().is_some_and(|&n| n < 0) {
                break;
            }
        }
        nstep += 1;
        let _ = nstep;
    }
    VISITED.with(|v| v.set(visited));
}
