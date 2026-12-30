//! The request's bucket limit (`search.max_buckets`) during a collection
//! pass: a pass stops with `TooManyBuckets` once the buckets its results will
//! certainly hold pass the limit. Stock counts buckets as it builds them, so a
//! nested aggregation's keys under owners that the build drops count for
//! nothing, however many there are; the request's memory bound guards them,
//! or a key limit ([`Globals::with_key_limit`]) where a caller has none.

use super::*;

impl Globals<'_> {
    /// These globals with a bucket limit: the most buckets the request may
    /// still make (`search.max_buckets` less what it made already).
    #[must_use]
    pub fn with_bucket_limit(mut self, limit: usize) -> Self {
        self.bucket_limit = limit;
        self
    }

    /// These globals with OpenSearch's `search.max_aggregation_rewrite_filters`
    /// ([`DEFAULT_REWRITE_FILTERS`] unless set): a `date_histogram` over more
    /// buckets than this in a segment is read document by document instead
    /// of counted from the points, and 0 counts nothing from the points, as
    /// the filter rewrite then never runs.
    #[must_use]
    pub fn with_rewrite_filters(mut self, max: usize) -> Self {
        self.rewrite_filters = max;
        self
    }

    /// These globals with a bound on what a pass holds: each nested
    /// histogram's or `terms`' key table takes at most `limit` keys (at least
    /// one), all owners' together, and a pass that meets one more, or whose
    /// nested range or filters aggregation holds more buckets, stops with
    /// [`lucene_search::Error::TooManyBuckets`]. Unlike the bucket limit this
    /// refuses requests stock answers (it counts what the build drops), so
    /// it is for a caller without a memory bound of its own; none unless set.
    /// `significant_terms`, `composite` and what is under them are not bound.
    #[must_use]
    pub fn with_key_limit(mut self, limit: usize) -> Self {
        self.key_limit = limit;
        self
    }
}

/// `nodes`' fresh states, each nested keyed aggregation's key table bound to
/// `key_limit` keys (a top-level one holds at most the field's values, which
/// the caller can reserve for).
pub(super) fn new_states(nodes: &[AggNode], key_limit: usize) -> Vec<State> {
    let mut states: Vec<State> = nodes.iter().map(State::new).collect();
    if key_limit != usize::MAX {
        for state in &mut states {
            bound_nested(state, key_limit);
        }
    }
    states
}

/// Binds the key tables of `state`'s sub-aggregations, at every depth, to
/// `limit` keys.
fn bound_nested(state: &mut State, limit: usize) {
    let (State::Keyed { subs, .. } | State::Fixed { subs, .. }) = state else {
        return;
    };
    for sub in subs {
        if let State::Keyed { ords, .. } = sub {
            ords.cap = limit.max(1);
        }
        bound_nested(sub, limit);
    }
}

/// Whether `states` or one nested in them (`nested`: they are themselves)
/// passed the key limit: a key table that refused a key for it, or more
/// fixed buckets than `limit`, which grow with their owners.
fn past_key_limit(states: &[State], limit: usize, nested: bool) -> bool {
    states.iter().any(|state| match state {
        State::Keyed { ords, subs, .. } => ords.over || past_key_limit(subs, limit, true),
        State::Fixed { docs, subs, .. } => {
            (nested && docs.len() > limit) || past_key_limit(subs, limit, true)
        }
        _ => false,
    })
}

/// Fails with `TooManyBuckets` when `states` pass the globals' key limit
/// ([`Globals::with_key_limit`]) or their bucket limit ([`check_limit`]).
pub(super) fn check_limits(nodes: &[AggNode], states: &[State], globals: &Globals) -> Result<()> {
    let limit = globals.key_limit;
    if limit != usize::MAX && past_key_limit(states, limit, false) {
        return Err(lucene_search::Error::TooManyBuckets(
            limit.saturating_add(1),
            limit,
        ));
    }
    check_limit(nodes, states, globals.bucket_limit)
}

/// Fails with `TooManyBuckets` when `states` will hold more buckets than
/// `limit` (counted from below by [`buckets_made`]).
fn check_limit(nodes: &[AggNode], states: &[State], limit: usize) -> Result<()> {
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
