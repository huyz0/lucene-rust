//! A Lucene-style scorer tree: ports of Lucene 10.5.0's `Scorer` composition
//! (`BooleanScorerSupplier.getInternal`, `ConjunctionScorer`,
//! `BlockMaxConjunctionScorer`, `DisjunctionSumScorer`, `DisjunctionMaxScorer`,
//! `WANDScorer`, `ReqExclScorer`, `ReqOptSumScorer`, `ConstantScoreScorer`)
//! and the `DefaultBulkScorer` loop that drives one into a collector.
//!
//! # Why this module exists
//!
//! [`crate::search_boolean_query_scored`] had fast paths for three shapes --
//! one term, a conjunction of terms, a disjunction of terms -- and one
//! exhaustive path for everything else: resolve every clause to a complete
//! doc list, intersect and subtract those lists, then look every match up in a
//! `HashMap` of summed clause scores. That path reads every posting of every
//! clause and cannot skip anything, so a `must` + `should` query, a
//! `must_not`, a boost or a `constant_score` wrapper cost 4-8x Lucene's time
//! on dense terms (`docs/benchmarks/m2-opensearch-e2e.md`). Lucene never
//! materializes a clause: it composes iterators, advances the rarest one, and
//! prunes with block maxima once the collector publishes a threshold. This is
//! that composition.
//!
//! # The trait
//!
//! [`Scorer`] folds Lucene's `Scorer`, its `iterator()` and its
//! `twoPhaseIterator()` into one object. `next_doc`/`advance` move the
//! **approximation**; a scorer whose [`Scorer::two_phase`] is `true` must then
//! be asked [`Scorer::matches`] before its document counts (Lucene's
//! `TwoPhaseIterator.matches`), and one whose `two_phase` is `false` matches
//! every document its approximation stops on. [`exact_advance`] is
//! `TwoPhaseIterator.asDocIdSetIterator(..).advance`.
//!
//! Scores follow Lucene's arithmetic, including where it is `f32` and where it
//! is `f64` (a conjunction and a disjunction sum in `double`; `ReqOptSumScorer`
//! adds its optional clause in `float`), and boosts are folded into the leaves'
//! weights the way `createWeight(searcher, scoreMode, boost)` passes them down,
//! so a boosted term scores `(boost * idf)`-weighted, not `boost * score`.

#[cfg(any(test, feature = "asserting"))]
pub(crate) mod asserting;
pub(crate) mod build;
mod bulk;
pub(crate) mod cache;
mod conjunction;
mod disi_approx;
mod disjunction;
pub(crate) mod extended;
pub(crate) mod function;
pub(crate) mod intervals;
pub(crate) mod join;
pub(crate) mod leaf;
pub(crate) mod multi_term;
pub(crate) mod phrase;
pub mod profile;
pub(crate) mod query_join;
pub(crate) mod ranges;
mod req;
mod sort_prefix;
mod substring;
pub use sort_prefix::pinned_sort_keys;
mod near_union;
pub(crate) mod span;
pub(crate) mod spans;
mod term_bits;
mod term_dismax;
#[cfg(any(test, feature = "asserting"))]
pub(crate) mod test_queries;
mod wand;

pub use build::LeafContext;
pub(crate) use bulk::{
    bulk_boolean, bulk_clause, score_segment, score_segment_below, score_segment_range,
    score_segment_time_limited, score_segment_with_deadline, Bulk,
};

use lucene_util::fixed_bit_set::FixedBitSet;

use crate::collector::ScoringCollector;
use crate::Result;

/// `DocIdSetIterator.NO_MORE_DOCS`.
pub(crate) const NO_MORE_DOCS: i32 = i32::MAX;

/// Lucene's `ScoreMode`, as far as a scorer tree needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// `TOP_SCORES`: scores are needed, and the collector may publish a
    /// minimum competitive score the tree can prune against.
    TopScores,
    /// `COMPLETE` or `TOP_DOCS_WITH_SCORES`: score matches without score-based
    /// pruning. Field-comparator competitive iterators are handled separately.
    Complete,
    /// `COMPLETE_NO_SCORES` or `TOP_DOCS`: scores are never read, and this
    /// scorer tree performs no score-based pruning.
    NoScores,
}

impl Mode {
    pub(crate) fn needs_scores(self) -> bool {
        self != Mode::NoScores
    }

    /// The mode a collector asks for.
    pub(crate) fn of<C: ScoringCollector + ?Sized>(collector: &C) -> Self {
        match collector.score_mode() {
            m if !m.needs_scores() => Mode::NoScores,
            crate::collector::ScoreMode::TopScores => Mode::TopScores,
            _ => Mode::Complete,
        }
    }
}

/// Lucene's `Scorer` + `DocIdSetIterator` + `TwoPhaseIterator`; see the module
/// doc for how the three fold into one.
pub(crate) trait Scorer {
    /// The approximation's current document: `-1` before the first call,
    /// [`NO_MORE_DOCS`] once exhausted.
    fn doc_id(&self) -> i32;
    /// Moves the approximation to its next document.
    fn next_doc(&mut self) -> Result<i32>;
    /// Moves the approximation to the first document at or after `target`,
    /// which must be past the current one.
    fn advance(&mut self, target: i32) -> Result<i32>;
    /// `DocIdSetIterator.cost()`: an upper bound on the number of documents
    /// the approximation visits.
    fn cost(&self) -> i64;
    /// Whether [`Self::matches`] must confirm the approximation's documents.
    fn two_phase(&self) -> bool {
        false
    }
    /// `TwoPhaseIterator.matches()` for the current document.
    fn matches(&mut self) -> Result<bool> {
        Ok(true)
    }
    /// `TwoPhaseIterator.matchCost()`.
    fn match_cost(&self) -> f32 {
        0.0
    }
    /// The current document's score; only valid once it is known to match.
    fn score(&mut self) -> Result<f32>;
    /// `Scorer.advanceShallow`: moves any block-max state to `target` and
    /// returns the last document the bounds it now holds cover.
    fn advance_shallow(&mut self, _target: i32) -> Result<i32> {
        Ok(NO_MORE_DOCS)
    }
    /// `Scorer.getMaxScore(upTo)`: a bound on every score up to and including
    /// `up_to`.
    fn max_score(&mut self, up_to: i32) -> Result<f32>;
    /// Whether [`Self::max_score`] is `+Infinity` whatever its `up_to` and
    /// whatever state the scorer is in (a block join averaging, summing or
    /// taking the extremes of its children's scores reports no bound), so
    /// no threshold can ever skip one of its documents. `false` unless a
    /// scorer knows it: a wrapper that does not forward it only loses a
    /// faster path.
    fn max_score_unbounded(&self) -> bool {
        false
    }
    /// `Scorable.setMinCompetitiveScore`: documents scoring below `min` may be
    /// skipped from now on.
    fn set_min_competitive_score(&mut self, _min: f32) -> Result<()> {
        Ok(())
    }
    /// `DocIdSetIterator.docIDRunEnd()` of the approximation: one past the
    /// end of the run of consecutive matches starting at the current document.
    fn doc_id_run_end(&self) -> i32 {
        self.doc_id().saturating_add(1)
    }
    /// `TwoPhaseIterator.docIDRunEnd()` of a two-phase scorer positioned on
    /// a document [`Self::matches`] confirmed: one past the end of the run
    /// of consecutive *matches* starting there, or the current document --
    /// the conservative default -- when no run is known. No bulk scorer
    /// reads it: `ReqExclBulkScorer` bulk-loads its excluded clause per window.
    #[allow(dead_code)]
    fn two_phase_run_end(&self) -> i32 {
        self.doc_id()
    }
    /// An exact zero-scoring filter that ignores competitive thresholds may
    /// mark its matches in [min, end) and advance to the first doc >= end.
    /// Marks are or-ed in: other clauses' marks in `words` stay.
    /// Word zero starts at min rounded down to 64. On false nothing moved.
    fn fill_filter_bits(&mut self, _min: i32, _end: i32, _words: &mut [u64]) -> Result<bool> {
        Ok(false)
    }
    /// Whether the approximation holds `target` (`> doc_id()`), when that is
    /// cheap to tell without moving past it: `Some(true)` positions on
    /// `target`, as [`Self::advance`] would; `Some(false)` leaves the
    /// scorer where it was, which a caller testing membership only (a
    /// prohibited clause) treats like an advance that overshot. `None`: use
    /// [`Self::advance`].
    fn advance_exact_cheap(&mut self, _target: i32) -> Option<bool> {
        None
    }
    /// A constant-scored iterator over a cached bit set: the set and the
    /// score every document gets, for a bulk scorer to walk the set's words
    /// itself instead of stepping the iterator document by document (Lucene
    /// hands such a range over as a `DocIdStream`). `None` for anything else.
    fn constant_bits(&self) -> Option<(std::sync::Arc<cache::CachedSet>, f32)> {
        None
    }
    /// The one score every document of this scorer gets, for a
    /// constant-score scorer (`ConstantScoreScorer`); `None` for any other.
    /// With [`Self::doc_id_run_end`] it lets a bulk scorer hand a run of
    /// consecutive matches to the collector as one range
    /// (`DenseConjunctionBulkScorer`'s `collectRange`).
    fn constant_score(&self) -> Option<f32> {
        None
    }
    /// Random access, for an iterator backed by a bit set (or matching every
    /// document): whether `doc` matches, without moving. `None` for an
    /// iterator that can only be advanced. `ConjunctionDISI` checks such
    /// iterators by membership (`BitSetConjunctionDISI`).
    fn contains(&self, _doc: i32) -> Option<bool> {
        None
    }
    /// `IndriScorer.getBoost()` for a scorer that is an `IndriScorer`
    /// (`IndriAndScorer`); `None` for every other scorer, which
    /// `IndriAndScorer.scoreDoc`'s `instanceof` check skips.
    fn indri_boost(&self) -> Option<f32> {
        None
    }
    /// `Scorable.smoothingScore(docId)`: `0` unless overridden.
    fn smoothing_score(&mut self, _doc: i32) -> Result<f32> {
        Ok(0.0)
    }
    /// `Scorer.nextDocsAndScores`: up to 64 matches from the current document
    /// on, below `up_to`, live ones only, over the *exact* iterator; leaves
    /// the scorer on the first document not returned.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        docs_and_scores_one_by_one(self, up_to, live_docs, out)
    }
    /// [`Self::next_docs_and_scores`] over only the documents whose bit is
    /// set in `mask` (bit `i` is document `base + i`); empty only when no
    /// document is left below `up_to`. A scorer whose scores cost more than
    /// its documents drops the others before it scores.
    fn next_docs_and_scores_masked(
        &mut self,
        up_to: i32,
        mask: &[u64],
        base: i32,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        loop {
            self.next_docs_and_scores(up_to, None, out)?;
            if out.docs.is_empty() {
                return Ok(());
            }
            out.retain_masked(mask, base);
            if !out.docs.is_empty() {
                return Ok(());
            }
        }
    }
    /// [`Self::next_docs_and_scores`] for a caller that never reads the
    /// scores (a scorer built without scores): the batch's documents, each
    /// scored `0`, without asking the scorer for any score.
    fn next_docs_unscored(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        docs_one_by_one(self, up_to, live_docs, out)
    }
    /// [`Self::next_docs_and_scores`] in the batches Lucene's scorer fills
    /// (`Scorer.nextDocsAndScores`' 64 live matches, unless Lucene's class
    /// overrides it), for a caller whose results depend on where batches
    /// end: `MaxScoreBulkScorer` re-reads the threshold between them.
    fn next_docs_and_scores_exact(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        self.next_docs_and_scores(up_to, live_docs, out)
    }
    /// Whether [`Self::next_docs_and_scores`] is this scorer's cheaper way
    /// to score: it reads its values a batch of documents at a time, where
    /// the document-at-a-time loop pays a chain of virtual calls per
    /// document. `DefaultBulkScorer`'s loop ([`bulk`]) then collects the
    /// batches. Only a scorer whose [`Self::set_min_competitive_score`] does
    /// nothing may say so: the batches skip nothing a threshold could.
    fn prefers_batches(&self) -> bool {
        false
    }
    /// Whether [`Self::next_docs_unscored`] is this scorer's cheaper way to
    /// list its matches, for a caller that needs no scores and no threshold:
    /// a window it fills a block at a time, read back a word at a time,
    /// where stepping pays a search per document.
    fn prefers_unscored_batches(&self) -> bool {
        false
    }
    /// The segment's `maxDoc`, for a scorer whose
    /// [`Self::prefers_unscored_batches`] depends on its density. Only the
    /// top-level scorer of a segment is told.
    fn set_segment_max_doc(&mut self, _max_doc: i32) {}
    /// The live matches from the current document to `up_to`, counted
    /// without listing them, the scorer left on the first match at or past
    /// `up_to`: what a counting collector would count stepping, where the
    /// scorer has a cheaper way (`BooleanScorer`'s window bits, popcounted).
    /// `None`, nothing moved, otherwise.
    fn count_until(
        &mut self,
        _up_to: i32,
        _live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
    ) -> Result<Option<u64>> {
        Ok(None)
    }
    /// Whether every score [`Self::next_docs_and_scores`] produces is a
    /// constant, read from nothing (so it cannot fail): a caller that
    /// does not read the scores may take its batches anyway.
    fn constant_scores(&self) -> bool {
        false
    }
    /// Whether [`Self::matches_batch`] answers: a two-phase scorer whose
    /// approximation is every document of the segment (so moving it to any
    /// later document lands on that document), confirming a batch of
    /// documents in one call.
    fn batch_matches(&self) -> bool {
        false
    }
    /// For each of `docs` (ascending, each past the current document):
    /// `advance(doc)` -- which lands on `doc` -- then `matches()`, into
    /// `keep` (as long as `docs`). Leaves the scorer on the last of `docs`.
    /// Only valid when [`Self::batch_matches`].
    ///
    /// # Errors
    /// Whatever confirming a document reports.
    fn matches_batch(&mut self, docs: &[i32], keep: &mut [bool]) -> Result<()> {
        for (&doc, k) in docs.iter().zip(keep.iter_mut()) {
            *k = self.advance(doc)? == doc && self.matches()?;
        }
        Ok(())
    }
}

/// [`Scorer::next_docs_and_scores`]'s default: one document at a time,
/// confirming each next one (so the scorer is left on a match, or past the
/// last).
pub(crate) fn docs_and_scores_one_by_one<S: Scorer + ?Sized>(
    s: &mut S,
    up_to: i32,
    live_docs: Option<&FixedBitSet>,
    out: &mut crate::bulk_scorer::DocScores,
) -> Result<()> {
    let is_live = |doc| live_docs.is_none_or(|l| l.get_doc(doc));
    docs_and_scores_where(s, up_to, is_live, out)
}

/// [`docs_and_scores_one_by_one`] over the documents `accept` takes.
pub(crate) fn docs_and_scores_where<S: Scorer + ?Sized>(
    s: &mut S,
    up_to: i32,
    accept: impl Fn(i32) -> bool,
    out: &mut crate::bulk_scorer::DocScores,
) -> Result<()> {
    out.docs.clear();
    out.scores.clear();
    let mut doc = s.doc_id();
    while doc < up_to && out.docs.len() < NEXT_DOCS_BATCH {
        if accept(doc) {
            out.docs.push(doc);
            out.scores.push(s.score()?);
        }
        doc = s.next_doc()?;
        if s.two_phase() {
            while doc != NO_MORE_DOCS && !s.matches()? {
                doc = s.next_doc()?;
            }
        }
    }
    Ok(())
}

/// [`Scorer::next_docs_unscored`]'s default: the matches of the exact
/// iterator, no score read.
pub(crate) fn docs_one_by_one<S: Scorer + ?Sized>(
    s: &mut S,
    up_to: i32,
    live_docs: Option<&FixedBitSet>,
    out: &mut crate::bulk_scorer::DocScores,
) -> Result<()> {
    out.docs.clear();
    out.scores.clear();
    let mut doc = s.doc_id();
    while doc < up_to && out.docs.len() < NEXT_DOCS_BATCH {
        if live_docs.is_none_or(|l| l.get_doc(doc)) {
            out.docs.push(doc);
            out.scores.push(0.0);
        }
        doc = s.next_doc()?;
        if s.two_phase() {
            while doc != NO_MORE_DOCS && !s.matches()? {
                doc = s.next_doc()?;
            }
        }
    }
    Ok(())
}

/// The batch [`Scorer::next_docs_and_scores`] fills.
pub(crate) const NEXT_DOCS_BATCH: usize = 64;

/// Whether the batched scoring paths ([`Scorer::prefers_batches`], the
/// function-score batches, `Bulk::TwoPhaseTerm`) are taken: always, except
/// in a test that turns them off to compare them with the
/// document-at-a-time paths they stand in for.
#[inline]
pub(crate) fn batches_on() -> bool {
    #[cfg(test)]
    {
        !tests::BATCHES_OFF.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        true
    }
}

pub(crate) type BoxScorer<'a> = Box<dyn Scorer + 'a>;

/// A scorer whose documents end before `end`: at or past it, it reports
/// [`NO_MORE_DOCS`]. A sorted search's last segment under `terminate_after`
/// iterates only up to the cut this way, instead of past it with every later
/// document masked out.
pub(crate) struct Below<'a> {
    inner: BoxScorer<'a>,
    end: i32,
    done: bool,
}

impl<'a> Below<'a> {
    pub(crate) fn new(inner: BoxScorer<'a>, end: i32) -> Self {
        Self {
            inner,
            end,
            done: false,
        }
    }

    fn clip(&mut self, doc: i32) -> i32 {
        if doc >= self.end {
            self.done = true;
            NO_MORE_DOCS
        } else {
            doc
        }
    }
}

impl Scorer for Below<'_> {
    fn doc_id(&self) -> i32 {
        if self.done {
            NO_MORE_DOCS
        } else {
            self.inner.doc_id()
        }
    }
    fn next_doc(&mut self) -> Result<i32> {
        if self.done {
            return Ok(NO_MORE_DOCS);
        }
        let d = self.inner.next_doc()?;
        Ok(self.clip(d))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.done || target >= self.end {
            self.done = true;
            return Ok(NO_MORE_DOCS);
        }
        let d = self.inner.advance(target)?;
        Ok(self.clip(d))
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
        self.inner.score()
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.inner.advance_shallow(target)
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        self.inner.max_score(up_to)
    }
    fn max_score_unbounded(&self) -> bool {
        self.inner.max_score_unbounded()
    }
    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        self.inner.set_min_competitive_score(min)
    }
    fn doc_id_run_end(&self) -> i32 {
        self.inner.doc_id_run_end().min(self.end)
    }
    fn two_phase_run_end(&self) -> i32 {
        self.inner.two_phase_run_end().min(self.end)
    }
    fn contains(&self, doc: i32) -> Option<bool> {
        self.inner.contains(doc).map(|m| m && doc < self.end)
    }
}

/// A scorer that ends once its searcher's timeout says so, asked at the
/// start of windows of documents that grow as `TimeLimitingBulkScorer`'s do.
/// Its documents come one at a time: no run or membership shortcut passes a
/// window without the question.
pub(crate) struct TimeLimited<'a> {
    inner: BoxScorer<'a>,
    limit: crate::reader::exitable::TimeLimit<'a>,
    window_end: i32,
    interval: i32,
    done: bool,
}

impl<'a> TimeLimited<'a> {
    pub(crate) fn new(inner: BoxScorer<'a>, limit: crate::reader::exitable::TimeLimit<'a>) -> Self {
        Self {
            inner,
            limit,
            window_end: 0,
            interval: bulk::TIME_LIMIT_INTERVAL,
            done: false,
        }
    }

    /// Whether the documents from `target` on may be visited.
    fn open(&mut self, target: i32) -> bool {
        if !self.done && target >= self.window_end {
            self.done = self.limit.expired();
            self.window_end = target.saturating_add(self.interval);
            self.interval = self.interval.saturating_add(self.interval >> 1);
        }
        !self.done
    }
}

impl Scorer for TimeLimited<'_> {
    fn doc_id(&self) -> i32 {
        if self.done {
            NO_MORE_DOCS
        } else {
            self.inner.doc_id()
        }
    }
    fn next_doc(&mut self) -> Result<i32> {
        if self.open(self.inner.doc_id().saturating_add(1)) {
            self.inner.next_doc()
        } else {
            Ok(NO_MORE_DOCS)
        }
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.open(target) {
            self.inner.advance(target)
        } else {
            Ok(NO_MORE_DOCS)
        }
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
        self.inner.score()
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.inner.advance_shallow(target)
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        self.inner.max_score(up_to)
    }
    fn max_score_unbounded(&self) -> bool {
        self.inner.max_score_unbounded()
    }
    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        self.inner.set_min_competitive_score(min)
    }
}

/// `TwoPhaseIterator.asDocIdSetIterator(...).advance(target)`.
pub(crate) fn exact_advance(s: &mut dyn Scorer, target: i32) -> Result<i32> {
    let doc = s.advance(target)?;
    confirm(s, doc)
}

/// `TwoPhaseIterator.asDocIdSetIterator(...).nextDoc()`.
pub(crate) fn exact_next(s: &mut dyn Scorer) -> Result<i32> {
    let doc = s.next_doc()?;
    confirm(s, doc)
}

fn confirm(s: &mut dyn Scorer, mut doc: i32) -> Result<i32> {
    if s.two_phase() {
        while doc != NO_MORE_DOCS && !s.matches()? {
            doc = s.next_doc()?;
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod sparse_tests;
#[cfg(test)]
pub(crate) mod tests;
