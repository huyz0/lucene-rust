//! The Faiss engine's leaf search: a filtered float graph is scanned
//! exactly when that costs less than its walk ([`faiss_scans`]).

use super::*;

/// The most a restricted Faiss walk's `efSearch` grows over `collector_k`.
const FAISS_MAX_LIST_GROWTH: usize = 8;

/// What a filtered walk of a float Faiss graph costs per slot of its
/// `efSearch` and per `ln(size)`, in vectors an exact scan scores. Measured
/// on GloVe-100 (500k vectors, M 16, `docs/benchmarks/faiss.md`): the walk
/// takes about 4.6 µs per slot at every filter from 5% to 50%, the scan
/// about 38 ns per passing vector, so a slot costs about 121 scanned
/// vectors, 9.2 per `ln(500k)`; 8 puts the switch near a 14% filter there
/// (measured crossover 15%). Calibrated at that one size; `ln(size)` is the
/// graph's expected depth.
const FAISS_WALK_SLOT_COST: f64 = 8.0;

/// Whether a filtered search of a float Faiss graph of `size` vectors, of
/// which `passing` pass, scans them exactly rather than walking with a beam
/// of `ef_search`.
pub(super) fn faiss_scans(size: usize, passing: usize, ef_search: usize) -> bool {
    (size.max(1) as f64).ln() * ef_search as f64 * FAISS_WALK_SLOT_COST > passing as f64
}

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
                || !field.index().is_float_hnsw()
                    && matches!(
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
    let ef_search = ef_search.max(k).max(floor);
    // A float graph's filtered walk costs what its beam asks for, however
    // few of the walked vectors pass; the exact scan costs the passing ones
    // (and finds the exact top `k`). Take the cheaper.
    if input.filter.is_some()
        && field.index().is_float_hnsw()
        && faiss_scans(size, passing, ef_search)
    {
        return Ok(None);
    }
    let params = lucene_faiss::SearchParams {
        ef_search: Some(ef_search),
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

#[cfg(test)]
mod tests {
    use super::faiss_scans;

    #[test]
    fn the_scan_rule_weighs_the_beam_against_the_passing_vectors() {
        // (size, passing, ef_search, scans): 5% and 10% filters of 500k at
        // the capped beam of 800 scan, 30% at a beam of 334 walks; the test
        // segments of 1,500 scan at a beam of 20, 6,000 walk.
        for (size, passing, ef, scans) in [
            (500_000, 25_000, 800, true),
            (500_000, 50_000, 800, true),
            (500_000, 150_000, 334, false),
            (1_500, 750, 20, true),
            (6_000, 3_000, 20, false),
            (6_000, 3_000, 200, true),
        ] {
            assert_eq!(
                faiss_scans(size, passing, ef),
                scans,
                "{size} {passing} {ef}"
            );
        }
    }
}
