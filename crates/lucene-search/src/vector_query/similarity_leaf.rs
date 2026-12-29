//! One leaf of a vector similarity search.

use super::*;

/// `AbstractVectorSimilarityQuery.scorerSupplier` for one leaf, once its
/// scorer and graph are open.
pub(super) struct SimilarityLeaf<'q, 'd> {
    pub(super) input: &'q VectorsInput<'d>,
    pub(super) resolved: &'q ResolvedField,
    pub(super) result_similarity: f32,
    pub(super) decay: f32,
    /// `Explicit.traversalSimilarity`: collect with
    /// `ExplicitVectorSimilarityCollector` (its `getKnnCollectorManager`).
    pub(super) traversal_similarity: Option<f32>,
    /// `acceptDocs.cost()`.
    pub(super) cardinality: usize,
}

impl SimilarityLeaf<'_, '_> {
    pub(super) fn run<S: VectorScorer>(
        &self,
        scorer: &mut S,
        graph: &LeafGraph<'_, '_>,
        ord_to_doc: &impl Fn(i32) -> Result<i32>,
        ord_to_docs: &OrdDocMaps<'_, '_>,
    ) -> Result<Vec<(i32, f32)>> {
        use crate::knn_collectors::{
            ExplicitVectorSimilarityCollector, VectorSimilarityCollector, DECAY_MAX_QUALITY,
        };
        let accept = accept_ords(self.input, self.resolved, ord_to_docs)?;
        let accept_bits = accept.as_ref().map(|a| a.bits());
        let filtered = self.input.filter.is_some();
        // Whether the hits are the reader's `search` output (and so, for
        // `Lucene90`, ordinals standing in for documents) rather than
        // `fromAcceptDocs`' real documents.
        let mut from_graph = false;
        let hits = if self.decay == DECAY_MAX_QUALITY {
            self.exact(scorer, accept_bits)?
        } else {
            // `approximateSearch(context, acceptDocs, visitLimit, ...)`:
            // unlimited without a filter, the filter's cardinality with one.
            let limit = if filtered {
                self.cardinality as u64
            } else {
                i32::MAX as u64
            };
            let options = SearchOptions {
                accept_ords: accept_bits,
                filtered_doc_count: Some(i32::try_from(self.cardinality).unwrap_or(i32::MAX)),
                seed_ords: None,
                // `AbstractVectorSimilarityQuery.DEFAULT_STRATEGY`: `Hnsw(0)`.
                filtered_search_threshold: 0,
            };
            let (hits, early) = match self.traversal_similarity {
                Some(traversal) => {
                    let mut collector = ExplicitVectorSimilarityCollector::new(
                        traversal,
                        self.result_similarity,
                        limit,
                    )?;
                    graph.search_with(scorer, &mut collector, options)?;
                    collector.into_hits()
                }
                None => {
                    let mut collector =
                        VectorSimilarityCollector::new(self.result_similarity, self.decay, limit);
                    graph.search_with(scorer, &mut collector, options)?;
                    collector.into_hits()
                }
            };
            if filtered && early {
                // The walk ran out of visits: `fromAcceptDocs`, exhaustive.
                self.exact(scorer, accept_bits)?
            } else {
                from_graph = true;
                hits
            }
        };
        let ordinals_as_docs = from_graph && graph.hits_are_ordinals();
        let mut out = Vec::with_capacity(hits.len());
        for (ord, score) in hits {
            out.push((
                if ordinals_as_docs {
                    ord
                } else {
                    ord_to_doc(ord)?
                },
                score,
            ));
        }
        Ok(out)
    }

    /// `VectorSimilarityScorerSupplier.fromAcceptDocs`: every accepted vector
    /// at or above the threshold.
    fn exact<S: VectorScorer>(
        &self,
        scorer: &mut S,
        accept: Option<&FixedBitSet>,
    ) -> Result<Vec<(i32, f32)>> {
        let mut out = Vec::new();
        let max_ord = scorer.max_ord();
        let mut ord = next_accepted(accept, 0);
        while ord < max_ord {
            #[cfg(test)]
            EXACT_ORDS.with(|n| n.set(n.get().saturating_add(1)));
            let score = scorer.score(ord)?;
            if score >= self.result_similarity {
                out.push((ord, score));
            }
            ord = next_accepted(accept, ord.saturating_add(1));
        }
        Ok(out)
    }
}

#[cfg(test)]
thread_local! {
    /// Ordinals [`SimilarityLeaf::exact`] looked at.
    pub(super) static EXACT_ORDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The first ordinal at or after `from` that `accept` has (every one without
/// it), `i32::MAX` past the last.
fn next_accepted(accept: Option<&FixedBitSet>, from: i32) -> i32 {
    match accept {
        None => from,
        Some(a) => usize::try_from(from)
            .ok()
            .and_then(|f| a.next_set_bit(f))
            .and_then(|o| i32::try_from(o).ok())
            .unwrap_or(i32::MAX),
    }
}
