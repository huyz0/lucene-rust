//! The Faiss engine's leaf search, moved out of `vector_query` unchanged.

use super::*;

/// The most a restricted Faiss walk's `efSearch` grows over `collector_k`.
const FAISS_MAX_LIST_GROWTH: usize = 8;

/// A float search of a field's Faiss index: the `per_leaf_top_k` best live
/// documents the filter passes, scored as Lucene scores them. `ef_search`
/// widens an HNSW walk (the collector's size) and `nprobes` an IVF scan (one
/// list unless the model supplies another default). `None` leaves the leaf to the
/// exhaustive scan: a field with no index, a filter cheaper to scan exactly,
/// or a search that found too few documents.
pub(super) fn faiss_leaf_results(
    faiss: &lucene_index::faiss_vectors::FaissReader,
    input: &VectorsInput<'_>,
    resolved: &ResolvedField,
    target: &[f32],
    plan: &LeafPlan,
) -> Result<Option<(LeafHits, bool)>> {
    let Some(field) = faiss.field(resolved.field_number) else {
        return Ok(None);
    };
    let size = field.index().ntotal();
    if size == 0 {
        return Ok(None);
    }
    let collector_k = plan.collector_k.min(size).max(1);
    let mut passing = input.live_docs.map_or(size, |l| l.cardinality().min(size));
    let wanted = match input.filter {
        None => plan.per_leaf_top_k.min(size),
        Some(filter) => {
            let cost = live_passing(Some(filter), input.live_docs, input.max_doc);
            passing = cost.min(size);
            if cost <= plan.per_leaf_top_k
                || matches!(
                    filtered_walk_plan(cost, size, collector_k),
                    FilteredWalk::Scan
                )
            {
                return Ok(None);
            }
            plan.per_leaf_top_k.min(cost)
        }
    };
    let accept = |doc: i32| {
        input.live_docs.is_none_or(|l| l.get_doc(doc))
            && input.filter.is_none_or(|f| f.get_doc(doc))
    };
    let restricted = input.live_docs.is_some() || input.filter.is_some();
    // Rejected documents are walked but fill no slot of the candidate list,
    // so a list sized for `collector_k` finds fewer accepted ones as the
    // share of accepted documents falls.
    let share = passing.max(1) as f64 / size.max(1) as f64;
    let ef_search = ((collector_k as f64 / share).ceil() as usize).clamp(
        collector_k,
        collector_k.saturating_mul(FAISS_MAX_LIST_GROWTH),
    );
    // The k-NN plugin walks with the query's own `ef_search` when it names
    // one; otherwise a stock index is walked with at least the `efSearch` it
    // recorded (`hnsw.efSearch`, the field's `ef_search`).
    let floor = if let Some(named) = plan.extras.native_ef_search {
        named
    } else if faiss.is_stock() {
        field
            .index()
            .recorded_ef_search()
            .and_then(|ef| usize::try_from(ef).ok())
            .unwrap_or(0)
    } else {
        0
    };
    let k = plan.per_leaf_top_k.min(size).max(1);
    let params = lucene_faiss::SearchParams {
        ef_search: Some(ef_search.max(k).max(floor)),
        nprobe: (plan.extras.ivf_nprobes != 0).then_some(plan.extras.ivf_nprobes),
    };
    let pq = field.index().uses_pq();
    let hits = field.search(
        target,
        if pq { collector_k.max(k) } else { k },
        &params,
        restricted.then_some(&accept as &dyn Fn(i32) -> bool),
    )?;
    if hits.len() < wanted {
        return Ok(None);
    }
    let mut hits: Vec<_> = hits
        .into_iter()
        .map(|(doc_id, score)| ScoreDoc { doc_id, score })
        .collect();
    if pq {
        // Faiss scores the packed codes. Restore the Lucene scores from
        // the original vectors in doc order, including sparse fields.
        let values = input.flat.float_vector_values(resolved.field_number)?;
        let mut ords = values.doc_to_ord()?;
        let mut scorer = values.scorer(target)?;
        hits.sort_unstable_by_key(|h| h.doc_id);
        for hit in &mut hits {
            let Some(ord) = ords.ordinal(hit.doc_id)? else {
                return Ok(None);
            };
            hit.score = scorer.score(ord)?;
        }
        hits.sort_unstable_by(|a, b| b.score.total_cmp(&a.score).then(a.doc_id.cmp(&b.doc_id)));
        hits.truncate(k);
    }
    Ok(Some((
        LeafHits {
            hits,
            ords: Vec::new(),
        },
        false,
    )))
}
