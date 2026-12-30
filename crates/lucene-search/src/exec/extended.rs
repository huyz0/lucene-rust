//! Per-segment scorers for [`crate::extended_query`]: each query's
//! `Weight.scorerSupplier`, reading the reader-wide statistics its
//! constructor would have gathered from [`crate::GlobalStats`] (or, with none
//! gathered, from the segment itself -- a single-segment search, where they
//! are the same).
//!
//! Every scorer here scores through [`crate::similarities`]: under the
//! default similarity that is [`crate::similarities::Bm25Similarity`]'s
//! `SimScorer`, the same `BM25Scorer` arithmetic the fast path computes.
//! Bounds are `MaxScoreCache.globalMaxScore`'s (`score(Float.MAX_VALUE, 1)`)
//! rather than merged impacts; a looser bound only means less pruning.

use std::ops::ControlFlow;
use std::sync::Arc;

use lucene_codecs::blocktree::{BlockTreeFields, SeekedTerm, TermWalk};
use lucene_codecs::postings::{Impact, LazyDocsCursor, PostingsFlags};

use super::build::{self, Child, LeafContext};
use super::disi_approx::{DisiApprox, DisiSub};
use super::leaf::{DocList, TermScorer};
use super::{BoxScorer, Mode, Scorer, NO_MORE_DOCS};
use crate::bulk_scorer::TermLeg;
use crate::extended_query::*;
use crate::field_norms::FieldNormsCursor;
use crate::query::{
    BooleanQuery, Clause, ConstantScoreQuery, MultiPhraseQuery, PhraseQuery, TermQuery,
};
use crate::similarities::{
    Bm25Similarity, CollectionStatistics, SimScorer, Similarity, TermStatistics,
};
use crate::{blocktree, sloppy_phrase, CollectionStats, Result};

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

/// `IndexSearcher.getSimilarity().scorer(...)`: the searcher's similarity, or
/// the default BM25 when the caller runs the fast path.
pub(crate) fn sim_scorer(
    ctx: &LeafContext<'_>,
    field: &str,
    boost: f32,
    collection: &CollectionStatistics,
    terms: &[TermStatistics],
) -> Arc<dyn SimScorer> {
    match ctx.similarity {
        Some(s) => s.scorer(field, boost, collection, terms),
        None => Bm25Similarity::default().scorer(field, boost, collection, terms),
    }
}

/// One term's reader-wide statistics with its field's (`docFreq` `0` when the
/// term is absent everywhere); `None` when no segment has the field. The
/// statistics pass records an entry for every term these queries name
/// ([`collect_terms`]); without one, this segment's own counters.
pub(crate) fn term_entry(
    ctx: &LeafContext<'_>,
    field: &str,
    term: &[u8],
) -> Result<Option<CollectionStats>> {
    if let Some(g) = ctx.global.and_then(|g| g.term(field, term)) {
        return Ok(Some(*g));
    }
    let Some(ft) = ctx.fields.field(field) else {
        return Ok(None);
    };
    let (doc_freq, total_term_freq) = match ft.try_seek_exact(term)? {
        Some(s) => (i64::from(s.doc_freq), s.total_term_freq),
        None => (0, 0),
    };
    Ok(Some(CollectionStats {
        doc_freq,
        doc_count: i64::from(ft.doc_count),
        total_term_freq,
        max_doc: i64::from(ctx.max_doc.unwrap_or(0)),
        sum_total_term_freq: ft.sum_total_term_freq,
        sum_doc_freq: ft.sum_doc_freq,
    }))
}

/// `searcher.collectionStatistics(field)` from an entry: `null` (here
/// `None`) when no document has the field.
pub(crate) fn collection_of(entry: &CollectionStats) -> Option<CollectionStatistics> {
    (entry.doc_count > 0).then(|| entry.collection_statistics())
}

/// The term's postings cursor in this segment, `None` when absent. `mode`
/// picks what `TermsEnum.impacts`/`postings(FREQS)` would decode.
fn cursor<'a>(
    ctx: &LeafContext<'a>,
    field: &str,
    term: &[u8],
    flags: PostingsFlags,
) -> Result<Option<(LazyDocsCursor<'a>, SeekedTerm)>> {
    let Some(doc_in) = ctx.doc_in else {
        return Ok(None);
    };
    let Some(ft) = ctx.fields.field(field) else {
        return Ok(None);
    };
    let seeked = match ctx
        .global
        .and_then(|g| g.term_state(field, term, ctx.fields))
    {
        Some(found) => found,
        None => ft.seek_term_state(term)?,
    };
    let Some(seeked) = seeked else {
        return Ok(None);
    };
    Ok(Some((
        ft.lazy_postings_for(&seeked, doc_in, flags)?,
        seeked,
    )))
}

fn scoring_flags(mode: Mode) -> PostingsFlags {
    if mode == Mode::TopScores {
        PostingsFlags::Freqs
    } else {
        PostingsFlags::FreqsNoImpacts
    }
}

pub(crate) fn norms_cursor<'a>(
    ctx: &LeafContext<'a>,
    field: &str,
) -> Option<FieldNormsCursor<'a, 'a>> {
    // Norms that cannot be built score as a field without norms.
    super::build::leaf_norms_cursor(ctx, field).ok().flatten()
}

fn pe(e: lucene_codecs::postings::Error) -> crate::Error {
    blocktree::Error::Postings(e).into()
}

/// The terms and fields a query here scores from, for the statistics pass:
/// `(field, term)` pairs whose reader-wide statistics it must gather.
pub(crate) fn collect_terms(q: &ExtendedQuery, out: &mut Vec<(String, Vec<u8>)>) {
    match q {
        ExtendedQuery::Synonym(s) => {
            for (t, _) in &s.terms {
                out.push((s.field.clone(), t.clone()));
            }
        }
        ExtendedQuery::CombinedField(c) => {
            for (f, _, t) in c.field_terms() {
                out.push((f.to_string(), t.to_vec()));
            }
        }
        ExtendedQuery::Blended(b) => {
            for (f, t, _) in &b.terms {
                out.push((f.clone(), t.clone()));
            }
        }
        ExtendedQuery::NGramPhrase(n) => {
            for t in &n.rewrite().terms {
                out.push((n.phrase.field.clone(), t.clone()));
            }
        }
        // `SpanWeight.buildSimWeight`: the terms the weight takes its
        // statistics from (and a not query's exclude side, built too).
        ExtendedQuery::Span(q) => crate::spans::all_terms(q, out),
        // `TermAutomatonWeight`: every term the automaton names.
        ExtendedQuery::TermAutomaton(q) => {
            for t in q.terms() {
                out.push((q.field().to_string(), t.to_vec()));
            }
        }
        _ => {}
    }
}

/// The terms of a multi-phrase, for the statistics pass.
pub(crate) fn collect_multi_phrase_terms(q: &MultiPhraseQuery, out: &mut Vec<(String, Vec<u8>)>) {
    for alts in &q.term_arrays {
        for t in alts {
            out.push((q.field.clone(), t.clone()));
        }
    }
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// `Weight.scorerSupplier(...).get(...)` for an extended query; `None` when
/// it matches nothing in this segment.
pub(crate) fn build<'a>(
    ctx: &LeafContext<'a>,
    q: &ExtendedQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    match q {
        ExtendedQuery::Synonym(s) => synonym(ctx, s, boost, mode, top_level),
        ExtendedQuery::CombinedField(c) => combined_field(ctx, c, boost, mode),
        ExtendedQuery::NGramPhrase(n) => {
            build::build(ctx, &Clause::Phrase(n.rewrite()), boost, mode, top_level)
        }
        ExtendedQuery::MultiTerm(m) => multi_term(ctx, m, boost, mode, top_level),
        ExtendedQuery::Blended(b) => blended(ctx, b, boost, mode, top_level),
        ExtendedQuery::IndriAnd(i) => indri_and(ctx, i, boost, mode),
        ExtendedQuery::LogOddsFusion(l) => log_odds(ctx, l, boost, mode),
        ExtendedQuery::BayesianScore(b) => bayesian(ctx, b, boost, mode, top_level),
        ExtendedQuery::DocAndScore(d) => doc_and_score(ctx, d, boost, mode),
        ExtendedQuery::NumericDocValuesRange(r) => {
            super::ranges::numeric_range(ctx, r, boost, mode)
        }
        ExtendedQuery::IndexSortRange(r) => {
            super::ranges::index_sort_range(ctx, r, boost, mode, top_level)
        }
        ExtendedQuery::PointRange(r) => super::ranges::point_range(ctx, r, boost, mode),
        ExtendedQuery::PointInSet(r) => super::ranges::point_in_set(ctx, r, boost, mode),
        ExtendedQuery::IndexOrDocValues(q) => {
            index_or_doc_values(ctx, q, boost, mode, top_level, None)
        }
        ExtendedQuery::Document(d) => super::ranges::document(ctx, d, boost, mode),
        ExtendedQuery::ToParentBlockJoin(q) => super::join::to_parent(ctx, q, boost, mode),
        ExtendedQuery::ToChildBlockJoin(q) => super::join::to_child(ctx, q, boost, mode),
        ExtendedQuery::ParentChildrenBlockJoin(q) => {
            super::join::parent_children(ctx, q, boost, mode)
        }
        ExtendedQuery::ParentsChildrenBlockJoin(q) => {
            super::join::parents_children(ctx, q, boost, mode)
        }
        ExtendedQuery::TermsIncludingScore(q) => {
            super::query_join::terms_including_score(ctx, q, boost, mode, top_level)
        }
        ExtendedQuery::GlobalOrdinals(q) => super::query_join::global_ordinals(ctx, q, boost, mode),
        ExtendedQuery::GlobalOrdinalsWithScore(q) => {
            super::query_join::global_ordinals_with_score(ctx, q, boost, mode)
        }
        ExtendedQuery::PointInSetIncludingScore(q) => {
            super::query_join::point_in_set_including_score(ctx, q, boost)
        }
        ExtendedQuery::Function(q) => super::function::function_query(ctx, q, boost),
        ExtendedQuery::FunctionRange(q) => super::function::function_range(ctx, q),
        ExtendedQuery::FunctionMatch(q) => super::function::function_match(ctx, q, boost, mode),
        ExtendedQuery::Substring(q) => super::substring::substring(ctx, q, boost, mode),
        ExtendedQuery::Interval(q) => super::intervals::interval(ctx, q, boost, mode),
        ExtendedQuery::Span(q) => super::spans::span_node(ctx, q, boost, mode, top_level),
        ExtendedQuery::Covering(q) => {
            crate::sandbox::search::covering::scorer(ctx, q, boost, mode, top_level)
        }
        ExtendedQuery::TermAutomaton(q) => {
            crate::sandbox::search::term_automaton::scorer(ctx, q, boost, mode, top_level)
        }
        ExtendedQuery::PhraseWildcardWeight(q) => {
            crate::sandbox::search::phrase_wildcard::scorer(ctx, q, boost, mode)
        }
        // `PhraseWildcardQuery.createWeight` expands its multi-terms over
        // the whole reader.
        ExtendedQuery::MoreLikeThisHighlight(_) => Err(crate::Error::IllegalState(
            "MoreLikeThisQuery is only highlighted here".into(),
        )),
        ExtendedQuery::MultiPhrasePrefix(_) => Err(crate::Error::IllegalState(
            "MultiPhrasePrefixQuery must be rewritten against the searcher \
             (rescorer::rewrite_rescore_clauses) before it is searched"
                .into(),
        )),
        ExtendedQuery::VisitOnly(_) | ExtendedQuery::Visited(_) => Err(crate::Error::IllegalState(
            "a visit-only query is only highlighted".into(),
        )),
        ExtendedQuery::PhraseWildcard(_) => Err(crate::Error::IllegalState(
            "PhraseWildcardQuery must be rewritten against the searcher \
             (rescorer::rewrite_rescore_clauses) before it is searched"
                .into(),
        )),
        ExtendedQuery::FunctionScore(q) => {
            super::function::function_score(ctx, q, boost, mode, top_level)
        }
        #[cfg(any(test, feature = "asserting"))]
        ExtendedQuery::Test(q) => super::test_queries::build(ctx, q, boost, mode, top_level),
        // `CommonTermsQuery` has no weight of its own: `rewrite(searcher)`
        // turns it into the boolean of its rare and frequent terms first.
        ExtendedQuery::CommonTerms(_) => Err(crate::Error::IllegalState(
            "CommonTermsQuery must be rewritten against the searcher \
             (rescorer::rewrite_rescore_clauses) before it is searched"
                .into(),
        )),
        // So has `MoreLikeThisQuery`: its rewrite finds the text's
        // interesting terms.
        ExtendedQuery::MoreLikeThis(_) | ExtendedQuery::MoreLikeThisSearch(_) => {
            Err(crate::Error::IllegalState(
                "MoreLikeThisQuery must be rewritten against the searcher \
                 (rescorer::rewrite_rescore_clauses) before it is searched"
                    .into(),
            ))
        }
        // And `FuzzyLikeThisQuery`: its rewrite finds the tokens' variants.
        ExtendedQuery::FuzzyLikeThis(_) => Err(crate::Error::IllegalState(
            "FuzzyLikeThisQuery must be rewritten against the searcher \
             (rescorer::rewrite_rescore_clauses) before it is searched"
                .into(),
        )),
        ExtendedQuery::LateJoin(_) => Err(crate::Error::IllegalState(
            "LateParsingQuery must be resolved against the searcher \
             (join::resolve_late_joins) before it is searched"
                .into(),
        )),
        // `RescoreTopNQuery` has no weight of its own: `rewrite(searcher)`
        // turns it into a `DocAndScoreQuery` first.
        ExtendedQuery::RescoreTopN(_) => Err(crate::Error::IllegalState(
            "RescoreTopNQuery must be rewritten against the searcher \
             (rescorer::rewrite_rescore_clauses) before it is searched"
                .into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// IndexOrDocValuesQuery
// ---------------------------------------------------------------------------

/// Whether a side of an `IndexOrDocValuesQuery` has a `ScorerSupplier` in this
/// segment -- `Weight.scorerSupplier` returning `null` for a field the segment
/// does not index that way -- and, for the index side, its `cost()`.
pub(crate) enum Supplier {
    /// No scorer supplier: the whole query matches nothing here.
    Absent,
    /// A supplier; its cost when it can be had without building the scorer
    /// (`PointRangeQuery`'s `estimateDocCount`, for the native long range
    /// too), `None` otherwise.
    Present(Option<i64>),
}

/// The index side's supplier and `cost()`.
pub(crate) fn index_side(ctx: &LeafContext<'_>, clause: &Clause) -> Result<Supplier> {
    if let Clause::PointsRange(q) = clause {
        // The one-dimensional long `PointRangeQuery` it stands for.
        if q.min > q.max {
            return Ok(Supplier::Absent);
        }
        let points = PointRangeQuery {
            field: q.field.clone(),
            num_dims: 1,
            bytes_per_dim: 8,
            lower: crate::extended_query::long_bytes(q.min).to_vec(),
            upper: crate::extended_query::long_bytes(q.max).to_vec(),
        };
        return super::ranges::point_range_cost(ctx, &points);
    }
    let Clause::Extended(e) = clause else {
        return Ok(Supplier::Present(None));
    };
    match e.as_ref() {
        ExtendedQuery::PointRange(q) => super::ranges::point_range_cost(ctx, q),
        ExtendedQuery::PointInSet(q) => Ok(match ctx.points {
            Some(p)
                if p.field_number(&q.field)
                    .is_some_and(|n| !super::ranges::point_set_disjoint(p, n, q)) =>
            {
                Supplier::Present(None)
            }
            _ => Supplier::Absent,
        }),
        _ => Ok(Supplier::Present(None)),
    }
}

/// Whether the doc-values side has a supplier: a doc-values query over a
/// field this segment has no doc values for has none.
fn dv_side_present(ctx: &LeafContext<'_>, clause: &Clause) -> Result<bool> {
    let field = match clause {
        Clause::Extended(e) => match e.as_ref() {
            ExtendedQuery::NumericDocValuesRange(q) => &q.field,
            _ => return Ok(true),
        },
        _ => return Ok(true),
    };
    let Some(reader) = ctx.reader else {
        return Err(crate::Error::MissingSegmentReader(field.to_string()));
    };
    Ok(reader
        .field_infos()
        .field_by_name(field)
        .is_some_and(|fi| fi.doc_values_type != lucene_codecs::field_infos::DocValuesType::None))
}

/// `IndexOrDocValuesQuery`'s `ScorerSupplier`: `get(leadCost)` with the lead
/// cost of the boolean it is a clause of, or -- `lead_cost` `None`, the query
/// run alone -- `bulkScorer()`, which always takes the index side.
pub(crate) fn index_or_doc_values<'a>(
    ctx: &LeafContext<'a>,
    q: &IndexOrDocValuesQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
    lead_cost: Option<i64>,
) -> Result<Option<BoxScorer<'a>>> {
    let Supplier::Present(cost) = index_side(ctx, &q.index_query)? else {
        return Ok(None);
    };
    if !dv_side_present(ctx, &q.dv_query)? {
        return Ok(None);
    }
    let plan = match lead_cost {
        None => crate::doc_value_query::IndexOrDocValuesPlan::Index,
        Some(lead) => crate::doc_value_query::plan_index_or_doc_values(cost, lead),
    };
    let side = match plan {
        crate::doc_value_query::IndexOrDocValuesPlan::Index => &q.index_query,
        crate::doc_value_query::IndexOrDocValuesPlan::DocValues => &q.dv_query,
    };
    #[cfg(test)]
    IODV_PLANS.with(|p| p.borrow_mut().push(plan));
    build::build(ctx, side, boost, mode, top_level)
}

#[cfg(test)]
thread_local! {
    /// How many phrases [`eager_phrase`] resolved on this thread, for tests.
    pub(crate) static EAGER_PHRASES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// Every side [`index_or_doc_values`] chose on this thread, for tests.
    pub(crate) static IODV_PLANS: std::cell::RefCell<Vec<crate::doc_value_query::IndexOrDocValuesPlan>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

// ---------------------------------------------------------------------------
// Positions: explicit phrase offsets
// ---------------------------------------------------------------------------

/// A phrase's frequency in one document when its terms sit at explicit
/// `offsets` (`PhraseQuery.Builder.add(term, position)`), `positions[i]`
/// being slot `i`'s raw positions. An exact phrase, or a sloppy one without
/// repeated terms, only ever compares `position - offset` across slots, so
/// the positions are rebased onto the slot index and handed to the matchers
/// written for implicit offsets. A sloppy phrase with repeats also compares
/// the raw positions (`tpPos`), so it runs the matcher with the offsets.
pub(crate) fn phrase_freq_at<P: AsRef<[i32]>>(
    positions: &[P],
    offsets: &[i32],
    repeats: &sloppy_phrase::PhraseRepeats,
    slop: u32,
    scratch: &mut sloppy_phrase::SloppyScratch,
    shifted: &mut Vec<Vec<i32>>,
) -> f32 {
    // The slots' position lists as slices: on the stack for an ordinary
    // phrase, so a document's match allocates nothing.
    const STACK: usize = 8;
    let mut on_stack: [&[i32]; STACK] = [&[]; STACK];
    let on_heap: Vec<&[i32]>;
    if slop > 0 && repeats.has_rpts {
        let slices: &[&[i32]] = if positions.len() <= STACK {
            for (slot, p) in on_stack.iter_mut().zip(positions) {
                *slot = p.as_ref();
            }
            &on_stack[..positions.len()]
        } else {
            on_heap = positions.iter().map(AsRef::as_ref).collect();
            &on_heap
        };
        return sloppy_phrase::sloppy_phrase_freq_offsets_in(
            scratch, slices, repeats, slop, offsets,
        );
    }
    // Each slot's positions moved by its offset; a slot already at its own
    // index (the usual case) is read in place.
    shifted.resize_with(positions.len(), Vec::new);
    for (slot, (src, dst)) in positions.iter().zip(shifted.iter_mut()).enumerate() {
        dst.clear();
        let delta = slot as i64 - i64::from(offsets[slot]);
        if delta == 0 {
            continue;
        }
        dst.extend(src.as_ref().iter().map(|&p| {
            i32::try_from(i64::from(p) + delta).unwrap_or(if delta < 0 {
                i32::MIN
            } else {
                i32::MAX
            })
        }));
    }
    let in_place = |slot: usize| slot as i64 == i64::from(offsets[slot]);
    let slices: &[&[i32]] = if positions.len() <= STACK {
        for (slot, s) in on_stack.iter_mut().enumerate().take(positions.len()) {
            *s = if in_place(slot) {
                positions[slot].as_ref()
            } else {
                shifted[slot].as_slice()
            };
        }
        &on_stack[..positions.len()]
    } else {
        on_heap = (0..positions.len())
            .map(|slot| {
                if in_place(slot) {
                    positions[slot].as_ref()
                } else {
                    shifted[slot].as_slice()
                }
            })
            .collect();
        &on_heap
    };
    if slop == 0 {
        crate::phrase_freq_exact(slices) as f32
    } else {
        sloppy_phrase::sloppy_phrase_freq_in(scratch, slices, repeats, slop)
    }
}

/// `PhraseWeight.scorer` for a phrase with explicit positions: the streaming
/// [`super::phrase::PhraseScorer`] with the offsets, or -- when a term is a
/// pulsed singleton with no `.doc` stream to walk -- the matches resolved up
/// front. Scores through the similarity (`PhraseWeight.getStats`).
pub(crate) fn positional_phrase<'a>(
    ctx: &LeafContext<'a>,
    p: &PhraseQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    if p.terms.len() < 2 {
        // `PhraseQuery.rewrite`: one term is a `TermQuery`.
        let Some(only) = p.terms.first() else {
            return Ok(None);
        };
        let t = Clause::Term(TermQuery::new(p.field.clone(), only.clone()));
        return build::build(ctx, &t, boost, mode, false);
    }
    // `PhraseQuery.rewrite`: positions rebased to start at 0.
    let raw = p.positions();
    let first = raw[0];
    let offsets: Vec<i32> = raw.iter().map(|&x| x - first).collect();
    let slots: Vec<Vec<Vec<u8>>> = p.terms.iter().map(|t| vec![t.clone()]).collect();
    let Some(field_terms) = ctx.fields.field(&p.field) else {
        return Ok(None);
    };
    let Some(pos_in) = ctx.pos_in else {
        return Err(crate::Error::MissingPosInput);
    };
    let mut stats = Vec::with_capacity(p.terms.len());
    let mut collection = None;
    let mut found = Vec::with_capacity(p.terms.len());
    for term in &p.terms {
        let Some(s) = field_terms.try_seek_exact(term)? else {
            return Ok(None);
        };
        found.push(s);
        let Some(entry) = term_entry(ctx, &p.field, term)? else {
            return Ok(None);
        };
        collection.get_or_insert(entry.collection_statistics());
        stats.push(entry.term_statistics(term));
    }
    let Some(collection) = collection else {
        return Ok(None);
    };
    let scorer = sim_scorer(ctx, &p.field, boost, &collection, &stats);
    let repeats = sloppy_phrase::PhraseRepeats::for_phrase_positions(&p.terms, &offsets);
    if let Some(doc_in) = ctx.doc_in {
        let mut match_cost = 0.0f32;
        let mut terms = Vec::with_capacity(p.terms.len());
        for (slot, (term, s)) in p.terms.iter().zip(&found).enumerate() {
            match_cost +=
                super::phrase::term_positions_cost(i64::from(s.doc_freq), s.total_term_freq);
            let Some(cursor) = field_terms.lazy_positions(term, doc_in, pos_in)? else {
                return Ok(None);
            };
            terms.push(super::phrase::PhraseTerm {
                cursor: cursor.into(),
                slot,
                cost: i64::from(s.doc_freq),
            });
        }
        super::phrase::sort_exact_phrase_terms(&mut terms, p, &offsets);
        return Ok(Some(Box::new(
            super::phrase::PhraseScorer::new(
                terms,
                0.0,
                p.slop,
                repeats,
                norms_cursor(ctx, &p.field),
                match_cost,
                mode == Mode::TopScores,
                mode.needs_scores(),
            )
            .with_sim_scorer(scorer)
            .with_offsets(offsets),
        )));
    }
    eager_phrase(
        ctx, pos_in, &p.field, &slots, &offsets, &repeats, p.slop, &scorer, mode,
    )
}

/// A phrase's matches resolved up front, each slot a set of alternative terms
/// (one term for a `PhraseQuery`), scored `simScorer.score(freq, norm)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eager_phrase<'a>(
    ctx: &LeafContext<'a>,
    pos_in: &lucene_codecs::postings::PosInput<'a>,
    field: &str,
    slots: &[Vec<Vec<u8>>],
    offsets: &[i32],
    repeats: &sloppy_phrase::PhraseRepeats,
    slop: u32,
    scorer: &Arc<dyn SimScorer>,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    // `UnionPostingsEnum` per position over its alternatives' lazy
    // positions, the phrase's conjunction over those as its approximation:
    // only documents every position has are visited, and only their
    // positions decoded.
    // `MultiPhraseWeight`: a position without postings is no scorer.
    if slots.iter().any(Vec::is_empty) {
        return Ok(None);
    }
    if slop == 0 {
        if let Some(order) = crate::phrase_search::exact_slot_order(slots, offsets) {
            let slots: Vec<_> = order.iter().map(|&i| slots[i].clone()).collect();
            let offsets: Vec<_> = order.iter().map(|&i| offsets[i]).collect();
            return eager_phrase(
                ctx, pos_in, field, &slots, &offsets, repeats, slop, scorer, mode,
            );
        }
    }
    #[cfg(test)]
    EAGER_PHRASES.with(|n| n.set(n.get() + 1));
    if slop == 0 {
        if let Some(wide) = single_wide_slot(slots) {
            return per_alternative_phrase(
                ctx, pos_in, field, slots, wide, offsets, repeats, scorer, mode,
            );
        }
    }
    let mut sources = open_unions(ctx, pos_in, field, slots)?;
    let mut norms = norms_cursor(ctx, field);
    let mut scratch = sloppy_phrase::SloppyScratch::default();
    let mut shifted = Vec::new();
    let mut merged = Vec::new();
    let mut positions: Vec<Vec<i32>> = vec![Vec::new(); slots.len()];
    let (mut order, mut freqs, mut starts): (Vec<usize>, Vec<u64>, Vec<i32>) =
        (Vec::new(), Vec::new(), Vec::new());
    let (mut docs, mut scores) = (Vec::new(), Vec::new());
    let mut doc = phrase_approximation(&mut sources, 0)?;
    while doc != NO_MORE_DOCS {
        if ctx.live_docs.is_none_or(|l| l.get_doc(doc)) {
            for u in sources.iter_mut() {
                u.collect(doc);
            }
            // An exact phrase reads the slots rarest-in-this-document first and
            // gives up as soon as no start position survives, so the
            // positions of the others (a frequent lead term, a prefix's many
            // alternatives) are never decoded for a document that fails.
            let exact = slop == 0 && sources.len() > 1;
            order.clear();
            order.extend(0..sources.len());
            if exact {
                freqs.clear();
                freqs.extend(sources.iter().map(|u| u.freq(doc)));
                order.sort_by_key(|&k| freqs[k]);
            }
            let mut survives = true;
            for (n, &k) in order.iter().enumerate() {
                let buf = &mut positions[k];
                let split = sources[k].positions(doc, buf)?;
                // Sorted and **not** deduplicated, as `UnionPostingsEnum`'s
                // `PositionsQueue` yields them (see
                // `crate::multi_phrase_slot_positions`): the alternatives'
                // ascending runs merged.
                match sources[k].on.len() {
                    0 | 1 => {}
                    2 => merge_runs(buf, split, &mut merged),
                    _ => buf.sort_unstable(),
                }
                if exact {
                    if n == 0 {
                        starts.clear();
                        starts.extend(buf.iter().map(|&p| p.wrapping_sub(offsets[k])));
                    } else {
                        keep_starts(&mut starts, buf, offsets[k]);
                    }
                    if starts.is_empty() {
                        survives = false;
                        break;
                    }
                }
            }
            if survives {
                let freq = phrase_freq_at(
                    &positions,
                    offsets,
                    repeats,
                    slop,
                    &mut scratch,
                    &mut shifted,
                );
                if freq != 0.0 {
                    docs.push(doc);
                    if mode.needs_scores() {
                        let norm = match norms.as_mut() {
                            Some(n) => n.norm_long(doc)?.unwrap_or(1),
                            None => 1,
                        };
                        scores.push(scorer.score(freq, norm));
                    }
                }
            }
        }
        doc = phrase_approximation(&mut sources, doc.saturating_add(1))?;
    }
    if docs.is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(DocList::new(docs, scores))))
}

/// The one slot of an exact phrase that has several alternatives (a prefix
/// expanded to its terms), when the other slots are single terms none of
/// the alternatives repeats: then each alternative is a plain phrase of its
/// own ([`per_alternative_phrase`]).
fn single_wide_slot(slots: &[Vec<Vec<u8>>]) -> Option<usize> {
    if slots.len() < 2 {
        return None;
    }
    let mut wide = None;
    for (k, alts) in slots.iter().enumerate() {
        match alts.len() {
            0 => return None,
            1 => {}
            _ => wide.replace(k).is_none().then_some(())?,
        }
    }
    let wide = wide?;
    if slots[wide].len() < 8 {
        return None;
    }
    let others: Vec<&Vec<u8>> = slots
        .iter()
        .enumerate()
        .filter(|&(k, _)| k != wide)
        .flat_map(|(_, a)| a.iter())
        .collect();
    let mut distinct: Vec<&Vec<u8>> = slots[wide].iter().collect();
    distinct.sort_unstable();
    distinct.dedup();
    (distinct.len() == slots[wide].len() && slots[wide].iter().all(|t| !others.contains(&t)))
        .then_some(wide)
}

/// [`eager_phrase`] for [`single_wide_slot`]: each alternative as an ordinary
/// exact phrase led by its own (small) postings, the results merged by
/// document. A prefix's alternatives together cover far more documents than
/// any one, and a union over all of them pays per document for every
/// alternative on it.
///
/// The phrase's frequency counts its first slot's occurrences. When that is
/// the wide one, each alternative's are its own and the plain phrases'
/// frequencies add up. When it is not, two alternatives on one position
/// both match the same occurrence, which counts once: the occurrences are
/// collected and counted apart.
#[allow(clippy::too_many_arguments)]
fn per_alternative_phrase<'a>(
    ctx: &LeafContext<'a>,
    pos_in: &lucene_codecs::postings::PosInput<'a>,
    field: &str,
    slots: &[Vec<Vec<u8>>],
    wide: usize,
    offsets: &[i32],
    repeats: &sloppy_phrase::PhraseRepeats,
    scorer: &Arc<dyn SimScorer>,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    let mut found: Vec<(i32, f32)> = Vec::new();
    let distinct = wide != 0 && mode.needs_scores();
    // The first slot's matching occurrences, as `(document, index)`.
    let mut matched: Vec<(i32, usize)> = Vec::new();
    let mut scratch = sloppy_phrase::SloppyScratch::default();
    let mut shifted = Vec::new();
    let mut positions: Vec<Vec<i32>> = vec![Vec::new(); slots.len()];
    let mut starts = Vec::new();
    for alt in &slots[wide] {
        let mut lead = super::span::LeafPositions::open(ctx, pos_in, field, alt)?;
        let mut rest: Vec<(usize, super::span::LeafPositions<'a>)> = Vec::new();
        for (k, a) in slots.iter().enumerate() {
            if k != wide {
                rest.push((
                    k,
                    super::span::LeafPositions::open(ctx, pos_in, field, &a[0])?,
                ));
            }
        }
        let mut doc = lead.advance(0)?;
        // Adjacent pairs count matches in a single merge. Keep both
        // position buffers in posting order even when the wide slot is first.
        if let ([(slot, other)], [0, 1], [first, second]) =
            (&mut rest[..], offsets, &mut positions[..])
        {
            let (lead_pos, other_pos) = (first, second);
            while doc != NO_MORE_DOCS {
                if ctx.live_docs.is_none_or(|l| l.get_doc(doc)) {
                    let d = other.advance(doc)?;
                    if d == NO_MORE_DOCS {
                        break;
                    }
                    if d != doc {
                        doc = lead.advance(d)?;
                        continue;
                    }
                    lead_pos.clear();
                    other_pos.clear();
                    lead.positions_at(doc, lead_pos)?;
                    other.positions_at(doc, other_pos)?;
                    let count = if *slot == 0 {
                        crate::phrase_search::phrase_freq_exact_two_count(other_pos, lead_pos)
                    } else {
                        crate::phrase_search::phrase_freq_exact_two_count(lead_pos, other_pos)
                    };
                    if count != 0 {
                        if distinct {
                            first_slot_matches(&[&*other_pos, &*lead_pos], offsets, |i| {
                                matched.push((doc, i));
                            });
                        } else {
                            found.push((doc, count as f32));
                        }
                    }
                }
                doc = lead.next_doc(doc)?;
            }
            continue;
        }
        'docs: while doc != NO_MORE_DOCS {
            if ctx.live_docs.is_none_or(|l| l.get_doc(doc)) {
                for (_, r) in rest.iter_mut() {
                    let d = r.advance(doc)?;
                    if d == NO_MORE_DOCS {
                        break 'docs;
                    }
                    if d != doc {
                        doc = lead.advance(d)?;
                        continue 'docs;
                    }
                }
                positions[wide].clear();
                lead.positions_at(doc, &mut positions[wide])?;
                starts.clear();
                starts.extend(
                    positions[wide]
                        .iter()
                        .map(|&p| p.wrapping_sub(offsets[wide])),
                );
                for (k, r) in rest.iter_mut() {
                    positions[*k].clear();
                    r.positions_at(doc, &mut positions[*k])?;
                    keep_starts(&mut starts, &positions[*k], offsets[*k]);
                    if starts.is_empty() {
                        break;
                    }
                }
                if distinct && !starts.is_empty() {
                    first_slot_matches(&positions, offsets, |i| matched.push((doc, i)));
                } else if !starts.is_empty() {
                    let freq =
                        phrase_freq_at(&positions, offsets, repeats, 0, &mut scratch, &mut shifted);
                    if freq != 0.0 {
                        found.push((doc, freq));
                    }
                }
            }
            doc = lead.next_doc(doc)?;
        }
    }
    if distinct {
        matched.sort_unstable();
        matched.dedup();
        found.extend(
            matched
                .chunk_by(|a, b| a.0 == b.0)
                .map(|run| (run[0].0, run.len() as f32)),
        );
    }
    if found.is_empty() {
        return Ok(None);
    }
    found.sort_unstable_by_key(|&(d, _)| d);
    let mut norms = norms_cursor(ctx, field);
    let (mut docs, mut scores) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < found.len() {
        let doc = found[i].0;
        let mut freq = 0.0f32;
        while i < found.len() && found[i].0 == doc {
            freq += found[i].1;
            i += 1;
        }
        docs.push(doc);
        if mode.needs_scores() {
            let norm = match norms.as_mut() {
                Some(n) => n.norm_long(doc)?.unwrap_or(1),
                None => 1,
            };
            scores.push(scorer.score(freq, norm));
        }
    }
    Ok(Some(Box::new(DocList::new(docs, scores))))
}

/// `UnionPostingsEnum`: one position's alternative terms, a heap on their
/// current documents so that advancing touches only the alternatives behind
/// the target, however many a prefix expanded to.
struct Union<'a> {
    alts: Vec<super::span::LeafPositions<'a>>,
    heap: std::collections::BinaryHeap<std::cmp::Reverse<(i32, usize)>>,
    /// The alternatives [`Self::collect`] took off the heap for a document.
    on: Vec<usize>,
    on_doc: i32,
}

impl<'a> Union<'a> {
    fn new(mut alts: Vec<super::span::LeafPositions<'a>>) -> Result<Self> {
        let mut heap = std::collections::BinaryHeap::with_capacity(alts.len());
        for (i, alt) in alts.iter_mut().enumerate() {
            let d = alt.advance(0)?;
            if d != NO_MORE_DOCS {
                heap.push(std::cmp::Reverse((d, i)));
            }
        }
        Ok(Union {
            alts,
            heap,
            on: Vec::new(),
            on_doc: -1,
        })
    }

    /// The first document at or after `target` any alternative is on.
    fn advance(&mut self, target: i32) -> Result<i32> {
        for i in self.on.drain(..) {
            // `on_doc < target` is the caller's contract; the alternatives
            // are put back behind it by the loop below.
            self.heap.push(std::cmp::Reverse((self.on_doc, i)));
        }
        while let Some(&std::cmp::Reverse((d, i))) = self.heap.peek() {
            if d >= target {
                return Ok(d);
            }
            self.heap.pop();
            let nd = self.alts[i].advance(target)?;
            if nd != NO_MORE_DOCS {
                self.heap.push(std::cmp::Reverse((nd, i)));
            }
        }
        Ok(NO_MORE_DOCS)
    }

    /// Takes the alternatives on `doc` (the document [`Self::advance`]
    /// returned) off the heap.
    fn collect(&mut self, doc: i32) {
        self.on_doc = doc;
        while let Some(&std::cmp::Reverse((d, i))) = self.heap.peek() {
            if d != doc {
                break;
            }
            self.heap.pop();
            self.on.push(i);
        }
    }

    /// The summed frequency of the collected alternatives.
    fn freq(&self, doc: i32) -> u64 {
        self.on
            .iter()
            .fold(0u64, |n, &i| n.saturating_add(self.alts[i].freq_at(doc)))
    }

    /// The collected alternatives' positions appended to `buf` (cleared
    /// first), alternative after alternative in term order; the length of the
    /// first run when there are two.
    fn positions(&mut self, doc: i32, buf: &mut Vec<i32>) -> Result<usize> {
        buf.clear();
        self.on.sort_unstable();
        let mut split = 0;
        for (n, &i) in self.on.iter().enumerate() {
            if n == 1 {
                split = buf.len();
            }
            self.alts[i].positions_at(doc, buf)?;
        }
        Ok(split)
    }
}

fn open_unions<'a>(
    ctx: &LeafContext<'a>,
    pos_in: &lucene_codecs::postings::PosInput<'a>,
    field: &str,
    slots: &[Vec<Vec<u8>>],
) -> Result<Vec<Union<'a>>> {
    let mut sources = Vec::with_capacity(slots.len());
    for alts in slots {
        let mut slot = Vec::with_capacity(alts.len());
        for t in alts {
            slot.push(super::span::LeafPositions::open(ctx, pos_in, field, t)?);
        }
        sources.push(Union::new(slot)?);
    }
    Ok(sources)
}

/// The phrase's approximation advanced to `target`: the first document at
/// or after it on which some alternative of every position is
/// (`ConjunctionDISI` over `UnionPostingsEnum`s).
fn phrase_approximation(slots: &mut [Union<'_>], target: i32) -> Result<i32> {
    let mut target = target;
    loop {
        let mut max = target;
        for slot in slots.iter_mut() {
            let min = slot.advance(target)?;
            if min == NO_MORE_DOCS {
                return Ok(NO_MORE_DOCS);
            }
            max = max.max(min);
        }
        if max == target {
            return Ok(target);
        }
        target = max;
    }
}

/// Whether `MultiPhraseQuery`'s approximation (every position's
/// `UnionPostingsEnum`) is on `doc`: `PhraseWeight.explain`'s test between
/// its two no-matches, "no matching terms" (not on it) and "no matching
/// phrase" (on it, positions not lining up). [`multi_phrase`]'s scorer
/// visits only the documents that match, so it cannot tell them apart.
pub(crate) fn multi_phrase_approximation_on(
    ctx: &LeafContext<'_>,
    q: &MultiPhraseQuery,
    doc: i32,
) -> Result<bool> {
    let Some(pos_in) = ctx.pos_in else {
        return Err(crate::Error::MissingPosInput);
    };
    let mut sources = open_unions(ctx, pos_in, &q.field, &q.term_arrays)?;
    Ok(phrase_approximation(&mut sources, doc)? == doc)
}

/// `MultiPhraseQuery`'s weight: one position rewrites to a `BooleanQuery` of
/// `SHOULD` terms; otherwise `PhraseWeight` over `UnionPostingsEnum`s, the
/// similarity's scorer built from every present term of every position
/// (`allTermStats`, duplicates included), positions as given
/// (`MultiPhraseQuery` does not rebase them).
pub(crate) fn multi_phrase<'a>(
    ctx: &LeafContext<'a>,
    q: &MultiPhraseQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    if q.term_arrays.is_empty() {
        return Ok(None);
    }
    if q.term_arrays.len() == 1 {
        let should: Vec<Clause> = q.term_arrays[0]
            .iter()
            .map(|t| Clause::Term(TermQuery::new(q.field.clone(), t.clone())))
            .collect();
        let b = Clause::Boolean(Box::new(BooleanQuery::new().with_should(should)));
        return build::build(ctx, &b, boost, mode, false);
    }
    let mut all = Vec::new();
    let mut collection = None;
    for alts in &q.term_arrays {
        for t in alts {
            if let Some(entry) = term_entry(ctx, &q.field, t)? {
                if entry.doc_freq > 0 {
                    collection.get_or_insert(entry.collection_statistics());
                    all.push(entry.term_statistics(t));
                }
            }
        }
    }
    let Some(collection) = collection else {
        return Ok(None);
    };
    let Some(_) = ctx.fields.field(&q.field) else {
        return Ok(None);
    };
    let Some(pos_in) = ctx.pos_in else {
        return Err(crate::Error::MissingPosInput);
    };
    let scorer = sim_scorer(ctx, &q.field, boost, &collection, &all);
    let offsets = q.positions();
    let repeats =
        sloppy_phrase::PhraseRepeats::for_multi_phrase_positions(&q.term_arrays, &offsets);
    eager_phrase(
        ctx,
        pos_in,
        &q.field,
        &q.term_arrays,
        &offsets,
        &repeats,
        q.slop,
        &scorer,
        mode,
    )
}

// ---------------------------------------------------------------------------
// SynonymQuery
// ---------------------------------------------------------------------------

/// A postings cursor as a `DisiWrapper` member.
struct Member<'a> {
    cursor: LazyDocsCursor<'a>,
    cost: i64,
}

impl DisiSub for Member<'_> {
    fn doc_id(&self) -> i32 {
        self.cursor.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.cursor.next_doc().map_err(pe)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.cursor.advance(target).map_err(pe)
    }
    fn cost(&self) -> i64 {
        self.cost
    }
}

impl Member<'_> {
    fn freq(&self) -> i32 {
        self.cursor.freq().unwrap_or(1)
    }
}

fn synonym<'a>(
    ctx: &LeafContext<'a>,
    q: &SynonymQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    // `SynonymQuery.rewrite`: nothing is an empty boolean, and one unboosted
    // term is that term.
    if q.terms.is_empty() {
        return Ok(None);
    }
    if !mode.needs_scores() || (q.terms.len() == 1 && q.terms[0].1 == 1.0) {
        let should: Vec<Clause> = q
            .terms
            .iter()
            .map(|(t, _)| Clause::Term(TermQuery::new(q.field.clone(), t.clone())))
            .collect();
        let b = Clause::Boolean(Box::new(BooleanQuery::new().with_should(should)));
        return build::build(ctx, &b, boost, mode, false);
    }
    // `SynonymWeight`: the pseudo-term's docFreq is the largest, its
    // totalTermFreq the sum.
    let mut doc_freq = 0i64;
    let mut total_term_freq = 0i64;
    let mut collection = None;
    for (t, _) in &q.terms {
        if let Some(entry) = term_entry(ctx, &q.field, t)? {
            collection.get_or_insert(entry);
            if entry.doc_freq > 0 {
                doc_freq = doc_freq.max(entry.doc_freq);
                total_term_freq = total_term_freq.wrapping_add(entry.total_term_freq);
            }
        }
    }
    let Some(collection) = collection.as_ref().and_then(collection_of) else {
        return Ok(None);
    };
    if doc_freq == 0 {
        return Ok(None);
    }
    // `SynonymQuery`: `new TermStatistics(new BytesRef("synonym pseudo-term"), ...)`.
    let pseudo = TermStatistics {
        doc_freq,
        total_term_freq,
        term: Some(Arc::from(&b"synonym pseudo-term"[..])),
    };
    let scorer = sim_scorer(ctx, &q.field, boost, &collection, &[pseudo]);
    let mut members = Vec::new();
    let mut boosts = Vec::new();
    for (t, b) in &q.terms {
        if let Some((cursor, seeked)) = self::cursor(ctx, &q.field, t, scoring_flags(mode))? {
            members.push(Member {
                cursor,
                cost: i64::from(seeked.stats.doc_freq),
            });
            boosts.push(*b);
        }
    }
    if members.is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(
        FreqSumScorer::new(
            members,
            boosts,
            scorer,
            Norms::One(norms_cursor(ctx, &q.field).map(Box::new)),
            false,
        )
        .with_impacts(mode == Mode::TopScores)
        .with_windows(top_level),
    )))
}

/// `SynonymQuery.mergeImpacts`' merge of several terms' competitive
/// impacts, each ascending by norm (as `Long.compareUnsigned` orders them)
/// with rising frequencies: walking the norms in order, the running sum of
/// every list's frequency so far -- which also covers the norms a list leaves
/// implicit -- kept wherever it rises. `None` for no list.
fn merge_impacts(lists: &[Vec<Impact>]) -> Option<Vec<Impact>> {
    match lists {
        [] => None,
        [only] => Some(only.clone()),
        _ => {
            // Per list: next index, the frequency already counted.
            let mut at = vec![0usize; lists.len()];
            let mut previous = vec![0i64; lists.len()];
            let mut sum_tf = 0i64;
            let mut merged: Vec<Impact> = Vec::new();
            loop {
                // The least norm among the lists' current impacts.
                let norm = lists
                    .iter()
                    .zip(&at)
                    .filter_map(|(l, &i)| l.get(i).map(|imp| imp.norm as u64))
                    .min();
                let Some(norm) = norm else {
                    return Some(merged);
                };
                for ((l, i), prev) in lists.iter().zip(at.iter_mut()).zip(previous.iter_mut()) {
                    if let Some(imp) = l.get(*i) {
                        if imp.norm as u64 == norm {
                            sum_tf = sum_tf.saturating_add(i64::from(imp.freq) - *prev);
                            *prev = i64::from(imp.freq);
                            *i = i.saturating_add(1);
                        }
                    }
                }
                let freq = sum_tf.min(i64::from(i32::MAX)) as i32;
                if merged.last().is_none_or(|last| freq > last.freq) {
                    merged.push(Impact {
                        freq,
                        norm: norm as i64,
                    });
                }
            }
        }
    }
}

/// How a [`FreqSumScorer`] reads a document's norm.
enum Norms<'a> {
    /// The field's own norm, `1` without one.
    One(Option<Box<FieldNormsCursor<'a, 'a>>>),
    /// `MultiNormsLeafSimScorer`: the weighted sum of every field's decoded
    /// length, re-encoded -- with [`DenseMemo`] when the fields allow it.
    Multi(
        Vec<(FieldNormsCursor<'a, 'a>, f32)>,
        Option<Box<DenseMemo<'a>>>,
    ),
}

/// [`Norms::Multi`] over one or two fields whose norms are dense, one byte
/// per document: the combined norm is then a function of the fields' norm
/// bytes alone, so it is computed once per distinct pair of bytes and
/// remembered, instead of decoding, weighting, rounding and re-encoding per
/// document (`MultiNormsLeafSimScorer`'s per-document work). The value
/// remembered is exactly what [`Norms::norm`]'s arithmetic gives for that
/// pair under `advanceExact`'s rule (`batch == false`); `longValues`' rule
/// (`batch`) differs only for a document whose fields sum to exactly zero,
/// which [`DenseMemo::norm`] tells apart.
struct DenseMemo<'a> {
    bytes: [&'a [u8]; 2],
    weights: [f32; 2],
    two: bool,
    /// Per `a | b << 8`: the combined norm byte, or [`DenseMemo::UNSET`].
    memo: Box<[u16]>,
}

impl<'a> DenseMemo<'a> {
    const UNSET: u16 = u16::MAX;

    fn new(fields: &[(FieldNormsCursor<'a, 'a>, f32)]) -> Option<Box<Self>> {
        let (first, second) = match fields {
            [a] => (a, None),
            [a, b] => (a, Some(b)),
            _ => return None,
        };
        let a = first.0.dense_bytes()?;
        let b = match second {
            Some(f) => Some(f.0.dense_bytes()?),
            None => None,
        };
        Some(Box::new(DenseMemo {
            bytes: [a, b.unwrap_or(&[])],
            weights: [first.1, second.map_or(0.0, |f| f.1)],
            two: b.is_some(),
            memo: vec![Self::UNSET; if b.is_some() { 1 << 16 } else { 1 << 8 }].into_boxed_slice(),
        }))
    }

    /// [`Self::norm`] for every one of `docs` (ascending) into `out`, or
    /// `false` (with `out` unspecified) when some field's byte array does
    /// not cover the last of them.
    fn norm_batch(&mut self, docs: &[i32], batch: bool, out: &mut Vec<i64>) -> bool {
        out.clear();
        let Some(&last) = docs.last() else {
            return true;
        };
        let last = last as usize;
        if last >= self.bytes[0].len() || (self.two && last >= self.bytes[1].len()) {
            return false;
        }
        let (first, second) = (self.bytes[0], self.bytes[1]);
        if self.two {
            for &doc in docs {
                // In bounds: `doc <= last`, inside both arrays.
                let (a, b) = (first[doc as usize], second[doc as usize]);
                out.push(self.norm_of(a, b, batch));
            }
        } else {
            for &doc in docs {
                out.push(self.norm_of(first[doc as usize], 0, batch));
            }
        }
        true
    }

    /// The combined norm of `doc` under `batch`'s rule, or `None` when some
    /// field's byte array does not cover it (the general path answers).
    #[inline]
    fn norm(&mut self, doc: i32, batch: bool) -> Option<i64> {
        let a = *self.bytes[0].get(doc as usize)?;
        let b = if self.two {
            *self.bytes[1].get(doc as usize)?
        } else {
            0
        };
        Some(self.norm_of(a, b, batch))
    }

    /// The combined norm of the field bytes `a` and `b` (`0` with one field).
    #[inline(always)]
    fn norm_of(&mut self, a: u8, b: u8, batch: bool) -> i64 {
        let key = usize::from(a) | usize::from(b) << 8;
        // `key < 1 << 16` (`1 << 8` for one field, where `b` is 0): the
        // memo's length.
        let mut slot = self.memo[key];
        if slot == Self::UNSET {
            slot = self.fill(key);
        }
        let norm = i64::from(slot as u8 as i8);
        if batch && norm == 0 && self.sum(key) == 0.0 {
            // `longValues` reads 1 for a document whose weighted lengths sum to exactly zero, which
            // encodes as 0 here, as does any sum that rounds to zero: only the first reads 1.
            return 1;
        }
        norm
    }

    /// The weighted, decoded lengths of the bytes in `key`, summed.
    fn sum(&self, key: usize) -> f32 {
        let table = length_table();
        let mut acc = 0.0f32;
        acc += self.weights[0] * table[key & 0xff];
        if self.two {
            acc += self.weights[1] * table[key >> 8];
        }
        acc
    }

    /// Computes and remembers the memo slot for `key`.
    #[cold]
    #[inline(never)]
    fn fill(&mut self, key: usize) -> u16 {
        let slot = u16::from(encode_multi_norm(self.sum(key), false) as u8);
        self.memo[key] = slot;
        slot
    }
}

/// `SmallFloat.byte4ToInt` for every norm byte (`LENGTH_TABLE`).
fn length_table() -> &'static [f32; 256] {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| lucene_util::small_float::byte4_to_int(i as u8) as f32)
    })
}

impl Norms<'_> {
    /// The norm `score` reads for `doc`. `batch` is
    /// `MultiFieldNormValues.longValues`' rule (a document no field has a
    /// norm for reads `1`), `false` its `advanceExact` rule (`0`).
    /// [`Self::norm`] for every one of `docs` (ascending) into `out`.
    fn norm_batch(&mut self, docs: &[i32], batch: bool, out: &mut Vec<i64>) -> Result<()> {
        match self {
            Norms::Multi(_, Some(memo)) => {
                if memo.norm_batch(docs, batch, out) {
                    return Ok(());
                }
            }
            // One field: its cursor reads a dense or constant field for the
            // whole batch at once, a missing norm as `1` as `norm` does.
            Norms::One(Some(n)) => {
                n.norm_long_batch(docs, out)?;
                return Ok(());
            }
            _ => {}
        }
        out.clear();
        for &doc in docs {
            out.push(self.norm(doc, batch)?);
        }
        Ok(())
    }

    fn norm(&mut self, doc: i32, batch: bool) -> Result<i64> {
        match self {
            Norms::One(n) => Ok(match n {
                Some(n) => n.norm_long(doc)?.unwrap_or(1),
                None => 1,
            }),
            Norms::Multi(fields, memo) => {
                if let Some(norm) = memo.as_mut().and_then(|m| m.norm(doc, batch)) {
                    return Ok(norm);
                }
                if fields.is_empty() {
                    return Ok(1);
                }
                let table = length_table();
                let mut acc = 0.0f32;
                for (cursor, weight) in fields.iter_mut() {
                    if let Some(norm) = cursor.norm_long(doc)? {
                        acc += *weight * table[usize::from(norm as u8)];
                    }
                }
                Ok(encode_multi_norm(acc, batch))
            }
        }
    }
}

/// `MultiFieldNormValues`' value for a document whose weighted, decoded
/// lengths sum to `acc`: `SmallFloat.intToByte4(Math.round(acc))`, read back
/// as the sign-extended byte `longValue()` returns -- or `1` under `batch`
/// (`longValues`' rule) when nothing was summed.
fn encode_multi_norm(acc: f32, batch: bool) -> i64 {
    if batch && acc == 0.0 {
        return 1;
    }
    let rounded = acc.round() as i64;
    let byte = lucene_util::small_float::int_to_byte4(
        u32::try_from(rounded.clamp(0, i64::from(i32::MAX))).unwrap_or(0),
    );
    i64::from(byte as i8)
}

/// `SynonymScorer` and `CombinedFieldScorer`: a disjunction of postings whose
/// score is `simScorer.score(sum(weight * freq), norm)`, the sum folded in
/// `topList()` order.
struct FreqSumScorer<'a> {
    approx: DisiApprox<Member<'a>>,
    /// Per member: the synonym's boost or the field's weight.
    weights: Vec<f32>,
    scorer: Arc<dyn SimScorer>,
    norms: Norms<'a>,
    /// `CombinedFieldScorer.freq`'s overflow guard.
    combined: bool,
    max: f32,
    list: Vec<usize>,
    /// `SynonymWeight`'s `ImpactsDISI` (`TOP_SCORES` only): the members'
    /// impacts bound each block, and blocks that cannot reach the minimum
    /// competitive score are skipped.
    impacts: bool,
    min_competitive: f32,
    /// The last document the current shallow bound covers.
    up_to: i32,
    /// [`Self::impact_bound`]'s per-member impact lists, reused.
    impact_lists: Vec<Vec<Impact>>,
    /// [`Self::impact_bound`]'s last answer and the window it was for, with
    /// the members' level-0 block ends then: the same window over the same
    /// blocks has the same bound.
    bound_cache: Option<(i32, Vec<i32>, Option<f32>)>,
    /// A BM25 score over one field's dense norm bytes: the norm byte and
    /// `Bm25Scorer.score`'s two parts read directly, the same expression.
    bm25_dense: Option<Bm25Dense<'a>>,
    /// [`Scorer::next_docs_and_scores`]' frequencies and norms, reused.
    batch_freqs: Vec<f32>,
    batch_norms: Vec<i64>,
    /// [`window`]'s buffers, for a synonym scored without a threshold.
    window: Option<Box<window::Window>>,
}

/// [`FreqSumScorer::bm25_dense`]: the norm bytes, `Bm25Scorer`'s weight and
/// its per-norm cache.
type Bm25Dense<'a> = (&'a [u8], f32, Box<[f32; 256]>);

impl<'a> FreqSumScorer<'a> {
    fn new(
        members: Vec<Member<'a>>,
        weights: Vec<f32>,
        scorer: Arc<dyn SimScorer>,
        norms: Norms<'a>,
        combined: bool,
    ) -> Self {
        let max = if combined {
            // `CombinedFieldScorer`: `score(Float.POSITIVE_INFINITY, 1L)`.
            let m = scorer.score(f32::INFINITY, 1);
            if m.is_nan() {
                f32::INFINITY
            } else {
                m
            }
        } else {
            crate::bulk_scorer::sim_global_max(scorer.as_ref(), f32::MAX)
        };
        let bm25_dense = match (&norms, scorer.bm25_parts()) {
            (Norms::One(Some(n)), Some((w, cache))) => {
                n.dense_bytes().map(|b| (b, w, Box::new(*cache)))
            }
            _ => None,
        };
        Self {
            bm25_dense,
            batch_freqs: Vec::with_capacity(super::NEXT_DOCS_BATCH),
            batch_norms: Vec::with_capacity(super::NEXT_DOCS_BATCH),
            approx: DisiApprox::new(members, i64::MAX),
            weights,
            scorer,
            norms,
            combined,
            max,
            list: Vec::new(),
            impacts: false,
            min_competitive: 0.0,
            up_to: -1,
            impact_lists: Vec::new(),
            bound_cache: None,
            window: None,
        }
    }

    /// Prune on the members' impacts, as `SynonymWeight` does in
    /// `TOP_SCORES`.
    fn with_impacts(mut self, on: bool) -> Self {
        self.impacts = on;
        self
    }

    /// Score in windows where [`window::eligible`], when the scorer is the
    /// query's own (`top_level`): a clause of a larger query is stepped by
    /// its parent, which a window would read ahead of.
    fn with_windows(mut self, top_level: bool) -> Self {
        if top_level && !self.combined && window::eligible(&self.weights) {
            self.window = Some(Box::new(window::Window::new()));
        }
        self
    }

    /// The scores of `out.docs`, whose frequencies are in `batch_freqs`.
    fn score_batch(&mut self, out: &mut crate::bulk_scorer::DocScores) -> Result<()> {
        // A BM25 scorer's two parts, read once per batch: `Bm25Scorer.score`
        // inline, the same expression.
        let scorer = Arc::clone(&self.scorer);
        let bm25 = scorer.bm25_parts();
        // The norms in one pass once the batch is known, as `longValues`.
        self.norms
            .norm_batch(&out.docs, self.combined, &mut self.batch_norms)?;
        out.scores.extend(
            self.batch_freqs
                .iter()
                .zip(&self.batch_norms)
                .map(|(&freq, &norm)| match bm25 {
                    Some((w, cache)) => w - w / (1.0 + freq * cache[norm as u8 as usize]),
                    None => scorer.score(freq, norm),
                }),
        );
        Ok(())
    }

    /// `Impacts.getDocIdUpTo(0)` of `SynonymQuery.mergeImpacts`' lead: the
    /// smallest block boundary at or after `target` among the members.
    fn shallow(&mut self, target: i32) -> Result<i32> {
        let mut up_to = NO_MORE_DOCS;
        for m in &mut self.approx.subs {
            up_to = up_to.min(m.cursor.advance_shallow(target).map_err(pe)?);
        }
        Ok(up_to)
    }

    /// `MaxScoreCache.getMaxScore` over `SynonymQuery.mergeImpacts`' merged
    /// impacts for the window ending at `up_to`: the largest score any
    /// `(freq, norm)` pair of the merge allows, or `None` when some member
    /// that can have a document there has no impacts reaching `up_to`
    /// (`mergeImpacts`' "impacts that trigger the maximum score").
    fn impact_bound(&mut self, up_to: i32) -> Option<f32> {
        // `MaxScoreCache`: keyed by the window and the blocks it reads (a
        // member past `up_to` is keyed by its doc, which decides whether it
        // takes part).
        let key_of = |m: &Member<'_>| {
            if m.cursor.doc_id() > up_to {
                i32::MIN
            } else {
                m.cursor.level0_last_doc_id()
            }
        };
        if let Some((at, keys, bound)) = &self.bound_cache {
            if *at == up_to
                && keys.len() == self.approx.subs.len()
                && keys
                    .iter()
                    .zip(&self.approx.subs)
                    .all(|(&k, m)| k == key_of(m))
            {
                return *bound;
            }
        }
        let bound = self.impact_bound_uncached(up_to);
        let keys: Vec<i32> = self.approx.subs.iter().map(key_of).collect();
        self.bound_cache = Some((up_to, keys, bound));
        bound
    }

    fn impact_bound_uncached(&mut self, up_to: i32) -> Option<f32> {
        let mut lists = std::mem::take(&mut self.impact_lists);
        let bound = self.fill_impact_lists(up_to, &mut lists).and_then(|used| {
            let mut max = 0.0f32;
            if let [only] = &lists[..used] {
                for i in only {
                    let s = self.scorer.score(i.freq as f32, i.norm);
                    if s.is_nan() {
                        return None;
                    }
                    max = max.max(s);
                }
                return Some(max);
            }
            let merged = merge_impacts(&lists[..used])?;
            for i in &merged {
                let s = self.scorer.score(i.freq as f32, i.norm);
                if s.is_nan() {
                    return None;
                }
                max = max.max(s);
            }
            Some(max)
        });
        self.impact_lists = lists;
        bound
    }

    /// `getLevel(impacts[i], docIdUpTo)` for every member that can have a
    /// document at or before `up_to`, weighted, into `lists`; how many were
    /// filled, or `None` when some member has no impacts reaching `up_to`.
    fn fill_impact_lists(&mut self, up_to: i32, lists: &mut Vec<Vec<Impact>>) -> Option<usize> {
        let mut used = 0;
        for (m, &w) in self.approx.subs.iter_mut().zip(&self.weights) {
            if m.cursor.doc_id() > up_to {
                continue;
            }
            // `getLevel(impacts[i], docIdUpTo)`.
            let l0 = m.cursor.level0_last_doc_id();
            let l1 = m.cursor.level1_last_doc_id();
            let impacts: &[Impact] = if l0 != NO_MORE_DOCS && l0 >= up_to {
                m.cursor.level0_impacts()
            } else if l1 != NO_MORE_DOCS && l1 >= up_to {
                m.cursor.level1_impacts()
            } else {
                return None;
            };
            if impacts.is_empty() {
                return None;
            }
            if lists.len() == used {
                lists.push(Vec::new());
            }
            let list = &mut lists[used];
            list.clear();
            if w != 1.0 {
                list.extend(impacts.iter().map(|i| Impact {
                    freq: (i.freq as f32 * w).ceil() as i32,
                    norm: i.norm,
                }));
            } else {
                list.extend_from_slice(impacts);
            }
            used += 1;
        }
        (used > 0).then_some(used)
    }

    /// `ImpactsDISI.advanceTarget`: from `target`, past every block whose
    /// bound is below the minimum competitive score.
    fn competitive_target(&mut self, mut target: i32) -> Result<i32> {
        if !self.impacts || self.min_competitive <= 0.0 || target <= self.up_to {
            return Ok(target);
        }
        loop {
            self.up_to = self.shallow(target)?;
            if self.up_to == NO_MORE_DOCS {
                return Ok(target);
            }
            match self.impact_bound(self.up_to) {
                Some(bound) if bound < self.min_competitive => {
                    target = self.up_to.saturating_add(1);
                }
                _ => return Ok(target),
            }
        }
    }

    fn freq(&mut self) -> f32 {
        if let Some([first, second]) = self.approx.pair_top_list() {
            // [`Self::freq`]'s loop over a list of one or two, unrolled.
            let term = |w: usize| self.approx.subs[w].freq() as f32 * self.weights[w];
            let one = if self.combined {
                term(first)
            } else {
                self.weights[first] * self.approx.subs[first].freq() as f32
            };
            if self.combined && one < 0.0 {
                return i32::MAX as f32;
            }
            if second == usize::MAX {
                return one;
            }
            let freq = one
                + if self.combined {
                    term(second)
                } else {
                    self.weights[second] * self.approx.subs[second].freq() as f32
                };
            if self.combined && freq < 0.0 {
                return i32::MAX as f32;
            }
            return freq;
        }
        self.approx.top_list(&mut self.list);
        let mut freq = 0.0f32;
        for (k, &w) in self.list.iter().enumerate() {
            let f = self.approx.subs[w].freq();
            if self.combined {
                // `postingsEnum.freq() * weight`, then the overflow guard.
                let term = f as f32 * self.weights[w];
                freq = if k == 0 { term } else { freq + term };
                if freq < 0.0 {
                    return i32::MAX as f32;
                }
            } else {
                // `DisiWrapperFreq.freq()`: `boost * pe.freq()`.
                let term = self.weights[w] * f as f32;
                freq = if k == 0 { term } else { freq + term };
            }
        }
        freq
    }
}

impl Scorer for FreqSumScorer<'_> {
    fn doc_id(&self) -> i32 {
        self.approx.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        if self.impacts && self.min_competitive > 0.0 {
            let target = self.competitive_target(self.doc_id().saturating_add(1))?;
            return self.approx.advance(target);
        }
        self.approx.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        let target = self.competitive_target(target)?;
        self.approx.advance(target)
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        if !self.impacts {
            return Ok(NO_MORE_DOCS);
        }
        self.shallow(target)
    }
    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        self.min_competitive = min;
        Ok(())
    }
    fn cost(&self) -> i64 {
        self.approx.cost()
    }
    fn score(&mut self) -> Result<f32> {
        let doc = self.doc_id();
        let freq = self.freq();
        if let Some((bytes, w, cache)) = &self.bm25_dense {
            if let Some(&b) = bytes.get(doc as usize) {
                return Ok(w - w / (1.0 + freq * cache[usize::from(b)]));
            }
        }
        let norm = self.norms.norm(doc, false)?;
        Ok(self.scorer.score(freq, norm))
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        if self.impacts && up_to != NO_MORE_DOCS {
            if let Some(bound) = self.impact_bound(up_to) {
                return Ok(bound.min(self.max));
            }
        }
        Ok(self.max)
    }
    /// `CombinedFieldScorer.nextDocsAndScores`: the batch reads norms with
    /// `MultiFieldNormValues.longValues`' rule.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        if let Some(mut window) = self.window.take() {
            let r = window::next_docs_and_scores(self, &mut window, up_to, live_docs, out);
            self.window = Some(window);
            return r;
        }
        out.docs.clear();
        out.scores.clear();
        let mut doc = self.doc_id();
        self.batch_freqs.clear();
        while doc < up_to && out.docs.len() < super::NEXT_DOCS_BATCH {
            if live_docs.is_none_or(|l| l.get_doc(doc)) {
                let freq = self.freq();
                out.docs.push(doc);
                self.batch_freqs.push(freq);
            }
            doc = self.next_doc()?;
        }
        self.score_batch(out)
    }
    fn prefers_batches(&self) -> bool {
        self.window.is_some()
    }
}

// ---------------------------------------------------------------------------
// CombinedFieldQuery
// ---------------------------------------------------------------------------

fn combined_field<'a>(
    ctx: &LeafContext<'a>,
    q: &CombinedFieldQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    // `rewrite`: no fields, or (the sandbox's) no terms, matches nothing.
    if q.fields.is_empty() || q.terms.is_empty() {
        return Ok(None);
    }
    if !mode.needs_scores() {
        q.check_norms(ctx.reader)?;
        let should: Vec<Clause> = q
            .field_terms()
            .map(|(f, _, t)| Clause::Term(TermQuery::new(f, t)))
            .collect();
        let b = Clause::Boolean(Box::new(BooleanQuery::new().with_should(should)));
        return build::build(ctx, &b, boost, mode, false);
    }
    Ok(combined_parts(ctx, q, boost)?.map(|p| -> BoxScorer<'a> {
        Box::new(FreqSumScorer::new(
            p.members, p.weights, p.scorer, p.norms, true,
        ))
    }))
}

/// What a scored `CombinedFieldQuery` is built from in one segment.
struct CombinedParts<'a> {
    members: Vec<Member<'a>>,
    weights: Vec<f32>,
    scorer: Arc<dyn SimScorer>,
    norms: Norms<'a>,
}

/// `CombinedFieldWeight.scorer`'s pieces; `None` when nothing matches here.
fn combined_parts<'a>(
    ctx: &LeafContext<'a>,
    q: &CombinedFieldQuery,
    boost: f32,
) -> Result<Option<CombinedParts<'a>>> {
    // `CombinedFieldWeight`: docFreq the largest, totalTermFreq the
    // weighted sum (`long += double`, a truncating cast each step), over
    // every `(field, term)`, field-major.
    let mut doc_freq = 0i64;
    let mut total_term_freq = 0i64;
    // `mergeCollectionStatistics`: once per field.
    let (mut max_doc, mut doc_count, mut sum_ttf, mut sum_df) = (0i64, 0i64, 0i64, 0i64);
    for (field, weight) in &q.fields {
        let mut field_entry = None;
        for term in &q.terms {
            let Some(entry) = term_entry(ctx, field, term)? else {
                continue;
            };
            if entry.doc_freq > 0 {
                doc_freq = doc_freq.max(entry.doc_freq);
                total_term_freq = (total_term_freq as f64
                    + f64::from(*weight) * entry.total_term_freq as f64)
                    as i64;
            }
            field_entry = Some(entry);
        }
        let Some(entry) = field_entry else {
            continue;
        };
        if entry.doc_count > 0 {
            max_doc = max_doc.max(entry.max_doc);
            doc_count = doc_count.max(entry.doc_count);
            sum_df = sum_df.max(entry.sum_doc_freq);
            sum_ttf =
                (sum_ttf as f64 + f64::from(*weight) * entry.sum_total_term_freq as f64) as i64;
        }
    }
    if doc_freq == 0 {
        return Ok(None);
    }
    let collection = CollectionStatistics {
        max_doc,
        doc_count,
        sum_total_term_freq: sum_ttf,
        sum_doc_freq: sum_df,
    };
    // `CombinedFieldQuery`: `new TermStatistics(new BytesRef("pseudo_term"), ...)`.
    let pseudo = TermStatistics {
        doc_freq,
        total_term_freq: total_term_freq.max(1),
        term: Some(Arc::from(&b"pseudo_term"[..])),
    };
    let scorer = sim_scorer(ctx, "pseudo_field", boost, &collection, &[pseudo]);
    let mut members = Vec::new();
    let mut weights = Vec::new();
    for (field, weight, term) in q.field_terms() {
        if let Some((cursor, seeked)) = cursor(ctx, field, term, PostingsFlags::FreqsNoImpacts)? {
            members.push(Member {
                cursor,
                cost: i64::from(seeked.stats.doc_freq),
            });
            weights.push(weight);
        }
    }
    if members.is_empty() {
        return Ok(None);
    }
    // `MultiNormsLeafSimScorer`: every field with norms, in field order. One
    // that omits them has a cursor too, at the norm a lone field scores with.
    let has_norms = |f: &str| {
        ctx.reader
            .and_then(|r| r.field_infos().field_by_name(f))
            .is_none_or(|info| !info.omit_norms)
    };
    let norms: Vec<(FieldNormsCursor<'a, 'a>, f32)> = q
        .fields
        .iter()
        .filter(|(f, _)| has_norms(f))
        .filter_map(|(f, w)| norms_cursor(ctx, f).map(|c| (c, *w)))
        .collect();
    let norms = if norms.is_empty() {
        Norms::One(None)
    } else {
        let memo = DenseMemo::new(&norms);
        Norms::Multi(norms, memo)
    };
    Ok(Some(CombinedParts {
        members,
        weights,
        scorer,
        norms,
    }))
}

/// A scored top-level `CombinedFieldQuery` whose term is in at most two of
/// its fields, as its own bulk scorer ([`CombinedWindow`]): `None` for any
/// other shape (the scorer tree runs it, [`FreqSumScorer`]), `Some(None)`
/// when nothing matches here. With three or more members the frequencies
/// are summed in `topList()` order, which the window does not keep.
pub(crate) fn combined_field_bulk<'a>(
    ctx: &LeafContext<'a>,
    q: &CombinedFieldQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<Option<Box<CombinedWindow<'a>>>>> {
    if q.fields.is_empty() || q.terms.is_empty() || !mode.needs_scores() {
        return Ok(None);
    }
    Ok(match combined_parts(ctx, q, boost)? {
        None => Some(None),
        Some(parts) if parts.members.len() <= 2 => Some(Some(Box::new(CombinedWindow::new(parts)))),
        Some(_) => None,
    })
}

/// The documents [`CombinedWindow`] gathers at once.
const COMBINED_WINDOW: usize = 4096;

/// `DefaultBulkScorer` over `CombinedFieldScorer` with one or two members,
/// computed a window of documents at a time instead of a document at a time.
///
/// Lucene's `CombinedFieldScorer` has no impacts and ignores the minimum
/// competitive score, so its bulk scorer visits, scores and collects every
/// document either field's postings hold. This does the same, in this
/// order per window of [`COMBINED_WINDOW`] documents: each member's postings
/// a decoded block at a time (`nextPostings`), its `freq * weight` added into
/// the document's slot; then the window's documents in order, with their
/// combined norms ([`Norms::norm`], the `advanceExact` rule `score()` reads);
/// then the BM25 scores of the whole batch (`BM25Scorer.score`'s arithmetic,
/// with no call per document, so it vectorizes); then the collector, every
/// live document in order.
///
/// The same values as the scorer tree, bit for bit: a document's frequency
/// is `t0`, `t1` or `t0 + t1` (`float` addition commutes, so the order
/// `topList()` would sum two in does not matter -- why this is limited to
/// two), the norm and score are the same functions, and every live document
/// is collected in ascending order, as `DefaultBulkScorer` would.
pub(crate) struct CombinedWindow<'a> {
    members: Vec<(Member<'a>, f32)>,
    scorer: Arc<dyn SimScorer>,
    norms: Norms<'a>,
    /// Per window slot: the summed `freq * weight` (zero between windows).
    acc: Box<[f32]>,
    /// Which window slots some member has a document in.
    bits: Box<[u64]>,
    block_docs: Vec<i32>,
    block_freqs: Vec<i32>,
    docs: Vec<i32>,
    freqs: Vec<f32>,
    norm_values: Vec<i64>,
    inverses: Vec<f32>,
    scores: Vec<f32>,
}

impl<'a> CombinedWindow<'a> {
    /// `CombinedFieldScorer.iterator().cost()`: the disjunction of its
    /// members.
    #[cfg_attr(not(any(test, feature = "asserting")), allow(dead_code))]
    pub(crate) fn cost(&self) -> i64 {
        self.members
            .iter()
            .fold(0i64, |c, (m, _)| c.saturating_add(m.cost))
    }

    fn new(parts: CombinedParts<'a>) -> Self {
        Self {
            members: parts.members.into_iter().zip(parts.weights).collect(),
            scorer: parts.scorer,
            norms: parts.norms,
            acc: vec![0.0; COMBINED_WINDOW].into_boxed_slice(),
            bits: vec![0; COMBINED_WINDOW / 64].into_boxed_slice(),
            block_docs: Vec::new(),
            block_freqs: Vec::new(),
            docs: Vec::with_capacity(COMBINED_WINDOW),
            freqs: Vec::with_capacity(COMBINED_WINDOW),
            norm_values: Vec::with_capacity(COMBINED_WINDOW),
            inverses: Vec::with_capacity(COMBINED_WINDOW),
            scores: Vec::with_capacity(COMBINED_WINDOW),
        }
    }

    pub(crate) fn score<C: crate::collector::ScoringCollector + ?Sized>(
        &mut self,
        live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        for (m, _) in self.members.iter_mut() {
            if m.doc_id() < min {
                m.advance(min)?;
            }
        }
        loop {
            let base = self
                .members
                .iter()
                .map(|(m, _)| m.doc_id())
                .min()
                .unwrap_or(NO_MORE_DOCS);
            if base >= max {
                return Ok(base);
            }
            // ARITH: saturating; `end - base <= COMBINED_WINDOW`.
            let end = base.saturating_add(COMBINED_WINDOW as i32).min(max);
            self.fill(base, end)?;
            self.gather(base, live_docs)?;
            self.compute_scores();
            // `BatchScoreBulkScorer`: only a document scoring at least the
            // current minimum competitive score is collected (and counted).
            let mut min_competitive = crate::bulk_scorer::min_competitive_score(collector);
            for (&doc, &score) in self.docs.iter().zip(&self.scores) {
                if score >= min_competitive {
                    collector.collect(doc, score);
                    min_competitive = crate::bulk_scorer::min_competitive_score(collector);
                }
            }
        }
    }

    /// Every member's documents in `[base, end)` into the window: the slot's
    /// bit set, `freq * weight` added to its frequency.
    fn fill(&mut self, base: i32, end: i32) -> Result<()> {
        for (m, weight) in self.members.iter_mut() {
            while m.cursor.doc_id() < end {
                m.cursor
                    .next_postings(end, &mut self.block_docs, &mut self.block_freqs)
                    .map_err(pe)?;
                if self.block_docs.is_empty() {
                    break;
                }
                for (&doc, &freq) in self.block_docs.iter().zip(&self.block_freqs) {
                    // ARITH: `base <= doc < end <= base + COMBINED_WINDOW`.
                    let i = (doc - base) as usize;
                    // `postingsEnum.freq() * weight`, summed.
                    self.acc[i] += freq as f32 * *weight;
                    self.bits[i >> 6] |= 1u64 << (i & 63);
                }
            }
        }
        Ok(())
    }

    /// The window's live documents in order, with their frequencies, and
    /// the window cleared for the next.
    fn gather(
        &mut self,
        base: i32,
        live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
    ) -> Result<()> {
        self.docs.clear();
        self.freqs.clear();
        for (w, word) in self.bits.iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            while bits != 0 {
                let i = w * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                // ARITH: `i < COMBINED_WINDOW`, and the slot is a document.
                let doc = base + i as i32;
                let freq = std::mem::take(&mut self.acc[i]);
                if live_docs.is_none_or(|l| l.get_doc(doc)) {
                    self.docs.push(doc);
                    self.freqs.push(freq);
                }
            }
        }
        self.norms
            .norm_batch(&self.docs, false, &mut self.norm_values)
    }

    /// `simScorer.score(freq, norm)` for the gathered batch.
    fn compute_scores(&mut self) {
        self.scores.clear();
        match self.scorer.bm25_parts() {
            Some((weight, cache)) => {
                self.inverses.clear();
                self.inverses.extend(
                    self.norm_values
                        .iter()
                        .map(|&n| cache[usize::from(n as u8)]),
                );
                // `BM25Scorer.score`, term for term.
                self.scores.extend(
                    self.freqs
                        .iter()
                        .zip(&self.inverses)
                        .map(|(&freq, &inv)| weight - weight / (1.0 + freq * inv)),
                );
            }
            None => self
                .scorer
                .score_bulk(&self.freqs, &self.norm_values, &mut self.scores),
        }
    }
}

// ---------------------------------------------------------------------------
// BlendedTermQuery
// ---------------------------------------------------------------------------

/// `BlendedTermQuery.rewrite`: every term scores with the largest `docFreq`
/// and the summed `totalTermFreq`, then `BOOLEAN_REWRITE` or
/// `DisjunctionMaxRewrite`.
fn blended<'a>(
    ctx: &LeafContext<'a>,
    q: &BlendedTermQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    let children = blended_children(ctx, q, boost, mode)?;
    match q.rewrite {
        BlendedRewrite::Boolean => build::compose(
            Vec::new(),
            Vec::new(),
            children,
            Vec::new(),
            0,
            mode,
            top_level,
        ),
        BlendedRewrite::DisjunctionMax(tie) => {
            // Java's rewritten DisjunctionMaxQuery forwards to a sole present
            // supplier, or to all suppliers only when its tie breaker is zero.
            let term_top_level =
                mode == Mode::TopScores && top_level && (children.len() == 1 || tie == 0.0);
            let mut terms: Vec<TermScorer<'a>> = children
                .into_iter()
                .map(|c| TermScorer::new(c.into_leg(), term_top_level))
                .collect();
            Ok(match terms.len() {
                0 => None,
                1 => terms.pop().map(|t| -> BoxScorer<'a> { Box::new(t) }),
                _ if mode.needs_scores() => Some(Box::new(
                    super::term_dismax::TermDisMaxScorer::new(terms, tie),
                )),
                _ => Some(Box::new(super::disjunction::DisjunctionScorer::new(
                    terms
                        .into_iter()
                        .map(|t| -> BoxScorer<'a> { Box::new(t) })
                        .collect(),
                    super::disjunction::Combine::Max(tie),
                    false,
                ))),
            })
        }
    }
}

/// `BlendedTermQuery.rewrite`'s term clauses, each a `TermQuery` over the
/// blended statistics (boosted when its boost is not 1), as the children of
/// the query it rewrites to.
fn blended_children<'a>(
    ctx: &LeafContext<'a>,
    q: &BlendedTermQuery,
    boost: f32,
    mode: Mode,
) -> Result<Vec<Child<'a>>> {
    let mut entries = Vec::with_capacity(q.terms.len());
    let mut df = 0i64;
    let mut ttf = 0i64;
    for (field, term, _) in &q.terms {
        let entry = term_entry(ctx, field, term)?;
        if let Some(e) = &entry {
            df = df.max(e.doc_freq);
            ttf = ttf.wrapping_add(e.total_term_freq);
        }
        entries.push(entry);
    }
    let mut children: Vec<Child<'a>> = Vec::new();
    for ((field, term, term_boost), entry) in q.terms.iter().zip(&entries) {
        let Some(entry) = entry else { continue };
        if df == 0 {
            continue;
        }
        let Some((cursor, seeked)) = cursor(
            ctx,
            field,
            term,
            if mode.needs_scores() {
                scoring_flags(mode)
            } else {
                PostingsFlags::DocsOnly
            },
        )?
        else {
            continue;
        };
        let cost = i64::from(seeked.stats.doc_freq);
        if !mode.needs_scores() {
            children.push(Child::Leg(Box::new(TermLeg::filter(cursor, cost))));
            continue;
        }
        let Some(collection) = collection_of(entry) else {
            continue;
        };
        let stats = TermStatistics {
            doc_freq: df,
            total_term_freq: ttf,
            term: Some(Arc::from(term.as_slice())),
        };
        // `new BoostQuery(termQuery, boost)` when the boost is not 1.
        let b = if *term_boost != 1.0 {
            term_boost * boost
        } else {
            boost
        };
        let scorer = sim_scorer(ctx, field, b, &collection, &[stats]);
        children.push(Child::Leg(Box::new(TermLeg::scoring_sim(
            cursor,
            scorer,
            norms_cursor(ctx, field),
            cost,
        ))));
    }
    Ok(children)
}

/// `FuzzyQuery.rewrite`: `TopTermsBlendedFreqScoringRewrite` makes it a
/// [`BlendedTermQuery`] with `BOOLEAN_REWRITE` over the reader-wide
/// expansion, each term boosted by its `FuzzyTermsEnum` boost
/// (`Math.max(0, boost)`). `None` when the field is in no segment.
fn fuzzy_blended(ctx: &LeafContext<'_>, q: &crate::FuzzyQuery) -> Result<Option<BlendedTermQuery>> {
    if let Some(e) = ctx.global.and_then(|g| g.fuzzy(q)) {
        return blended_expansion(&q.field, e).map(Some);
    }
    let Some(ft) = ctx.fields.field(&q.field) else {
        return Ok(None);
    };
    let own = crate::fuzzy_expansion_across_leaves(&[ft], q, i64::from(ft.doc_count))?;
    blended_expansion(&q.field, &own).map(Some)
}

pub(crate) fn blended_expansion(
    field: &str,
    e: &crate::FuzzyCollectionStats,
) -> Result<BlendedTermQuery> {
    BlendedTermQuery::new(
        e.terms
            .iter()
            .map(|(t, b)| (field.to_string(), t.clone(), b.max(0.0))),
        BlendedRewrite::Boolean,
    )
}

/// What a top-level clause rewrites to when that is a boolean, so
/// `bulk_clause` can hand it `BooleanWeight.bulkScorer` (Lucene rewrites
/// these queries before it creates a weight, and a pure disjunction of terms
/// is then scored by `MaxScoreBulkScorer`, not a `WANDScorer`).
pub(crate) enum BulkRewrite<'a> {
    /// The rewritten query, to be bulk-scored as any clause is.
    Clause(Clause),
    /// `BlendedTermQuery`'s `BOOLEAN_REWRITE`: its term clauses, already
    /// built over the blended statistics.
    Legs(Vec<Child<'a>>),
}

/// [`BulkRewrite`] for `clause`, when it is a scoring multi-term rewrite, a
/// blended query with the boolean rewrite or a fuzzy query; `None` for every
/// other clause (and when nothing reads a score).
pub(crate) fn bulk_rewrite<'a>(
    ctx: &LeafContext<'a>,
    clause: &Clause,
    boost: f32,
    mode: Mode,
) -> Result<Option<BulkRewrite<'a>>> {
    if !mode.needs_scores() {
        return Ok(None);
    }
    Ok(match clause {
        Clause::Extended(e) => match e.as_ref() {
            ExtendedQuery::MultiTerm(q)
                if matches!(
                    q.rewrite,
                    RewriteMethod::ScoringBoolean
                        | RewriteMethod::TopTermsScoringBoolean(_)
                        | RewriteMethod::TopTermsBoostOnlyBoolean(_)
                        | RewriteMethod::TopTermsBlendedFreqScoring(_)
                ) =>
            {
                rewritten(ctx, q)?.map(BulkRewrite::Clause)
            }
            ExtendedQuery::Blended(b) if b.rewrite == BlendedRewrite::Boolean => {
                Some(BulkRewrite::Legs(blended_children(ctx, b, boost, mode)?))
            }
            _ => None,
        },
        Clause::Fuzzy(f) => Some(BulkRewrite::Legs(fuzzy_children(ctx, f, boost, mode)?)),
        _ => None,
    })
}

/// `FuzzyQuery`'s scorer, under any similarity and score mode: its rewrite
/// ([`fuzzy_blended`]).
pub(crate) fn fuzzy_sim<'a>(
    ctx: &LeafContext<'a>,
    q: &crate::FuzzyQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    let Some(blended) = fuzzy_blended(ctx, q)? else {
        return Ok(None);
    };
    self::blended(ctx, &blended, boost, mode, top_level)
}

/// A fuzzy `SHOULD` clause of a boolean whose `minimumNumberShouldMatch` is
/// at most 1, flattened into it: `BooleanQuery.rewrite` inlines a nested
/// pure disjunction ("Flatten nested disjunctions"), and the fuzzy clause's
/// rewrite is one, so its term clauses become the enclosing boolean's own
/// `SHOULD` clauses -- summed with its other clauses in one disjunction, not
/// as a sub-total.
pub(crate) fn fuzzy_children<'a>(
    ctx: &LeafContext<'a>,
    q: &crate::FuzzyQuery,
    boost: f32,
    mode: Mode,
) -> Result<Vec<Child<'a>>> {
    match fuzzy_blended(ctx, q)? {
        Some(blended) => blended_children(ctx, &blended, boost, mode),
        None => Ok(Vec::new()),
    }
}

// ---------------------------------------------------------------------------
// MultiTermQuery rewrite methods
// ---------------------------------------------------------------------------

/// The terms `source` matches in one segment, in term order, each with its
/// stats and postings pointers -- at most `limit` of them (the first, which
/// are the smallest), `None` for every one.
///
/// `limit` is `TopTermsRewrite`'s queue under a constant boost: once the
/// queue is full, every later term of the segment sorts after its last and
/// is uncompetitive (`collect` returns before `termState()`), so the walk
/// stops there instead of decoding every remaining term's metadata.
pub(crate) fn expand_terms(
    fields: &BlockTreeFields,
    source: &MultiTermSource,
    limit: Option<usize>,
) -> Result<Vec<(Vec<u8>, SeekedTerm)>> {
    let mut out = Vec::new();
    visit_terms(fields, source, limit, &mut |term, seeked| {
        out.push((term.to_vec(), seeked));
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(out)
}

/// What [`visit_terms`] hands each term to: the bytes are the walk's own,
/// valid for the call.
pub(crate) type TermSink<'s> = dyn FnMut(&[u8], SeekedTerm) -> Result<ControlFlow<()>> + 's;

/// [`expand_terms`], handing each term to `sink` as the walk reaches it
/// rather than collecting them. A sink that returns [`ControlFlow::Break`]
/// ends the walk there, as the constant-score wrappers `return` once a term
/// matches every document of the field.
pub(crate) fn visit_terms(
    fields: &BlockTreeFields,
    source: &MultiTermSource,
    limit: Option<usize>,
    sink: &mut TermSink<'_>,
) -> Result<()> {
    let limit = limit.unwrap_or(usize::MAX);
    let mut take = |it: &mut dyn TermWalk| -> Result<()> {
        let mut taken = 0usize;
        while taken < limit {
            let Some(t) = it.next_term() else {
                break;
            };
            let (term, seeked) = t?;
            taken = taken.saturating_add(1);
            if sink(term, seeked)?.is_break() {
                break;
            }
        }
        Ok(())
    };
    match source {
        MultiTermSource::Prefix(p) => {
            let Some(ft) = fields.field(&p.field) else {
                return Ok(());
            };
            let pattern = lucene_codecs::wildcard::WildcardPattern::prefix(&p.prefix);
            let mut it = ft.intersect_states(&pattern);
            take(&mut it)
        }
        MultiTermSource::Wildcard(w) => {
            let Some(ft) = fields.field(&w.field) else {
                return Ok(());
            };
            let pattern = lucene_codecs::wildcard::WildcardPattern::new(&w.pattern);
            let mut it = ft.intersect_states(&pattern);
            take(&mut it)
        }
        MultiTermSource::Regexp(r) => {
            let Some(ft) = fields.field(&r.field) else {
                return Ok(());
            };
            let pattern = r.compile()?;
            let mut it = ft.regexp_intersect_states(&pattern);
            take(&mut it)
        }
        MultiTermSource::TermRange(r) => {
            let Some(ft) = fields.field(&r.field) else {
                return Ok(());
            };
            let mut it = ft.iter();
            let mut on = match &r.lower {
                Some(lo) => !matches!(
                    it.try_seek_ceil(lo)?,
                    lucene_codecs::blocktree::SeekStatus::End
                ),
                None => it.try_next_term()?.is_some(),
            };
            let mut taken = 0usize;
            while on && taken < limit {
                let term = it.term().unwrap_or_default();
                let past = match &r.upper {
                    None => false,
                    Some(hi) if r.include_upper => term > hi.as_slice(),
                    Some(hi) => term >= hi.as_slice(),
                };
                if past {
                    break;
                }
                if r.accepts(term) {
                    if let Some(seeked) = it.try_seeked_term()? {
                        taken = taken.saturating_add(1);
                        if sink(it.term().unwrap_or_default(), seeked)?.is_break() {
                            break;
                        }
                    }
                }
                on = it.try_next_term()?.is_some();
            }
            Ok(())
        }
        // `TermsQuery.getTermsEnum`: `TermsEnum.EMPTY` for no terms, else a
        // `SeekingTermSetTermsEnum` -- `FilteredTermsEnum.next` driven over
        // the field's terms, seeking to each set term in turn.
        MultiTermSource::TermSet(q) => {
            let Some(ft) = fields.field(&q.field) else {
                return Ok(());
            };
            if q.terms.is_empty() {
                return Ok(());
            }
            let mut filter = crate::join::SeekingTermSet::new(std::sync::Arc::clone(&q.terms));
            let mut it = ft.iter();
            let mut do_seek = true;
            let mut taken = 0usize;
            while taken < limit {
                let term = if do_seek {
                    do_seek = false;
                    let Some(t) = filter.next_seek().map(<[u8]>::to_vec) else {
                        break;
                    };
                    if it.try_seek_ceil(&t)? == lucene_codecs::blocktree::SeekStatus::End {
                        break;
                    }
                    it.term().map(<[u8]>::to_vec).unwrap_or_default()
                } else {
                    match it.try_next_term()? {
                        Some(t) => t.to_vec(),
                        None => break,
                    }
                };
                use crate::reader::filtered_terms_enum::AcceptStatus;
                let status = filter.accept_term(&term);
                if matches!(status, AcceptStatus::Yes | AcceptStatus::YesAndSeek) {
                    if let Some(seeked) = it.try_seeked_term()? {
                        taken = taken.saturating_add(1);
                        if sink(&term, seeked)?.is_break() {
                            break;
                        }
                    }
                }
                match status {
                    AcceptStatus::YesAndSeek | AcceptStatus::NoAndSeek => do_seek = true,
                    AcceptStatus::End => break,
                    AcceptStatus::Yes | AcceptStatus::No => {}
                }
            }
            Ok(())
        }
        // `CompiledAutomaton.getTermsEnum`: `Terms.intersect` over the
        // compiled byte automaton, skipping every block it proves dead.
        MultiTermSource::Automaton(a) => {
            use lucene_util::automaton::CompiledAutomaton;
            let Some(ft) = fields.field(&a.field) else {
                return Ok(());
            };
            let compiled = CompiledAutomaton::with_options(&a.automaton, false, true, a.binary)
                .map_err(|e| crate::Error::InvalidQuery(format!("automaton: {e:?}")))?;
            let mut it = ft.compiled_terms(&compiled);
            take(&mut it)
        }
    }
}

/// `TermCollectingRewrite.collectTerms` over `segments` (each segment's
/// fields, in reader order) then the rewrite method's `build`: the boolean,
/// constant-scored boolean, or blended query the scoring rewrites produce.
/// `None` for the constant-score and doc-values rewrites, which run per
/// segment without a reader-wide rewrite.
pub(crate) fn rewrite_multi_term(
    segments: &[&BlockTreeFields],
    q: &MultiTermQuery,
) -> Result<Option<Clause>> {
    let field = q.field().to_string();
    let top = match q.rewrite {
        RewriteMethod::ConstantScoreBlended
        | RewriteMethod::ConstantScore
        | RewriteMethod::DocValues => return Ok(None),
        RewriteMethod::ScoringBoolean | RewriteMethod::ConstantScoreBoolean => None,
        RewriteMethod::TopTermsScoringBoolean(n)
        | RewriteMethod::TopTermsBoostOnlyBoolean(n)
        | RewriteMethod::TopTermsBlendedFreqScoring(n) => Some(n.min(MAX_CLAUSE_COUNT)),
    };
    // Term -> (docFreq, totalTermFreq) summed over the segments that have it.
    let mut terms: std::collections::BTreeMap<Vec<u8>, (i64, i64)> = Default::default();
    for fields in segments {
        for (term, seeked) in expand_terms(fields, &q.source, top)? {
            if let Some(limit) = top {
                // `TopTermsRewrite`'s queue with every boost `1`: a term is
                // kept when it is among the `size` smallest seen so far.
                if !terms.contains_key(&term) && terms.len() == limit {
                    let largest = terms.keys().next_back().cloned().unwrap_or_default();
                    if term > largest {
                        continue;
                    }
                    terms.remove(&largest);
                }
            }
            let e = terms.entry(term).or_insert((0, 0));
            e.0 += i64::from(seeked.stats.doc_freq);
            e.1 = e.1.wrapping_add(seeked.stats.total_term_freq);
            if top.is_none() && terms.len() > MAX_CLAUSE_COUNT {
                // `ScoringRewrite.checkMaxClauseCount`.
                return Err(crate::Error::InvalidQuery("too many clauses".into()));
            }
        }
    }
    let term_query = |t: &Vec<u8>, df: i64| {
        Clause::Term(TermQuery::new(field.clone(), t.clone()).with_doc_freq(df))
    };
    Ok(Some(match q.rewrite {
        RewriteMethod::ScoringBoolean | RewriteMethod::TopTermsScoringBoolean(_) => {
            Clause::Boolean(Box::new(
                BooleanQuery::new().with_should(
                    terms
                        .iter()
                        .map(|(t, &(df, _))| term_query(t, df))
                        .collect::<Vec<_>>(),
                ),
            ))
        }
        RewriteMethod::ConstantScoreBoolean => {
            Clause::ConstantScore(Box::new(ConstantScoreQuery::new(
                Clause::Boolean(Box::new(
                    BooleanQuery::new().with_should(
                        terms
                            .iter()
                            .map(|(t, &(df, _))| term_query(t, df))
                            .collect::<Vec<_>>(),
                    ),
                )),
                1.0,
            )))
        }
        RewriteMethod::TopTermsBoostOnlyBoolean(_) => Clause::Boolean(Box::new(
            BooleanQuery::new().with_should(
                terms
                    .iter()
                    .map(|(t, &(df, _))| {
                        Clause::ConstantScore(Box::new(ConstantScoreQuery::new(
                            term_query(t, df),
                            1.0,
                        )))
                    })
                    .collect::<Vec<_>>(),
            ),
        )),
        RewriteMethod::TopTermsBlendedFreqScoring(_) => {
            let blended = BlendedTermQuery::new(
                terms.keys().map(|t| (field.clone(), t.clone(), 1.0f32)),
                BlendedRewrite::Boolean,
            )?;
            Clause::from(blended)
        }
        _ => return Ok(None),
    }))
}

/// `clause` with every query the statistics pass rewrote over the reader
/// ([`crate::multi_segment::ReaderRewrite`]) replaced by its rewrite: what
/// the clause's matches in a segment are a function of, so what the
/// segment's query cache keys them by (Lucene caches the rewritten query).
/// The segment outlives the reader, and another reader may keep other terms.
/// The statistics a kept term carries are left out, as `TermQuery.equals`
/// does: they change with every refresh and the matches do not.
/// The flag is `false` when a rewrite sits where it cannot be spelled out (in
/// a query wrapping another), and the matches must not be cached.
pub(crate) fn reader_rewritten<'c>(
    clause: &'c Clause,
    global: Option<&crate::GlobalStats>,
) -> Result<(std::borrow::Cow<'c, Clause>, bool)> {
    use std::borrow::Cow;
    let Some(global) = global else {
        return Ok((Cow::Borrowed(clause), true));
    };
    if !crate::multi_segment::clause_has_reader_rewrite(clause) {
        return Ok((Cow::Borrowed(clause), true));
    }
    fn all(clauses: &mut [Clause], global: &crate::GlobalStats) -> Result<()> {
        clauses.iter_mut().try_for_each(|c| one(c, global))
    }
    fn one(c: &mut Clause, global: &crate::GlobalStats) -> Result<()> {
        match c {
            Clause::Fuzzy(q) => {
                if let Some(e) = global.fuzzy(q) {
                    *c = Clause::from(blended_expansion(&q.field, e)?);
                }
            }
            Clause::Boolean(b) => {
                for list in [&mut b.must, &mut b.should, &mut b.filter, &mut b.must_not] {
                    all(list, global)?;
                }
            }
            Clause::DisjunctionMax(d) => all(&mut d.disjuncts, global)?,
            Clause::Boost(b) => one(&mut b.inner, global)?,
            Clause::ConstantScore(cs) => one(&mut cs.inner, global)?,
            Clause::Extended(e) => {
                if let ExtendedQuery::MultiTerm(m) = &**e {
                    if let Some(r) = global.extended_rewrite(&format!("{m:?}")) {
                        *c = r.clone();
                        one(c, global)?;
                    }
                }
            }
            Clause::Term(t) => (t.doc_freq, t.total_term_freq) = (None, None),
            _ => {}
        }
        Ok(())
    }
    let mut out = clause.clone();
    one(&mut out, global)?;
    let whole = !crate::multi_segment::clause_has_reader_rewrite(&out);
    Ok((Cow::Owned(out), whole))
}

/// `query` with its reader-wide rewrites spelled out ([`reader_rewritten`]),
/// so that each segment answers it alone; `None` when it has none, or one
/// segment is the reader.
pub(crate) fn rewrite_over_reader(
    segments: &[crate::multi_segment::OpenSegment<'_>],
    query: &BooleanQuery,
) -> Result<Option<BooleanQuery>> {
    if segments.len() < 2 || !crate::multi_segment::has_reader_rewrite(query) {
        return Ok(None);
    }
    let global = crate::multi_segment::unscored_preparation(segments, query, None)?;
    let clause = Clause::Boolean(Box::new(query.clone()));
    let (rewritten, _) = reader_rewritten(&clause, global.as_ref())?;
    Ok(match rewritten.into_owned() {
        Clause::Boolean(q) => Some(*q),
        _ => None,
    })
}

/// The reader-wide rewrite the statistics pass made for `q`, or this
/// segment's own.
fn rewritten(ctx: &LeafContext<'_>, q: &MultiTermQuery) -> Result<Option<Clause>> {
    let key = format!("{q:?}");
    if let Some(c) = ctx.global.and_then(|g| g.extended_rewrite(&key)) {
        return Ok(Some(c.clone()));
    }
    rewrite_multi_term(&[ctx.fields], q)
}

fn multi_term<'a>(
    ctx: &LeafContext<'a>,
    q: &MultiTermQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    match q.rewrite {
        RewriteMethod::ConstantScoreBlended | RewriteMethod::ConstantScore => {
            let blended = q.rewrite == RewriteMethod::ConstantScoreBlended;
            if blended {
                let classic = match &q.source {
                    MultiTermSource::Prefix(p) => Some(Clause::Prefix(p.clone())),
                    MultiTermSource::Wildcard(w) => Some(Clause::Wildcard(w.clone())),
                    MultiTermSource::Regexp(r) => Some(Clause::Regexp(r.clone())),
                    _ => None,
                };
                if let Some(c) = classic {
                    return build::build(ctx, &c, boost, mode, top_level);
                }
            }
            // Streamed, as the wrappers consume their `TermsEnum`: a short
            // automaton or range can match tens of thousands of terms.
            let mut stream = super::multi_term::StreamedTerms::new(ctx, q.field(), blended);
            visit_terms(ctx.fields, &q.source, None, &mut |term, seeked| {
                stream.push(term, seeked)?;
                Ok(if stream.settled() {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                })
            })?;
            stream.finish(ctx, q.field(), boost, mode)
        }
        // `DocValuesRewriteMethod.rewrite`: `new ConstantScoreQuery(new
        // MultiTermQueryDocValuesWrapper(query))`. The wrapper's weight is
        // created without scores, so the segment's query cache sees it as
        // Lucene's `LRUQueryCache` does.
        RewriteMethod::DocValues if mode.needs_scores() => {
            let wrapper = Clause::Extended(Box::new(ExtendedQuery::MultiTerm(q.clone())));
            let constant = Clause::ConstantScore(Box::new(ConstantScoreQuery::new(wrapper, 1.0)));
            build::build(ctx, &constant, boost, mode, top_level)
        }
        RewriteMethod::DocValues => super::ranges::doc_values_rewrite(ctx, q, boost, mode),
        _ => match rewritten(ctx, q)? {
            Some(c) => build::build(ctx, &c, boost, mode, top_level),
            None => Ok(None),
        },
    }
}

mod fusion;
mod positions;
mod window;
use fusion::{bayesian, indri_and, log_odds};
#[cfg(test)]
use fusion::{logit, rewrite_log_odds, sigmoid, softplus, Rewritten};
use positions::{first_slot_matches, keep_starts, merge_runs};

// ---------------------------------------------------------------------------
// DocAndScoreQuery
// ---------------------------------------------------------------------------

/// `DocAndScoreQuery`'s scorer: this segment's slice of the fixed hits,
/// each scoring `score * boost`. The segment is found by its `docBase`,
/// which only a segment opened through its reader carries.
fn doc_and_score<'a>(
    ctx: &LeafContext<'a>,
    q: &DocAndScoreQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    let Some(reader) = ctx.reader else {
        return Err(crate::Error::MissingSegmentReader(
            "DocAndScoreQuery".into(),
        ));
    };
    let Some((docs, scores)) = q.segment(reader.doc_base) else {
        return Ok(None);
    };
    if docs.is_empty() {
        return Ok(None);
    }
    // Java checks the reader's identity; a document past this segment's end
    // means the hits came from a different reader.
    if docs.last().is_some_and(|&d| d >= reader.max_doc) {
        return Err(crate::Error::IllegalState(
            "This DocAndScore query was created by a different reader".into(),
        ));
    }
    let scores = if mode.needs_scores() {
        scores.iter().map(|&s| s * boost).collect()
    } else {
        Vec::new()
    };
    Ok(Some(Box::new(DocList::new(docs, scores))))
}

// ---------------------------------------------------------------------------
// Resolving outside the tree
// ---------------------------------------------------------------------------

/// The documents (and, with `scores`, each one's score) an extended query
/// matches in one segment, for the eager paths that resolve a clause to a
/// list: `resolve_clause_docs` and `clause_scores`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve(
    fields: &BlockTreeFields,
    doc_in: Option<&lucene_codecs::postings::DocInput<'_>>,
    pos_in: Option<&lucene_codecs::postings::PosInput<'_>>,
    pay_in: Option<&lucene_codecs::postings::PayInput<'_>>,
    live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
    points: Option<&crate::points_query::PointsInput<'_>>,
    norms: Option<&std::collections::HashMap<String, crate::FieldNorms<'_>>>,
    global: Option<&crate::GlobalStats>,
    q: &ExtendedQuery,
    scores: bool,
) -> Result<Vec<(i32, f32)>> {
    crate::explain::with_leaf_reader(|reader, similarity| {
        let ctx = LeafContext {
            fields,
            doc_in,
            pos_in,
            pay_in,
            live_docs,
            points,
            norms,
            global,
            // Set while `IndexSearcher.explain` runs: a block join's parent
            // filter needs the segment's size.
            max_doc: crate::explain::leaf().map(|(max_doc, _)| max_doc),
            cache: None,
            // Set while `IndexSearcher.explain` runs: a `DocAndScoreQuery` finds
            // its segment by the reader's doc base, and the scorer scores under
            // the searcher's similarity.
            reader,
            similarity,
        };
        let mode = if scores {
            Mode::Complete
        } else {
            Mode::NoScores
        };
        let Some(mut s) = build(&ctx, q, 1.0, mode, false)? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let mut doc = super::exact_next(&mut *s)?;
        while doc != NO_MORE_DOCS {
            if live_docs.is_none_or(|l| l.get_doc(doc)) {
                let score = if scores { s.score()? } else { 0.0 };
                out.push((doc, score));
            }
            doc = super::exact_next(&mut *s)?;
        }
        Ok(out)
    })
}

/// Every document `clause` matches in one segment, deletions not applied --
/// `global` the reader-wide preparation of its function queries, if any --
/// its scorer's iterator (`Weight.scorer(ctx).iterator()`) -- as a bit set
/// of `max_doc` documents. Collected through the clause's bulk scorer, a
/// window at a time rather than a scorer step each: the same documents.
pub(crate) fn segment_match_bits(
    seg: &crate::multi_segment::OpenSegment<'_>,
    clause: &Clause,
    global: Option<&crate::GlobalStats>,
) -> Result<lucene_util::fixed_bit_set::FixedBitSet> {
    use lucene_util::fixed_bit_set::FixedBitSet;
    if let (Clause::Extended(e), Some(reader)) = (clause, seg.reader) {
        if let crate::extended_query::ExtendedQuery::NumericDocValuesRange(q) = &**e {
            if let Some(bits) = super::ranges::dense_range_bits(reader, q)? {
                return Ok(bits);
            }
        }
    }
    let ctx = LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: seg.points,
        norms: None,
        global,
        max_doc: seg.max_doc,
        cache: None,
        reader: seg.reader,
        similarity: seg.similarity,
    };
    let len = usize::try_from(seg.max_doc.unwrap_or(0)).unwrap_or(0);
    let clause = lone_filter(clause);
    let mut words = match super::term_bits::term_filter_words(seg, clause, len)? {
        Some(words) => words,
        None => {
            let mut words = vec![0; len.div_ceil(64)];
            if let Some(bulk) = super::bulk_clause(&ctx, clause, 1.0, Mode::NoScores)? {
                crate::segment_match::mark_matches(bulk, None, ctx.max_doc, &mut words)?;
            }
            words
        }
    };
    // A scorer returns this segment's documents, below `maxDoc`; a corrupt
    // one's bits past it are not kept.
    if let (Some(last), rest @ 1..) = (words.last_mut(), len & 63) {
        *last &= u64::MAX >> (64usize.saturating_sub(rest));
    }
    Ok(FixedBitSet::from_words(words, len))
}

/// The clause that a boolean of nothing but one filter matches as, through
/// any such nesting; any other clause as it is. Only for matching without
/// scores: its scorer can then hand over a whole bit set.
pub(crate) fn lone_filter(mut clause: &Clause) -> &Clause {
    while let Clause::Boolean(b) = clause {
        let ([only], true) = (
            &b.filter[..],
            b.must.is_empty()
                && b.should.is_empty()
                && b.must_not.is_empty()
                && b.minimum_should_match == 0,
        ) else {
            break;
        };
        clause = only;
    }
    clause
}

#[cfg(test)]
mod tests;
