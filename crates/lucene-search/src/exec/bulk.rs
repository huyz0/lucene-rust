//! Bulk scorers and their selection: `Weight.bulkScorer` for the top-level
//! query, and `BooleanScorerSupplier.booleanScorer()`'s choice between
//! `BatchScoreBulkScorer` (one term), `BlockMaxConjunctionBulkScorer` (a
//! conjunction), `MaxScoreBulkScorer` (a disjunction, optionally filtered),
//! `ReqExclBulkScorer` around any of them for `MUST_NOT` clauses, and
//! `DefaultBulkScorer` over the scorer tree for every other shape.
//!
//! The term-shaped bulk scorers are the batch ports in `bulk_scorer`; they
//! take their clauses as [`TermLeg`]s, which a term, a boosted term and a
//! constant-scored term all become (`build::term_leg`). `MaxScoreBulkScorer`
//! and `BlockMaxConjunctionBulkScorer` also run over clauses that are not
//! all terms, as in Lucene ([`ScorerLeg`], `Bulk::ScorerConjunction`). Any
//! other shape runs on the scorer tree, as Lucene does for the shapes it has
//! no bulk scorer for -- except two where Lucene's tree never skips a
//! document and ours need not either: a dismax of terms (`DisMaxBulk`) and
//! `MUST` + `SHOULD` with a minimum (the same two scorers, as a block-max
//! conjunction).

use lucene_util::fixed_bit_set::FixedBitSet;

use super::build::{
    boost_chain, build_clauses, child, compose, term_leg, term_sum, Child, LeafContext, TermForm,
    TermSum,
};
use super::conjunction::ConjunctionScorer;
use super::conjunction::LegConjunctionScorer;
use super::conjunction::TermBitsConjunction;
use super::disjunction::{Combine, DisjunctionScorer};
use super::leaf::{TermScorer, ZeroScorer};
use super::req::{ReqExclScorer, ReqOptSumScorer};
use super::{BoxScorer, Mode, NO_MORE_DOCS};
use crate::bulk_scorer::{
    min_competitive_score, score_term_window, BulkLeg, ConjunctionBulk, DisMaxBulk, DocScores,
    MaxScore, MaxScoreLeg, ReqOptBulk, TermLeg,
};
use crate::collector::ScoringCollector;
use crate::query::{BooleanQuery, Clause};
use crate::Result;

/// A bulk scorer for one segment.
pub(crate) enum Bulk<'a> {
    /// `DefaultBulkScorer` over a scorer tree, with the threshold last handed
    /// to it.
    Scorer(BoxScorer<'a>, f32),
    /// `BatchScoreBulkScorer`, with its batch buffer.
    Term(Box<TermLeg<'a>>, DocScores),
    /// `BlockMaxConjunctionBulkScorer`; the legs cheapest first.
    Conjunction(Vec<TermLeg<'a>>, ConjunctionBulk),
    /// One scoring term and non-scoring clauses (none two-phase), a batch
    /// of the term's postings at a time. See
    /// [`crate::bulk_scorer::score_filtered_term_window`].
    FilteredTerm(Box<TermLeg<'a>>, BoxScorer<'a>, DocScores),
    /// A top-scoring term intersected with a filter's bit set. Keep the
    /// scorer tree's per-hit publication and iterator order.
    BitFilteredTerm(
        Box<TermLeg<'a>>,
        std::sync::Arc<super::cache::CachedSet>,
        i64,
    ),
    /// One scoring term and a two-phase filter over every document that
    /// confirms runs of documents at once. See
    /// [`crate::bulk_scorer::score_term_two_phase_window`].
    TwoPhaseTerm(
        Box<TermLeg<'a>>,
        BoxScorer<'a>,
        Box<crate::bulk_scorer::TwoPhaseRun>,
    ),
    /// One scoring clause that has its own bulk scorer (a nested boolean or
    /// dismax) and a dense filter answering membership: the clause's bulk
    /// scorer, its hits kept only where the filter matches. See
    /// [`FilterCollector`].
    Filtered(Box<Bulk<'a>>, BoxScorer<'a>),
    /// `BlockMaxConjunctionBulkScorer` over clauses that are not all terms
    /// (a nested boolean, a dismax); cheapest first.
    ScorerConjunction(Vec<BoxScorer<'a>>, ConjunctionBulk),
    /// `MaxScoreBulkScorer`, with `filteredOptionalBulkScorer`'s filter.
    Disjunction(Vec<TermLeg<'a>>, Option<BoxScorer<'a>>, MaxScore),
    /// [`Bulk::Disjunction`] whose filter is one term: the same
    /// `MaxScoreBulkScorer`, with the filter's `TermScorer` called directly
    /// rather than through `dyn Scorer`, so its leapfrog `advance` inlines.
    TermFilteredDisjunction(Vec<TermLeg<'a>>, Box<super::leaf::TermScorer<'a>>, MaxScore),
    /// Terms of which at least `minimum_should_match > 1` must match, scored,
    /// a window at a time. See [`crate::bulk_scorer::MsmBulk`].
    MinShouldMatch(Vec<TermLeg<'a>>, Box<crate::bulk_scorer::MsmBulk>),
    /// `MaxScoreBulkScorer` over clauses that are not all terms (a nested
    /// boolean, a dismax), with `filteredOptionalBulkScorer`'s filter.
    ScorerDisjunction(Vec<ScorerLeg<'a>>, Option<BoxScorer<'a>>, MaxScore),
    /// `ReqOptSumScorer`'s shape outside `TOP_SCORES`, a batch at a time:
    /// the required legs (cheapest first), then the optional ones. See
    /// `ReqOptBulk`.
    ReqOpt(Vec<TermLeg<'a>>, Vec<TermLeg<'a>>, Box<ReqOptBulk>),
    /// `ReqOptSumScorer` over one required constant-scoring bit set (a
    /// cached clause) and one optional scoring term, outside `TOP_SCORES`. See
    /// [`crate::bulk_scorer::score_req_bits_opt_term`].
    ReqBitsOpt(
        std::sync::Arc<super::cache::CachedSet>,
        f32,
        Box<TermLeg<'a>>,
    ),
    /// `ReqOptSumScorer` over one required scorer whose maximum score is
    /// unbounded (so no threshold ever skips a document of it, nor makes
    /// the optional clause required) and one optional term: every required
    /// match scored, the term's score added where it matches. See
    /// [`req_scorer_opt_score`].
    ReqScorerOpt(BoxScorer<'a>, Box<TermLeg<'a>>),
    /// `DefaultBulkScorer` over `ReqOptSumScorer(TermScorer, TermScorer)`
    /// under `TOP_SCORES` (`+a ?b`): the scorer tree's own algorithm, every
    /// call monomorphic. The `f32` is the threshold last published.
    ReqOptTerms(Box<ReqOptTerms<'a>>, f32),
    /// The same with a cached constant-scoring bit set for the required
    /// clause (`+(cached) ?b`): `ReqOptSumScorer(ConstantScoreScorer,
    /// TermScorer)`, the set's iterator and the term both monomorphic.
    ReqBitsOptTerm(Box<ReqBitsOptTerm<'a>>, f32),
    /// The same over `ReqOptSumScorer(TermScorer, DisjunctionSumScorer)`
    /// (`+a ?b ?c`, or `+a ?(b c)`).
    ReqOptTermSum(Box<ReqOptTermSum<'a>>, f32),
    /// The same with a lone `FILTER` term for the required clause
    /// (`#a ?b ?c`): `ReqOptSumScorer(FilterScorer(TermScorer),
    /// DisjunctionSumScorer)`.
    FilterOptTermSum(Box<FilterOptTermSum<'a>>, f32),
    /// The same with a `FILTER` clause the query answers as a bit set (a
    /// dense point range, `#range ?b ?c`): `ReqOptSumScorer(FilterScorer(
    /// ConstantScoreScorer), DisjunctionSumScorer)`.
    FilterBitsOptTermSum(Box<FilterBitsOptTermSum<'a>>, f32),
    /// The same over `ReqOptSumScorer(ReqExclScorer(ConjunctionScorer,
    /// TermScorer), TermScorer)` (`+a +b ?c -d`).
    ReqExclOptTerm(Box<ReqExclOptTerm<'a>>, f32),
    /// The same over `ReqOptSumScorer(ReqExclScorer(TermScorer, TermScorer),
    /// TermScorer)` (`+a ?b -c`).
    ReqTermExclOptTerm(Box<ReqTermExclOptTerm<'a>>, f32),
    /// The same over `ReqOptSumScorer(ConjunctionScorer(TermScorer, bits),
    /// TermScorer)` (`+a #bits ?b`), the filter a cached bit set.
    ReqTermBitsOptTerm(Box<ReqTermBitsOptTerm<'a>>, f32),
    /// The same with one prohibited term (`+a #bits ?b -c`).
    ReqTermBitsExclOptTerm(Box<ReqTermBitsExclOptTerm<'a>>, f32),
    /// The same approximation with cached prohibited term membership.
    ReqBitsExclOptTerm(Box<ReqExclOptTerm<'a, super::cache::CachedScorer>>, f32),
    /// `ReqExclBulkScorer`.
    ReqExcl(Box<Bulk<'a>>, BoxScorer<'a>, FixedBitSet),
    /// A dismax of terms, a window at a time. See `DisMaxBulk`.
    DisMax(Vec<TermLeg<'a>>, Box<DisMaxBulk>),
    /// A disjunction whose scores nobody reads: its terms' documents and its
    /// other clauses' matches OR-ed into a window's bits, as `BooleanScorer`
    /// fills its `matching` bits when neither scores nor `minShouldMatch`
    /// need buckets. See [`union_score`].
    Union(Vec<TermLeg<'a>>, Vec<BoxScorer<'a>>),
    /// `DenseConjunctionBulkScorer`: a conjunction of terms whose scores
    /// nobody reads, dense enough that each window is the AND of its legs'
    /// bits. See [`dense_conjunction_score`].
    DenseConjunction(Vec<TermLeg<'a>>),
    /// A scored `CombinedFieldQuery` of one or two members, a window at a
    /// time. See [`super::extended::CombinedWindow`].
    Combined(Box<super::extended::CombinedWindow<'a>>),
    /// `ToParentBlockJoinQuery`'s `BlockJoinBulkScorer`: the child's bulk
    /// scorer, its hits folded into their parents.
    BlockJoin(Box<super::join::BlockJoinBulk<'a>>),
    /// `DisjunctionMaxBulkScorer`: a zero-tie dismax under `TOP_SCORES` over
    /// its disjuncts' own bulk scorers. See [`DisMaxOf`].
    DisMaxOf(Box<DisMaxOf<'a>>),
}

/// [`Bulk::ReqOptTerms`]' scorer.
pub(crate) type ReqOptTerms<'a> = ReqOptSumScorer<TermScorer<'a>, TermScorer<'a>>;

/// [`Bulk::ReqBitsOptTerm`]' scorer.
pub(crate) type ReqBitsOptTerm<'a> = ReqOptSumScorer<super::cache::CachedScorer, TermScorer<'a>>;

/// [`Bulk::ReqOptTermSum`]' scorer.
pub(crate) type ReqOptTermSum<'a> = ReqOptSumScorer<TermScorer<'a>, TermSum<'a>>;

/// [`Bulk::FilterOptTermSum`]' scorer.
pub(crate) type FilterOptTermSum<'a> = ReqOptSumScorer<ZeroScorer<TermScorer<'a>>, TermSum<'a>>;
/// [`Bulk::FilterBitsOptTermSum`]' scorer.
pub(crate) type FilterBitsOptTermSum<'a> =
    ReqOptSumScorer<ZeroScorer<super::cache::CachedScorer>, TermSum<'a>>;

/// [`Bulk::ReqTermExclOptTerm`]' scorer.
pub(crate) type ReqTermExclOptTerm<'a> =
    ReqOptSumScorer<ReqExclScorer<TermScorer<'a>, TermScorer<'a>>, TermScorer<'a>>;

/// [`Bulk::ReqTermBitsOptTerm`]' scorer.
pub(crate) type ReqTermBitsOptTerm<'a> = ReqOptSumScorer<TermBitsConjunction<'a>, TermScorer<'a>>;

/// [`Bulk::ReqTermBitsExclOptTerm`]' scorer.
pub(crate) type ReqTermBitsExclOptTerm<'a> =
    ReqOptSumScorer<ReqExclScorer<TermBitsConjunction<'a>, TermScorer<'a>>, TermScorer<'a>>;

/// [`Bulk::ReqExclOptTerm`]' scorer.
pub(crate) type ReqExclOptTerm<'a, E = TermScorer<'a>> =
    ReqOptSumScorer<ReqExclScorer<LegConjunctionScorer<'a>, E>, TermScorer<'a>>;

impl<'a> Bulk<'a> {
    pub(crate) fn scorer(s: BoxScorer<'a>) -> Self {
        Bulk::Scorer(s, 0.0)
    }

    /// `BulkScorer.cost()`: each variant's Java bulk scorer's, the sum of
    /// a disjunction's clauses, the cheapest of a conjunction's, the
    /// required clause's of a `ReqOptSumScorer` or `ReqExclBulkScorer`.
    pub(crate) fn cost(&self) -> i64 {
        fn sum(costs: impl Iterator<Item = i64>) -> i64 {
            costs.fold(0i64, i64::saturating_add)
        }
        fn min(costs: impl Iterator<Item = i64>) -> i64 {
            costs.min().unwrap_or(0)
        }
        match self {
            Bulk::Scorer(s, _) => s.cost(),
            Bulk::Term(leg, _) => leg.cost,
            Bulk::BitFilteredTerm(leg, _, cost) => leg.cost.min(*cost),
            // `ConjunctionBulkScorer.cost()`: its lead's, the filters included.
            Bulk::Conjunction(legs, state) => {
                min(legs.iter().map(|l| l.cost)).min(state.filters_cost())
            }
            Bulk::ReqOpt(legs, _, _) | Bulk::DenseConjunction(legs) => {
                min(legs.iter().map(|l| l.cost))
            }
            Bulk::FilteredTerm(leg, filter, _) | Bulk::TwoPhaseTerm(leg, filter, _) => {
                leg.cost.min(filter.cost())
            }
            Bulk::Filtered(bulk, filter) => bulk.cost().min(filter.cost()),
            Bulk::ScorerConjunction(scorers, _) => min(scorers.iter().map(|s| s.cost())),
            Bulk::Disjunction(legs, _, _)
            | Bulk::TermFilteredDisjunction(legs, _, _)
            | Bulk::DisMax(legs, _) => sum(legs.iter().map(|l| l.cost)),
            Bulk::Union(legs, others) => sum(legs
                .iter()
                .map(|l| l.cost)
                .chain(others.iter().map(|s| s.cost()))),
            Bulk::MinShouldMatch(legs, msm) => crate::bulk_scorer::cost_with_min_should_match(
                legs.iter().map(|l| l.cost),
                msm.msm(),
            ),
            Bulk::ScorerDisjunction(legs, _, _) => sum(legs.iter().map(|l| l.cost)),
            Bulk::ReqBitsOpt(set, _, _) => set.cardinality(),
            Bulk::ReqScorerOpt(req, _) => req.cost(),
            Bulk::ReqOptTerms(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqBitsOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqOptTermSum(s, _) => super::Scorer::cost(&**s),
            Bulk::FilterOptTermSum(s, _) => super::Scorer::cost(&**s),
            Bulk::FilterBitsOptTermSum(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqBitsExclOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqExclOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqTermExclOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqTermBitsOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqTermBitsExclOptTerm(s, _) => super::Scorer::cost(&**s),
            Bulk::ReqExcl(req, ..) => req.cost(),
            Bulk::Combined(window) => window.cost(),
            Bulk::BlockJoin(join) => join.cost(),
            Bulk::DisMaxOf(d) => sum(d.subs.iter().map(|(b, _)| b.cost())),
        }
    }

    /// Which bulk scorer this is, for tests that pin the dispatch.
    #[cfg(test)]
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Bulk::Scorer(..) => "scorer",
            Bulk::Term(..) => "term",
            Bulk::Conjunction(..) => "conjunction",
            Bulk::FilteredTerm(..) => "filtered_term",
            Bulk::BitFilteredTerm(..) => "bit_filtered_term",
            Bulk::TwoPhaseTerm(..) => "two_phase_term",
            Bulk::Filtered(..) => "filtered",
            Bulk::ScorerConjunction(..) => "scorer_conjunction",
            Bulk::Disjunction(_, None, _) => "disjunction",
            Bulk::MinShouldMatch(..) => "min_should_match",
            Bulk::Disjunction(_, Some(_), _) | Bulk::TermFilteredDisjunction(..) => {
                "filtered_disjunction"
            }
            Bulk::ScorerDisjunction(..) => "scorer_disjunction",
            Bulk::ReqOpt(..) => "req_opt",
            Bulk::ReqBitsOpt(..) => "req_bits_opt",
            Bulk::ReqScorerOpt(..) => "req_scorer_opt",
            Bulk::ReqOptTerms(..) => "req_opt_terms",
            Bulk::ReqBitsOptTerm(..) => "req_bits_opt_term",
            Bulk::ReqOptTermSum(..) => "req_opt_term_sum",
            Bulk::FilterOptTermSum(..) => "filter_opt_term_sum",
            Bulk::FilterBitsOptTermSum(..) => "filter_bits_opt_term_sum",
            Bulk::ReqBitsExclOptTerm(..) => "req_bits_excl_opt_term",
            Bulk::ReqExclOptTerm(..) => "req_excl_opt_term",
            Bulk::ReqTermExclOptTerm(..) => "req_term_excl_opt_term",
            Bulk::ReqTermBitsOptTerm(..) => "req_term_bits_opt_term",
            Bulk::ReqTermBitsExclOptTerm(..) => "req_term_bits_excl_opt_term",
            Bulk::ReqExcl(..) => "req_excl",
            Bulk::DisMax(..) => "dismax",
            Bulk::Union(..) => "union",
            Bulk::DenseConjunction(..) => "dense_conjunction",
            Bulk::Combined(..) => "combined",
            Bulk::BlockJoin(..) => "block_join",
            Bulk::DisMaxOf(..) => "dismax_of",
        }
    }

    /// `BulkScorer.score(collector, acceptDocs, min, max)`: collects the
    /// matches in `[min, max)` and returns the next document to score, at or
    /// past `max` ([`NO_MORE_DOCS`] when there is none).
    pub(crate) fn score<C: ScoringCollector + ?Sized>(
        &mut self,
        mode: Mode,
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        match self {
            Bulk::Scorer(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::BitFilteredTerm(leg, set, cost) => {
                let super::cache::CachedSet::Bits { bits, .. } = &**set else {
                    unreachable!("checked by constant_bits")
                };
                bit_filtered_term(leg, bits, *cost, live_docs, collector, min, max)
            }
            Bulk::Term(leg, buf) => score_term_window(leg, buf, live_docs, collector, min, max),
            Bulk::Conjunction(legs, state) => state.score(legs, live_docs, collector, min, max),
            Bulk::FilteredTerm(leg, filter, buf) => crate::bulk_scorer::score_filtered_term_window(
                leg,
                &mut **filter,
                buf,
                live_docs,
                collector,
                min,
                max,
            ),
            Bulk::TwoPhaseTerm(leg, filter, run) => {
                crate::bulk_scorer::score_term_two_phase_window(
                    leg,
                    &mut **filter,
                    run,
                    |doc| live_docs.is_none_or(|live| live.get_doc(doc)),
                    collector,
                    min,
                    max,
                )
            }
            Bulk::ScorerConjunction(scorers, state) => {
                state.score_unfiltered(scorers, live_docs, collector, min, max)
            }
            Bulk::Disjunction(legs, filter, state) => {
                let filter = filter.as_deref_mut().map(|f| f as &mut dyn super::Scorer);
                state.score(legs, filter, live_docs, collector, min, max)
            }
            Bulk::TermFilteredDisjunction(legs, filter, state) => {
                state.score(legs, Some(&mut **filter), live_docs, collector, min, max)
            }
            Bulk::ScorerDisjunction(legs, filter, state) => {
                let filter = filter.as_deref_mut().map(|f| f as &mut dyn super::Scorer);
                state.score(legs, filter, live_docs, collector, min, max)
            }
            Bulk::ReqOpt(req, opt, state) => state.score(req, opt, live_docs, collector, min, max),
            Bulk::ReqBitsOpt(set, c, leg) => crate::bulk_scorer::score_req_bits_opt_term(
                set, *c, leg, live_docs, collector, min, max,
            ),
            Bulk::ReqScorerOpt(req, leg) => {
                req_scorer_opt_score(&mut **req, leg, live_docs, collector, min, max)
            }
            Bulk::ReqBitsExclOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqExclOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqTermExclOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqTermBitsOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqTermBitsExclOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::FilterOptTermSum(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::FilterBitsOptTermSum(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqOptTermSum(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqOptTerms(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::ReqBitsOptTerm(s, published) => {
                default_score(&mut **s, published, mode, live_docs, collector, min, max)
            }
            Bulk::DisMax(legs, state) => state.score(legs, live_docs, collector, min, max),
            Bulk::Union(legs, others) => union_score(legs, others, live_docs, collector, min, max),
            Bulk::DenseConjunction(legs) => {
                dense_conjunction_score(legs, live_docs, collector, min, max)
            }
            Bulk::Combined(c) => c.score(live_docs, collector, min, max),
            Bulk::BlockJoin(j) => j.score(live_docs, collector, min, max),
            Bulk::DisMaxOf(d) => d.score(mode, live_docs, collector, min, max),
            Bulk::MinShouldMatch(legs, state) => state.score(legs, live_docs, collector, min, max),
            Bulk::Filtered(inner, filter) => {
                let mut fc = FilterCollector {
                    inner: collector,
                    filter: &**filter,
                };
                // As a trait object: a filtered scorer inside another would
                // otherwise instantiate this function for ever-deeper types.
                let fc: &mut dyn ScoringCollector = &mut fc;
                inner.score(mode, live_docs, fc, min, max)
            }
            Bulk::ReqExcl(req, excl, window) => req_excl_score(
                req,
                &mut **excl,
                window,
                mode,
                live_docs,
                collector,
                min,
                max,
            ),
        }
    }
}

/// [`Bulk::Filtered`]'s collector: the hits of the scoring clause's bulk
/// scorer, forwarded only where `filter` matches -- the documents
/// `ConjunctionScorer(clause, filter)` would collect, with their scores.
/// The threshold is the real collector's, so the clause prunes by it: a
/// document it skips could not have entered the results through the filter
/// either. Until a threshold exists every match of the clause is offered and
/// the filtered ones counted, so an exact total is the conjunction's; past
/// it (a lower bound) fewer non-competitive documents are counted. The batch
/// shortcuts, which assume every offered document is a hit, are declined.
struct FilterCollector<'c, 'f, 'a, C: ?Sized> {
    inner: &'c mut C,
    /// Answers `contains` for every document (checked when planned).
    filter: &'f (dyn super::Scorer + 'a),
}

impl<C: ScoringCollector + ?Sized> ScoringCollector for FilterCollector<'_, '_, '_, C> {
    fn collect(&mut self, doc_id: i32, score: f32) {
        if self.filter.contains(doc_id) == Some(true) {
            self.inner.collect(doc_id, score);
        }
    }
    fn min_competitive_score(&self) -> Option<f32> {
        self.inner.min_competitive_score()
    }
    fn score_mode(&self) -> crate::collector::ScoreMode {
        self.inner.score_mode()
    }
    fn pruning_threshold(&self) -> Option<f32> {
        self.inner.pruning_threshold()
    }
}

/// Whether `child` is a one-phase scorer (not a term leg) that
/// `ReqOptSumScorer` would never skip in: outside `TOP_SCORES` it skips
/// nothing; in `TOP_SCORES` only when the scorer's maximum is unbounded for
/// every block ([`super::Scorer::max_score_unbounded`]): `reqMaxScore` and
/// every block's maximum are then infinite, so no threshold skips a block
/// (`advanceImpacts`) or makes the optional clause required
/// (`setMinCompetitiveScore`), and nothing reaches the required scorer's own
/// `setMinCompetitiveScore`, which `ReqOptSumScorer` never calls.
fn unbounded_one_phase(child: &Child<'_>, mode: Mode) -> bool {
    match child {
        Child::Scorer(s) => !s.two_phase() && (mode != Mode::TopScores || s.max_score_unbounded()),
        _ => false,
    }
}

/// [`Bulk::ReqScorerOpt`]: `DefaultBulkScorer` over `ReqOptSumScorer` when
/// its required scorer's maximum is unbounded -- every required match in
/// `[min, max)`, live ones collected with the required score plus, as a
/// `float` addition, the optional term's where it is on the same document.
/// Returns the next document to score.
fn req_scorer_opt_score<C: ScoringCollector + ?Sized>(
    req: &mut dyn super::Scorer,
    leg: &mut TermLeg<'_>,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    #[cfg(test)]
    test_only_req_scorer_opt::record();
    let mut doc = req.doc_id();
    if doc < min {
        doc = req.advance(min)?;
    }
    while doc < max {
        if live_docs.is_none_or(|l| l.get_doc(doc)) {
            let mut score = req.score()?;
            if leg.doc_id() < doc {
                leg.advance(doc)?;
            }
            if leg.doc_id() == doc {
                score += leg.score()?;
            }
            collector.collect(doc, score);
        }
        doc = req.next_doc()?;
    }
    Ok(doc)
}

/// `DenseConjunctionBulkScorer.WINDOW_SIZE`: the documents
/// [`dense_conjunction_score`] intersects at once.
const DENSE_WINDOW: i32 = 4096;

/// Marks `leg`'s documents in `[base, end)` in `words` (bit `i` is document
/// `base + i`, `end - base <= DENSE_WINDOW`), a decoded block at a time, and
/// leaves the leg on its first document at or past `end`.
fn fill_window(
    leg: &mut TermLeg<'_>,
    base: i32,
    end: i32,
    words: &mut [u64; (DENSE_WINDOW / 64) as usize],
    batch: &mut DocScores,
) -> Result<()> {
    if leg.doc_id() < base {
        leg.advance(base)?;
    }
    while leg.doc_id() < end {
        leg.next_docs_and_scores(end, None, batch)?;
        if batch.docs.is_empty() {
            break;
        }
        for &doc in &batch.docs {
            // ARITH: base <= doc < end <= base + DENSE_WINDOW.
            let i = ((doc - base) as usize) & (DENSE_WINDOW as usize - 1);
            words[i >> 6] |= 1u64 << (i & 63);
        }
    }
    Ok(())
}

/// [`Bulk::DenseConjunction`]: `DenseConjunctionBulkScorer` over term legs.
/// Each window of [`DENSE_WINDOW`] documents, starting where every leg could
/// match, is the AND of the legs' bits (the lead's first, cheapest first),
/// masked by the live documents; a counting collector takes it by popcount,
/// any other collector its set bits in order with a score of 0. The same
/// documents as the leapfrog, so the same hits and the same count.
fn dense_conjunction_score<C: ScoringCollector + ?Sized>(
    legs: &mut [TermLeg<'_>],
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    const WORDS: usize = (DENSE_WINDOW / 64) as usize;
    let mut words = [0u64; WORDS];
    let mut other = [0u64; WORDS];
    let mut batch = DocScores::default();
    let count_only = collector.add_hits(0);
    loop {
        // The first document every leg may share.
        let mut base = min;
        for leg in legs.iter() {
            base = base.max(leg.doc_id());
        }
        if base >= max {
            return Ok(legs[0].doc_id().max(base));
        }
        let end = base.saturating_add(DENSE_WINDOW).min(max);
        fill_window(&mut legs[0], base, end, &mut words, &mut batch)?;
        for leg in legs[1..].iter_mut() {
            if words.iter().all(|&w| w == 0) {
                break;
            }
            fill_window(leg, base, end, &mut other, &mut batch)?;
            for (w, o) in words.iter_mut().zip(other.iter_mut()) {
                *w &= std::mem::take(o);
            }
        }
        if let Some(live) = live_docs {
            for (w, word) in words.iter_mut().enumerate() {
                if *word != 0 {
                    // ARITH: a set bit is a document below `end`.
                    *word &= live_word(live, base + (w * 64) as i32);
                }
            }
        }
        if count_only {
            let n: u64 = words
                .iter_mut()
                .map(|w| u64::from(std::mem::take(w).count_ones()))
                .sum();
            collector.add_hits(n);
        } else {
            for (w, word) in words.iter_mut().enumerate() {
                let mut bits = std::mem::take(word);
                while bits != 0 {
                    // ARITH: a bit below `end - base`.
                    let doc = base + (w * 64) as i32 + bits.trailing_zeros() as i32;
                    bits &= bits - 1;
                    collector.collect(doc, 0.0);
                }
            }
        }
        // Every leg is now at or past `end`; the next window starts at the
        // first document they may all share.
        if end >= max {
            let mut next = end;
            for leg in legs.iter() {
                next = next.max(leg.doc_id());
            }
            return Ok(next);
        }
    }
}

/// [`Bulk::Union`]: the documents of any leg or other clause in
/// `[min, max)`, live ones collected in order with a score of 0 (the mode
/// reads none). A window of 4096 documents at a time, as `BooleanScorer`'s:
/// every leg marks its documents in the window's bits, a block at a time, and
/// every other clause its matches (a two-phase clause confirms each
/// candidate), which are then read in order -- no per-document merge of the
/// clauses' heads. Returns the next document to score.
fn union_score<C: ScoringCollector + ?Sized>(
    legs: &mut [TermLeg<'_>],
    others: &mut [BoxScorer<'_>],
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    const WINDOW: i32 = 4096;
    let mut words = [0u64; (WINDOW / 64) as usize];
    let mut batch = DocScores::default();
    let count_only = collector.add_hits(0);
    for leg in legs.iter_mut() {
        if leg.doc_id() < min {
            leg.advance(min)?;
        }
    }
    for other in others.iter_mut() {
        if other.doc_id() < min {
            other.advance(min)?;
        }
    }
    loop {
        let base = legs
            .iter()
            .map(TermLeg::doc_id)
            .chain(others.iter().map(|s| s.doc_id()))
            .min()
            .unwrap_or(NO_MORE_DOCS);
        if base >= max {
            return Ok(base);
        }
        // Word-aligned, as `BooleanScorer`'s windows are, so a clause that
        // marks its own matches (`fill_filter_bits`) writes the same words.
        let base = base & !63;
        let end = base.saturating_add(WINDOW).min(max);
        for leg in legs.iter_mut() {
            // A decoded block at a time, as the single-term bulk scorer reads.
            while leg.doc_id() < end {
                leg.next_docs_and_scores(end, None, &mut batch)?;
                if batch.docs.is_empty() {
                    break;
                }
                for &doc in &batch.docs {
                    // ARITH: base <= doc < base + WINDOW.
                    let i = (doc - base) as usize;
                    words[i >> 6] |= 1u64 << (i & 63);
                }
            }
        }
        for other in others.iter_mut() {
            let two_phase = other.two_phase();
            // A nested unscored disjunction (an unscored `combined_fields`
            // is one) marks its members' blocks itself.
            if !two_phase
                && other.doc_id() < end
                && other.fill_filter_bits(base, end, &mut words)?
            {
                continue;
            }
            let mut doc = other.doc_id();
            while doc < end {
                // ARITH: base <= doc < base + WINDOW.
                let i = (doc - base) as usize;
                let bit = 1u64 << (i & 63);
                // A document already in the union needs no confirmation:
                // the terms mark theirs first, so their documents skip the
                // positions of a phrase or span beside them.
                if words[i >> 6] & bit == 0 && (!two_phase || other.matches()?) {
                    words[i >> 6] |= bit;
                }
                doc = other.next_doc()?;
            }
        }
        if count_only {
            // A counting collector: the window's live matches by popcount.
            let mut n = 0u64;
            for (w, word) in words.iter_mut().enumerate() {
                let mut bits = std::mem::take(word);
                if let Some(live) = live_docs.filter(|_| bits != 0) {
                    // ARITH: a set bit is a document below `end`.
                    bits &= live_word(live, base + (w * 64) as i32);
                }
                n += u64::from(bits.count_ones());
            }
            collector.add_hits(n);
            continue;
        }
        for (w, word) in words.iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            while bits != 0 {
                // ARITH: w < WINDOW / 64 and the bit < 64: below `end`.
                let doc = base + (w * 64) as i32 + bits.trailing_zeros() as i32;
                bits &= bits - 1;
                if live_docs.is_none_or(|l| l.get_doc(doc)) {
                    collector.collect(doc, 0.0);
                }
            }
        }
    }
}

/// [`Bulk::DisMaxOf`]: `DisjunctionMaxBulkScorer`. A window of
/// [`DisMaxOf::WINDOW`] documents at a time, every disjunct's bulk scorer
/// collects into the window's bits and keeps each document's best score;
/// the window is then replayed into the real collector in doc-id order.
/// The disjuncts prune against the real collector's threshold, which a
/// zero-tie dismax's score (the best disjunct's) can only beat if one
/// disjunct does.
pub(crate) struct DisMaxOf<'a> {
    /// Each disjunct's bulk scorer and the next document it scores.
    subs: Vec<(Bulk<'a>, i32)>,
    /// One bit past the window, as Java's `WINDOW_SIZE + 1` bit set.
    bits: Box<[u64; DisMaxOf::WORDS]>,
    scores: Box<[f32; DisMaxOf::WINDOW as usize]>,
    /// The segment's `maxDoc` (`NO_MORE_DOCS` when unknown): scoring stops
    /// there whatever the disjuncts report as their next document.
    max_doc: i32,
}

impl<'a> DisMaxOf<'a> {
    /// `BooleanScorer`'s window size.
    const WINDOW: i32 = 4096;
    const WORDS: usize = (Self::WINDOW as usize).div_ceil(64);

    fn new(subs: Vec<(Bulk<'a>, i32)>, max_doc: Option<i32>) -> Self {
        Self {
            max_doc: max_doc.unwrap_or(NO_MORE_DOCS),
            subs,
            bits: Box::new([0; Self::WORDS]),
            scores: Box::new([0.0; Self::WINDOW as usize]),
        }
    }

    fn score<C: ScoringCollector + ?Sized>(
        &mut self,
        mode: Mode,
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        let max = max.min(self.max_doc);
        loop {
            let next = self
                .subs
                .iter()
                .map(|(_, n)| *n)
                .min()
                .unwrap_or(NO_MORE_DOCS);
            if next >= self.max_doc {
                return Ok(NO_MORE_DOCS);
            }
            if next >= max {
                return Ok(next);
            }
            let window_min = next.max(min);
            let window_max = window_min.saturating_add(Self::WINDOW).min(max);
            {
                let mut window = DisMaxWindow {
                    outer: &*collector,
                    base: window_min,
                    bits: &mut self.bits,
                    scores: &mut self.scores,
                };
                for (sub, at) in self.subs.iter_mut() {
                    if *at < window_max {
                        // As a trait object, as `Bulk::Filtered` passes its own.
                        let w: &mut dyn ScoringCollector = &mut window;
                        *at = sub.score(mode, live_docs, w, window_min, window_max)?;
                    }
                }
            }
            for (w, word) in self.bits.iter_mut().enumerate() {
                let mut bits = std::mem::take(word);
                while bits != 0 {
                    // ARITH: w < WORDS and the bit < 64: inside the window.
                    let i = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let score = std::mem::take(&mut self.scores[i]);
                    collector.collect(window_min + i as i32, score);
                }
            }
        }
    }
}

/// [`DisMaxOf`]'s window collector: marks each document and keeps its best
/// score; thresholds and score mode are the real collector's.
struct DisMaxWindow<'w, C: ?Sized> {
    outer: &'w C,
    base: i32,
    bits: &'w mut [u64; DisMaxOf::WORDS],
    scores: &'w mut [f32; DisMaxOf::WINDOW as usize],
}

impl<C: ScoringCollector + ?Sized> ScoringCollector for DisMaxWindow<'_, C> {
    fn collect(&mut self, doc_id: i32, score: f32) {
        // ARITH: the disjuncts collect inside [base, base + WINDOW).
        let i = (doc_id - self.base) as usize;
        self.bits[i >> 6] |= 1u64 << (i & 63);
        let s = &mut self.scores[i];
        *s = s.max(score);
    }
    fn min_competitive_score(&self) -> Option<f32> {
        self.outer.min_competitive_score()
    }
    fn score_mode(&self) -> crate::collector::ScoreMode {
        self.outer.score_mode()
    }
    fn pruning_threshold(&self) -> Option<f32> {
        self.outer.pruning_threshold()
    }
}

/// The 64 bits of `live` from document `from` on (bit `i` is document
/// `from + i`); bits past its end are clear.
fn live_word(live: &FixedBitSet, from: i32) -> u64 {
    let words = live.words();
    let from = from as usize;
    let (at, shift) = (from >> 6, from & 63);
    let lo = words.get(at).copied().unwrap_or(0) >> shift;
    if shift == 0 {
        return lo;
    }
    // ARITH: 0 < shift < 64.
    let hi = words.get(at + 1).copied().unwrap_or(0) << (64 - shift);
    lo | hi
}

/// `DefaultBulkScorer.score`, with `TopScoreDocCollector`'s leaf collector's
/// half of the pruning handshake: `setScorer` and every competitive hit pass
/// a newly published threshold down as `setMinCompetitiveScore`.
fn default_score<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    let prune = mode == Mode::TopScores;
    let needs_scores = mode.needs_scores();
    let two_phase = scorer.two_phase();
    if prune {
        publish(scorer, published, collector)?;
    }
    let mut doc = scorer.doc_id();
    if doc < min {
        doc = if doc == min - 1 {
            scorer.next_doc()?
        } else {
            scorer.advance(min)?
        };
    }
    if !two_phase && doc < max {
        if let Some((set, score)) = scorer.constant_bits() {
            if let super::cache::CachedSet::Bits { bits, .. } = &*set {
                let score = if needs_scores { score } else { 0.0 };
                return constant_bits_score(
                    scorer, published, prune, bits, score, live_docs, collector, doc, max,
                );
            }
        }
    }
    // A scorer whose first run is short (any but a dense iterator) never
    // reaches the range path: it stays on the loop below.
    if !two_phase
        && !prune
        && live_docs.is_none()
        && doc < max
        && scorer.doc_id_run_end().min(max).saturating_sub(doc) >= DENSE_RUN_MIN
    {
        if let Some(score) = scorer.constant_score() {
            let score = if needs_scores { score } else { 0.0 };
            return constant_runs_score(scorer, collector, score, doc, max);
        }
    }
    // The same dense run under a collector that prunes (a `match_all` page):
    // the queue fills from the run's first documents, and every later one
    // ties on score and loses on doc id, so the run up to the `totalHits`
    // threshold is counted rather than collected one by one.
    if !two_phase
        && prune
        && needs_scores
        && doc < max
        && scorer.doc_id_run_end().min(max).saturating_sub(doc) >= TOP_RUN_MIN
        && super::batches_on()
    {
        if let Some(score) = scorer.constant_score() {
            return constant_runs_top(scorer, published, live_docs, collector, score, doc, max);
        }
    }
    if needs_scores && doc < max && scorer.prefers_batches() && super::batches_on() {
        return batch_score(scorer, published, prune, live_docs, collector, doc, max);
    }
    if two_phase && doc < max && scorer.batch_matches() && super::batches_on() {
        let constant = if needs_scores {
            scorer.constant_score()
        } else {
            Some(0.0)
        };
        if let Some(score) = constant {
            return confirm_score(
                scorer, published, prune, live_docs, collector, score, doc, max,
            );
        }
    }
    // Only counted: the scorer's own count, where it has one.
    if !needs_scores && !prune && !two_phase && doc < max {
        if let Some(next) = count_until(scorer, live_docs, collector, max)? {
            return Ok(next);
        }
    }
    // Matches only: the scorer's own batches, where it reads them cheaper.
    if !needs_scores && !prune && !two_phase && doc < max && scorer.prefers_unscored_batches() {
        let mut batch = DocScores::default();
        loop {
            scorer.next_docs_unscored(max, live_docs, &mut batch)?;
            if batch.docs.is_empty() {
                return Ok(scorer.doc_id());
            }
            for &d in &batch.docs {
                collector.collect(d, 0.0);
            }
        }
    }
    while doc < max {
        if live_docs.is_none_or(|l| l.get_doc(doc)) && (!two_phase || scorer.matches()?) {
            let score = if needs_scores { scorer.score()? } else { 0.0 };
            collector.collect(doc, score);
            if prune {
                publish(scorer, published, collector)?;
            }
        }
        doc = scorer.next_doc()?;
    }
    Ok(doc)
}

/// Documents confirmed per [`super::Scorer::matches_batch`] call by
/// [`confirm_score`].
const CONFIRM_BATCH: i32 = 256;

/// [`default_score`] over a constant-scored two-phase scorer whose
/// approximation is every document ([`super::Scorer::batch_matches`]): the
/// live documents of each window of [`CONFIRM_BATCH`] confirmed in one call,
/// then collected in order with `score` -- the documents the
/// document-at-a-time loop collects. `doc` is the scorer's current document,
/// below `max`; with `prune`, the scorer's threshold is published after each
/// hit. Returns the next document to score.
#[allow(clippy::too_many_arguments)]
fn confirm_score<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    prune: bool,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    score: f32,
    doc: i32,
    max: i32,
) -> Result<i32> {
    let live = |d: i32| live_docs.is_none_or(|l| l.get_doc(d));
    // A batch's documents are past the scorer's, so the current one goes alone.
    if live(doc) && scorer.matches()? {
        collector.collect(doc, score);
        if prune {
            publish(scorer, published, collector)?;
            if !scorer.batch_matches() {
                return Ok(NO_MORE_DOCS);
            }
        }
    }
    // The approximation is every document of the segment, which its cost counts.
    let end = max.min(i32::try_from(scorer.cost()).unwrap_or(i32::MAX));
    let mut docs: Vec<i32> = Vec::with_capacity(CONFIRM_BATCH as usize);
    let mut keep = vec![false; CONFIRM_BATCH as usize];
    let mut from = doc.saturating_add(1);
    while from < end {
        let to = end.min(from.saturating_add(CONFIRM_BATCH));
        docs.clear();
        docs.extend((from..to).filter(|&d| live(d)));
        if !docs.is_empty() {
            scorer.matches_batch(&docs, &mut keep[..docs.len()])?;
            for (&d, &k) in docs.iter().zip(&keep) {
                if k {
                    collector.collect(d, score);
                    // A threshold the constant cannot beat empties the scorer
                    // right after the hit that published it, as in the loop.
                    if prune {
                        publish(scorer, published, collector)?;
                        if !scorer.batch_matches() {
                            return Ok(NO_MORE_DOCS);
                        }
                    }
                }
            }
        }
        from = to;
    }
    scorer.advance(max)
}

/// [`default_score`] over a constant-score scorer with no deleted documents
/// and no threshold to publish: `DenseConjunctionBulkScorer.scoreWindow`'s
/// `acceptDocs == null` path -- each run of consecutive matches
/// ([`super::Scorer::doc_id_run_end`]) at least `WINDOW_SIZE / 2` long goes to
/// the collector as one `collectRange`; from the first shorter one on, the
/// rest is collected document by document, as `DefaultBulkScorer` would (a
/// sparse tail would otherwise pay a `docIDRunEnd` per document, which Java
/// avoids by choosing the dense scorer on cost). `doc` is the scorer's
/// current document, below `max`. Returns the next document to score.
fn constant_runs_score<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    collector: &mut C,
    score: f32,
    mut doc: i32,
    max: i32,
) -> Result<i32> {
    while doc < max {
        let end = scorer.doc_id_run_end().min(max);
        if end.saturating_sub(doc) < DENSE_RUN_MIN {
            break;
        }
        collector.collect_range(doc, end, score);
        doc = scorer.advance(end)?;
    }
    while doc < max {
        collector.collect(doc, score);
        doc = scorer.next_doc()?;
    }
    Ok(doc)
}

/// [`default_score`] under a collector that only counts, for a scorer
/// with its own count ([`super::Scorer::count_until`]): the next document
/// to score, or `None` with nothing moved. Out of line, so the scoring
/// loop it sits in front of keeps its shape.
#[inline(never)]
fn count_until<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max: i32,
) -> Result<Option<i32>> {
    if !collector.add_hits(0) {
        return Ok(None);
    }
    let Some(n) = scorer.count_until(max, live_docs)? else {
        return Ok(None);
    };
    collector.add_hits(n);
    Ok(Some(scorer.doc_id()))
}

/// [`default_score`]'s loop over a constant-score scorer's runs of
/// consecutive matches for a collector that prunes: each live document is
/// collected, with the threshold published after it, as the loop would,
/// until the collector's queue is full; from there each later live
/// document of the run would only bump the count, so the next
/// [`ScoringCollector::constant_score_hits_needed`] of them are counted at
/// once (by popcount over the live documents, as `DenseConjunctionBulkScorer`
/// applies them), and the threshold is published where the loop would have
/// published it. `doc` is the scorer's current document, below `max`.
/// Returns the next document to score.
fn constant_runs_top<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    score: f32,
    mut doc: i32,
    max: i32,
) -> Result<i32> {
    while doc < max {
        let end = scorer.doc_id_run_end().min(max);
        while doc < end {
            if let Some(live) = live_docs {
                if !live.get_doc(doc) {
                    doc = doc.saturating_add(1);
                    continue;
                }
            }
            collector.collect(doc, score);
            publish(scorer, published, collector)?;
            if *published > score {
                // The scorer has seen the threshold (a `ConstantScoreScorer`
                // empties itself): ask it for the next match rather than
                // walking on through the run.
                doc = doc.saturating_add(1);
                break;
            }
            // ARITH: `doc < end <= max`, an `i32`.
            #[allow(clippy::arithmetic_side_effects)]
            let next = doc + 1;
            let need = collector.constant_score_hits_needed().unwrap_or(0);
            if need > 0 && next < end && collector.count_losing_hits(0, score) {
                let (n, to) = live_prefix(live_docs, next, end, need);
                if collector.count_losing_hits(n, score) {
                    doc = to;
                    if n == need {
                        // The last one counted is where the loop publishes.
                        publish(scorer, published, collector)?;
                        if *published > score {
                            break;
                        }
                    }
                    continue;
                }
            }
            doc = next;
        }
        // The scorer still sits on the run's first document: on to the next
        // match at or after where the run (or the window) ended.
        doc = scorer.advance(doc)?;
    }
    Ok(doc)
}

/// The first `need` live documents of `from..end` (all of them if fewer):
/// how many there are, and the document just past the last one counted.
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation)]
fn live_prefix(live_docs: Option<&FixedBitSet>, from: i32, end: i32, need: u64) -> (u64, i32) {
    let Some(live) = live_docs else {
        let n = need.min(u64::try_from(end.saturating_sub(from)).unwrap_or(0));
        // ARITH: `n <= end - from`, so the sum is at most `end`.
        #[allow(clippy::arithmetic_side_effects)]
        return (n, from + n as i32);
    };
    let (from, end) = (from as usize, end as usize);
    let words = live.words();
    let mut counted = 0u64;
    let mut at = from;
    while at < end {
        // One word, masked to `at..end`.
        let wi = at >> 6;
        let lo = at & 63;
        let hi = (end - (wi << 6)).min(64);
        let mut w = words.get(wi).copied().unwrap_or(0) >> lo;
        if hi - lo < 64 {
            w &= (1u64 << (hi - lo)) - 1;
        }
        let c = u64::from(w.count_ones());
        if counted + c >= need {
            // The (need - counted)-th set bit of `w` ends the prefix.
            let mut k = need - counted;
            let mut bit = 0usize;
            while k > 0 {
                bit = w.trailing_zeros() as usize;
                w &= w - 1;
                k -= 1;
            }
            return (need, (at + bit + 1) as i32);
        }
        counted += c;
        at = (wi << 6) + hi;
    }
    (counted, end as i32)
}

/// The shortest run [`constant_runs_top`] takes: below it a run is not worth
/// leaving the document-at-a-time loop for. A small segment's whole
/// `match_all` run is shorter than [`DENSE_RUN_MIN`].
const TOP_RUN_MIN: i32 = 64;

/// `DenseConjunctionBulkScorer.WINDOW_SIZE / 2`: the shortest run of
/// matches handed over as a range.
const DENSE_RUN_MIN: i32 = 2048;

/// [`default_score`] over a scorer that [prefers
/// batches](super::Scorer::prefers_batches): its matches below `max` a
/// batch at a time ([`super::Scorer::next_docs_and_scores`]), each
/// collected in order with its score -- the documents and scores the
/// document-at-a-time loop collects. Such a scorer ignores thresholds, so
/// publishing one once per batch rather than after each hit changes
/// nothing it does. `doc` is the scorer's current document, below `max`.
fn batch_score<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    prune: bool,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    mut doc: i32,
    max: i32,
) -> Result<i32> {
    // The batches start on a match.
    if scorer.two_phase() {
        while doc < max && !scorer.matches()? {
            doc = scorer.next_doc()?;
        }
        if doc >= max {
            return Ok(doc);
        }
    }
    let mut buf = DocScores::default();
    loop {
        scorer.next_docs_and_scores(max, live_docs, &mut buf)?;
        if buf.docs.is_empty() {
            return Ok(scorer.doc_id());
        }
        let from = collector.collect_many(&buf.docs, &buf.scores, 0);
        for (&d, &score) in buf.docs[from..].iter().zip(&buf.scores[from..]) {
            collector.collect(d, score);
        }
        if prune {
            publish(scorer, published, collector)?;
        }
    }
}

/// [`default_score`] over a constant-scored cached bit set: every set bit in
/// `[doc, max)` collected at `score`, read word by word, the scorer moved
/// once at the end to where the walk stopped. Pruning publishes after each
/// hit as the document-at-a-time loop does; once the threshold passes the
/// constant, the scorer has emptied itself and the walk ends.
#[allow(clippy::too_many_arguments)]
fn constant_bits_score<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    prune: bool,
    bits: &FixedBitSet,
    score: f32,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    doc: i32,
    max: i32,
) -> Result<i32> {
    let words = bits.words();
    let len = bits.len();
    let end = usize::try_from(max).map_or(len, |m| m.min(len));
    // `doc` is the scorer's current document, a set bit: the walk starts on it.
    let mut at = usize::try_from(doc).unwrap_or(0);
    if !prune && at < end && collector.add_hits(0) {
        // A collector that only counts: the window's live set bits by
        // popcount, a word at a time, rather than a call per document.
        let (n, _) = count_set_bits(words, live_docs, at, end, u64::MAX);
        collector.add_hits(n);
        at = end;
    }
    // Hits collected one by one; the tail count is tried every 16th, so a
    // collector that never allows it (one feeding aggregations) costs one
    // call per 16 hits, not one per hit.
    let mut collected = 0u32;
    while at < end {
        let d = at as i32;
        if live_docs.is_none_or(|l| l.get_doc(d)) {
            collector.collect(d, score);
            collected = collected.wrapping_add(1);
            if !prune && collected.is_multiple_of(16) && collector.count_losing_hits(0, score) {
                // An exact count with the queue full: every later hit ties
                // on score and loses on doc id, so the rest of the window
                // only adds to the total. Count it by popcount.
                // ARITH: `at < end <= len`.
                #[allow(clippy::arithmetic_side_effects)]
                let (n, _) = count_set_bits(words, live_docs, at + 1, end, u64::MAX);
                if collector.count_losing_hits(n, score) {
                    at = end;
                    break;
                }
            }
            if prune {
                publish(scorer, published, collector)?;
                if *published > score {
                    // `ConstantScoreScorer.setMinCompetitiveScore`: emptied,
                    // and so to the end, whether or not `scorer` did so
                    // itself: a caller going by windows must not come back.
                    return scorer.advance(NO_MORE_DOCS);
                }
                // A full queue: every later hit ties on score and loses on
                // doc id, so until the `totalHits` threshold is crossed each
                // one only bumps the count. Count them a word at a time; the
                // one that crosses it is where the loop above would publish
                // and stop.
                if let Some(need) = collector.constant_score_hits_needed() {
                    if need > 0 && collector.count_losing_hits(0, score) {
                        // ARITH: `at < end <= len`.
                        #[allow(clippy::arithmetic_side_effects)]
                        let (n, stop) = count_set_bits(words, live_docs, at + 1, end, need);
                        if collector.count_losing_hits(n, score) {
                            if stop.is_some() {
                                publish(scorer, published, collector)?;
                                if *published > score {
                                    return scorer.advance(NO_MORE_DOCS);
                                }
                            }
                            at = stop.unwrap_or(end);
                            if stop.is_none() {
                                break;
                            }
                        }
                    }
                }
            }
        }
        // The next set bit after `at`, from the words directly.
        // ARITH: `at < end <= len`, so `at + 1` does not overflow.
        #[allow(clippy::arithmetic_side_effects)]
        let from = at + 1;
        at = lucene_util::fixed_bit_set::next_set_bit_in_words(words, from).unwrap_or(len);
    }
    let at = if at < end {
        at
    } else {
        // Past `max`: where the scorer's next set bit is.
        lucene_util::fixed_bit_set::next_set_bit_in_words(words, end).unwrap_or(len)
    };
    let next = if at < len { at as i32 } else { NO_MORE_DOCS };
    if next == doc {
        return Ok(doc);
    }
    scorer.advance(next)
}

/// The set bits of `words` (and of `live`, when there is one) in
/// `[from, end)`, counted until `need` of them: the count, and the document
/// that reached `need` if one did.
pub(super) fn count_set_bits(
    words: &[u64],
    live: Option<&FixedBitSet>,
    from: usize,
    end: usize,
    need: u64,
) -> (u64, Option<usize>) {
    let live = live.map(FixedBitSet::words);
    let mut count = 0u64;
    let mut w = from / 64;
    // ARITH: word indices below `end / 64 + 1 <= words.len()`; popcounts of
    // at most `end` bits.
    #[allow(clippy::arithmetic_side_effects)]
    while w * 64 < end {
        let mut word = words.get(w).copied().unwrap_or(0);
        if let Some(l) = live {
            // FBS: `l` is the live docs' word slice, not the bit set, read
            // with a checked `get`: a word past its end counts nothing.
            word &= l.get(w).copied().unwrap_or(0);
        }
        if w == from / 64 {
            word &= u64::MAX << (from % 64);
        }
        if (w + 1) * 64 > end {
            word &= u64::MAX >> (64 - (end - w * 64));
        }
        let ones = u64::from(word.count_ones());
        if count + ones >= need {
            for _ in 1..need - count {
                word &= word - 1;
            }
            return (need, Some(w * 64 + word.trailing_zeros() as usize));
        }
        count += ones;
        w += 1;
    }
    (count, None)
}

#[inline]
fn publish<S: super::Scorer + ?Sized, C: ScoringCollector + ?Sized>(
    scorer: &mut S,
    published: &mut f32,
    collector: &C,
) -> Result<()> {
    let m = min_competitive_score(collector);
    if m > *published {
        scorer.set_min_competitive_score(m)?;
        *published = m;
    }
    Ok(())
}

/// `DefaultBulkScorer` over `ConjunctionScorer` for a term and a bitset.
/// Preserve its cost order (the filter wins ties), including the first match
/// past a scoring window. Unlike a term batch this counts every visited hit
/// after the collector publishes a minimum competitive score.
fn bit_filtered_term<C: ScoringCollector + ?Sized>(
    term: &mut TermLeg<'_>,
    bits: &FixedBitSet,
    filter_cost: i64,
    live: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    term.set_min_competitive_score(min_competitive_score(collector));
    let filter_leads = filter_cost <= term.cost;
    let mut doc = term.doc_id();
    let mut target = min;
    loop {
        if doc < target {
            if filter_leads {
                let Some(next) = bits.next_set_bit(target as usize) else {
                    return Ok(NO_MORE_DOCS);
                };
                doc = term.tree_advance(next as i32)?;
            } else if doc.saturating_add(1) == target {
                doc = term.tree_next_doc()?;
            } else {
                doc = term.tree_advance(target)?;
            }
        }
        if doc == NO_MORE_DOCS {
            return Ok(doc);
        }
        if bits.get_doc(doc) {
            if doc >= max {
                return Ok(doc);
            }
            if live.is_none_or(|l| l.get_doc(doc)) {
                // ConjunctionScorer sums from +0, even for a -0 boost.
                collector.collect(doc, 0.0 + term.score()?);
                term.set_min_competitive_score(min_competitive_score(collector));
            }
        }
        target = doc.saturating_add(1);
    }
}

/// Exact exclusions can decode postings in batches. Two-phase
/// exclusions need confirmation on each candidate before it is marked.
fn mark_excluded(
    excl: &mut dyn super::Scorer,
    end: i32,
    batch: &mut DocScores,
    mut mark: impl FnMut(usize),
) -> Result<()> {
    if excl.two_phase() {
        let mut doc = excl.doc_id();
        while doc < end {
            if excl.matches()? {
                mark(doc as usize);
            }
            doc = excl.next_doc()?;
        }
    } else {
        while excl.doc_id() < end {
            excl.next_docs_unscored(end, None, batch)?;
            for &doc in &batch.docs {
                mark(doc as usize);
            }
        }
    }
    Ok(())
}

/// `ReqExclBulkScorer.score` (Lucene 10.6): windows of 4096 documents, each
/// with the excluded clause's matches bulk-loaded and inverted into the mask
/// (and-ed with the live documents) the required bulk scorer collects
/// through. `window` holds the mask, indexed by document; only the current
/// window's bits are ever set.
#[allow(clippy::too_many_arguments)]
fn req_excl_score<C: ScoringCollector + ?Sized>(
    req: &mut Bulk<'_>,
    excl: &mut dyn super::Scorer,
    window: &mut FixedBitSet,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    const WINDOW_SIZE: i64 = 4096;
    let mut up_to = min;
    let mut excluded = DocScores::default();
    let mut previous = (0usize, 0usize);
    while up_to < max {
        let window_min = up_to;
        let window_max = i64::from(max).min(i64::from(window_min) + WINDOW_SIZE) as i32;
        if excl.doc_id() < window_min {
            excl.advance(window_min)?;
        }
        // A sparse prohibition misses entire windows. Keep the same scoring
        // boundaries, but let the required scorer use the live mask directly.
        if excl.doc_id() >= window_max {
            up_to = req.score(mode, live_docs, collector, window_min, window_max)?;
            continue;
        }
        let (lo, hi) = (window_min as usize, window_max as usize);
        // A 4096-doc window can span 65 words when the required scorer
        // resumes mid-word. Keep dense postings in their bit-set encoding.
        let mut prohibited = [0u64; 65];
        let marked = excl.fill_filter_bits(window_min, window_max, &mut prohibited)?;
        if marked {
            if let Bulk::Scorer(required, _) = req {
                let mut matched = [0u64; 65];
                if required.fill_filter_bits(window_min, window_max, &mut matched)? {
                    // A lone FILTER scores every match zero, including
                    // losing hits after the top-k threshold is published.
                    for (i, &word) in matched.iter().enumerate() {
                        let mut bits = word & !prohibited[i];
                        if bits == 0 {
                            continue;
                        }
                        let at = (lo >> 6) + i;
                        if let Some(live) = live_docs {
                            bits &= live.words().get(at).copied().unwrap_or(0);
                        }
                        while bits != 0 {
                            // ARITH: only bits below window_max were marked.
                            collector
                                .collect(((at << 6) + bits.trailing_zeros() as usize) as i32, 0.0);
                            bits &= bits - 1;
                        }
                    }
                    up_to = required.doc_id();
                    continue;
                }
            }
        }
        // WindowBits: the batched term can test a window-relative mask
        // directly. A late exclusion must not allocate a segment-sized mask.
        if let Bulk::TwoPhaseTerm(leg, filter, run) = req {
            let base = lo >> 6;
            if !marked {
                mark_excluded(excl, window_max, &mut excluded, |d| {
                    prohibited[(d >> 6) - base] |= 1 << (d & 63);
                })?;
            }
            up_to = crate::bulk_scorer::score_term_two_phase_window(
                leg,
                &mut **filter,
                run,
                |doc| {
                    let d = doc as usize;
                    prohibited[(d >> 6) - base] & (1 << (d & 63)) == 0
                        && live_docs.is_none_or(|live| live.get_doc(doc))
                },
                collector,
                window_min,
                window_max,
            )?;
            continue;
        }
        window.clear_range(previous.0, previous.1.min(window.len()));
        if window.len() < hi {
            *window = FixedBitSet::new(hi.max(window.len().saturating_mul(2)));
        }
        if marked {
            window.or_words_at(lo >> 6, &prohibited);
        } else {
            mark_excluded(excl, window_max, &mut excluded, |doc| {
                // FBS: the batch ends before window_max, covered by window.
                window.set(doc);
            })?;
        }
        let length = hi - lo;
        let valid = live_docs.map_or(length, |l| length.min(l.len().saturating_sub(lo)));
        window.flip_range(lo, lo + valid);
        window.clear_range(lo + valid, hi);
        if let Some(live) = live_docs.filter(|_| valid != 0) {
            // Intersect 64 documents at a time. The tail outside the live
            // mask is already clear, even when the window starts past it.
            FixedBitSet::and_range(live, lo, window, lo, valid);
        }
        previous = (lo, hi);
        up_to = req.score(mode, Some(&*window), collector, window_min, window_max)?;
    }
    if up_to == max {
        up_to = req.score(mode, live_docs, collector, max, max)?;
    }
    Ok(up_to)
}

/// `Weight.bulkScorer` for a top-level clause.
pub(crate) fn bulk_clause<'a>(
    ctx: &LeafContext<'a>,
    clause: &Clause,
    boost: f32,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    if let Clause::Boolean(b) = clause {
        return bulk_boolean_own(ctx, b, boost, mode);
    }
    if let Clause::Boost(b) = clause {
        let (chain, inner) = boost_chain(b);
        if let Clause::Boolean(inner) = inner {
            return bulk_boolean_own(ctx, inner, chain * boost, mode);
        }
    }
    let (dismax_boost, inner) = match clause {
        Clause::Boost(b) => {
            let (chain, inner) = boost_chain(b);
            (chain * boost, inner)
        }
        other => (boost, other),
    };
    if let Clause::DisjunctionMax(d) = inner {
        // `DisjunctionMaxQuery.rewrite`: one disjunct is that query.
        if let [only] = &d.disjuncts[..] {
            return bulk_clause(ctx, only, dismax_boost, mode);
        }
        if let Some(bulk) = bulk_dismax(ctx, d, dismax_boost, mode)? {
            return Ok(bulk);
        }
        // `DisjunctionMaxWeight.bulkScorer`: with no tie-breaker a top-scores
        // dismax takes the maximum of its disjuncts' own bulk scorers, each
        // built as a top-level clause (`setTopLevelScoringClause`).
        if mode == Mode::TopScores && d.tie_breaker == 0.0 && d.disjuncts.len() > 1 {
            let mut subs = Vec::with_capacity(d.disjuncts.len());
            for disjunct in &d.disjuncts {
                if let Some(b) = bulk_clause(ctx, disjunct, dismax_boost, mode)? {
                    subs.push((b, 0));
                }
            }
            return Ok(match subs.len() {
                0 => None,
                1 => subs.pop().map(|(b, _)| b),
                _ => Some(Bulk::DisMaxOf(Box::new(DisMaxOf::new(subs, ctx.max_doc)))),
            });
        }
    }
    if let Clause::Extended(e) = inner {
        // Java: BlockScoreQueryWrapper.createWeight returns inWeight directly
        // without scores, retaining its specialized bulk scorer and top-level hook.
        #[cfg(any(test, feature = "asserting"))]
        if let crate::extended_query::ExtendedQuery::Test(q) = e.as_ref() {
            if matches!(q.kind(), crate::test_support::TestKind::BlockScore(_))
                && !mode.needs_scores()
            {
                return bulk_clause(ctx, q.query(), dismax_boost, mode);
            }
        }
        if let crate::extended_query::ExtendedQuery::CombinedField(c) = e.as_ref() {
            if let Some(bulk) = super::extended::combined_field_bulk(ctx, c, dismax_boost, mode)? {
                return Ok(bulk.map(Bulk::Combined));
            }
        }
        if let crate::extended_query::ExtendedQuery::ToParentBlockJoin(q) = e.as_ref() {
            // `BoostQuery.rewrite`: boosted by zero, it is searched unscored.
            if dismax_boost != 0.0 {
                if let Some(bulk) = super::join::to_parent_bulk(ctx, q, dismax_boost, mode)? {
                    return Ok(bulk);
                }
            }
        }
        if let crate::extended_query::ExtendedQuery::IndriAnd(q) = e.as_ref() {
            if let Some(bulk) = bulk_indri_terms(ctx, q, mode)? {
                return Ok(Some(bulk));
            }
        }
    }
    match super::extended::bulk_rewrite(ctx, inner, dismax_boost, mode)? {
        Some(super::extended::BulkRewrite::Clause(rewritten)) => {
            return bulk_clause(ctx, &rewritten, dismax_boost, mode);
        }
        Some(super::extended::BulkRewrite::Legs(children))
            if children.iter().all(Child::is_leg) =>
        {
            // `BooleanQuery.rewrite` of its `SHOULD` term clauses: one is that
            // term; more are `MaxScoreBulkScorer`'s disjunction.
            let mut legs: Vec<TermLeg<'a>> = children.into_iter().map(Child::into_leg).collect();
            return Ok(match legs.len() {
                0 => None,
                1 => legs
                    .pop()
                    .map(|leg| Bulk::Term(Box::new(leg), DocScores::default())),
                _ => {
                    let state = MaxScore::new(&mut legs).with_max_doc(ctx.max_doc);
                    Some(Bulk::Disjunction(legs, None, state))
                }
            });
        }
        _ => {}
    }
    Ok(match child(ctx, clause, boost, mode, true)? {
        Some(Child::Leg(leg)) => Some(Bulk::Term(leg, DocScores::default())),
        Some(c) => Some(Bulk::scorer(c.into_scorer(mode))),
        None => None,
    })
}

/// An `IndriAndQuery` of plain terms, two or more of them present here, as
/// a [`Bulk::Union`] of their documents; `None` for any other shape.
///
/// `IndriAndScorer.scoreDoc` folds only sub-scorers that are `IndriScorer`s,
/// and a term's `TermScorer` is not one, so every document such a query
/// matches scores exactly `0` -- and `IndriDisjunctionScorer` ignores the
/// minimum competitive score, so `DefaultBulkScorer` collects every live
/// document of the union, in order, at `0`. That is [`union_score`], over
/// docs-only cursors: no frequency is decoded and no term score computed,
/// because none is ever read. With one term present the query is that term
/// (`IndriAndWeight`'s single scorer), scored normally, so it is declined.
fn bulk_indri_terms<'a>(
    ctx: &LeafContext<'a>,
    q: &crate::extended_query::IndriAndQuery,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    if !mode.needs_scores() || !q.clauses.iter().all(|c| matches!(c, Clause::Term(_))) {
        return Ok(None);
    }
    let mut legs = Vec::with_capacity(q.clauses.len());
    for c in &q.clauses {
        match term_leg(ctx, c, 1.0, Mode::NoScores)? {
            TermForm::Leg(leg) => legs.push(*leg),
            TermForm::Absent => {}
            TermForm::Other => return Ok(None),
        }
    }
    Ok((legs.len() >= 2).then_some(Bulk::Union(legs, Vec::new())))
}

/// A scored dismax whose disjuncts are all terms, as [`DisMaxBulk`]; `None`
/// when it is not that shape (the scorer tree runs it).
fn bulk_dismax<'a>(
    ctx: &LeafContext<'a>,
    d: &crate::query::DisjunctionMaxQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<Option<Bulk<'a>>>> {
    if !mode.needs_scores() {
        return Ok(None);
    }
    let mut legs = Vec::with_capacity(d.disjuncts.len());
    for disjunct in &d.disjuncts {
        match term_leg(ctx, disjunct, boost, mode)? {
            TermForm::Leg(leg) => legs.push(*leg),
            TermForm::Absent => {}
            TermForm::Other => return Ok(None),
        }
    }
    Ok(Some(match legs.len() {
        0 => None,
        // `DisjunctionMaxQuery`'s one-scorer case: the scorer itself.
        1 => Some(Bulk::Term(
            Box::new(legs.pop().expect("one leg")),
            DocScores::default(),
        )),
        _ => Some(Bulk::DisMax(legs, Box::new(DisMaxBulk::new(d.tie_breaker)))),
    }))
}

/// `subs.get(..).iterator().next().bulkScorer()`: the bulk scorer of the one
/// positive clause a boolean has in this segment. A term leg or a plain
/// scorer is used as built; a nested boolean gets its own bulk scorer, which
/// means building it again from its clause.
fn lone<'a>(
    ctx: &LeafContext<'a>,
    built: Child<'a>,
    clause: &Clause,
    boost: f32,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    // A nested boolean or dismax has its own bulk scorer, built from the
    // clause again.
    let nested = match clause {
        Clause::Boolean(_) | Clause::DisjunctionMax(_) => true,
        Clause::Boost(b) => matches!(
            boost_chain(b).1,
            Clause::Boolean(_) | Clause::DisjunctionMax(_)
        ),
        _ => false,
    };
    Ok(match built {
        Child::Leg(leg) => Some(Bulk::Term(leg, DocScores::default())),
        Child::Scorer(_) | Child::TermSum(_) if nested => {
            return bulk_clause(ctx, clause, boost, mode)
        }
        c => Some(Bulk::scorer(c.into_scorer(mode))),
    })
}

/// `weight.bulkScorer(leaf)` of a search's top-level boolean: the
/// boolean's own bulk scorer ([`bulk_boolean_own`]), or -- under the test
/// framework's asserting searcher, one segment in a hundred, as
/// `AssertingWeight` picks it -- the default bulk scorer over its scorer
/// tree, so the plain scorers are also checked through a bulk scorer.
pub(crate) fn bulk_boolean<'a>(
    ctx: &LeafContext<'a>,
    q: &BooleanQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    #[cfg(any(test, feature = "asserting"))]
    if !super::asserting::usually_own_bulk() {
        let clause = Clause::Boolean(Box::new(q.clone()));
        return Ok(super::build::build(ctx, &clause, boost, mode, true)?.map(Bulk::scorer));
    }
    bulk_boolean_own(ctx, q, boost, mode)
}

/// A filter read into window bits scores the survivors of each batch; for
/// a term whose every frequency is one, a norm-byte table gives the score.
fn prepare_masked_unit_scores(state: &MaxScore, legs: &mut [TermLeg<'_>]) {
    if state.filters_by_bits() {
        for leg in legs {
            leg.prepare_unit_scores();
        }
    }
}

/// A filter this many times cheaper than the one scoring term leads it when
/// every match is collected. Lucene's `ConjunctionDISI` lets any cheaper
/// iterator lead; swept on 1M and 10M documents (1 to 32 segments, with and
/// without deletions) that took 1.3x longer on average and up to 4.6x near
/// equal costs, where the term's decoded batches win. 8 was within 5% of
/// the best cut-off on average, 4 and 16 slightly behind.
const FILTER_LEAD_RATIO: i64 = 8;

/// A nested boolean or dismax keeps its own bulk scorer, filtered by
/// membership, while the filter matches at least one document in this many
/// of the clause's. Lucene leap-frogs whenever the filter is cheaper; swept
/// as above, that took up to 2x longer where filter and clause cost about the
/// same, and 8 up to 2x longer at three to eight times cheaper filters,
/// where the leapfrog already wins. 4 was within 2.2% of the best cut-off on
/// average and at most 1.4x off.
const FILTERED_BULK_RATIO: i64 = 4;

/// Every filter's bit set, when each is a scorer the query cache or a range
/// walk answered as a [`CachedSet::Bits`](super::cache::CachedSet::Bits),
/// leaving out filters that match the whole segment.
fn bit_set_filters(
    filter: &[(Child<'_>, &Clause)],
    max_doc: i32,
) -> Option<Vec<(std::sync::Arc<super::cache::CachedSet>, i64)>> {
    let mut sets = Vec::with_capacity(filter.len());
    for (c, _) in filter {
        let Child::Scorer(s) = c else { return None };
        if let Some((set, _)) = s.constant_bits() {
            sets.push((set, s.cost()));
        } else if !matches_whole_segment(s.as_ref(), max_doc) {
            return None;
        }
    }
    Some(sets)
}

/// An unpositioned single-phase filter whose first run of matches covers
/// the whole segment (a range holding every value, `DocIdSetIterator.all`):
/// it removes nothing from a conjunction, as `BooleanQuery.rewrite` drops a
/// `MatchAllDocsQuery` filter beside a required clause.
fn matches_whole_segment<S: super::Scorer + ?Sized>(s: &S, max_doc: i32) -> bool {
    !s.two_phase()
        && s.doc_id() == -1
        && s.cost() >= i64::from(max_doc)
        && s.doc_id_run_end() >= max_doc
}

/// `BooleanWeight.bulkScorer`: `BooleanQuery.rewrite`'s single-clause
/// unwrapping, then `BooleanScorerSupplier.booleanScorer()`, then
/// `DefaultBulkScorer` over the scorer tree when that declines.
pub(crate) fn bulk_boolean_own<'a>(
    ctx: &LeafContext<'a>,
    q: &BooleanQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    let clauses = q.must.len() + q.filter.len() + q.should.len() + q.must_not.len();
    if clauses == 1 {
        // `BooleanQuery.rewrite`: a lone `MUST` is its clause only when no
        // `SHOULD` is required -- with `minimum_should_match` 1 and no
        // `SHOULD` clause the query matches nothing.
        if let [only] = &q.must[..] {
            if q.minimum_should_match == 0 {
                return bulk_clause(ctx, only, boost, mode);
            }
        }
        if let [only] = &q.should[..] {
            if q.minimum_should_match <= 1 {
                return bulk_clause(ctx, only, boost, mode);
            }
        }
    }

    // Plain exhaustive disjunctions need neither deferred clauses nor
    // scorer-tree composition. Keep their legs in the final vector.
    'terms: {
        if mode == Mode::Complete
            && clauses >= 8
            && q.should.len() == clauses
            && q.minimum_should_match <= 1
            && !super::build::asserting_active()
            && q.should.iter().all(|c| matches!(c, Clause::Term(_)))
        {
            let mut legs = Vec::with_capacity(clauses);
            for c in &q.should {
                match term_leg(ctx, c, boost, mode)? {
                    TermForm::Leg(leg) => legs.push(*leg),
                    TermForm::Absent => {}
                    TermForm::Other => break 'terms,
                }
            }
            return Ok(match legs.len() {
                0 => None,
                1 => legs
                    .pop()
                    .map(|leg| Bulk::Term(Box::new(leg), DocScores::default())),
                _ => {
                    let state = MaxScore::new(&mut legs).with_max_doc(ctx.max_doc);
                    Some(Bulk::Disjunction(legs, None, state))
                }
            });
        }
    }

    let Some((mut must, mut filter, mut should, must_not)) =
        build_clauses(ctx, q, boost, mode, true)?
    else {
        return Ok(None);
    };
    let mut must_not: Vec<Child<'a>> = must_not.into_iter().map(|(c, _)| c).collect();

    // `BooleanWeight.scorerSupplier`'s per-segment adjustments.
    let mut msm = q.minimum_should_match;
    if should.len() == msm {
        must.append(&mut should);
        msm = 0;
    }
    if filter.is_empty() && must.is_empty() && should.is_empty() {
        return Ok(None);
    }
    if should.len() < msm {
        return Ok(None);
    }
    if !mode.needs_scores() && msm == 0 && must.len() + filter.len() > 0 {
        should.clear();
    }

    // `booleanScorer()`: the positive clauses' bulk scorer, if there is one.
    let required = must.len() + filter.len();
    let all_legs = |v: &[(Child<'a>, &Clause)]| v.iter().all(|(c, _)| c.is_leg());
    // `BooleanScorerSupplier.booleanScorer` uses the scorer tree when the
    // positive side visits at most 0.3% of documents and has exclusions.
    let sparse_limit = ctx.max_doc.map(|max| 3 * i64::from(max) / 1000);
    let positive: Option<Bulk<'a>> = if required == 0 {
        if should.len() == 1 {
            let (c, clause) = should.pop().expect("one optional clause");
            lone(ctx, c, clause, boost, mode)?
        } else if msm <= 1 && !mode.needs_scores() {
            // Nobody reads a score: the union, a window of bits at a time,
            // as `BooleanScorer` without buckets.
            let (mut legs, mut others) = (Vec::new(), Vec::new());
            for (c, _) in std::mem::take(&mut should) {
                if c.is_leg() {
                    legs.push(c.into_leg());
                } else {
                    others.push(c.into_scorer(mode));
                }
            }
            Some(Bulk::Union(legs, others))
        } else if msm <= 1 && all_legs(&should) {
            let mut legs: Vec<TermLeg<'a>> = std::mem::take(&mut should)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect();
            let state = MaxScore::new(&mut legs).with_max_doc(ctx.max_doc);
            Some(Bulk::Disjunction(legs, None, state))
        } else if msm > 1 && all_legs(&should) && mode.needs_scores() {
            // `WANDScorer` with `minShouldMatch` in Lucene, a candidate at a
            // time; here a window at a time.
            let legs: Vec<TermLeg<'a>> = std::mem::take(&mut should)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect();
            Some(Bulk::MinShouldMatch(
                legs,
                Box::new(crate::bulk_scorer::MsmBulk::new(msm)),
            ))
        } else if msm <= 1 && mode == Mode::TopScores {
            // `optionalBulkScorer`: `MaxScoreBulkScorer` over whatever the
            // clauses are.
            let mut legs = scorer_legs(std::mem::take(&mut should), mode)?;
            let state = MaxScore::new(&mut legs).with_max_doc(ctx.max_doc);
            Some(Bulk::ScorerDisjunction(legs, None, state))
        } else {
            None
        }
    } else if must.is_empty() && should.len() > 1 && msm >= 1 {
        // A materialized range can supply the mask one word at a time.
        // For sparse scoring terms, keep jumping to candidates instead of
        // copying a window for a handful of hits.
        let range_bits = match filter.as_slice() {
            [(Child::Scorer(s), Clause::PointsRange(_))] if s.constant_bits().is_some() => {
                let cost = should
                    .iter()
                    .map(|(c, _)| c.cost())
                    .fold(0_i64, i64::saturating_add);
                ctx.max_doc.is_some_and(|max| {
                    cost >= i64::from(max / 64)
                        && cost >= 2 * i64::from(lucene_codecs::postings::BLOCK_SIZE)
                })
            }
            _ => false,
        };
        if (mode == Mode::TopScores
            || (mode == Mode::Complete
                && matches!(filter.as_slice(), [(_, Clause::PointsRange(_))])))
            && msm == 1
            && all_legs(&should)
        {
            let mut legs: Vec<TermLeg<'a>> = std::mem::take(&mut should)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect();
            let state = MaxScore::new(&mut legs).with_max_doc(ctx.max_doc);
            if filter.len() == 1 && all_legs(&filter) {
                // `filter_of`'s scorer for a lone term, unboxed.
                let (c, _) = filter.pop().expect("one filter clause");
                let term = super::leaf::TermScorer::at_level(c.into_leg(), false, true);
                let cost = super::Scorer::cost(&term);
                let state = state.with_filter(&legs, cost, ctx.max_doc);
                prepare_masked_unit_scores(&state, &mut legs);
                Some(Bulk::TermFilteredDisjunction(legs, Box::new(term), state))
            } else {
                let filter_scorer = filter_of(std::mem::take(&mut filter));
                let mut state = state.with_filter(&legs, filter_scorer.cost(), ctx.max_doc);
                if range_bits && !state.filters_by_bits() {
                    state = state.with_range_mask();
                }
                prepare_masked_unit_scores(&state, &mut legs);
                Some(Bulk::Disjunction(legs, Some(filter_scorer), state))
            }
        } else if mode == Mode::TopScores && msm == 1 {
            let filter_scorer = filter_of(std::mem::take(&mut filter));
            let mut legs = scorer_legs(std::mem::take(&mut should), mode)?;
            let state = MaxScore::new(&mut legs)
                .with_max_doc(ctx.max_doc)
                .with_filter(&legs, filter_scorer.cost(), ctx.max_doc);
            Some(Bulk::ScorerDisjunction(legs, Some(filter_scorer), state))
        } else {
            None
        }
    } else if required > 0 && should.is_empty() && msm == 0 {
        if required == 1 {
            if let Some((c, clause)) = must.pop() {
                lone(ctx, c, clause, boost, mode)?
            } else {
                let (c, _) = filter.pop().expect("one filter clause");
                // `disableScoring(filter.bulkScorer())`: its matches score 0,
                // and the collector's threshold never reaches the clause, so
                // under `TOP_SCORES` every match is counted.
                Some(match c {
                    Child::Leg(leg) if mode == Mode::TopScores => Bulk::scorer(Box::new(
                        ZeroScorer(Child::Leg(leg).into_scorer(Mode::NoScores)),
                    )),
                    Child::Leg(leg) => Bulk::Term(leg, DocScores::default()),
                    c if mode.needs_scores() => {
                        Bulk::scorer(Box::new(ZeroScorer(c.into_scorer(Mode::NoScores))))
                    }
                    c => Bulk::scorer(c.into_scorer(Mode::NoScores)),
                })
            }
        } else if mode == Mode::TopScores && must.len() <= 1 {
            if must_not.is_empty() && super::batches_on() {
                if let ([(Child::Leg(_), _)], [(Child::Scorer(s), _)]) = (&must[..], &filter[..]) {
                    if let Some((set, _)) = s.constant_bits() {
                        let Child::Leg(leg) = must.pop().expect("one term").0 else {
                            unreachable!()
                        };
                        return Ok(Some(Bulk::BitFilteredTerm(leg, set, s.cost())));
                    }
                }
            }
            // `requiredBulkScorer`: one scoring clause (or none) under
            // `TOP_SCORES` gets no bulk scorer of its own, but
            // `DefaultBulkScorer` over `ConjunctionScorer`, which collects --
            // and so counts -- every document the scoring clause's impacts
            // iterator lands on. The clauses built above are its children.
            return bulk_tree_of(
                children(must),
                children(filter),
                children(should),
                must_not,
                msm,
                mode,
            );
        } else if all_legs(&must) && all_legs(&filter) {
            let mut legs: Vec<TermLeg<'a>> = std::mem::take(&mut must)
                .into_iter()
                .chain(std::mem::take(&mut filter))
                .map(|(c, _)| c.into_leg())
                .collect();
            legs.sort_by_key(|l| l.cost);
            let max_doc = segment_max_doc(ctx);
            // `requiredBulkScorer`'s `DenseConjunctionBulkScorer` choice: no
            // scores, a segment of at least a window, and a lead matching at
            // least one document in 32.
            #[cfg(test)]
            let forced = super::tests::FORCE_DENSE_CONJUNCTION.with(std::cell::Cell::get);
            #[cfg(not(test))]
            let forced = false;
            if !mode.needs_scores()
                && (forced
                    || (max_doc != NO_MORE_DOCS
                        && max_doc >= DENSE_WINDOW
                        && legs[0].cost >= i64::from(max_doc / 32)))
            {
                Some(Bulk::DenseConjunction(legs))
            } else {
                let state = ConjunctionBulk::new(legs.len(), max_doc);
                Some(Bulk::Conjunction(legs, state))
            }
        } else if mode.needs_scores()
            && must.len() == 1
            && all_legs(&must)
            && filter.iter().all(|(c, _)| !c.is_leg())
        {
            // One scoring term and filters that are not terms (a cached set,
            // a range, a prefix): Lucene's `ConjunctionScorer` under
            // `DefaultBulkScorer`, a batch at a time.
            let (c, _) = must.pop().expect("one scoring clause");
            // Decide before consuming the children, even after a two-phase
            // filter warms into a cached set. A rebuild would sample the
            // same clauses twice and repeat expensive range walks.
            if !must_not.is_empty()
                && sparse_limit.is_some_and(|limit| {
                    c.cost() <= limit || filter.iter().any(|(child, _)| child.cost() <= limit)
                })
            {
                return bulk_tree_of(
                    vec![c],
                    children(filter),
                    children(should),
                    must_not,
                    msm,
                    mode,
                );
            }
            let filter_scorer = filter_of(std::mem::take(&mut filter));
            // Collecting every match, the term's batches read all of its
            // postings: a filter matching far fewer documents leads instead.
            if mode == Mode::Complete
                && !filter_scorer.two_phase()
                && filter_scorer.cost().saturating_mul(FILTER_LEAD_RATIO) < c.cost()
            {
                return bulk_tree_of(
                    vec![c],
                    vec![Child::Scorer(filter_scorer)],
                    children(should),
                    must_not,
                    msm,
                    mode,
                );
            }
            if filter_scorer.two_phase() {
                if !filter_scorer.batch_matches() || !super::batches_on() {
                    return bulk_tree_of(
                        vec![c],
                        vec![Child::Scorer(filter_scorer)],
                        children(should),
                        must_not,
                        msm,
                        mode,
                    );
                }
                // Like FilteredTerm, the positive side still needs the
                // common MUST_NOT handling below.
                Some(Bulk::TwoPhaseTerm(
                    Box::new(c.into_leg()),
                    filter_scorer,
                    Box::default(),
                ))
            } else {
                Some(Bulk::FilteredTerm(
                    Box::new(c.into_leg()),
                    filter_scorer,
                    DocScores::default(),
                ))
            }
        } else if mode.needs_scores()
            && must.len() == 1
            && filter.iter().all(|(c, _)| !c.is_leg())
            && has_own_bulk(must[0].1)
        {
            // A nested boolean or dismax and filters that are not terms: the
            // clause's own bulk scorer, filtered by membership -- when the
            // filter can answer it and matches at least one document in
            // four of the clause's (else the conjunction's leapfrog, which
            // lets a sparse filter lead, reads less).
            let (c, clause) = must.pop().expect("one scoring clause");
            let inner_cost = c.cost();
            let filter_scorer = filter_of(std::mem::take(&mut filter));
            let dense = filter_scorer.cost().saturating_mul(FILTERED_BULK_RATIO) >= inner_cost;
            if filter_scorer.two_phase() || filter_scorer.contains(0).is_none() || !dense {
                return bulk_tree_of(
                    vec![c],
                    vec![Child::Scorer(filter_scorer)],
                    children(should),
                    must_not,
                    msm,
                    mode,
                );
            }
            drop(c);
            match bulk_clause(ctx, clause, boost, mode)? {
                Some(inner) => Some(Bulk::Filtered(Box::new(inner), filter_scorer)),
                None => return Ok(None),
            }
        } else if let Some(sets) =
            (mode.needs_scores() && must.len() > 1 && all_legs(&must) && !filter.is_empty())
                .then(|| bit_set_filters(&filter, segment_max_doc(ctx)))
                .flatten()
        {
            // Scoring terms and filters that are bit sets (a range, a cached
            // filter): `BlockMaxConjunctionBulkScorer` or, collecting every
            // match, `ConjunctionBulkScorer` -- the terms keep the term
            // conjunction's static dispatch and the filters are bit tests,
            // where Lucene's constant-0 scorers are clauses like the others.
            filter.clear();
            let mut legs: Vec<TermLeg<'a>> = std::mem::take(&mut must)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect();
            legs.sort_by_key(|l| l.cost);
            let state = ConjunctionBulk::new(legs.len(), segment_max_doc(ctx)).with_filters(sets);
            Some(Bulk::Conjunction(legs, state))
        } else if mode.needs_scores() && must.len() > 1 {
            // `BlockMaxConjunctionBulkScorer` over any clauses, when none is
            // two-phase: the filters join it as constant-0 scorers.
            let mut scorers: Vec<(i64, BoxScorer<'a>)> = std::mem::take(&mut must)
                .into_iter()
                .map(|(c, _)| (c.cost(), c.into_scorer(mode)))
                .chain(std::mem::take(&mut filter).into_iter().map(|(c, _)| {
                    let s = c.into_scorer(Mode::NoScores);
                    let zero: BoxScorer<'a> = Box::new(ZeroScorer(s));
                    (zero.cost(), zero)
                }))
                .collect();
            if scorers.iter().any(|(_, s)| s.two_phase()) {
                // Not this bulk scorer's shape; rebuild as the scorer tree.
                return bulk_boolean_tree(ctx, q, boost, mode);
            }
            scorers.sort_by_key(|(c, _)| *c);
            let scorers: Vec<BoxScorer<'a>> = scorers.into_iter().map(|(_, s)| s).collect();
            let state = ConjunctionBulk::new(scorers.len(), segment_max_doc(ctx));
            Some(Bulk::ScorerConjunction(scorers, state))
        } else {
            None
        }
    } else if let Some((set, c)) = (must.len() == 1
        && filter.is_empty()
        && should.len() == 1
        && msm == 0
        && mode == Mode::Complete
        && should[0].0.is_leg())
    .then(|| match &must[0].0 {
        Child::Scorer(s) => s.constant_bits(),
        Child::Leg(_) | Child::TermSum(_) => None,
    })
    .flatten()
    {
        // A required clause the query cache answers as a constant-scored bit
        // set, and one optional term, every match scored: `ReqOptSumScorer`,
        // without a virtual call per document on either side. Under
        // `TOP_SCORES` the scorer tree runs, whose impacts approximation
        // decides which documents the collector counts.
        let (leg, _) = should.pop().expect("one optional clause");
        must.clear();
        Some(Bulk::ReqBitsOpt(set, c, Box::new(leg.into_leg())))
    } else if let Some((set, c, cost)) = (must.len() == 1
        && filter.is_empty()
        && should.len() == 1
        && msm == 0
        && mode == Mode::TopScores
        && should[0].0.is_leg())
    .then(|| match &must[0].0 {
        Child::Scorer(s) if s.doc_id() == -1 => {
            s.constant_bits().map(|(set, c)| (set, c, s.cost()))
        }
        _ => None,
    })
    .flatten()
    {
        // The same under `TOP_SCORES`: the scorer tree's own
        // `ReqOptSumScorer`, rebuilt over the cached set's own iterator so
        // neither side is a virtual call per document.
        let (opt, _) = should.pop().expect("one optional clause");
        must.clear();
        let req = super::cache::CachedScorer::constant(set, c, true).with_cost(cost);
        let s = ReqBitsOptTerm::new(
            Box::new(req),
            Box::new(TermScorer::new(opt.into_leg(), true)),
            true,
        )?;
        Some(Bulk::ReqBitsOptTerm(Box::new(s), 0.0))
    } else if must.len() == 1
        && filter.is_empty()
        && should.len() == 1
        && must_not.is_empty()
        && msm == 0
        && mode == Mode::TopScores
        && must[0].0.is_leg()
        && should[0].0.is_leg()
    {
        // `+a ?b` for top scores: `booleanScorer()` declines and
        // `DefaultBulkScorer` runs `ReqOptSumScorer` over the two
        // `TermScorer`s -- exactly the tree, without a virtual call.
        let (opt, _) = should.pop().expect("one optional clause");
        let (req, _) = must.pop().expect("one required clause");
        let s = ReqOptTerms::new(
            Box::new(TermScorer::new(req.into_leg(), true)),
            Box::new(TermScorer::new(opt.into_leg(), true)),
            true,
        )?;
        Some(Bulk::ReqOptTerms(Box::new(s), 0.0))
    } else if must.len() == 1
        && filter.is_empty()
        && should.len() == 1
        && must_not.len() == 1
        && msm == 0
        && mode == Mode::TopScores
        && must[0].0.is_leg()
        && should[0].0.is_leg()
        && must_not[0].is_leg()
    {
        // `+a ?b -c` for top scores: the tree `ReqOptSumScorer(
        // ReqExclScorer(a, c), b)`, every call monomorphic.
        let (opt, _) = should.pop().expect("one optional clause");
        let (req, _) = must.pop().expect("one required clause");
        let excl = must_not.pop().expect("one prohibited clause").into_leg();
        let req = ReqExclScorer::new(
            Box::new(TermScorer::new(req.into_leg(), true)),
            Box::new(TermScorer::new(excl, false)),
        );
        let s = ReqTermExclOptTerm::new(
            Box::new(req),
            Box::new(TermScorer::new(opt.into_leg(), true)),
            true,
        )?;
        return Ok(Some(Bulk::ReqTermExclOptTerm(Box::new(s), 0.0)));
    } else if let Some((set, set_cost)) = (must.len() == 1
        && filter.len() == 1
        && should.len() == 1
        && must_not.len() <= 1
        && msm == 0
        && mode == Mode::TopScores
        && must[0].0.is_leg()
        && should[0].0.is_leg()
        && must_not.iter().all(|c| c.is_leg()))
    .then(|| match &filter[0].0 {
        // A filter's own score is never read: only its matches.
        Child::Scorer(f) if f.doc_id() == -1 => f.constant_bits().map(|(set, _)| (set, f.cost())),
        _ => None,
    })
    .flatten()
    {
        // `+a #bits ?b` and `+a #bits ?b -c` for top scores: the tree
        // `ReqOptSumScorer(ReqExclScorer?(ConjunctionScorer(a, bits), c), b)`,
        // every call monomorphic and the filter a bit test.
        let (opt, _) = should.pop().expect("one optional clause");
        let (req, _) = must.pop().expect("one required clause");
        filter.clear();
        let conj = TermBitsConjunction::new(TermScorer::new(req.into_leg(), true), set, set_cost);
        let opt = Box::new(TermScorer::new(opt.into_leg(), true));
        return Ok(Some(match must_not.pop() {
            None => Bulk::ReqTermBitsOptTerm(
                Box::new(ReqTermBitsOptTerm::new(Box::new(conj), opt, true)?),
                0.0,
            ),
            Some(excl) => {
                let req = ReqExclScorer::new(
                    Box::new(conj),
                    Box::new(TermScorer::new(excl.into_leg(), false)),
                );
                Bulk::ReqTermBitsExclOptTerm(
                    Box::new(ReqTermBitsExclOptTerm::new(Box::new(req), opt, true)?),
                    0.0,
                )
            }
        }));
    } else if !must.is_empty()
        && must.len() + filter.len() > 1
        && should.len() == 1
        && must_not.len() == 1
        && msm == 0
        && mode == Mode::TopScores
        && all_legs(&must)
        && all_legs(&filter)
        && all_legs(&should)
        && must_not[0].is_leg()
    {
        // `+a +b ?c -d` for top scores: `ReqOptSumScorer` over `req`'s
        // conjunction (not top level, so not block-max) inside the
        // exclusion, and the optional `TermScorer`, every call monomorphic.
        let conj = LegConjunctionScorer::new(
            std::mem::take(&mut filter)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect(),
            std::mem::take(&mut must)
                .into_iter()
                .map(|(c, _)| c.into_leg())
                .collect(),
            true,
        );
        let excl = must_not.pop().expect("one prohibited clause").into_leg();
        let excl = TermScorer::new(excl, false);
        let (opt, _) = should.pop().expect("one optional clause");
        let opt = Box::new(TermScorer::new(opt.into_leg(), true));
        // A sparse lead rarely probes the exclusion. Keep its postings
        // cursor, and do not count such a search towards mask admission.
        if let (Some(cache), Some(max_doc), [clause]) =
            (ctx.cache, ctx.max_doc, q.must_not.as_slice())
        {
            if q.must.len() == 2
                && q.filter.is_empty()
                && super::Scorer::cost(&conj).saturating_mul(4) >= i64::from(max_doc)
            {
                let cost = super::Scorer::cost(&excl);
                if let Some(super::cache::CacheResult::Hit(set)) =
                    cache.exclusion_mask(clause, max_doc, cost, || fresh_exclusion(ctx, clause))?
                {
                    let exclude = super::cache::CachedScorer::new(set);
                    let req = ReqExclScorer::new(
                        Box::new(conj.prefer_sequential_pair()),
                        Box::new(exclude),
                    );
                    return Ok(Some(Bulk::ReqBitsExclOptTerm(
                        Box::new(ReqExclOptTerm::new(Box::new(req), opt, true)?),
                        0.0,
                    )));
                }
            }
        }
        let req = ReqExclScorer::new(Box::new(conj), Box::new(excl));
        Some(Bulk::ReqExclOptTerm(
            Box::new(ReqExclOptTerm::new(Box::new(req), opt, true)?),
            0.0,
        ))
    } else if let Some((set, cost)) = (must.is_empty()
        && must_not.is_empty()
        && msm == 0
        && mode == Mode::TopScores
        && (matches!(&should[..], [(Child::TermSum(_), _)])
            || (should.len() > 1 && all_legs(&should))))
    .then(|| match &filter[..] {
        [(Child::Scorer(s), _)] if s.doc_id() == -1 => {
            s.constant_bits().map(|(set, _)| (set, s.cost()))
        }
        _ => None,
    })
    .flatten()
    {
        // `#bits ?b ?c` for top scores: the same `ReqOptSumScorer` with the
        // filter's own bit set iterator inside the zero-scoring
        // `FilterScorer`, so no call per document is virtual.
        let mut legs: Vec<TermLeg<'a>> = Vec::with_capacity(should.len());
        for (c, _) in std::mem::take(&mut should) {
            match c {
                Child::TermSum(sum) => legs.extend(sum),
                c => legs.push(c.into_leg()),
            }
        }
        filter.clear();
        let opt = Box::new(term_sum(legs, mode));
        let req = super::cache::CachedScorer::constant(set, 0.0, false).with_cost(cost);
        let req = Box::new(ZeroScorer(Box::new(req)));
        Some(Bulk::FilterBitsOptTermSum(
            Box::new(FilterBitsOptTermSum::new(req, opt, true)?),
            0.0,
        ))
    } else if must.len() + filter.len() == 1
        && must_not.is_empty()
        && msm == 0
        && mode == Mode::TopScores
        && must.iter().chain(&filter).all(|(c, _)| c.is_leg())
        && (matches!(&should[..], [(Child::TermSum(_), _)])
            || (should.len() > 1 && all_legs(&should)))
    {
        // `+a ?b ?c`, `+a ?(b c)` or `#a ?b ?c` for top scores:
        // `ReqOptSumScorer` over the `TermScorer` (a `FILTER` one inside
        // `req`'s zero-scoring `FilterScorer`) and `opt`'s
        // `DisjunctionSumScorer` of terms (not top level, so not
        // `WANDScorer`), every call monomorphic.
        let mut legs: Vec<TermLeg<'a>> = Vec::with_capacity(should.len());
        for (c, _) in std::mem::take(&mut should) {
            match c {
                Child::TermSum(sum) => legs.extend(sum),
                c => legs.push(c.into_leg()),
            }
        }
        let opt = Box::new(term_sum(legs, mode));
        if let Some((req, _)) = must.pop() {
            let req = Box::new(TermScorer::new(req.into_leg(), true));
            Some(Bulk::ReqOptTermSum(
                Box::new(ReqOptTermSum::new(req, opt, true)?),
                0.0,
            ))
        } else {
            let (req, _) = filter.pop().expect("one filter clause");
            let req = Box::new(ZeroScorer(Box::new(TermScorer::new(req.into_leg(), false))));
            Some(Bulk::FilterOptTermSum(
                Box::new(FilterOptTermSum::new(req, opt, true)?),
                0.0,
            ))
        }
    } else if must.len() == 1
        && filter.is_empty()
        && should.len() == 1
        && msm == 0
        && mode.needs_scores()
        && should[0].0.is_leg()
        && unbounded_one_phase(&must[0].0, mode)
    {
        // A required clause no threshold can skip in (a block join scoring
        // its children's average, say) and one optional term:
        // `ReqOptSumScorer` without a virtual call per document on the
        // optional side or around the two.
        let (leg, _) = should.pop().expect("one optional clause");
        let (req, _) = must.pop().expect("one required clause");
        Some(Bulk::ReqScorerOpt(
            req.into_scorer(mode),
            Box::new(leg.into_leg()),
        ))
    } else if required > 0
        && msm == 0
        && mode == Mode::Complete
        && all_legs(&must)
        && all_legs(&filter)
        && all_legs(&should)
    {
        // Every match, scored: `ReqOptSumScorer` skips nothing, so neither
        // does the batch loop. Under `TOP_SCORES` the scorer tree runs
        // instead, because the collector's lower-bound total counts exactly
        // the documents `ReqOptSumScorer`'s impacts approximation hands it.
        let mut req: Vec<TermLeg<'a>> = std::mem::take(&mut must)
            .into_iter()
            .chain(std::mem::take(&mut filter))
            .map(|(c, _)| c.into_leg())
            .collect();
        req.sort_by_key(|l| l.cost);
        let opt: Vec<TermLeg<'a>> = std::mem::take(&mut should)
            .into_iter()
            .map(|(c, _)| c.into_leg())
            .collect();
        let state = Box::new(ReqOptBulk::new());
        Some(Bulk::ReqOpt(req, opt, state))
    } else {
        None
    };

    if let Some(positive) = positive {
        if must_not.is_empty() {
            return Ok(Some(positive));
        }
        if sparse_limit.is_some_and(|limit| positive.cost() <= limit) {
            return bulk_boolean_tree(ctx, q, boost, mode);
        }
        let mut excluded: Vec<BoxScorer<'a>> = must_not
            .into_iter()
            .map(|c| c.into_scorer(Mode::NoScores))
            .collect();
        let excl: BoxScorer<'a> = if excluded.len() == 1 {
            let mut scorer = excluded.pop().expect("one prohibited clause");
            if let (Some(cache), Some(max_doc), [clause]) =
                (ctx.cache, ctx.max_doc, q.must_not.as_slice())
            {
                let cost = scorer.cost();
                match cache
                    .dense_exclusion(clause, max_doc, cost, || fresh_exclusion(ctx, clause))?
                {
                    Some(super::cache::CacheResult::Hit(set)) => {
                        scorer = Box::new(super::cache::CachedScorer::new(set));
                    }
                    Some(super::cache::CacheResult::Empty) => return Ok(Some(positive)),
                    None => {}
                }
            }
            scorer
        } else {
            Box::new(DisjunctionScorer::new(excluded, Combine::Sum, false))
        };
        return Ok(Some(Bulk::ReqExcl(
            Box::new(positive),
            excl,
            FixedBitSet::new(0),
        )));
    }

    // No bulk scorer for this shape: the scorer tree, `getInternal`'s.
    let strip = |v: Vec<(Child<'a>, &Clause)>| -> Vec<Child<'a>> {
        v.into_iter().map(|(c, _)| c).collect()
    };
    Ok(compose(
        strip(must),
        strip(filter),
        strip(should),
        must_not,
        msm,
        mode,
        true,
    )?
    .map(Bulk::scorer))
}

/// A prohibited term's own scorer, for a cached mask to read to the end
/// while the search keeps the one it built: `CachingWrapperWeight` caches
/// from `in.scorer(context)`, never from the caller's iterator.
fn fresh_exclusion<'a>(ctx: &LeafContext<'a>, clause: &Clause) -> Result<Option<BoxScorer<'a>>> {
    Ok(match term_leg(ctx, clause, 1.0, Mode::NoScores)? {
        TermForm::Leg(leg) => Some(Box::new(TermScorer::new(*leg, false))),
        TermForm::Absent | TermForm::Other => None,
    })
}

/// Whether `clause` gets a bulk scorer of its own (a boolean or a dismax,
/// behind any boosts) rather than `DefaultBulkScorer` over its scorer.
/// The segment's `maxDoc` a bulk scorer is built with, `NO_MORE_DOCS` when
/// the context knows none.
fn segment_max_doc(ctx: &LeafContext<'_>) -> i32 {
    ctx.max_doc
        .or(ctx.reader.map(|r| r.max_doc))
        .unwrap_or(NO_MORE_DOCS)
}

fn has_own_bulk(clause: &Clause) -> bool {
    match clause {
        Clause::Boolean(_) | Clause::DisjunctionMax(_) => true,
        Clause::Boost(b) => matches!(
            boost_chain(b).1,
            Clause::Boolean(_) | Clause::DisjunctionMax(_)
        ),
        _ => false,
    }
}

/// The scorer tree for `q`, driven by `DefaultBulkScorer`: what
/// `booleanScorer()` returning `null` means.
fn bulk_boolean_tree<'a>(
    ctx: &LeafContext<'a>,
    q: &BooleanQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    Ok(super::build::build_boolean_root(ctx, q, boost, mode, true)?.map(Bulk::scorer))
}

/// `DefaultBulkScorer` over the boolean's scorer tree, composed from the
/// clauses [`bulk_boolean_own`] already built: the scorer
/// [`bulk_boolean_tree`] builds, without building every clause a second
/// time (a point range's matches, a term's dictionary seek).
fn bulk_tree_of<'a>(
    must: Vec<Child<'a>>,
    filter: Vec<Child<'a>>,
    should: Vec<Child<'a>>,
    must_not: Vec<Child<'a>>,
    msm: usize,
    mode: Mode,
) -> Result<Option<Bulk<'a>>> {
    let scorer = super::build::compose(must, filter, should, must_not, msm, mode, true)?;
    #[cfg(any(test, feature = "asserting"))]
    let scorer = scorer.map(|s| super::asserting::wrap(s, mode, true));
    Ok(scorer.map(Bulk::scorer))
}

/// The built clauses of one group, without the clauses they came from.
fn children<'a>(v: Vec<(Child<'a>, &Clause)>) -> Vec<Child<'a>> {
    v.into_iter().map(|(c, _)| c).collect()
}

/// `filteredOptionalBulkScorer`'s filter: the `FILTER` clauses as one
/// iterator.
fn filter_of<'a>(filter: Vec<(Child<'a>, &Clause)>) -> BoxScorer<'a> {
    let mut filters: Vec<BoxScorer<'a>> = filter
        .into_iter()
        .map(|(c, _)| c.into_scorer(Mode::NoScores))
        .collect();
    if filters.len() == 1 {
        filters.pop().expect("one filter")
    } else {
        Box::new(ConjunctionScorer::new(filters, Vec::new()))
    }
}

/// The `SHOULD` clauses as [`MaxScore`] clauses, positioned on their first
/// match.
fn scorer_legs<'a>(should: Vec<(Child<'a>, &Clause)>, mode: Mode) -> Result<Vec<ScorerLeg<'a>>> {
    should
        .into_iter()
        .map(|(c, _)| Ok(ScorerLeg::new(c.into_scorer(mode))))
        .collect()
}

impl<'a> ScorerLeg<'a> {
    pub(crate) fn new(s: BoxScorer<'a>) -> Self {
        let cost = s.cost();
        let doc = s.doc_id();
        ScorerLeg {
            s,
            doc,
            cost,
            max_window_score: 0.0,
        }
    }
}

/// A [`MaxScore`] clause that is any scorer: `DisiWrapper` around it,
/// iterating `scorer.iterator()` -- a two-phase scorer's *exact* view, as
/// `TwoPhaseIterator.asDocIdSetIterator` gives `MaxScoreBulkScorer`.
pub(crate) struct ScorerLeg<'a> {
    s: BoxScorer<'a>,
    doc: i32,
    cost: i64,
    max_window_score: f32,
}

impl BulkLeg for ScorerLeg<'_> {
    fn doc_id(&self) -> i32 {
        self.s.doc_id()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        super::exact_advance(&mut *self.s, target)
    }
    fn next_doc(&mut self) -> Result<i32> {
        super::exact_next(&mut *self.s)
    }
    fn score(&mut self) -> Result<f32> {
        super::Scorer::score(&mut *self.s)
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        super::Scorer::advance_shallow(&mut *self.s, target)
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        super::Scorer::max_score(&mut *self.s, up_to)
    }
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut DocScores,
    ) -> Result<()> {
        // `Scorer`'s, over the exact iterator -- not `BulkLeg for BoxScorer`,
        // which method resolution would pick and which walks the
        // approximation.
        super::Scorer::next_docs_and_scores(&mut *self.s, up_to, live_docs, out)
    }
    fn next_docs_and_scores_exact(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut DocScores,
    ) -> Result<()> {
        super::Scorer::next_docs_and_scores_exact(&mut *self.s, up_to, live_docs, out)
    }
    /// The scorer's own cheap membership test, which for a two-phase
    /// scorer would answer for the approximation, not the exact view.
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        if self.s.two_phase() {
            return None;
        }
        super::Scorer::advance_exact_cheap(&mut *self.s, target)
    }
}

impl MaxScoreLeg for ScorerLeg<'_> {
    fn cur(&self) -> i32 {
        self.doc
    }
    fn set_cur(&mut self, doc: i32) {
        self.doc = doc;
    }
    fn leg_cost(&self) -> i64 {
        self.cost
    }
    fn window_max(&self) -> f32 {
        self.max_window_score
    }
    fn set_window_max(&mut self, score: f32) {
        self.max_window_score = score;
    }
    fn next_docs_and_scores_masked(
        &mut self,
        up_to: i32,
        mask: &[u64],
        base: i32,
        out: &mut DocScores,
    ) -> Result<()> {
        self.s.next_docs_and_scores_masked(up_to, mask, base, out)
    }
}

impl crate::bulk_scorer::BulkLeg for BoxScorer<'_> {
    fn doc_id(&self) -> i32 {
        super::Scorer::doc_id(&**self)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        super::Scorer::advance(&mut **self, target)
    }
    fn next_doc(&mut self) -> Result<i32> {
        super::Scorer::next_doc(&mut **self)
    }
    fn score(&mut self) -> Result<f32> {
        super::Scorer::score(&mut **self)
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        super::Scorer::advance_shallow(&mut **self, target)
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        super::Scorer::max_score(&mut **self, up_to)
    }
    /// `Scorer.nextDocsAndScores`. Only non-two-phase scorers reach a bulk
    /// scorer as a `BulkLeg`, so the exact iterator is the approximation.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut DocScores,
    ) -> Result<()> {
        debug_assert!(!self.two_phase());
        super::Scorer::next_docs_and_scores(&mut **self, up_to, live_docs, out)
    }
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        if self.two_phase() {
            return None;
        }
        super::Scorer::advance_exact_cheap(&mut **self, target)
    }
    fn filter_set(&self) -> Option<std::sync::Arc<super::cache::CachedSet>> {
        if self.two_phase() {
            return None;
        }
        super::Scorer::constant_bits(&**self).map(|(set, _)| set)
    }
}

/// Scores `bulk` over the whole segment, whose `maxDoc` is `max_doc` (the
/// leaf context's; only the asserting bulk scorer reads it).
#[cfg_attr(not(any(test, feature = "asserting")), allow(unused_variables))]
pub(crate) fn score_segment<C: ScoringCollector + ?Sized>(
    bulk: &mut Bulk<'_>,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max_doc: Option<i32>,
) -> Result<()> {
    score_segment_range(bulk, mode, live_docs, collector, max_doc, 0, NO_MORE_DOCS)
}

/// [`score_segment`] over the documents in `[from, to)` only: one partition
/// of a segment split across a concurrent search's slices
/// (`IndexSearcher.searchLeaf` handing `minDocId`/`maxDocId` of a
/// `LeafReaderContextPartition` to `BulkScorer.score`).
pub(crate) fn score_segment_range<C: ScoringCollector + ?Sized>(
    bulk: &mut Bulk<'_>,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max_doc: Option<i32>,
    from: i32,
    to: i32,
) -> Result<()> {
    tell_max_doc(bulk, max_doc);
    // `AssertingBulkScorer`, under the test framework's asserting searcher:
    // the segment in random windows, each collector checked.
    #[cfg(any(test, feature = "asserting"))]
    if let Some(mut asserting) = super::asserting::AssertingBulk::installed(max_doc) {
        let collector: &mut dyn ScoringCollector = &mut AsDyn(collector);
        asserting.score(bulk, mode, live_docs, collector, from, to)?;
        return Ok(());
    }
    if !lucene_util::memory::in_scope() {
        bulk.score(mode, live_docs, collector, from, to)?;
        return Ok(());
    }
    // A request's segment in growing windows, as OpenSearch's
    // `CancellableBulkScorer` scores one: between them, a cancel or the
    // request's memory bound stops it, and a passed deadline (a search
    // `timeout`) ends its collection with what it collected.
    // A host that set its own window (`Scope::set_check_docs`) gets it fixed;
    // otherwise each window is twice the last.
    let fixed = lucene_util::memory::check_docs();
    let mut interval = if fixed > 0 {
        fixed
    } else {
        CANCELLABLE_INITIAL_INTERVAL
    };
    let mut min = from;
    while min < to {
        lucene_util::memory::checkpoint()?;
        if lucene_util::memory::past_deadline() {
            return Ok(());
        }
        min = bulk.score(
            mode,
            live_docs,
            collector,
            min,
            min.saturating_add(interval).min(to),
        )?;
        if fixed == 0 {
            interval = interval.saturating_mul(2).min(CANCELLABLE_MAX_INTERVAL);
        }
    }
    Ok(())
}

/// Tells a segment's top-level scorer the segment's size.
fn tell_max_doc(bulk: &mut Bulk<'_>, max_doc: Option<i32>) {
    if let (Bulk::Scorer(scorer, _), Some(max_doc)) = (bulk, max_doc) {
        scorer.set_segment_max_doc(max_doc);
    }
}

/// `CancellableBulkScorer.INITIAL_INTERVAL`: the first window's documents.
const CANCELLABLE_INITIAL_INTERVAL: i32 = 4096;
/// `CancellableBulkScorer.MAX_INTERVAL`: each window twice the last, up to
/// this.
const CANCELLABLE_MAX_INTERVAL: i32 = 1 << 20;

/// A possibly unsized collector as a `dyn` one.
#[cfg(any(test, feature = "asserting"))]
pub(crate) struct AsDyn<'c, C: ?Sized>(pub(crate) &'c mut C);

#[cfg(any(test, feature = "asserting"))]
impl<C: ScoringCollector + ?Sized> ScoringCollector for AsDyn<'_, C> {
    fn collect(&mut self, doc: i32, score: f32) {
        self.0.collect(doc, score);
    }
    fn min_competitive_score(&self) -> Option<f32> {
        self.0.min_competitive_score()
    }
    fn score_mode(&self) -> crate::collector::ScoreMode {
        self.0.score_mode()
    }
    fn pruning_threshold(&self) -> Option<f32> {
        self.0.pruning_threshold()
    }
    fn constant_score_hits_needed(&self) -> Option<u64> {
        self.0.constant_score_hits_needed()
    }
    fn count_losing_hits(&mut self, n: u64, score: f32) -> bool {
        self.0.count_losing_hits(n, score)
    }
    fn add_hits(&mut self, n: u64) -> bool {
        self.0.add_hits(n)
    }
    fn collect_many(&mut self, docs: &[i32], scores: &[f32], doc_base: i32) -> usize {
        self.0.collect_many(docs, scores, doc_base)
    }
    fn collect_range(&mut self, min: i32, max: i32, score: f32) {
        self.0.collect_range(min, max, score);
    }
}

/// `TimeLimitingBulkScorer.INTERVAL`: the first window's width in documents.
pub(super) const TIME_LIMIT_INTERVAL: i32 = 100;

/// `TimeLimitingBulkScorer.score`: [`score_segment`] a window of documents
/// at a time, the window growing by half each step, the deadline checked
/// before each one. Returns `true` when the deadline stopped it
/// (`TimeExceededException`, which `IndexSearcher` turns into partial
/// results); what was collected before that stands.
pub(crate) fn score_segment_with_deadline<C: ScoringCollector + ?Sized>(
    bulk: &mut Bulk<'_>,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max_doc: Option<i32>,
    deadline: std::time::Instant,
) -> Result<bool> {
    score_segment_time_limited(bulk, mode, live_docs, collector, max_doc, || {
        std::time::Instant::now() >= deadline
    })
}

/// `TimeLimitingBulkScorer.score` over the whole segment with any
/// `QueryTimeout.shouldExit`: asked once before each window, the first
/// window [`TIME_LIMIT_INTERVAL`] documents wide and each next one half as
/// wide again, starting where the wrapped bulk scorer said the last one
/// ended. Returns `true` when `should_exit` stopped it
/// (`TimeExceededException`); what was collected before that stands.
/// Under the asserting searcher each window goes through one
/// `AssertingBulkScorer`, which the time-limiting scorer wraps in Java.
pub(crate) fn score_segment_time_limited<C: ScoringCollector + ?Sized>(
    bulk: &mut Bulk<'_>,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max_doc: Option<i32>,
    mut should_exit: impl FnMut() -> bool,
) -> Result<bool> {
    tell_max_doc(bulk, max_doc);
    #[cfg(any(test, feature = "asserting"))]
    let mut asserting = super::asserting::AssertingBulk::installed(max_doc);
    #[cfg(not(any(test, feature = "asserting")))]
    let _ = max_doc;
    let (mut min, max) = (0i32, NO_MORE_DOCS);
    let mut interval = TIME_LIMIT_INTERVAL;
    while min < max {
        // `MathUtil.unsignedMin(min + interval, max)`: an overflowing sum
        // is a huge unsigned value, so `max` wins.
        let new_max = min.checked_add(interval).map_or(max, |m| m.min(max));
        let grown = interval.saturating_add(interval >> 1);
        if interval < grown {
            interval = grown;
        }
        if should_exit() {
            return Ok(true);
        }
        #[cfg(any(test, feature = "asserting"))]
        if let Some(asserting) = asserting.as_mut() {
            let collector: &mut dyn ScoringCollector = &mut AsDyn(&mut *collector);
            min = asserting.score(bulk, mode, live_docs, collector, min, new_max)?;
            continue;
        }
        min = bulk.score(mode, live_docs, collector, min, new_max)?;
    }
    Ok(false)
}

/// [`score_segment`] over the documents below `end` only.
pub(crate) fn score_segment_below<C: ScoringCollector + ?Sized>(
    bulk: &mut Bulk<'_>,
    mode: Mode,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    end: i32,
) -> Result<()> {
    bulk.score(mode, live_docs, collector, 0, end)?;
    Ok(())
}

/// How many windows [`Bulk::ReqScorerOpt`] scored, per thread, for a test
/// that must show the path is taken.
#[cfg(test)]
pub(crate) mod test_only_req_scorer_opt {
    use std::cell::Cell;

    thread_local! {
        static WINDOWS: Cell<u64> = const { Cell::new(0) };
    }

    pub(crate) fn record() {
        WINDOWS.with(|w| w.set(w.get() + 1));
    }

    pub(crate) fn take() -> u64 {
        WINDOWS.with(|w| w.replace(0))
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use crate::exec::leaf::DocList;

    // Terms of one field share their norm: a conjunction scoring every match
    // reads it once per match and scores exactly as each term reading its
    // own. The field has no norm for some documents, so its norms are sparse.
    #[test]
    fn a_conjunction_of_one_field_reads_each_norm_once() -> Result<()> {
        use crate::directory_reader::DirectoryReader;
        use crate::query::TermQuery;
        use lucene_index::document::{Document, Store, TextField};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;

        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..6000 {
                let mut d = Document::new();
                if i % 5 != 0 {
                    let mut body = String::from("red blue ");
                    for _ in 0..i % 7 {
                        body.push_str("pad ");
                    }
                    if i % 3 == 0 {
                        body.push_str("red ");
                    }
                    d.add(TextField::new("body", body, Store::No));
                } else {
                    d.add(TextField::new("other", "red blue", Store::No));
                }
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segs = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_owned()]).unwrap();
        let ctx = crate::function::leaf_context(&segs[0], Some(&norms[0]), None, None);
        let term = |t: &str| Clause::Term(TermQuery::new("body", t));
        let q = BooleanQuery {
            must: vec![term("red"), term("blue")],
            ..Default::default()
        };
        let mut reference = bulk_boolean_tree(&ctx, &q, 1.5, Mode::Complete)?.unwrap();
        let mut expected = crate::TopDocsCollector::with_total_hits_threshold(25, u64::MAX);
        reference.score(Mode::Complete, None, &mut expected, 0, 6000)?;
        crate::bulk_scorer::shared_norm_reads::take();
        let mut bulk = bulk_boolean_own(&ctx, &q, 1.5, Mode::TopScores)?.unwrap();
        assert_eq!(bulk.kind(), "conjunction");
        let mut actual = crate::TopDocsCollector::with_total_hits_threshold(25, u64::MAX);
        bulk.score(Mode::TopScores, None, &mut actual, 0, 6000)?;
        assert_eq!(actual.top_docs(), expected.top_docs());
        assert_eq!(actual.total_hits(), expected.total_hits());
        // Every match (4,800 documents have the field) was scored from one
        // norm lookup, not one per term.
        assert_eq!(crate::bulk_scorer::shared_norm_reads::take(), 4800);
        Ok(())
    }

    #[test]
    fn rewritten_term_filter_resumes_with_deletions_and_competitive_scores() -> Result<()> {
        use crate::directory_reader::DirectoryReader;
        use crate::query::TermQuery;
        use lucene_index::document::{Document, Store, TextField};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;

        let dir = lucene_store::ByteBuffersDirectory::new();
        let mut live = FixedBitSet::new(9000);
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..9000 {
                let mut body = String::from("all ");
                if i % 3 != 0 {
                    body.push_str("red repeated repeated ");
                }
                if i % 4 == 0 {
                    body.push_str("blue ");
                }
                if i % 101 == 0 {
                    body.push_str("rare ");
                }
                if i % 2 == 0 {
                    body.push_str("permit ");
                }
                if i % 7 != 0 {
                    live.set(i);
                }
                let mut d = Document::new();
                d.add(TextField::new("body", body, Store::No));
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segs = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_owned()]).unwrap();
        let ctx = crate::function::leaf_context(&segs[0], Some(&norms[0]), None, None);
        let term = |t: &str| Clause::Term(TermQuery::new("body", t));
        for (filter, other) in [
            ("rare", "blue"),
            ("rare", "repeated"),
            ("permit", "repeated"),
            ("permit", "blue"),
            ("permit", "rare"),
            ("permit", "missing"),
        ] {
            let inner = BooleanQuery {
                should: vec![term("red"), term(other)],
                minimum_should_match: 1,
                ..Default::default()
            };
            let q = BooleanQuery {
                must: vec![Clause::Boolean(Box::new(inner))],
                filter: vec![term(filter)],
                ..Default::default()
            };
            // The search runs the rewritten query: rule 13 inlines the lone
            // MUST's SHOULDs beside the filter.
            let searched = match Clause::Boolean(Box::new(q.clone())).rewrite() {
                Clause::Boolean(b) => *b,
                other => unreachable!("{other:?}"),
            };
            let mut reference = bulk_boolean_tree(&ctx, &q, 1.5, Mode::Complete)?.unwrap();
            let mut expected = crate::TopDocsCollector::with_total_hits_threshold(19, u64::MAX);
            reference.score(Mode::Complete, Some(&live), &mut expected, 0, 9000)?;
            for threshold in [0, 100, 10000] {
                let mut actual = crate::TopDocsCollector::with_total_hits_threshold(19, threshold);
                let mut bulk = bulk_boolean_own(&ctx, &searched, 1.5, Mode::TopScores)?.unwrap();
                for (min, max) in [(0, 103), (103, 4163), (4163, 9000)] {
                    bulk.score(Mode::TopScores, Some(&live), &mut actual, min, max)?;
                }
                assert_eq!(actual.top_docs(), expected.top_docs());
                if threshold == 10000 {
                    assert_eq!(actual.total_hits(), expected.total_hits());
                }
            }
        }
        Ok(())
    }

    // `+(a b) #range`, the commonest OpenSearch search (`must: match`,
    // `filter: range`), runs as the filtered `MaxScore` of `a b #range`
    // (`BooleanQuery.rewrite`'s inlining): once the threshold is reached it
    // skips documents that cannot compete, where the nested form scored every
    // filtered match (0.17-0.48x of Lucene at the 10k hit threshold).
    #[test]
    fn a_lone_must_disjunction_beside_a_range_filter_prunes_like_lucene() -> Result<()> {
        use crate::directory_reader::DirectoryReader;
        use crate::query::{PointsRangeQuery, TermQuery};
        use lucene_index::document::{Document, LongPoint, Store, TextField};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;

        let dir = lucene_store::ByteBuffersDirectory::new();
        let mut live = FixedBitSet::new(9000);
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..9000 {
                let mut body = String::from("all ");
                if i % 3 != 0 {
                    body.push_str("red ");
                }
                if i % 4 == 0 {
                    body.push_str("blue blue ");
                }
                if i % 11 == 0 {
                    body.push_str("green green green ");
                }
                if i % 7 != 0 {
                    live.set(i);
                }
                let mut d = Document::new();
                d.add(TextField::new("body", body, Store::No));
                d.add(LongPoint::new("day", &[(i % 365) as i64]).unwrap());
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segs = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_owned()]).unwrap();
        let ctx = crate::function::leaf_context(&segs[0], Some(&norms[0]), None, None);
        let term = |t: &str| Clause::Term(TermQuery::new("body", t));
        for (terms, must_not) in [
            (vec!["red", "blue"], None),
            (vec!["red", "blue", "green"], None),
            (vec!["red", "green"], Some("blue")),
        ] {
            let inner = BooleanQuery {
                should: terms.iter().map(|t| term(t)).collect(),
                ..Default::default()
            };
            let q = BooleanQuery {
                must: vec![Clause::Boolean(Box::new(inner))],
                filter: vec![Clause::PointsRange(PointsRangeQuery::new("day", 30, 300))],
                must_not: must_not.map(term).into_iter().collect(),
                ..Default::default()
            };
            let searched = match Clause::Boolean(Box::new(q.clone())).rewrite() {
                Clause::Boolean(b) => *b,
                other => unreachable!("{other:?}"),
            };
            let mut reference = bulk_boolean_tree(&ctx, &q, 1.5, Mode::Complete)?.unwrap();
            let mut expected = crate::TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
            reference.score(Mode::Complete, Some(&live), &mut expected, 0, 9000)?;
            let all = expected.total_hits().value;
            assert!(all > 3000, "{all} filtered matches");
            for threshold in [0, 100, 10000] {
                let mut actual = crate::TopDocsCollector::with_total_hits_threshold(10, threshold);
                // The search runs the rewritten query: rule 13 inlines the
                // lone MUST's SHOULDs beside the filter.
                let mut bulk = bulk_boolean_own(&ctx, &searched, 1.5, Mode::TopScores)?.unwrap();
                let kind = bulk.kind();
                let want = if must_not.is_some() {
                    "req_excl"
                } else {
                    "filtered_disjunction"
                };
                assert_eq!(kind, want, "{terms:?}");
                for (min, max) in [(0, 103), (103, 4163), (4163, 9000)] {
                    bulk.score(Mode::TopScores, Some(&live), &mut actual, min, max)?;
                }
                assert_eq!(
                    actual.top_docs(),
                    expected.top_docs(),
                    "{terms:?} {threshold}"
                );
                let counted = actual.total_hits().value;
                if threshold < all {
                    // Documents that cannot compete were never collected.
                    assert!(
                        counted < all - all / 4,
                        "{terms:?} {threshold}: {counted} of {all}"
                    );
                } else {
                    assert_eq!(actual.total_hits(), expected.total_hits());
                }
            }
        }
        Ok(())
    }

    #[derive(Default)]
    struct Hits(Vec<(i32, f32)>);

    impl ScoringCollector for Hits {
        fn collect(&mut self, doc_id: i32, score: f32) {
            self.0.push((doc_id, score));
        }
    }

    #[test]
    fn dismax_resumes_without_reusing_scores_from_the_previous_window() -> Result<()> {
        let child = |docs, scores| (Bulk::scorer(Box::new(DocList::new(docs, scores))), 0);
        let subs = vec![
            child(
                vec![0, 1, 64, 4096, 4097, 8200],
                vec![10., 9., 4., 2., 1., 3.],
            ),
            child(vec![1, 64, 4096, 4098, 8200], vec![3., 8., 7., 0., 6.]),
        ];
        let mut bulk = Bulk::DisMaxOf(Box::new(DisMaxOf::new(subs, Some(8201))));
        assert_eq!(bulk.kind(), "dismax_of");
        assert_eq!(bulk.cost(), 11);
        let mut live = FixedBitSet::new(8201);
        live.set_range(0, 8201);
        live.clear(64);
        let mut hits = Hits::default();
        // Start at 1 so that 4097 occupies the same slot in the next window.
        let next = bulk.score(Mode::TopScores, Some(&live), &mut hits, 1, 4100)?;
        assert_eq!(next, 8200);
        assert_eq!(hits.0, [(1, 9.), (4096, 7.), (4097, 1.), (4098, 0.)]);
        hits.0.clear();
        assert_eq!(
            bulk.score(Mode::TopScores, Some(&live), &mut hits, next, NO_MORE_DOCS)?,
            NO_MORE_DOCS
        );
        assert_eq!(hits.0, [(8200, 6.)]);
        Ok(())
    }

    #[test]
    fn top_scores_dismax_filters_after_selecting_its_bulk_children() -> Result<()> {
        use crate::exec::cache::{CachedScorer, CachedSet};
        use crate::query::{DisjunctionMaxQuery, MatchAllDocsQuery, TermQuery};
        let fields = lucene_codecs::blocktree::BlockTreeFields::default();
        let ctx = LeafContext {
            fields: &fields,
            doc_in: None,
            pos_in: None,
            pay_in: None,
            live_docs: None,
            points: None,
            norms: None,
            global: None,
            max_doc: Some(5),
            cache: None,
            reader: None,
            similarity: None,
        };
        let all = Clause::MatchAllDocs(MatchAllDocsQuery::new(5));
        let missing = Clause::Term(TermQuery::new("absent", "word"));
        let dismax =
            |b| Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new([all.clone(), b], 0.)));
        let single = bulk_clause(&ctx, &dismax(missing), 2., Mode::TopScores)?.unwrap();
        assert_ne!(single.kind(), "dismax_of");
        let pair = bulk_clause(&ctx, &dismax(all.clone()), 2., Mode::TopScores)?.unwrap();
        assert_eq!(pair.kind(), "dismax_of");
        let mut bits = FixedBitSet::new(5);
        bits.set(1);
        bits.set(4);
        let filter = CachedScorer::new(std::sync::Arc::new(CachedSet::Bits {
            bits,
            cardinality: 2,
        }));
        let mut filtered = Bulk::Filtered(Box::new(pair), Box::new(filter));
        assert_eq!(filtered.kind(), "filtered");
        assert_eq!(filtered.cost(), 2);
        let mut hits = Hits::default();
        assert_eq!(
            filtered.score(Mode::TopScores, None, &mut hits, 0, NO_MORE_DOCS)?,
            NO_MORE_DOCS
        );
        assert_eq!(hits.0, [(1, 2.), (4, 2.)]);
        Ok(())
    }
}
