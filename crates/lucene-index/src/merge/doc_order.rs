//! The documents of a merge in merged order, without an index sort.

use super::*;

/// One document of a merge: its source's place in the merge and its id
/// there. A merge holds one per merged document, so the place is no wider
/// than it needs.
pub(super) type SourceDoc = (u32, i32);

/// Builds the "concatenate sources in order" doc-visit order every
/// `merge_*_doc_values`/`merge_norms`/`write_merged_term_vectors` helper walks for
/// [`merge_stored_only_segments`]: source 0's live docs (in ascending
/// original-doc-id order), then source 1's, etc. -- exactly the order
/// `merged_docs` itself is built in above. Factored out so the same
/// `merge_*` helpers can also be driven by [`merge_sorted_stored_only_segments`]'s
/// k-way-merge order instead, without duplicating each helper's field-
/// resolution/candidate logic per call site.
/// `SortingCodecReader.wrap(mergedView, docMap)` compacted by the merge: the
/// merged view's documents in `new_to_old` order, each a `(source, doc)`,
/// the deleted ones left out. `new_to_old` must be a permutation of the
/// merged view's `0..sum(maxDoc)` -- `Sorter.DocMap`'s own invariant, checked
/// here because a hook supplied it.
pub(super) fn reordered_doc_order(
    new_to_old: &[i32],
    per_source_max_doc: &[i32],
    sources: &[MergeSource<'_>],
) -> Result<Vec<SourceDoc>> {
    // Each merged-view document's source and its id there.
    let mut owner: Vec<SourceDoc> = Vec::new();
    for (src, &max_doc) in per_source_max_doc.iter().enumerate() {
        owner.extend((0..max_doc.max(0)).map(|d| (src as u32, d)));
    }
    if new_to_old.len() != owner.len() {
        return Err(Error::InvalidReorder(format!(
            "the doc map covers {} documents but the merged view has {}",
            new_to_old.len(),
            owner.len()
        )));
    }
    let mut seen = vec![false; owner.len()];
    let mut order = Vec::with_capacity(owner.len());
    for &old in new_to_old {
        let Some(at) = usize::try_from(old).ok().filter(|&o| o < owner.len()) else {
            return Err(Error::InvalidReorder(format!(
                "old document {old} is outside the merged view"
            )));
        };
        if std::mem::replace(&mut seen[at], true) {
            return Err(Error::InvalidReorder(format!(
                "old document {old} appears twice"
            )));
        }
        let (src, doc) = owner[at];
        // FBS: `doc < max_doc`, and the caller checked every source's
        // `bits.len() == max_doc` (`LiveDocsLengthMismatch`); bounded again
        // so a caller that did not is a dead document, not a ghost bit.
        let live = sources[src as usize].live_docs.is_none_or(|bits| {
            let d = doc as usize;
            d < bits.len() && bits.get(d)
        });
        if live {
            order.push((src, doc));
        }
    }
    Ok(order)
}

pub(super) fn concat_doc_order(per_source_live_ids: &[Vec<i32>]) -> Vec<SourceDoc> {
    let mut order = Vec::with_capacity(per_source_live_ids.iter().map(Vec::len).sum());
    for (src_idx, live_ids) in per_source_live_ids.iter().enumerate() {
        for &doc_id in live_ids {
            order.push((src_idx as u32, doc_id));
        }
    }
    order
}
