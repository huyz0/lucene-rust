//! Pieces of [`super::score_competitive`]: a constant clause cached as a bit
//! set, read for nothing but its documents, walked a word at a time
//! (`DenseConjunctionBulkScorer`'s `BitSetDocIdStream`) with the competitive
//! iterator consulted per match; and the scoring tree read lazily beside the
//! matching tree.

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{count_rest, Iter, Leaf, Sc, SortError, TopField, NO_MORE_DOCS};
use crate::exec::{self, Scorer};
use crate::Result;

/// The walk from `doc`, when the scorer is a cached bit set: `None` once the
/// segment is done, else the document the ordinary loop goes on from (where
/// the competitive iterator became the sparser side, it leads there). A
/// scorer of any other kind is left at `doc`.
pub(super) fn walk(
    scorer: &mut dyn Scorer,
    tf: &mut TopField,
    leaf: &mut Leaf<'_>,
    live_docs: Option<&FixedBitSet>,
    doc: i32,
    lead_cost: i64,
) -> Result<Option<i32>> {
    let Some((set, _)) = scorer.constant_bits() else {
        return Ok(Some(doc));
    };
    let exec::cache::CachedSet::Bits { bits, .. } = &*set else {
        return Ok(Some(doc));
    };
    match walk_bits(bits, scorer, tf, leaf, live_docs, doc, lead_cost)? {
        None => Ok(None),
        Some(d) if scorer.doc_id() < d => scorer.advance(d).map(Some),
        Some(_) => Ok(Some(scorer.doc_id())),
    }
}

/// Set-bit runs shorter than this are walked one document at a time.
const WORD_RUN_MIN: i32 = 8;

/// [`score_competitive`](super::score_competitive) over a bit set's matches
/// from `doc` on.
#[allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_arguments
)]
fn walk_bits(
    bits: &FixedBitSet,
    scorer: &mut dyn Scorer,
    tf: &mut TopField,
    leaf: &mut Leaf<'_>,
    live_docs: Option<&FixedBitSet>,
    doc: i32,
    lead_cost: i64,
) -> Result<Option<i32>> {
    let words = bits.words();
    let live = live_docs.map(FixedBitSet::words);
    let nwords = words.len();
    let mut wi = (doc >> 6) as usize;
    let mut w = words.get(wi).copied().unwrap_or(0) & (u64::MAX << (doc & 63));
    loop {
        if let Some(l) = live {
            // FBS: `l` is the live docs' word slice; `slice::get` bounds the
            // index, and a word past it reads as no live document.
            w &= l.get(wi).copied().unwrap_or(0);
        }
        while w != 0 {
            let d = ((wi as i32) << 6) + w.trailing_zeros() as i32;
            if let Some(it) = leaf
                .competitive()
                .filter(|it| !matches!(it, Iter::All { .. }))
            {
                if it.cost() < lead_cost {
                    return Ok(Some(d));
                }
                let mut c = it.doc_id();
                if c < d {
                    c = it.advance(d)?;
                }
                if c == NO_MORE_DOCS {
                    return Ok(None);
                }
                if c != d {
                    // Jump to the competitive iterator's next document.
                    let cw = (c >> 6) as usize;
                    if cw != wi {
                        wi = cw;
                        if wi >= nwords {
                            return Ok(None);
                        }
                        w = words[wi] & (u64::MAX << (c & 63));
                        if let Some(l) = live {
                            // FBS: as above, a bounds-checked slice read.
                            w &= l.get(wi).copied().unwrap_or(0);
                        }
                    } else {
                        w &= u64::MAX << (c & 63);
                    }
                    continue;
                }
            }
            // A run of set bits inside the word is rejected in bulk, as the
            // document-at-a-time loop's runs are.
            let run = (!(w >> (d & 63))).trailing_zeros() as i32;
            if run >= WORD_RUN_MIN && leaf.visits_all() {
                let to = d + run;
                let r = leaf.reject_run(tf, d, to, live_docs);
                if r > d {
                    // Past the rejected documents; `to` ends inside this word.
                    let c = r.min(to);
                    w = if c & 63 == 0 {
                        0
                    } else {
                        w & (u64::MAX << (c & 63))
                    };
                    continue;
                }
            }
            w &= w - 1;
            let mut sc: Sc<'_> = None;
            if leaf.quick_reject(tf, d, &mut sc) {
                continue;
            }
            leaf.collect(tf, d, sc)?;
            if leaf.terminated {
                return Ok(None);
            }
            if leaf.collected_all_competitive {
                if scorer.doc_id() < d {
                    scorer.advance(d)?;
                }
                count_rest(scorer, tf, leaf, live_docs)?;
                return Ok(None);
            }
        }
        wi += 1;
        if wi >= nwords {
            return Ok(None);
        }
        // A run of full words (a range over documents in index order) is
        // rejected in bulk while nothing narrows the documents to visit,
        // as the document-at-a-time loop's runs are.
        if words[wi] == u64::MAX && leaf.visits_all() {
            let mut ew = wi;
            while ew + 1 < nwords && words[ew + 1] == u64::MAX {
                ew += 1;
            }
            if ew > wi {
                let from = (wi << 6) as i32;
                let to = (((ew + 1) << 6) as i32).min(bits.len() as i32);
                let d = leaf.reject_run(tf, from, to, live_docs);
                if d >= to {
                    wi = ew + 1;
                    if wi >= nwords {
                        return Ok(None);
                    }
                    w = words[wi];
                    continue;
                }
                wi = (d >> 6) as usize;
                w = words[wi] & (u64::MAX << (d & 63));
                continue;
            }
        }
        w = words[wi];
    }
}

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
