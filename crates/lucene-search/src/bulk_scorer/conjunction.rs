//! `BlockMaxConjunctionBulkScorer`: a conjunction of required clauses,
//! scored a window of the cheapest clause's block at a time.

use std::sync::Arc;

use lucene_util::fixed_bit_set::FixedBitSet;

use crate::exec::cache::CachedSet;

use super::*;

// ---------------------------------------------------------------------------
// A conjunction: BlockMaxConjunctionBulkScorer.
// ---------------------------------------------------------------------------

/// `BlockMaxConjunctionBulkScorer`'s buffers, kept across windowed calls.
pub(crate) struct ConjunctionBulk {
    sum_of_others: Vec<f64>,
    single: DocScores,
    acc: DocScoreAcc,
    /// `maxDoc`, or `NO_MORE_DOCS` when the segment's is not known.
    max_doc: i32,
    /// Required clauses that are bit sets (a range, a cached filter), kept
    /// out of the legs: they score 0 and answer membership with a bit test,
    /// where Lucene's constant-0 scorers each cost a virtual call per document.
    filters: Vec<Arc<CachedSet>>,
    /// The cheapest filter's scorer cost, `i64::MAX` with none.
    filters_cost: i64,
}

impl ConjunctionBulk {
    /// `new BlockMaxConjunctionBulkScorer(maxDoc, scorers)`'s state for `n`
    /// clauses; `max_doc` is `NO_MORE_DOCS` when unknown.
    pub(crate) fn new(n: usize, max_doc: i32) -> Self {
        Self {
            sum_of_others: vec![f64::INFINITY; n],
            single: DocScores::default(),
            acc: DocScoreAcc::default(),
            max_doc,
            filters: Vec::new(),
            filters_cost: i64::MAX,
        }
    }

    /// The same conjunction also requiring every set in `filters`, each a
    /// [`CachedSet::Bits`] of the segment with its scorer's cost.
    ///
    /// The windows stay the cheapest leg's blocks even when a filter costs
    /// less. Lucene's filter lead has no blocks (`Scorer.advanceShallow`'s
    /// default), so its windows span up to 65,536 documents and prune far
    /// less: 1.0-2.9x slower on big5, so and nyc_taxis at a 10,000 threshold,
    /// 11x on big5's two terms and a one-hour range, for a larger lower-bound
    /// total.
    pub(crate) fn with_filters(mut self, filters: Vec<(Arc<CachedSet>, i64)>) -> Self {
        debug_assert!(filters
            .iter()
            .all(|(f, _)| matches!(&**f, CachedSet::Bits { .. })));
        self.filters_cost = filters.iter().map(|&(_, c)| c).min().unwrap_or(i64::MAX);
        self.filters = filters.into_iter().map(|(f, _)| f).collect();
        self
    }

    /// The cheapest filter's scorer cost, `i64::MAX` with none.
    pub(crate) fn filters_cost(&self) -> i64 {
        self.filters_cost
    }

    /// `BlockMaxConjunctionBulkScorer.score(collector, acceptDocs, min, max)`
    /// over `legs`, which must be at least two, cheapest first. Returns the
    /// next document to score, `NO_MORE_DOCS` once past `maxDoc`.
    pub(crate) fn score<L: BulkLeg, C: ScoringCollector + ?Sized>(
        &mut self,
        legs: &mut [L],
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        // Two copies, so the filterless loop compiles as it did before the
        // filters: with their code beside it, its postings `next_doc` was no
        // longer inlined (+15% instructions on two terms).
        if self.filters.is_empty() {
            self.score_with::<false, _, _>(legs, live_docs, collector, min, max)
        } else {
            self.score_filtered(legs, live_docs, collector, min, max)
        }
    }

    /// [`Self::score`] for a conjunction built without filters, whose legs
    /// may be any scorers.
    pub(crate) fn score_unfiltered<L: BulkLeg, C: ScoringCollector + ?Sized>(
        &mut self,
        legs: &mut [L],
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        debug_assert!(self.filters.is_empty());
        self.score_with::<false, _, _>(legs, live_docs, collector, min, max)
    }

    #[inline(never)]
    fn score_filtered<L: BulkLeg, C: ScoringCollector + ?Sized>(
        &mut self,
        legs: &mut [L],
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        self.score_with::<true, _, _>(legs, live_docs, collector, min, max)
    }

    /// [`Self::score`], `FILTERS` when [`Self::with_filters`] gave any.
    fn score_with<const FILTERS: bool, L: BulkLeg, C: ScoringCollector + ?Sized>(
        &mut self,
        legs: &mut [L],
        live_docs: Option<&FixedBitSet>,
        collector: &mut C,
        min: i32,
        max: i32,
    ) -> Result<i32> {
        // Lucene 10.6 (branch_10_6, #16855): scoring stops at `maxDoc`
        // rather than iterating windows up to the given `max`.
        let max = max.min(self.max_doc);
        let n = legs.len();
        // Lucene's clause count, the bit-set filters included, for the
        // score rounding bounds.
        let filters: &[Arc<CachedSet>] = if FILTERS { &self.filters } else { &[] };
        let num_scorers = n + filters.len();
        let (sum_of_others, single, acc) =
            (&mut self.sum_of_others, &mut self.single, &mut self.acc);
        let mut window_min = legs[0].doc_id().max(min);
        if min_competitive_score(collector) == 0.0 {
            window_min = if FILTERS {
                conjunction_doc_first_filtered(legs, filters, live_docs, collector, min, max)?
            } else {
                conjunction_doc_first(legs, live_docs, collector, min, max)?
            };
        }
        while window_min < max {
            // A window starts on a document every bit-set filter holds, as
            // Lucene's leapfrog moves the lead past a filter's gap.
            if FILTERS {
                window_min = first_in_all(filters, window_min);
                if window_min >= max {
                    break;
                }
            }
            // The cheapest clause's block boundary is the window.
            let shallow = legs[0].advance_shallow(window_min)?;
            let window_max = last_window_or_capped(shallow, window_min, max);

            // `computeMaxScore`.
            for leg in legs.iter_mut() {
                leg.advance_shallow(window_min)?;
            }
            let mut max_window_score = 0.0f64;
            for (i, leg) in legs.iter_mut().enumerate() {
                let m = leg.max_score(window_max)? as f64;
                sum_of_others[i] = m;
                max_window_score += m;
            }
            for i in (0..n - 1).rev() {
                sum_of_others[i] += sum_of_others[i + 1];
            }

            // `scoreWindowScoreFirst`.
            let window_end = window_max.saturating_add(1);
            let mut min_competitive = min_competitive_score(collector);
            if (max_window_score as f32) >= min_competitive {
                if legs[0].doc_id() < window_min {
                    legs[0].advance(window_min)?;
                }
                if legs[0].doc_id() < window_end {
                    loop {
                        legs[0].next_docs_and_scores(window_end, live_docs, single)?;
                        if single.docs.is_empty() {
                            break;
                        }
                        // The first clause's filter folded into the copy.
                        let first = if sum_of_others[1] != sum_of_others[0] {
                            min_required_score(sum_of_others[1], min_competitive, num_scorers)
                        } else {
                            0.0
                        };
                        if first > 0.0 {
                            acc.copy_from_filtered(single, first);
                        } else {
                            acc.copy_from(single);
                        }
                        if FILTERS {
                            retain_in_sets(acc, filters);
                        }
                        for i in 1..n {
                            let remaining = sum_of_others[i];
                            // Two equal consecutive sums mean clause `i - 1` scores
                            // nothing, so filtering again would remove nothing.
                            if i > 1 && remaining != sum_of_others[i - 1] {
                                filter_competitive_hits(
                                    acc,
                                    remaining,
                                    min_competitive,
                                    num_scorers,
                                );
                            }
                            apply_required_clause(acc, &mut legs[i])?;
                        }
                        acc.collect_all(collector);
                        min_competitive = min_competitive_score(collector);
                    }
                    let mut max_other = -1;
                    for leg in &legs[1..] {
                        max_other = max_other.max(leg.doc_id());
                    }
                    if legs[0].doc_id() < max_other {
                        legs[0].advance(max_other)?;
                    }
                }
            } else {
                // The whole window goes without a single block body decoded.
                #[cfg(any(test, feature = "test-support"))]
                crate::test_only_maxscore_block_skip_counter::record_skip();
            }
            window_min = legs[0].doc_id().max(window_end);
        }
        Ok(if window_min >= self.max_doc {
            NO_MORE_DOCS
        } else {
            window_min
        })
    }
}

/// `scoreDocFirstUntilDynamicPruning`: a plain leapfrog, scoring every match,
/// until the collector publishes a threshold. Returns the lead's next doc.
fn conjunction_doc_first<L: BulkLeg, C: ScoringCollector + ?Sized>(
    legs: &mut [L],
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    let mut doc = legs[0].doc_id();
    if doc < min {
        doc = legs[0].advance(min)?;
    }
    // Terms of one field read the same norm: look it up once per match,
    // where each of Lucene's `TermScorer`s reads it again.
    let shared_norms = legs.windows(2).all(|w| w[0].shares_norms(&w[1]));
    // Filters over cached bit sets are tested here, a bit per candidate,
    // instead of through their scorers. Such a leg stays where it was: its
    // score is the same anywhere, and later moves only go forward.
    let sets: Vec<Option<std::sync::Arc<crate::exec::cache::CachedSet>>> =
        legs.iter().map(BulkLeg::filter_set).collect();
    if sets.iter().all(Option::is_none) {
        return doc_first_loop::<false, _, _>(
            legs,
            &sets,
            live_docs,
            collector,
            max,
            doc,
            shared_norms,
        );
    }
    doc_first_loop::<true, _, _>(legs, &sets, live_docs, collector, max, doc, shared_norms)
}

/// [`conjunction_doc_first`]'s leapfrog from `doc`; `SETS` when some leg is
/// a bit-set filter (`sets`), kept out of the loop that has none.
#[allow(clippy::too_many_arguments)]
fn doc_first_loop<const SETS: bool, L: BulkLeg, C: ScoringCollector + ?Sized>(
    legs: &mut [L],
    sets: &[Option<std::sync::Arc<crate::exec::cache::CachedSet>>],
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    max: i32,
    mut doc: i32,
    shared_norms: bool,
) -> Result<i32> {
    'outer: while doc < max {
        if live_docs.is_none_or(|l| l.get_doc(doc)) {
            for i in 1..legs.len() {
                let set = if SETS {
                    sets.get(i).and_then(Option::as_deref)
                } else {
                    None
                };
                if let Some(crate::exec::cache::CachedSet::Bits { bits, .. }) = set {
                    let at = usize::try_from(doc).unwrap_or(usize::MAX);
                    if at < bits.len() && bits.get(at) {
                        continue;
                    }
                    // The set's next document, which the lead seeks.
                    let next = at
                        .checked_add(1)
                        .filter(|&n| n < bits.len())
                        .and_then(|n| bits.next_set_bit(n))
                        .and_then(|n| i32::try_from(n).ok())
                        .unwrap_or(NO_MORE_DOCS);
                    doc = if next >= max {
                        next
                    } else {
                        legs[0].advance(next)?
                    };
                    continue 'outer;
                }
                let mut other = legs[i].doc_id();
                if other < doc {
                    // A dense clause answers from its block's bits: a miss
                    // moves only the lead, and no scan for the clause's next
                    // document (which the lead would then seek) runs.
                    other = match legs[i].advance_exact_cheap(doc) {
                        Some(true) => doc,
                        Some(false) => {
                            doc = legs[0].next_doc()?;
                            continue 'outer;
                        }
                        None => legs[i].advance(doc)?,
                    };
                }
                if other != doc {
                    doc = legs[0].advance(other)?;
                    continue 'outer;
                }
            }
            let mut score = 0.0f64;
            if shared_norms {
                #[cfg(test)]
                shared_norm_reads::record();
                let norm_inverse = legs[0].norm_inverse()?;
                for leg in legs.iter_mut() {
                    score += leg.score_at(norm_inverse)? as f64;
                }
            } else {
                for leg in legs.iter_mut() {
                    score += leg.score()? as f64;
                }
            }
            collector.collect(doc, score as f32);
            if min_competitive_score(collector) > 0.0 {
                return legs[0].next_doc();
            }
        }
        doc = legs[0].next_doc()?;
    }
    Ok(doc)
}

/// [`conjunction_doc_first`] with bit-set `filters` beside the legs, each
/// tested before the legs: a bit test, and a miss names the lead's next
/// target, as `lead2.advance` does in `ConjunctionBulkScorer`. Its own loop,
/// so the filterless one compiles as it did without filters.
fn conjunction_doc_first_filtered<L: BulkLeg, C: ScoringCollector + ?Sized>(
    legs: &mut [L],
    filters: &[Arc<CachedSet>],
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
    min: i32,
    max: i32,
) -> Result<i32> {
    let mut doc = legs[0].doc_id();
    if doc < min {
        doc = legs[0].advance(min)?;
    }
    let shared_norms = legs.windows(2).all(|w| w[0].shares_norms(&w[1]));
    'outer: while doc < max {
        if live_docs.is_none_or(|l| l.get_doc(doc)) {
            for filter in filters {
                let CachedSet::Bits { bits, .. } = &**filter else {
                    continue;
                };
                let at = usize::try_from(doc).unwrap_or(usize::MAX);
                if at < bits.len() && bits.get(at) {
                    continue;
                }
                let next = next_set_doc(bits, at);
                doc = if next >= max {
                    next
                } else {
                    legs[0].advance(next)?
                };
                continue 'outer;
            }
            for i in 1..legs.len() {
                let mut other = legs[i].doc_id();
                if other < doc {
                    other = match legs[i].advance_exact_cheap(doc) {
                        Some(true) => doc,
                        Some(false) => {
                            doc = legs[0].next_doc()?;
                            continue 'outer;
                        }
                        None => legs[i].advance(doc)?,
                    };
                }
                if other != doc {
                    doc = legs[0].advance(other)?;
                    continue 'outer;
                }
            }
            let mut score = 0.0f64;
            if shared_norms {
                let norm_inverse = legs[0].norm_inverse()?;
                for leg in legs.iter_mut() {
                    score += leg.score_at(norm_inverse)? as f64;
                }
            } else {
                for leg in legs.iter_mut() {
                    score += leg.score()? as f64;
                }
            }
            collector.collect(doc, score as f32);
            if min_competitive_score(collector) > 0.0 {
                return legs[0].next_doc();
            }
        }
        doc = legs[0].next_doc()?;
    }
    Ok(doc)
}

/// `bits`' first document after `at`, `NO_MORE_DOCS` past its end.
#[inline]
fn next_set_doc(bits: &FixedBitSet, at: usize) -> i32 {
    at.checked_add(1)
        .filter(|&n| n < bits.len())
        .and_then(|n| bits.next_set_bit(n))
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(NO_MORE_DOCS)
}

/// The first document from `doc` on that every filter holds.
fn first_in_all(filters: &[Arc<CachedSet>], mut doc: i32) -> i32 {
    'again: loop {
        for filter in filters {
            let CachedSet::Bits { bits, .. } = &**filter else {
                continue;
            };
            let Ok(at) = usize::try_from(doc) else {
                return doc;
            };
            if at >= bits.len() {
                return NO_MORE_DOCS;
            }
            if !bits.get(at) {
                doc = match bits.next_set_bit(at) {
                    Some(next) => i32::try_from(next).unwrap_or(NO_MORE_DOCS),
                    None => return NO_MORE_DOCS,
                };
                continue 'again;
            }
        }
        return doc;
    }
}

/// Keeps the buffered documents that every set in `sets` holds: required
/// clauses that score 0, so the scores stay as they are.
fn retain_in_sets(acc: &mut DocScoreAcc, sets: &[Arc<CachedSet>]) {
    for set in sets {
        let CachedSet::Bits { bits, .. } = &**set else {
            continue;
        };
        let mut n = 0;
        for i in 0..acc.docs.len() {
            let doc = acc.docs[i];
            let at = usize::try_from(doc).unwrap_or(usize::MAX);
            if at < bits.len() && bits.get(at) {
                acc.docs[n] = doc;
                acc.scores[n] = acc.scores[i];
                n += 1;
            }
        }
        acc.truncate(n);
    }
}

/// Test hook: matches scored with one shared norm lookup.
#[cfg(test)]
pub(crate) mod shared_norm_reads {
    use std::cell::Cell;
    thread_local! {
        static READS: Cell<u64> = const { Cell::new(0) };
    }
    pub(crate) fn record() {
        READS.with(|r| r.set(r.get() + 1));
    }
    pub(crate) fn take() -> u64 {
        READS.with(|r| r.replace(0))
    }
}
