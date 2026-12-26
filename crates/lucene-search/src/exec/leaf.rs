//! Leaf scorers and the single-child wrappers: `TermScorer`,
//! `ConstantScoreScorer`, the zero-score `FilterScorer` a lone `FILTER` clause
//! becomes, `MatchAllDocsQuery`'s range, and a materialized list for clause
//! kinds that have no streaming scorer yet.

use super::{BoxScorer, Scorer, NO_MORE_DOCS};
use crate::bulk_scorer::TermLeg;
use crate::Result;
use lucene_util::fixed_bit_set::FixedBitSet;

/// `TermScorer`: a [`TermLeg`] iterated through `ImpactsDISI` once the tree,
/// running in `TOP_SCORES`, hands it a minimum competitive score (so its
/// non-competitive blocks are skipped), and plainly otherwise.
///
/// Until that first threshold `ImpactsDISI` passes every call straight
/// through (its `upTo` is `NO_MORE_DOCS`), so this does too, without the
/// indirection: `impacts` turns on with the first threshold.
pub(crate) struct TermScorer<'a> {
    leg: TermLeg<'a>,
    /// `TOP_SCORES`: a threshold may be set.
    top_scores: bool,
    /// A threshold has been set: iterate through the impacts.
    impacts: bool,
}

impl<'a> TermScorer<'a> {
    /// Java: `TermQuery` requires `setTopLevelScoringClause` before pruning,
    /// while `ConstantScoreScorer` uses only `TOP_SCORES`, including when a
    /// constant-scored term is fused into this scorer.
    pub(crate) fn at_level(leg: TermLeg<'a>, top_scores: bool, top_level: bool) -> Self {
        let prune = top_scores && (top_level || leg.is_constant_scorer());
        Self::new(leg, prune)
    }

    /// The term's leg, for a caller that reads its postings a block at a
    /// time ([`super::term_dismax::TermDisMaxScorer`]). Its threshold is
    /// this scorer's: the leg iterates through its impacts exactly when this
    /// scorer does.
    pub(crate) fn leg_mut(&mut self) -> &mut TermLeg<'a> {
        &mut self.leg
    }

    pub(crate) fn new(leg: TermLeg<'a>, top_scores: bool) -> Self {
        Self {
            leg,
            top_scores,
            impacts: false,
        }
    }
}

impl Scorer for TermScorer<'_> {
    #[inline]
    fn doc_id(&self) -> i32 {
        self.leg.doc_id()
    }

    #[inline]
    fn next_doc(&mut self) -> Result<i32> {
        if self.impacts {
            self.leg.impacts_next_doc()
        } else {
            self.leg.next_doc()
        }
    }

    #[inline]
    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.impacts {
            self.leg.impacts_advance(target)
        } else {
            self.leg.advance(target)
        }
    }

    fn fill_filter_bits(&mut self, min: i32, end: i32, words: &mut [u64]) -> Result<bool> {
        if self.top_scores {
            return Ok(false);
        }
        self.leg.fill_filter_bits(min, end, words)
    }

    fn cost(&self) -> i64 {
        self.leg.cost
    }

    /// A bit-set postings block answers membership with one bit test.
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        if self.impacts {
            return None;
        }
        crate::bulk_scorer::BulkLeg::advance_exact_cheap(&mut self.leg, target)
    }

    #[inline]
    fn score(&mut self) -> Result<f32> {
        self.leg.score()
    }

    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.leg.shallow_advance(target)
    }

    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        Ok(self.leg.max_score(up_to))
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if self.top_scores && min > 0.0 {
            self.leg.set_min_competitive_score(min);
            self.impacts = true;
        }
        Ok(())
    }

    fn doc_id_run_end(&self) -> i32 {
        self.leg.doc_id_run_end()
    }

    /// `TermScorer.nextDocsAndScores`: the rest of the postings block below
    /// `up_to` at once (`nextPostings`), its norms and scores in batch --
    /// `ImpactsDISI.ensureCompetitive` first, which the leg runs from its own
    /// threshold. The trait's default scores one document per call, which
    /// was the largest cost of a term beside phrases in a disjunction.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        self.leg.next_docs_and_scores(up_to, live_docs, out)
    }

    fn constant_scores(&self) -> bool {
        self.leg.is_constant()
    }

    /// The rest of the postings block below `up_to` (no frequency or norm
    /// read for a score).
    fn next_docs_unscored(
        &mut self,
        up_to: i32,
        live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        self.leg.next_docs_unscored(up_to, live_docs, out)
    }
}

/// `ConstantScoreScorer`: the wrapped scorer's matches, each scoring `score`.
/// In `TOP_SCORES` a minimum competitive score above `score` empties it --
/// `DocIdSetIteratorWrapper.delegate = DocIdSetIterator.empty()` -- which is
/// what lets a filter-only query stop once the top hits fill.
pub(crate) struct ConstantScorer<'a> {
    inner: BoxScorer<'a>,
    score: f32,
    top_scores: bool,
    emptied: bool,
    doc: i32,
}

impl<'a> ConstantScorer<'a> {
    pub(crate) fn new(inner: BoxScorer<'a>, score: f32, top_scores: bool) -> Self {
        let doc = inner.doc_id();
        Self {
            inner,
            score,
            top_scores,
            emptied: false,
            doc,
        }
    }
}

impl Scorer for ConstantScorer<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }

    fn next_doc(&mut self) -> Result<i32> {
        self.doc = if self.emptied {
            NO_MORE_DOCS
        } else {
            self.inner.next_doc()?
        };
        Ok(self.doc)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        self.doc = if self.emptied {
            NO_MORE_DOCS
        } else {
            self.inner.advance(target)?
        };
        Ok(self.doc)
    }

    /// A hit only: a miss says nothing of where the next match is, which
    /// an advance finds (a filter's set can end far ahead of `target`).
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        if self.emptied || self.inner.advance_exact_cheap(target) != Some(true) {
            return None;
        }
        self.doc = target;
        Some(true)
    }

    fn cost(&self) -> i64 {
        self.inner.cost()
    }

    fn two_phase(&self) -> bool {
        self.inner.two_phase()
    }

    fn matches(&mut self) -> Result<bool> {
        self.inner.matches()
    }

    fn match_cost(&self) -> f32 {
        self.inner.match_cost()
    }

    fn score(&mut self) -> Result<f32> {
        Ok(self.score)
    }

    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(self.score)
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if self.top_scores && min > self.score {
            self.emptied = true;
        }
        Ok(())
    }

    fn contains(&self, doc: i32) -> Option<bool> {
        if self.emptied {
            return None;
        }
        self.inner.contains(doc)
    }

    fn constant_score(&self) -> Option<f32> {
        (!self.emptied).then_some(self.score)
    }

    fn batch_matches(&self) -> bool {
        !self.emptied && self.inner.batch_matches()
    }

    fn matches_batch(&mut self, docs: &[i32], keep: &mut [bool]) -> Result<()> {
        self.inner.matches_batch(docs, keep)?;
        self.doc = self.inner.doc_id();
        Ok(())
    }

    fn constant_bits(&self) -> Option<(std::sync::Arc<super::cache::CachedSet>, f32)> {
        if self.emptied || self.inner.two_phase() {
            return None;
        }
        self.inner.constant_bits().map(|(set, _)| (set, self.score))
    }

    #[allow(
        clippy::arithmetic_side_effects,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
    /// `Scorer.nextDocsAndScores`' 64 live matches, read off a cached bit set
    /// a word at a time rather than one `advance` per document.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        let Some((set, score)) = self.constant_bits() else {
            return super::docs_and_scores_one_by_one(self, up_to, live_docs, out);
        };
        let super::cache::CachedSet::Bits { bits, .. } = &*set else {
            return super::docs_and_scores_one_by_one(self, up_to, live_docs, out);
        };
        out.docs.clear();
        out.scores.clear();
        let words = bits.words();
        let live = live_docs.map(FixedBitSet::words);
        let mut doc = self.doc;
        let end = up_to.min(bits.len() as i32);
        let mut next = doc;
        while doc < end && out.docs.len() < super::NEXT_DOCS_BATCH {
            let wi = (doc >> 6) as usize;
            let mut w = words[wi] & (u64::MAX << (doc & 63));
            if let Some(l) = live {
                // FBS: `l` is the live docs' word slice; `slice::get` bounds
                // the index, and a word past it reads as no live document.
                w &= l.get(wi).copied().unwrap_or(0);
            }
            let word_end = ((wi as i32) + 1) << 6;
            next = word_end;
            while w != 0 {
                let d = ((wi as i32) << 6) + w.trailing_zeros() as i32;
                if d >= end {
                    next = d;
                    break;
                }
                if out.docs.len() == super::NEXT_DOCS_BATCH {
                    next = d;
                    break;
                }
                out.docs.push(d);
                out.scores.push(score);
                w &= w - 1;
                next = d + 1;
            }
            if w == 0 && next < word_end {
                next = word_end;
            }
            doc = next;
        }
        drop(set);
        // On the first match at or after where the batch stopped.
        if next > self.doc {
            self.doc = self.inner.advance(next)?;
        }
        Ok(())
    }

    fn doc_id_run_end(&self) -> i32 {
        if self.emptied {
            return self.doc.saturating_add(1);
        }
        self.inner.doc_id_run_end()
    }

    fn two_phase_run_end(&self) -> i32 {
        if self.emptied {
            return self.doc;
        }
        self.inner.two_phase_run_end()
    }
}

/// The anonymous `FilterScorer` `BooleanScorerSupplier.req` wraps a lone
/// `FILTER` clause in when scores are needed: its matches, scoring `0`.
pub(crate) struct ZeroScorer<S: Scorer + ?Sized>(pub(crate) Box<S>);

impl<S: Scorer + ?Sized> Scorer for ZeroScorer<S> {
    fn doc_id(&self) -> i32 {
        self.0.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.0.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.0.advance(target)
    }
    /// A hit only, as [`ConstantScorer`]'s.
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        (self.0.advance_exact_cheap(target) == Some(true)).then_some(true)
    }
    fn fill_filter_bits(&mut self, min: i32, end: i32, words: &mut [u64]) -> Result<bool> {
        self.0.fill_filter_bits(min, end, words)
    }

    fn cost(&self) -> i64 {
        self.0.cost()
    }
    fn two_phase(&self) -> bool {
        self.0.two_phase()
    }
    fn matches(&mut self) -> Result<bool> {
        self.0.matches()
    }
    fn match_cost(&self) -> f32 {
        self.0.match_cost()
    }
    fn two_phase_run_end(&self) -> i32 {
        self.0.two_phase_run_end()
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.0.advance_shallow(target)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }

    fn contains(&self, doc: i32) -> Option<bool> {
        self.0.contains(doc)
    }

    /// The inner set, scored zero instead of its constant.
    fn constant_bits(&self) -> Option<(std::sync::Arc<super::cache::CachedSet>, f32)> {
        self.0.constant_bits().map(|(set, _)| (set, 0.0))
    }
}

/// Every document in `[0, max_doc)`: `MatchAllDocsQuery`'s iterator
/// (`DocIdSetIterator.all`), scored by the [`ConstantScorer`] around it.
pub(crate) struct AllDocs {
    doc: i32,
    max_doc: i32,
}

impl AllDocs {
    pub(crate) fn new(max_doc: i32) -> Self {
        Self { doc: -1, max_doc }
    }
}

impl Scorer for AllDocs {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc.saturating_add(1))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.doc = if target >= self.max_doc {
            NO_MORE_DOCS
        } else {
            target
        };
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        i64::from(self.max_doc)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }

    fn contains(&self, doc: i32) -> Option<bool> {
        Some((0..self.max_doc).contains(&doc))
    }

    /// `DocIdSetIterator.all`'s `docIDRunEnd`: every document to `maxDoc`.
    fn doc_id_run_end(&self) -> i32 {
        self.max_doc
    }
}

/// A clause resolved up front to its ascending matches and their scores --
/// the fallback for clause kinds without a streaming scorer here yet. Correct
/// for any clause; as expensive as the materializing path it replaces, but
/// only for the one clause, not the whole query.
pub(crate) struct DocList {
    docs: Vec<i32>,
    /// Aligned with `docs`; empty when scores are not needed.
    scores: Vec<f32>,
    max: f32,
    /// Index of the current document in `docs`; `-1` before the first.
    at: isize,
}

impl DocList {
    pub(crate) fn new(docs: Vec<i32>, scores: Vec<f32>) -> Self {
        debug_assert!(scores.is_empty() || scores.len() == docs.len());
        debug_assert!(docs.windows(2).all(|w| w[0] < w[1]));
        let max = scores.iter().copied().fold(0.0f32, f32::max);
        Self {
            docs,
            scores,
            max,
            at: -1,
        }
    }

    // SENTINEL: `-1` = "not yet positioned", `DocIdSetIterator`'s own
    // unpositioned doc id. Its callers are `doc_id` (which must report it)
    // and `next_doc`/`advance` (which only return it before a first move,
    // which they never do: both move `at` to 0 or past it first).
    fn current(&self) -> i32 {
        match usize::try_from(self.at) {
            Ok(i) => self.docs.get(i).copied().unwrap_or(NO_MORE_DOCS),
            Err(_) => -1,
        }
    }
}

impl Scorer for DocList {
    fn doc_id(&self) -> i32 {
        self.current()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.at = self.at.saturating_add(1);
        Ok(self.current())
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        let from = usize::try_from(self.at.saturating_add(1)).unwrap_or(0);
        let rest = self.docs.get(from..).unwrap_or(&[]);
        let skip = rest.partition_point(|&d| d < target);
        self.at = isize::try_from(from.saturating_add(skip)).unwrap_or(isize::MAX);
        Ok(self.current())
    }
    fn cost(&self) -> i64 {
        i64::try_from(self.docs.len()).unwrap_or(i64::MAX)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(usize::try_from(self.at)
            .ok()
            .and_then(|i| self.scores.get(i).copied())
            .unwrap_or(0.0))
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(self.max)
    }
}
