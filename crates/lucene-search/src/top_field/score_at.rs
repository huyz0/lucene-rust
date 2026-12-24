//! The scoring tree a sort by score reads lazily, beside the matching tree.

use super::{Sc, SortError};
use crate::exec::{self, Scorer};
use crate::Result;

/// The scoring tree, pointed at `doc` for [`super::Leaf::value`] to read lazily.
pub(super) fn score_at<'s>(scores: &'s mut Option<&mut ScoreAt<'_>>, doc: i32) -> Sc<'s> {
    scores.as_deref_mut().map(|s| {
        s.doc = doc;
        s as &mut dyn Scorer
    })
}

/// A scoring tree read only for the documents whose score is compared:
/// `score()` first moves it to [`Self::doc`], which the non-scoring tree has
/// already matched, so it is there.
pub(super) struct ScoreAt<'a> {
    pub(super) inner: exec::BoxScorer<'a>,
    pub(super) doc: i32,
}

impl Scorer for ScoreAt<'_> {
    fn doc_id(&self) -> i32 {
        self.inner.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.inner.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.inner.advance(target)
    }
    fn cost(&self) -> i64 {
        self.inner.cost()
    }
    fn score(&mut self) -> Result<f32> {
        if self.inner.doc_id() < self.doc {
            exec::exact_advance(&mut *self.inner, self.doc)?;
        }
        if self.inner.doc_id() != self.doc {
            return Err(SortError::ScoringTree(self.doc).into());
        }
        self.inner.score()
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        self.inner.max_score(up_to)
    }
}
