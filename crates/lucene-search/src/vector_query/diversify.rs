//! lucene-join's diversifying child KNN queries: a walk that keeps the best
//! child of each parent (`DiversifyingNearestChildrenKnnCollector`), and the
//! exact search grouping by parent.

use super::{
    java_float_compare, knn_multi_segment_with, read_ahead_dense, AcceptOrds, KnnByteVectorQuery,
    KnnFloatVectorQuery, KnnSegment, LeafExtras, LeafGraph, LeafHits, LeafPlan, SearchOptions,
};
use crate::collector::ScoreDoc;
use crate::{Error, Result};
use lucene_codecs::hnsw::{KnnCollect, VectorScorer};
use lucene_util::fixed_bit_set::FixedBitSet;

/// `DiversifyingNearestChildrenKnnCollector.ParentChildScore`: a child, its
/// parent and its similarity -- and the child's ordinal, which a seeded second
/// pass starts from (Java maps the doc back through `MappedDISI`).
#[derive(Debug, Clone, Copy)]
pub(super) struct ParentChildScore {
    child: i32,
    ord: i32,
    parent: i32,
    score: f32,
}

impl ParentChildScore {
    /// `compareTo`: by score, then the lower child first (it compares
    /// greater: "lower ids are preferred").
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        java_float_compare(self.score, o.score).then_with(|| o.child.cmp(&self.child))
    }
}

/// `DiversifyingNearestChildrenKnnCollector.NodeIdCachingHeap`: a min-heap
/// of the best child per parent, 1-based, with each parent's heap position.
pub(super) struct NodeIdCachingHeap {
    max_size: usize,
    /// `heapNodes[1..=size]`; slot 0 unused.
    nodes: Vec<ParentChildScore>,
    size: usize,
    index: std::collections::HashMap<i32, usize>,
}

impl NodeIdCachingHeap {
    fn new(max_size: usize) -> Self {
        let empty = ParentChildScore {
            child: 0,
            ord: 0,
            parent: 0,
            score: 0.0,
        };
        Self {
            max_size,
            nodes: vec![empty; max_size.saturating_add(1).min(1 << 20)],
            size: 0,
            index: std::collections::HashMap::new(),
        }
    }

    fn top(&self) -> ParentChildScore {
        self.nodes[1]
    }

    fn set(&mut self, i: usize, v: ParentChildScore) {
        if i >= self.nodes.len() {
            self.nodes.resize(i + 1, v);
        }
        self.nodes[i] = v;
    }

    /// `insertWithOverflow(node, parentNode, score)`.
    fn insert_with_overflow(&mut self, v: ParentChildScore) -> bool {
        if let Some(&at) = self.index.get(&v.parent) {
            if self.nodes[at].score < v.score {
                self.update_element(at, v);
                return true;
            }
            return false;
        }
        if self.size >= self.max_size {
            let top = self.nodes[1];
            if v.score < top.score || (v.score == top.score && v.child > top.child) {
                return false;
            }
            // `updateTop`.
            self.index.remove(&top.parent);
            self.nodes[1] = v;
            self.down_heap(1, true);
            return true;
        }
        // `pushIn`.
        self.size += 1;
        let at = self.size;
        self.set(at, v);
        self.up_heap(at);
        true
    }

    /// `updateElement(heapIndex, nodeId, parentId, score)`.
    fn update_element(&mut self, at: usize, v: ParentChildScore) {
        let old = self.nodes[at].score;
        self.nodes[at] = v;
        if v.score < old {
            self.up_heap(at);
        } else {
            self.down_heap(at, true);
        }
    }

    fn up_heap(&mut self, orig: usize) {
        let mut i = orig;
        let bottom = self.nodes[i];
        let mut j = i >> 1;
        while j > 0 && bottom.cmp(&self.nodes[j]).is_lt() {
            self.nodes[i] = self.nodes[j];
            self.index.insert(self.nodes[i].parent, i);
            i = j;
            j >>= 1;
        }
        self.index.insert(bottom.parent, i);
        self.nodes[i] = bottom;
    }

    /// `downHeap(i)`, or `downHeapWithoutCacheUpdate(i)` without `cache`.
    fn down_heap(&mut self, mut i: usize, cache: bool) {
        let node = self.nodes[i];
        let mut j = i << 1;
        let mut k = j + 1;
        if k <= self.size && self.nodes[k].cmp(&self.nodes[j]).is_lt() {
            j = k;
        }
        while j <= self.size && self.nodes[j].cmp(&node).is_lt() {
            self.nodes[i] = self.nodes[j];
            if cache {
                self.index.insert(self.nodes[i].parent, i);
            }
            i = j;
            j = i << 1;
            k = j + 1;
            if k <= self.size && self.nodes[k].cmp(&self.nodes[j]).is_lt() {
                j = k;
            }
        }
        if cache {
            self.index.insert(node.parent, i);
        }
        self.nodes[i] = node;
    }

    /// `popToDrain()`.
    fn pop_to_drain(&mut self) {
        if self.size > 0 {
            self.nodes[1] = self.nodes[self.size];
            self.size -= 1;
            self.down_heap(1, false);
        }
    }
}

/// `DiversifyingNearestChildrenKnnCollector`, behind the reader's
/// `OrdinalTranslatedKnnCollector`: an ordinal is translated to its document
/// before the parent is looked up.
pub(super) struct DiversifyingCollector<'p, 'f> {
    k: usize,
    visit_limit: u64,
    visited: u64,
    parents: &'p FixedBitSet,
    ord_to_doc: &'f dyn Fn(i32) -> Result<i32>,
    heap: NodeIdCachingHeap,
    error: Option<Error>,
}

impl<'p, 'f> DiversifyingCollector<'p, 'f> {
    pub(super) fn new(
        k: usize,
        visit_limit: u64,
        parents: &'p FixedBitSet,
        ord_to_doc: &'f dyn Fn(i32) -> Result<i32>,
    ) -> Self {
        Self {
            k,
            visit_limit,
            visited: 0,
            parents,
            ord_to_doc,
            heap: NodeIdCachingHeap::new(k.max(1)),
            error: None,
        }
    }

    /// `topDocs()`: the heap drained, best first, as `(doc, ord, score)`.
    pub(super) fn top_docs(mut self) -> Result<Vec<(i32, i32, f32)>> {
        if let Some(e) = self.error.take() {
            return Err(e);
        }
        while self.heap.size > self.k {
            self.heap.pop_to_drain();
        }
        let n = self.heap.size;
        let mut out = vec![(0, 0, 0.0f32); n];
        for i in 1..=n {
            let top = self.heap.top();
            out[n - i] = (top.child, top.ord, top.score);
            self.heap.pop_to_drain();
        }
        Ok(out)
    }
}

impl KnnCollect for DiversifyingCollector<'_, '_> {
    fn k(&self) -> usize {
        self.k
    }
    fn early_terminated(&self) -> bool {
        self.visited >= self.visit_limit
    }
    fn inc_visited_count(&mut self, count: usize) {
        self.visited = self.visited.saturating_add(count as u64);
    }
    fn visited_count(&self) -> u64 {
        self.visited
    }
    fn visit_limit(&self) -> u64 {
        self.visit_limit
    }
    fn collect(&mut self, ord: i32, similarity: f32) -> bool {
        let doc = match (self.ord_to_doc)(ord) {
            Ok(d) => d,
            Err(e) => {
                self.error.get_or_insert(e);
                return false;
            }
        };
        let parent = usize::try_from(doc)
            .ok()
            .and_then(|d| self.parents.next_set_bit(d))
            .and_then(|p| i32::try_from(p).ok())
            .unwrap_or(i32::MAX);
        self.heap.insert_with_overflow(ParentChildScore {
            child: doc,
            ord,
            parent,
            score: similarity,
        })
    }
    fn min_competitive_similarity(&self) -> f32 {
        if self.heap.size >= self.k {
            self.heap.top().score
        } else {
            f32::NEG_INFINITY
        }
    }
}

/// A diversified hit: the child's document, its ordinal and its similarity.
type ChildHit = (i32, i32, f32);

/// `DiversifyingChildren*KnnVectorQuery.exactSearch`: each parent's best
/// accepted child (the first on a tie), the best `min(k, cost)` of those.
/// Java walks the accepted documents; this walks their ordinals, which
/// ascend with them. The two are the same walk: Java's filter is
/// `childFilter AND FieldExistsQuery(field)`, so every accepted document has
/// a vector, and so an ordinal.
pub(super) fn diversified_exact_search<S: VectorScorer>(
    scorer: &mut S,
    accept_ords: &FixedBitSet,
    cost: usize,
    k: usize,
    parents: &FixedBitSet,
    ord_to_doc: &dyn Fn(i32) -> Result<i32>,
) -> Result<Vec<(i32, i32, f32)>> {
    let queue_size = k.min(cost);
    if queue_size == 0 {
        return Ok(Vec::new());
    }
    // `HitQueue(queueSize, true)`: prefilled with sentinels (`-inf`,
    // `Integer.MAX_VALUE`), its top the worst entry -- the lowest score, then
    // the highest document -- replaced whenever a parent's best beats it.
    let mut queue: std::collections::BinaryHeap<WorstFirst> = (0..queue_size)
        .map(|_| WorstFirst((i32::MAX, -1, f32::NEG_INFINITY)))
        .collect();
    let mut current_parent = -1i64;
    let mut current: Option<(i32, i32, f32)> = None;
    let offer = |queue: &mut std::collections::BinaryHeap<WorstFirst>, hit: (i32, i32, f32)| {
        if let Some(mut top) = queue.peek_mut() {
            if hit.2 > top.0 .2 {
                top.0 = hit;
            }
        }
    };
    let end = scorer.max_ord().max(0) as usize;
    let span = scorer.read_ahead_span();
    let mut read_until = 0usize;
    let mut next = accept_ords.next_set_bit(0);
    while let Some(o) = next.filter(|&o| o < end) {
        next = accept_ords.next_set_bit(o + 1);
        if span > 0 && o >= read_until {
            read_until = read_ahead_dense(scorer, accept_ords, o, span, end);
        }
        let ord = o as i32;
        let doc = ord_to_doc(ord)?;
        // Ordinals ascend by document, so a document before the current parent
        // is its child too.
        if i64::from(doc) > current_parent {
            let parent = usize::try_from(doc)
                .ok()
                .and_then(|d| parents.next_set_bit(d))
                .map_or(i64::MAX, |p| p as i64);
            if let Some(hit) = current.take() {
                offer(&mut queue, hit);
            }
            current_parent = parent;
        }
        let score = scorer.score(ord)?;
        if current.is_none_or(|(_, _, s)| score > s) {
            current = Some((doc, ord, score));
        }
    }
    if let Some(hit) = current {
        offer(&mut queue, hit);
    }
    // `while (queue.size() > 0 && queue.top().score < 0) pop()`, then the
    // rest popped worst first into the array from its end.
    while queue.peek().is_some_and(|w| w.0 .2 < 0.0) {
        queue.pop();
    }
    // Ascending under `WorstFirst` is best first.
    Ok(queue.into_sorted_vec().into_iter().map(|w| w.0).collect())
}

/// A `HitQueue` entry ordered so a max-heap's top is `HitQueue`'s: the lowest
/// score (`Float.compare`), then the highest document.
pub(super) struct WorstFirst(pub(super) (i32, i32, f32));

impl PartialEq for WorstFirst {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for WorstFirst {}
impl PartialOrd for WorstFirst {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for WorstFirst {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        java_float_compare(o.0 .2, self.0 .2).then(self.0 .0.cmp(&o.0 .0))
    }
}

/// `DiversifyingChildren*KnnVectorQuery.approximateSearch`: the reader's
/// `searchNearestVectors` into a `DiversifyingNearestChildrenKnnCollector`.
pub(super) fn diversified_approximate<S: VectorScorer>(
    scorer: &mut S,
    graph: &LeafGraph<'_, '_>,
    k: usize,
    limit: u64,
    options: SearchOptions<'_>,
    parents: &FixedBitSet,
    ord_to_doc: &dyn Fn(i32) -> Result<i32>,
) -> Result<(Vec<ChildHit>, bool)> {
    // `Lucene90HnswVectorsReader.search` collects documents already.
    let identity = |o: i32| -> Result<i32> { Ok(o) };
    let translate: &dyn Fn(i32) -> Result<i32> = if graph.hits_are_ordinals() {
        &identity
    } else {
        ord_to_doc
    };
    let mut c = DiversifyingCollector::new(k, limit, parents, translate);
    if scorer.max_ord() > 0 && k > 0 {
        graph.search_with(scorer, &mut c, options)?;
    }
    let early = KnnCollect::early_terminated(&c);
    Ok((c.top_docs()?, early))
}

/// [`leaf_results`](super::leaf_results) for the diversifying child queries: the same
/// `getLeafResults` branches, with `DiversifyingNearestChildrenKnnCollector`
/// and the parent-grouping `exactSearch`. A leaf without parents has no
/// results (its collector manager returns `null`).
#[allow(clippy::too_many_arguments)]
pub(super) fn diversified_leaf_results<S: VectorScorer>(
    scorer: &mut S,
    graph: &LeafGraph<'_, '_>,
    accept: Option<&AcceptOrds<'_>>,
    ord_to_doc: &dyn Fn(i32) -> Result<i32>,
    max_doc: i32,
    plan: &LeafPlan,
    seed_ords: Option<&[i32]>,
    parents: Option<&FixedBitSet>,
) -> Result<(LeafHits, bool)> {
    let Some(parents) = parents else {
        return Ok((LeafHits::default(), false));
    };
    let size = scorer.max_ord().max(0) as usize;
    let collector_k = plan.collector_k.min(size);
    let per_leaf_top_k = plan.per_leaf_top_k.min(size);
    let accept_bits = accept.map(|a| a.bits());
    let (hits, early) = if !plan.filtered {
        diversified_approximate(
            scorer,
            graph,
            collector_k,
            plan.visited_limit,
            SearchOptions {
                accept_ords: accept_bits,
                filtered_doc_count: Some(max_doc),
                seed_ords,
                filtered_search_threshold: plan.extras.filtered_search_threshold,
            },
            parents,
            ord_to_doc,
        )?
    } else {
        let bits = accept_bits.expect("a filtered leaf always has an accept set");
        let cost = bits.cardinality();
        if cost <= per_leaf_top_k {
            (
                diversified_exact_search(scorer, bits, cost, plan.k, parents, ord_to_doc)?,
                false,
            )
        } else {
            let limit = plan.visited_limit.min(cost as u64 + 1);
            let (hits, early) = diversified_approximate(
                scorer,
                graph,
                collector_k,
                limit,
                SearchOptions {
                    accept_ords: Some(bits),
                    filtered_doc_count: Some(cost as i32),
                    seed_ords,
                    filtered_search_threshold: plan.extras.filtered_search_threshold,
                },
                parents,
                ord_to_doc,
            )?;
            if (!early && hits.len() >= per_leaf_top_k) || plan.extras.timed_out() {
                (hits, early)
            } else {
                (
                    diversified_exact_search(scorer, bits, cost, plan.k, parents, ord_to_doc)?,
                    false,
                )
            }
        }
    };
    let mut ords: Vec<i32> = hits.iter().map(|h| h.1).collect();
    ords.sort_unstable();
    Ok((
        LeafHits {
            hits: hits
                .into_iter()
                .map(|(doc_id, _, score)| ScoreDoc { doc_id, score })
                .collect(),
            ords,
        },
        early,
    ))
}

/// `IndexSearcher.search(DiversifyingChildrenFloatKnnVectorQuery, ..)`'s
/// rewrite over a multi-segment index: [`search_knn_float_vector_query_multi_segment`](super::search_knn_float_vector_query_multi_segment)'s
/// fan-out, pro-rata sizing, optimistic re-entry and merge, each leaf's
/// collector keeping only the best child per parent
/// (`DiversifyingNearestChildrenKnnCollectorManager`, optimistic too). Hits
/// are children. `parents` has one entry per segment: its parent filter's
/// bit set, `None` (or no entry) for a segment without parents -- no results
/// there.
pub fn search_diversifying_children_float_knn_multi_segment(
    segments: &[KnnSegment<'_>],
    parents: &[Option<&FixedBitSet>],
    query: &KnnFloatVectorQuery,
) -> Result<Vec<ScoreDoc>> {
    knn_multi_segment_with(
        segments,
        query,
        false,
        LeafExtras::default(),
        None,
        Some(parents),
    )
}

/// [`search_diversifying_children_float_knn_multi_segment`] over the leaves
/// that have the field, of an index of `index_max_doc` documents.
pub(crate) fn search_diversifying_children_float(
    segments: &[KnnSegment<'_>],
    parents: &[Option<&FixedBitSet>],
    query: &KnnFloatVectorQuery,
    index_max_doc: i64,
) -> Result<Vec<ScoreDoc>> {
    let extras = LeafExtras {
        index_max_doc: Some(index_max_doc),
        ..LeafExtras::default()
    };
    knn_multi_segment_with(segments, query, false, extras, None, Some(parents))
}

/// [`search_diversifying_children_float`] of byte vectors.
pub(crate) fn search_diversifying_children_byte(
    segments: &[KnnSegment<'_>],
    parents: &[Option<&FixedBitSet>],
    query: &KnnByteVectorQuery,
    index_max_doc: i64,
) -> Result<Vec<ScoreDoc>> {
    let extras = LeafExtras {
        index_max_doc: Some(index_max_doc),
        ..LeafExtras::default()
    };
    knn_multi_segment_with(segments, query, false, extras, None, Some(parents))
}

/// `DiversifyingChildrenByteKnnVectorQuery`'s equivalent of
/// [`search_diversifying_children_float_knn_multi_segment`].
pub fn search_diversifying_children_byte_knn_multi_segment(
    segments: &[KnnSegment<'_>],
    parents: &[Option<&FixedBitSet>],
    query: &KnnByteVectorQuery,
) -> Result<Vec<ScoreDoc>> {
    knn_multi_segment_with(
        segments,
        query,
        false,
        LeafExtras::default(),
        None,
        Some(parents),
    )
}
