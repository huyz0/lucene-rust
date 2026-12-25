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
