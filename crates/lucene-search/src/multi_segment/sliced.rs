//! A concurrent search's slices, scored a collector per slice.

use super::{maxscore_counting_split_sliced, OpenSegment, SPLIT_EXACT_COUNT_MIN_MATCHES};
use crate::collector::{LeafCollector, ScoreDoc, ScoringCollector, TopDocsCollector, TotalHits};
use crate::field_norms::FieldNorms;
use crate::query::BooleanQuery;
use crate::Result;
use std::collections::HashMap;

/// [`super::search_boolean_query_multi_segment_maxscore_counting_split`] as a
/// concurrent search runs it: `IndexSearcher.search(query,
/// TopScoreDocCollectorManager)` with an executor, one
/// `TopScoreDocCollector` per slice of `slices` (whole segments, or
/// partitions of one: [`crate::slices::Partition`]), the slices sharing one
/// [`crate::collector::MaxScoreAccumulator`], their top hits merged as
/// `TopDocs.merge` merges them and their totals summed. `slices` must cover
/// every segment exactly once ([`crate::slices::partitions_cover`]).
///
/// No slice holds more than its `top_n` hits: memory does not grow with the
/// segments, and a slice prunes against the best bar any slice has proved.
pub fn search_boolean_query_sliced_counting_split(
    segments: &[OpenSegment<'_>],
    query: &BooleanQuery,
    norms: &[Option<&HashMap<String, FieldNorms<'_>>>],
    top_n: usize,
    total_hits_threshold: u64,
    slices: &[Vec<crate::slices::Partition>],
) -> Result<(Vec<ScoreDoc>, TotalHits)> {
    maxscore_counting_split_sliced(
        segments,
        query,
        norms,
        top_n,
        total_hits_threshold,
        SPLIT_EXACT_COUNT_MIN_MATCHES,
        Some(slices),
    )
}

/// One slice's search for [`search_slices_counting`]: given the slice's
/// partitions and a runner that scores them, in order, through the slice's
/// own collector, the slice's top hits and total.
pub type SliceRunner<'r> = dyn FnMut(
        &mut dyn FnMut(
            crate::slices::Partition,
            &mut LeafCollector<'_, TopDocsCollector>,
        ) -> Result<()>,
    ) -> Result<(Vec<ScoreDoc>, TotalHits)>
    + 'r;

/// `IndexSearcher.search(query, TopScoreDocCollectorManager(top_n,
/// total_hits_threshold))` with an executor: one [`TopDocsCollector`] per
/// slice, each visiting its partitions by ascending document through a
/// [`LeafCollector`], every collector sharing one
/// [`crate::collector::MaxScoreAccumulator`] (none for an exact count, as
/// Java's manager builds none for `Integer.MAX_VALUE`); the slices run on
/// rayon's pool when `parallel`, else in turn on this thread. Each slice is
/// handed to `per_slice` with its partitions and the runner that scores them
/// into its collector, so a slice can do more on its own thread (a separate
/// count). The answer is `TopScoreDocCollectorManager.reduce`'s:
/// `TopDocs.merge` of the slices' hits (score, then document), the totals
/// summed, a lower bound when any slice's is.
pub fn search_slices_counting<P>(
    doc_bases: &[i32],
    slices: &[Vec<crate::slices::Partition>],
    top_n: usize,
    total_hits_threshold: u64,
    parallel: bool,
    per_slice: P,
) -> Result<(Vec<ScoreDoc>, TotalHits)>
where
    P: Fn(&[crate::slices::Partition], &mut SliceRunner<'_>) -> Result<(Vec<ScoreDoc>, TotalHits)>
        + Sync,
{
    use crate::collector::{MaxScoreAccumulator, TotalHitsRelation};
    let acc =
        (total_hits_threshold != u64::MAX).then(|| std::sync::Arc::new(MaxScoreAccumulator::new()));
    let index: Vec<Vec<usize>> = (0..slices.len()).map(|i| vec![i]).collect();
    let parts = crate::slices::run_slices_if(parallel, &index, |slice| {
        let mut order = slices[slice[0]].clone();
        order.sort_by_key(|p| (doc_bases.get(p.segment).copied().unwrap_or(0), p.min_doc));
        let mut run = |leaf: &mut dyn FnMut(
            crate::slices::Partition,
            &mut LeafCollector<'_, TopDocsCollector>,
        ) -> Result<()>| {
            let mut collector =
                TopDocsCollector::with_total_hits_threshold(top_n, total_hits_threshold);
            if let Some(acc) = &acc {
                // Doc ids reach it global: each leaf's base is set as it is entered.
                collector = collector.with_shared_max_score(std::sync::Arc::clone(acc), 0);
            }
            for &part in &order {
                let base = doc_bases.get(part.segment).copied().unwrap_or(0);
                collector.enter_leaf(base);
                leaf(part, &mut LeafCollector::new(&mut collector, base))?;
            }
            Ok((collector.top_docs().to_vec(), collector.total_hits()))
        };
        per_slice(&order, &mut run)
    });
    let mut merged = TopDocsCollector::new(top_n);
    let mut total = TotalHits {
        value: 0,
        relation: TotalHitsRelation::EqualTo,
    };
    for part in parts {
        let (hits, slice_total) = part?;
        for hit in hits {
            merged.collect(hit.doc_id, hit.score);
        }
        total.value = total.value.saturating_add(slice_total.value);
        if slice_total.relation == TotalHitsRelation::GreaterThanOrEqualTo {
            total.relation = TotalHitsRelation::GreaterThanOrEqualTo;
        }
    }
    Ok((merged.top_docs().to_vec(), total))
}
