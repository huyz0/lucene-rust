//! The request's bucket limit (`search.max_buckets`) during a collection
//! pass: a pass stops with `TooManyBuckets` once the buckets its results will
//! certainly hold pass the limit. Stock counts buckets as it builds them, so a
//! nested aggregation's keys under owners that the build drops count for
//! nothing, however many there are; the request's memory bound guards them.

use super::*;

/// `nodes`' fresh states.
pub(super) fn new_states(nodes: &[AggNode]) -> Vec<State> {
    nodes.iter().map(State::new).collect()
}

/// Fails with `TooManyBuckets` when `states` will hold more buckets than
/// `limit` (counted from below by [`buckets_made`]).
pub(super) fn check_limit(nodes: &[AggNode], states: &[State], limit: usize) -> Result<()> {
    let made = buckets_made(nodes, states, true);
    if made > limit {
        return Err(lucene_search::Error::TooManyBuckets(made, limit));
    }
    Ok(())
}

/// A lower bound on the buckets `nodes`' results will hold: what
/// `consumeBucketsAndMaybeBreak` will at least count when they are built, so
/// a request stock answers is never refused. `kept` says every owning bucket
/// of `states` will be built (top level, or under histograms, ranges and
/// filters only); under a `terms` some owners are dropped at build, and
/// their sub-aggregations are not counted. Every histogram bucket of a kept
/// owner is built; a `terms` builds up to its shard size per owner, so at
/// least the smaller of that and all its keys; a range or filters
/// aggregation builds its fixed buckets per owner.
fn buckets_made(nodes: &[AggNode], states: &[State], kept: bool) -> usize {
    let mut made = 0usize;
    for (node, state) in nodes.iter().zip(states) {
        let (own, subs, subs_kept) = match (node, state) {
            (
                AggNode::Histogram { .. } | AggNode::DateHistogram { .. },
                State::Keyed { keys, subs, .. },
            ) => (keys.len(), subs.as_slice(), kept),
            (
                AggNode::Terms { shard_size, .. } | AggNode::NumericTerms { shard_size, .. },
                State::Keyed { keys, subs, .. },
            ) => (keys.len().min(*shard_size), subs.as_slice(), false),
            (AggNode::Range { .. } | AggNode::Filters { .. }, State::Fixed { docs, subs, .. }) => {
                (docs.len(), subs.as_slice(), kept)
            }
            (_, State::Fixed { subs, .. }) => (0, subs.as_slice(), kept),
            (_, State::Keyed { subs, .. }) => (0, subs.as_slice(), false),
            _ => (0, &[][..], false),
        };
        made = made
            .saturating_add(if kept { own } else { 0 })
            .saturating_add(buckets_made(node.subs(), subs, subs_kept));
    }
    made
}
