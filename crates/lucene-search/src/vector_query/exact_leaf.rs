//! The exhaustive scan of a leaf whose native index was not worth probing.

use super::*;

/// The exact `k` best live documents the filter passes, best first (the
/// lower doc on a tie), scored on the leaf's raw vectors, and whether the
/// search's deadline cut the scan short.
pub(super) fn exact_float_leaf(
    input: &VectorsInput<'_>,
    resolved: &ResolvedField,
    target: &[f32],
    plan: &LeafPlan,
) -> Result<(LeafHits, bool)> {
    let k = plan.collector_k.max(1);
    // Asked before the first vector and then as often as a graphless exact
    // search asks: at most this many vectors are scored between two checks.
    let mut unchecked = 0usize;
    let mut timed_out = || {
        if unchecked > 0 {
            unchecked -= 1;
            return false;
        }
        unchecked = EXHAUSTIVE_BULK_SCORE_ORDS - 1;
        plan.extras.timed_out()
    };
    let mut early = false;
    let values = input.flat.float_vector_values(resolved.field_number)?;
    let similarity = resolved.entry.similarity;
    let mut scratch = vec![0f32; target.len()];
    let mut top = Top::with_capacity(k.saturating_add(1));
    let live = |doc: i32| input.live_docs.is_none_or(|l| l.get_doc(doc));
    match input.filter {
        // A filter visits only the documents it passes, in doc order, so
        // the cost follows the filter and not the field: a small tenant's
        // range of a large segment reads only that range's vectors.
        Some(filter) => {
            let mut ords = values.doc_to_ord()?;
            let mut from = 0usize;
            while let Some(bit) = filter.next_set_bit(from) {
                from = bit.saturating_add(1);
                // A set bit is below `max_doc`, an `i32`.
                let doc = i32::try_from(bit).unwrap_or(i32::MAX);
                if !live(doc) {
                    continue;
                }
                if let Some(ord) = ords.ordinal(doc)? {
                    if timed_out() {
                        early = true;
                        break;
                    }
                    offer(
                        &mut top,
                        k,
                        doc,
                        similarity.score(target, values.vector_ref(ord, &mut scratch)?),
                    );
                }
            }
        }
        None => {
            for ord in 0..values.size() {
                let doc = values.ord_to_doc(ord)?;
                if live(doc) {
                    if timed_out() {
                        early = true;
                        break;
                    }
                    offer(
                        &mut top,
                        k,
                        doc,
                        similarity.score(target, values.vector_ref(ord, &mut scratch)?),
                    );
                }
            }
        }
    }
    let mut hits: Vec<ScoreDoc> = top
        .into_iter()
        .map(|std::cmp::Reverse((OrdScore(score), neg))| ScoreDoc {
            doc_id: -neg,
            score,
        })
        .collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.doc_id.cmp(&b.doc_id)));
    Ok((
        LeafHits {
            hits,
            ords: Vec::new(),
        },
        early,
    ))
}

/// The best hits so far, the worst of them on top.
type Top = std::collections::BinaryHeap<std::cmp::Reverse<(OrdScore, i32)>>;

/// Keeps `doc` when it is among the `k` best. Inlined into the scan's loops,
/// where a call per vector would show.
#[inline(always)]
fn offer(top: &mut Top, k: usize, doc: i32, score: f32) {
    // Ties keep the lower doc: it ranks above a higher one.
    top.push(std::cmp::Reverse((OrdScore(score), -doc)));
    if top.len() > k {
        top.pop();
    }
}

/// A score ordered by `total_cmp`, for a heap.
#[derive(Clone, Copy, PartialEq)]
struct OrdScore(f32);

impl Eq for OrdScore {}

impl PartialOrd for OrdScore {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrdScore {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
