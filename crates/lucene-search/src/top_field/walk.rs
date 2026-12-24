//! The per-segment walk of a sorted search: `Weight.DefaultBulkScorer`'s
//! competitive loops over the matching documents, feeding the leaf
//! collector.

use super::*;

mod bits;

/// `DefaultBulkScorer.score` for a collector that may have a competitive
/// iterator (`scoreCompetitiveIterator`, `scoreTwoPhaseOrCompetitiveIterator`):
/// the scorer is advanced past documents the iterator has ruled out.
pub(super) fn score_competitive(
    scorer: &mut dyn Scorer,
    mut scores: Option<&mut ScoreAt<'_>>,
    self_scores: bool,
    tf: &mut TopField,
    leaf: &mut Leaf<'_>,
    live_docs: Option<&FixedBitSet>,
) -> Result<()> {
    let two_phase = scorer.two_phase();
    // Membership instead of leapfrog: when the scorer can say whether a
    // document matches without moving (a cached bit set, match-all), a
    // narrowed competitive set is walked on its own and each of its documents
    // tested -- one move per candidate instead of two. Scores, when a key
    // reads them, come from the separate scoring tree either way.
    // (Scores read off the iterating scorer need it on each collected
    // document: leapfrog only.)
    let mut by_membership = !two_phase && !self_scores && scorer.contains(0).is_some();
    let lead_cost = scorer.cost();
    // Runs are asked for until this many documents in a row start none: an
    // iterator without runs then stops paying for the question.
    const RUN_PATIENCE: u32 = 64;
    // The shortest run that keeps the question coming.
    const RUN_MIN: i32 = 16;
    let mut run_misses = 0u32;
    let mut batch = crate::bulk_scorer::DocScores::default();
    let mut ords: Vec<Option<i64>> = Vec::new();
    let mut doc = match leaf.competitive() {
        Some(it) if it.doc_id() > 0 => scorer.advance(it.doc_id())?,
        _ => scorer.next_doc()?,
    };
    if !two_phase && !self_scores && scores.is_none() && doc != NO_MORE_DOCS {
        let Some(d) = bits::walk(scorer, tf, leaf, live_docs, doc, lead_cost)? else {
            return Ok(());
        };
        doc = d;
    }
    while doc != NO_MORE_DOCS {
        if by_membership {
            // Only an iterator sparser than the scorer leads: a skip-index
            // one (its cost unknown) or a dense set would walk documents the
            // scorer never matches.
            if let Some(it) = leaf
                .competitive()
                .filter(|it| !matches!(it, Iter::All { .. }) && it.cost() < lead_cost)
            {
                let d = if it.doc_id() < doc {
                    it.advance(doc)?
                } else {
                    it.doc_id()
                };
                if d == NO_MORE_DOCS {
                    return Ok(());
                }
                match scorer.contains(d) {
                    Some(true) if live_docs.is_none_or(|l| l.get_doc(d)) => {
                        // The fast reject first, as the other two paths do.
                        let mut sc = score_at(&mut scores, d);
                        if !leaf.quick_reject(tf, d, &mut sc) {
                            leaf.collect(tf, d, sc)?;
                            if leaf.terminated {
                                return Ok(());
                            }
                        }
                    }
                    Some(_) => {}
                    // The scorer stopped answering membership: leapfrog
                    // from here, with `d` still to be looked at.
                    None => {
                        by_membership = false;
                        doc = scorer.advance(d)?;
                        continue;
                    }
                }
                doc = d.saturating_add(1);
                continue;
            }
            if scorer.doc_id() < doc {
                doc = scorer.advance(doc)?;
                continue;
            }
        }
        // (`All` rules nothing out: no call.)
        if let Some(it) = leaf
            .competitive()
            .filter(|it| !matches!(it, Iter::All { .. }))
        {
            if it.doc_id() < doc {
                let next = it.advance(doc)?;
                if next != doc {
                    doc = scorer.advance(next)?;
                    continue;
                }
            }
        }
        // Matches a batch at a time once runs have stopped coming. Lucene's
        // `scoreCompetitiveIterator` collects one document per `nextDoc`;
        // this collects the same documents in the same order, but the
        // scorer fills a block of documents in one call instead of a chain
        // of virtual moves per document, and the leading keyword key's
        // column reads for the block go out back to back. Taken only while
        // every document is visited and no score bound or early
        // termination can move the scorer.
        if !two_phase
            && !self_scores
            && !by_membership
            && run_misses >= RUN_PATIENCE
            && !leaf.early
            && !tf.can_set_min_score
            && exec::batches_on()
            && leaf.first_key_inline()
            && leaf.visits_all()
        {
            // Deleted matches stay in the batch: the competitive iterator
            // is moved over them too, as the walk below moves it.
            scorer.next_docs_unscored(NO_MORE_DOCS, None, &mut batch)?;
            if !batch.docs.is_empty() {
                #[cfg(test)]
                tests::BATCHES.with(|c| c.set(c.get() + 1));
                let pre_read = leaf.first_key_ords(&batch.docs, &mut ords);
                let mut i = 0;
                while i < batch.docs.len() {
                    if pre_read && leaf.visits_all() {
                        i = leaf.reject_batch(tf, &batch.docs, &ords, i, live_docs);
                    }
                    let (Some(&d), at_i) = (batch.docs.get(i), i) else {
                        break;
                    };
                    i += 1;
                    // A bottom that started a competitive iterator rules out
                    // the batch's documents it does not hold, as the walk
                    // below would.
                    if let Some(it) = leaf
                        .competitive()
                        .filter(|it| !matches!(it, Iter::All { .. }))
                    {
                        let at = if it.doc_id() < d {
                            it.advance(d)?
                        } else {
                            it.doc_id()
                        };
                        if at != d {
                            continue;
                        }
                    }
                    if live_docs.is_some_and(|l| !l.get_doc(d)) {
                        continue;
                    }
                    let mut sc = score_at(&mut scores, d);
                    let first = if pre_read {
                        ords.get(at_i).copied()
                    } else {
                        None
                    };
                    if !leaf.quick_reject_with(tf, d, &mut sc, first) {
                        leaf.collect(tf, d, sc)?;
                        // Only an early-terminating leaf stops or counts the
                        // rest at once, and it never batches.
                        debug_assert!(!leaf.terminated && !leaf.collected_all_competitive);
                    }
                }
                doc = scorer.doc_id();
                // The iterator may have gone past the scorer while it ruled
                // out the batch's last documents: the scorer follows it, as
                // the walk below keeps the two.
                let ahead = leaf
                    .competitive()
                    .filter(|it| !matches!(it, Iter::All { .. }))
                    .map(|it| it.doc_id());
                if let Some(next) = ahead.filter(|&n| n > doc) {
                    doc = if next == NO_MORE_DOCS {
                        NO_MORE_DOCS
                    } else {
                        scorer.advance(next)?
                    };
                }
                continue;
            }
            if scorer.doc_id() != doc {
                doc = scorer.doc_id();
                continue;
            }
        }
        // A run of matches (match-all): walked here, one document at a
        // time, without moving the scorer, while nothing narrows the
        // documents to visit.
        // (Asked only then: a postings list computes its run end per call.)
        let run_end =
            if !two_phase && !self_scores && run_misses < RUN_PATIENCE && leaf.visits_all() {
                scorer.doc_id_run_end()
            } else {
                doc
            };
        if run_end <= doc.saturating_add(1) {
            run_misses = run_misses.saturating_add(1);
        } else {
            // Short runs (a filter matching a good share of documents, not
            // all of them) do not pay for the question: they count as misses.
            if run_end.saturating_sub(doc) >= RUN_MIN {
                run_misses = 0;
            } else {
                run_misses = run_misses.saturating_add(1);
            }
            let mut d = doc;
            while d < run_end {
                d = leaf.reject_run(tf, d, run_end, live_docs);
                if d >= run_end {
                    break;
                }
                if !live_docs.is_none_or(|l| l.get_doc(d)) {
                    d += 1;
                    continue;
                }
                let mut sc = score_at(&mut scores, d);
                if !leaf.quick_reject(tf, d, &mut sc) {
                    leaf.collect(tf, d, sc)?;
                    if leaf.terminated {
                        return Ok(());
                    }
                    if leaf.collected_all_competitive {
                        if d > doc {
                            scorer.advance(d)?;
                        }
                        return count_rest(scorer, tf, leaf, live_docs);
                    }
                    if !leaf.visits_all() {
                        d += 1;
                        break;
                    }
                }
                d += 1;
            }
            doc = if d == NO_MORE_DOCS {
                NO_MORE_DOCS
            } else if d > doc {
                scorer.advance(d)?
            } else {
                scorer.next_doc()?
            };
            continue;
        }
        if live_docs.is_none_or(|l| l.get_doc(doc)) && (!two_phase || scorer.matches()?) {
            let mut sc: Sc<'_> = if self_scores {
                Some(&mut *scorer)
            } else {
                score_at(&mut scores, doc)
            };
            if leaf.quick_reject(tf, doc, &mut sc) {
                doc = step(scorer, leaf, doc, lead_cost)?;
                continue;
            }
            leaf.collect(tf, doc, sc)?;
            if leaf.terminated {
                return Ok(());
            }
            if leaf.collected_all_competitive {
                return count_rest(scorer, tf, leaf, live_docs);
            }
        }
        doc = step(scorer, leaf, doc, lead_cost)?;
    }
    Ok(())
}

/// The next candidate after `doc`: the scorer's next document, or -- when
/// the competitive iterator is the sparser of the two -- the scorer advanced
/// to the competitive iterator's next. Either way the loop then checks the
/// other side, so the same documents are collected in the same order.
#[inline]
fn step(scorer: &mut dyn Scorer, leaf: &mut Leaf<'_>, doc: i32, lead_cost: i64) -> Result<i32> {
    if let Some(it) = leaf.competitive() {
        if it.cost() < lead_cost && doc < NO_MORE_DOCS {
            let next = it.advance(doc.saturating_add(1))?;
            return if next == NO_MORE_DOCS {
                Ok(NO_MORE_DOCS)
            } else {
                scorer.advance(next)
            };
        }
    }
    scorer.next_doc()
}

/// The scoring tree, pointed at `doc` for [`Leaf::value`] to read lazily.
fn score_at<'s>(scores: &'s mut Option<&mut ScoreAt<'_>>, doc: i32) -> Sc<'s> {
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

/// The rest of a segment once a sort led by the document id has filled its
/// queue: every later document is non-competitive, so `collect` would only
/// count it (`countHit`, then `thresholdCheck` stopping the segment once the
/// count passes the threshold). That is done here directly, a run of
/// consecutive matches at a time where the scorer reports one.
pub(super) fn count_rest(
    scorer: &mut dyn Scorer,
    tf: &mut TopField,
    leaf: &mut Leaf<'_>,
    live_docs: Option<&FixedBitSet>,
) -> Result<()> {
    let two_phase = scorer.two_phase();
    let limit = if tf.exhaustive {
        u64::MAX
    } else {
        tf.threshold
    };
    let mut doc = scorer.next_doc()?;
    while doc != NO_MORE_DOCS {
        if !two_phase && live_docs.is_none() {
            // Every document up to the run's end matches: count them at once,
            // but no further than the one that passes the threshold.
            let end = scorer.doc_id_run_end();
            let run = u64::try_from(i64::from(end) - i64::from(doc))
                .unwrap_or(1)
                .max(1);
            let room = limit.saturating_sub(tf.total_hits).saturating_add(1);
            let n = run.min(room);
            tf.total_hits += n;
            if n < run || tf.total_hits > limit {
                break;
            }
            doc = if end == NO_MORE_DOCS {
                NO_MORE_DOCS
            } else {
                scorer.advance(end)?
            };
            continue;
        }
        if live_docs.is_none_or(|l| l.get_doc(doc)) && (!two_phase || scorer.matches()?) {
            tf.total_hits += 1;
            if tf.total_hits > limit {
                break;
            }
        }
        doc = scorer.next_doc()?;
    }
    if tf.total_hits > limit {
        // `countHit`'s switch to a lower bound (telling the comparators, so a
        // later segment's competitive iterator starts from it), then
        // `thresholdCheck`'s `CollectionTerminatedException`.
        if tf.relation == TotalHitsRelation::EqualTo && !tf.exhaustive {
            leaf.set_hits_threshold_reached(tf)?;
        }
        tf.relation = TotalHitsRelation::GreaterThanOrEqualTo;
        leaf.terminated = true;
    }
    Ok(())
}
