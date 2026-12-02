//! `SkipBlockRangeIterator` and `SkipperBasedCompetitiveState`'s adaptive
//! iterator: the doc-values skip index as a numeric or ordinal key's
//! competitive iterator.

use super::NO_MORE_DOCS;

/// `SkipBlockRangeIterator` as a competitive iterator (its block match state
/// is not needed: a competitive iterator only has to be a superset).
pub(super) struct SkipIter<'a> {
    pub(super) skipper: lucene_codecs::doc_values::DocValuesSkipper<'a>,
    pub(super) min: i64,
    pub(super) max: i64,
    pub(super) doc: i32,
}

/// `SkipperBasedCompetitiveState.State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkipState {
    Warming,
    Active,
    Disabled,
}

/// `SkipperBasedCompetitiveState.WARMUP_BOUNDARY_CROSSINGS`.
const WARMUP_BOUNDARY_CROSSINGS: u32 = 16;

/// `AdaptiveSkipIterator`: a [`SkipIter`] that watches whether it skips.
/// After [`WARMUP_BOUNDARY_CROSSINGS`] skip-block boundaries crossed without
/// skipping it disables itself (every document from then on); one effective
/// skip makes it permanent. The state outlives the iterator: the competitive
/// state's next update carries it over (Java's field of the enclosing
/// state).
pub(super) struct AdaptiveSkip<'a> {
    pub(super) inner: SkipIter<'a>,
    pub(super) state: SkipState,
    pub(super) block_end_doc: i32,
    pub(super) boundary_crossings: u32,
    pub(super) max_doc: i32,
    pub(super) doc: i32,
}

impl AdaptiveSkip<'_> {
    pub(super) fn advance(&mut self, target: i32) -> i32 {
        self.doc = match self.state {
            // `iterator.update(DocIdSetIterator.all(maxDoc))`.
            SkipState::Disabled if target >= self.max_doc => NO_MORE_DOCS,
            SkipState::Disabled => target,
            SkipState::Active => self.inner.advance(target),
            SkipState::Warming => {
                let result = self.inner.advance(target);
                if target > self.block_end_doc {
                    self.block_end_doc = self.inner.skipper.max_doc_id(0);
                    self.boundary_crossings += 1;
                    if result > target {
                        // Skipping happened: stay on permanently.
                        self.state = SkipState::Active;
                    } else if self.boundary_crossings >= WARMUP_BOUNDARY_CROSSINGS {
                        // Not helping: stop paying for it.
                        self.state = SkipState::Disabled;
                    }
                }
                result
            }
        };
        self.doc
    }
}

impl SkipIter<'_> {
    /// `SkipBlockRangeIterator.advance`.
    pub(super) fn advance(&mut self, target: i32) -> i32 {
        if target <= self.skipper.max_doc_id(0) {
            if self.doc > -1 {
                self.doc = target;
                return target;
            }
        } else {
            self.skipper.advance(target);
        }
        self.skipper.advance_range(self.min, self.max);
        self.doc = target.max(self.skipper.min_doc_id(0));
        self.doc
    }
}
