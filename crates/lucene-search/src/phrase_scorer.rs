//! Two-phase phrase scoring over lazy positions: a port of Lucene 10.5.0's
//! `PhraseScorer` driving `ExactPhraseMatcher` / `SloppyPhraseMatcher`.
//!
//! The approximation is the conjunction of the phrase's terms, walked as a
//! leapfrog over [`PositionsCursor`]s (rarest term leads). A candidate
//! document is then confirmed in two steps, the way `PhraseScorer.matches`
//! does it:
//!
//! 1. Once the collector has a threshold, the best score the document could
//!    possibly reach -- its phrase frequency is at most the smallest of its
//!    terms' frequencies (`PhraseMatcher.maxFreq`) -- is checked first. A
//!    document that cannot compete is rejected **without reading a single
//!    position**.
//! 2. Otherwise an exact phrase is matched as `ExactPhraseMatcher` does
//!    ([`exact_phrase_freq`]): each term's positions are read one at a time,
//!    only as far as the matching needs, and the rest are left for the
//!    cursor to step over. A sloppy phrase reads each term's positions into a
//!    small reused buffer for [`crate::sloppy_phrase::sloppy_phrase_freq_in`].
//!
//! Positions are decoded only for documents that reach step 2, and each
//! term's `.pos` stream is only ever stepped forward.

use lucene_codecs::postings::{Impact, PositionsCursor, NO_MORE_DOCS};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::bulk_scorer::min_competitive_score;
use crate::collector::ScoringCollector;
use crate::field_norms::FieldNormsCursor;
use crate::{blocktree, similarity, sloppy_phrase, Result};

/// One phrase term's cursor and its slot in the phrase.
struct PhraseLeg<'a> {
    cursor: PositionsCursor<'a>,
    /// Index into the phrase's terms, i.e. into the per-document position
    /// buffers the matchers read.
    slot: usize,
}

/// Scores every document of the segment that contains the phrase.
///
/// `cursors[i]` is the cursor for `query.terms[i]`; `cost[i]` its document
/// frequency. `weight` is the summed idf, `slop` the query's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn score_phrase<C: ScoringCollector>(
    cursors: Vec<(PositionsCursor<'_>, i64)>,
    weight: f32,
    slop: u32,
    repeats: &sloppy_phrase::PhraseRepeats,
    mut norms: Option<FieldNormsCursor<'_, '_>>,
    live_docs: Option<&FixedBitSet>,
    collector: &mut C,
) -> Result<()> {
    let n = cursors.len();
    // `ConjunctionDISI` leads with the cheapest iterator. A cursor holds its
    // block buffers inline (kilobytes), so the order is found on the costs
    // alone (a stable sort, ties in term order) and the cursors are swapped
    // into it in place; the legs then reuse the cursors' own allocation.
    let mut cursors = cursors;
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| cursors[i].1);
    // `at[slot]`: where the cursor of term `slot` stands now.
    let mut at: Vec<usize> = (0..n).collect();
    let mut slot_at: Vec<usize> = (0..n).collect();
    for (pos, &slot) in order.iter().enumerate() {
        let from = at[slot];
        if from != pos {
            cursors.swap(pos, from);
            let displaced = slot_at[pos];
            at[displaced] = from;
            slot_at[from] = displaced;
            at[slot] = pos;
            slot_at[pos] = slot;
        }
    }
    for (entry, &slot) in cursors.iter_mut().zip(&order) {
        entry.1 = slot as i64;
    }
    let mut legs: Vec<PhraseLeg<'_>> = cursors
        .into_iter()
        .map(|(cursor, slot)| PhraseLeg {
            cursor,
            slot: slot as usize,
        })
        .collect();

    let mut positions: Vec<Vec<i32>> = vec![Vec::new(); n];
    // `ExactPhraseMatcher`'s per-term state, by slot.
    let mut at_slot = vec![(0i32, 0i32); n];
    // The sloppy matcher's buffers, reused across documents.
    let mut scratch = sloppy_phrase::SloppyScratch::default();
    let unnormed = similarity::UNNORMED_NORM_INVERSE;

    let pe = |e| -> crate::Error { blocktree::Error::Postings(e).into() };
    // The collector's threshold the cached `min_x` was found for.
    let mut min_x_for = f32::NAN.to_bits();
    let mut min_x = None;
    // `ExactPhraseMatcher`'s `ImpactsDISI`: under a threshold, an exact
    // phrase skips the lead's blocks whose merged impacts cannot compete.
    // Built at the first threshold: most phrases never see one.
    let mut skip: Option<ImpactSkip> = None;
    // The skip's `upTo` and the threshold it was found for, kept here so a
    // document inside a checked block costs one compare.
    let mut skip_up_to = -1;
    let mut skip_min = 0.0f32.to_bits();
    let mut doc = legs[0].cursor.next_doc().map_err(pe)?;
    'outer: while doc != NO_MORE_DOCS {
        if slop == 0 && doc > skip_up_to {
            let min = min_competitive_score(collector);
            match skip_block(
                &mut skip,
                &mut skip_up_to,
                &mut skip_min,
                &mut legs,
                doc,
                min,
                weight,
                norms.as_ref(),
            )? {
                NO_MORE_DOCS => break,
                target if target > doc => {
                    doc = legs[0].cursor.advance(target).map_err(pe)?;
                    continue 'outer;
                }
                _ => {}
            }
        }
        for i in 1..n {
            let mut other = legs[i].cursor.doc_id();
            if other < doc {
                other = legs[i].cursor.advance(doc).map_err(pe)?;
            }
            if other != doc {
                doc = legs[0].cursor.advance(other).map_err(pe)?;
                continue 'outer;
            }
        }
        if live_docs.is_none_or(|l| l.get_doc(doc)) {
            let min_competitive = min_competitive_score(collector);
            if min_competitive.to_bits() != min_x_for {
                min_x_for = min_competitive.to_bits();
                // A new threshold bounds the current block again.
                if min_competitive.to_bits() != skip_min {
                    skip_up_to = -1;
                }
                min_x = min_competitive_x(weight, min_competitive);
            }
            // `PhraseScorer.matches`: if even `matcher.maxFreq()` cannot
            // compete, no position needs reading. An exact phrase occurs at
            // most as often as its rarest term; a sloppy one's frequency is at
            // most the `float` sum of its terms' (`SloppyPhraseMatcher.maxFreq`:
            // each position heads at most one match of weight at most 1).
            // The norm is read once a document needs it: to bound it here, or
            // to score a match (`PhraseScorer.score`), never for a candidate
            // whose positions do not line up.
            let mut norm_inverse = None;
            let competitive = min_competitive <= 0.0 || {
                let norm = match norms.as_mut() {
                    Some(nc) => nc.norm_inverse(doc)?,
                    None => unnormed,
                };
                norm_inverse = Some(norm);
                let max_freq = if slop == 0 {
                    match &legs[..] {
                        [a, b] => a.cursor.freq().min(b.cursor.freq()) as f32,
                        _ => legs.iter().map(|l| l.cursor.freq()).min().unwrap_or(0) as f32,
                    }
                } else {
                    legs.iter()
                        .fold(0.0f32, |sum, l| sum + l.cursor.freq() as f32)
                };
                // `do_score(weight, max_freq, norm_inverse) >= min_competitive`,
                // without its divide: see `min_competitive_x`.
                min_x.is_some_and(|t| max_freq * norm >= t)
            };
            if competitive {
                let freq = if slop == 0 {
                    exact_phrase_freq(&mut legs, &mut at_slot, |slot| slot as i32, 0, false)? as f32
                } else if let [a, b] = &mut legs[..] {
                    if a.cursor.freq() == 1 && b.cursor.freq() == 1 {
                        // A pair whose terms each occur once in the document
                        // (most documents of a short field): one position
                        // each, read in place. The legs stand in rarity
                        // order: `slot` says which is the phrase's first term.
                        let pa = a.cursor.next_position().map_err(pe)?;
                        let pb = b.cursor.next_position().map_err(pe)?;
                        let (first, second) = if a.slot == 0 { (pa, pb) } else { (pb, pa) };
                        sloppy_phrase::sloppy_phrase_freq_in(
                            &mut scratch,
                            &[&[first], &[second]],
                            repeats,
                            slop,
                        )
                    } else {
                        buffered_sloppy_freq(
                            &mut legs,
                            &mut positions,
                            &mut scratch,
                            repeats,
                            slop,
                        )?
                    }
                } else {
                    buffered_sloppy_freq(&mut legs, &mut positions, &mut scratch, repeats, slop)?
                };
                if freq > 0.0 {
                    let norm_inverse = match (norm_inverse, norms.as_mut()) {
                        (Some(norm), _) => norm,
                        (None, Some(nc)) => nc.norm_inverse(doc)?,
                        (None, None) => unnormed,
                    };
                    let score = similarity::do_score(weight, freq, norm_inverse);
                    collector.collect(doc, score);
                }
            }
        }
        doc = legs[0].cursor.next_doc().map_err(pe)?;
    }
    Ok(())
}

/// Every term's positions in the document, then `SloppyPhraseMatcher`'s
/// frequency over them.
fn buffered_sloppy_freq(
    legs: &mut [PhraseLeg<'_>],
    positions: &mut [Vec<i32>],
    scratch: &mut sloppy_phrase::SloppyScratch,
    repeats: &sloppy_phrase::PhraseRepeats,
    slop: u32,
) -> Result<f32> {
    let pe = |e| -> crate::Error { blocktree::Error::Postings(e).into() };
    for leg in legs.iter_mut() {
        let buf = &mut positions[leg.slot];
        buf.clear();
        leg.cursor.positions_until(buf, i32::MAX).map_err(pe)?;
    }
    // A stack array for any ordinary phrase, a heap `Vec` only past eight terms.
    let mut inline: [&[i32]; 8] = [&[]; 8];
    let spilled: Vec<&[i32]>;
    let slices: &[&[i32]] = if positions.len() <= inline.len() {
        for (slot, p) in inline.iter_mut().zip(positions.iter()) {
            *slot = p.as_slice();
        }
        &inline[..positions.len()]
    } else {
        spilled = positions.iter().map(|p| p.as_slice()).collect();
        &spilled
    };
    Ok(sloppy_phrase::sloppy_phrase_freq_in(
        scratch, slices, repeats, slop,
    ))
}

/// What `ExactPhraseMatcher` reads of one phrase term in the current document.
pub(crate) trait ExactLeg {
    fn freq(&self) -> i32;
    fn next_position(&mut self) -> Result<i32>;
    /// The term's index in the phrase.
    fn slot(&self) -> usize;
    /// Every position of the document not yet read, appended to `out`.
    fn positions_into(&mut self, out: &mut Vec<i32>) -> Result<()> {
        self.positions_until(out, i32::MAX)
    }
    /// [`Self::positions_into`] that may stop once a position past `limit`
    /// is read, leaving the rest unread.
    fn positions_until(&mut self, out: &mut Vec<i32>, limit: i32) -> Result<()> {
        for _ in 0..self.freq() {
            let p = self.next_position()?;
            out.push(p);
            if p > limit {
                break;
            }
        }
        Ok(())
    }
}

impl ExactLeg for PhraseLeg<'_> {
    fn freq(&self) -> i32 {
        self.cursor.freq()
    }
    #[inline]
    fn next_position(&mut self) -> Result<i32> {
        self.cursor
            .next_position()
            .map_err(|e| blocktree::Error::Postings(e).into())
    }
    fn slot(&self) -> usize {
        self.slot
    }
    fn positions_until(&mut self, out: &mut Vec<i32>, limit: i32) -> Result<()> {
        self.cursor
            .positions_until(out, limit)
            .map_err(|e| blocktree::Error::Postings(e).into())
    }
}

/// `ExactPhraseMatcher.reset`, then `nextMatch` until it fails: the phrase's
/// frequency in the document, or `1` at its first occurrence when
/// `stop_at_first`. Positions are read only as far as the matching needs:
/// once any term runs out, the rest of every term's positions stay unread
/// for the cursor to step over. The slot `lead` advances after each match, so
/// the frequency counts its occurrences and not a repeated position of
/// another slot; `at` (one entry per slot) holds each term's position minus
/// its offset and the positions it has left.
pub(crate) fn exact_phrase_freq<L: ExactLeg>(
    legs: &mut [L],
    at: &mut [(i32, i32)],
    offset: impl Fn(usize) -> i32,
    lead: usize,
    stop_at_first: bool,
) -> Result<i32> {
    if let [a, b] = legs {
        let (a, b) = if a.slot() == lead { (a, b) } else { (b, a) };
        let (oa, ob) = (offset(a.slot()), offset(b.slot()));
        return exact_pair_freq(a, b, oa, ob, stop_at_first);
    }
    for leg in legs.iter_mut() {
        let slot = leg.slot();
        let first = leg.next_position()?;
        at[slot] = (
            first.wrapping_sub(offset(slot)),
            leg.freq().saturating_sub(1),
        );
    }
    let mut freq = 0i32;
    loop {
        // Every term must sit at the same phrase start.
        let target = legs.iter().map(|l| at[l.slot()].0).max().unwrap_or(0);
        let mut aligned = true;
        for leg in legs.iter_mut() {
            let slot = leg.slot();
            let (rel, left) = &mut at[slot];
            while *rel < target {
                if *left <= 0 {
                    return Ok(freq);
                }
                *left = left.saturating_sub(1);
                *rel = leg.next_position()?.wrapping_sub(offset(slot));
            }
            aligned &= *rel == target;
        }
        if aligned {
            freq = freq.saturating_add(1);
            if stop_at_first {
                return Ok(freq);
            }
            let Some(leg) = legs.iter_mut().find(|l| l.slot() == lead) else {
                return Ok(freq);
            };
            let (rel, left) = &mut at[lead];
            if *left <= 0 {
                return Ok(freq);
            }
            *left = left.saturating_sub(1);
            *rel = leg.next_position()?.wrapping_sub(offset(lead));
        }
    }
}

/// [`exact_phrase_freq`] for two terms, `a` the leading one: a two-pointer
/// walk over their positions, each read only when the other has moved past it.
#[inline]
fn exact_pair_freq<L: ExactLeg>(
    a: &mut L,
    b: &mut L,
    oa: i32,
    ob: i32,
    stop_at_first: bool,
) -> Result<i32> {
    let (mut left_a, mut left_b) = (a.freq(), b.freq());
    if !stop_at_first && left_a >= BULK_PAIR_FREQ && left_b >= BULK_PAIR_FREQ {
        return bulk_pair_freq(a, b, oa, ob);
    }
    let mut ra = a.next_position()?.wrapping_sub(oa);
    let mut rb = b.next_position()?.wrapping_sub(ob);
    // Most documents of a short field hold each term once.
    if left_a == 1 && left_b == 1 {
        return Ok(i32::from(ra == rb));
    }
    let mut freq = 0i32;
    loop {
        if ra < rb {
            left_a = left_a.saturating_sub(1);
            if left_a <= 0 {
                return Ok(freq);
            }
            ra = a.next_position()?.wrapping_sub(oa);
        } else if rb < ra {
            left_b = left_b.saturating_sub(1);
            if left_b <= 0 {
                return Ok(freq);
            }
            rb = b.next_position()?.wrapping_sub(ob);
        } else {
            freq = freq.saturating_add(1);
            left_a = left_a.saturating_sub(1);
            if stop_at_first || left_a <= 0 {
                return Ok(freq);
            }
            ra = a.next_position()?.wrapping_sub(oa);
        }
    }
}

/// From this many positions of each term in a document, a counted pair reads
/// both lists whole and merges them without branches: two frequent words of
/// a long document ("of the") take most positions either way, and reading
/// them one at a time cost 30% on Wikipedia articles.
const BULK_PAIR_FREQ: i32 = 8;

/// Positions [`bulk_pair_freq`] keeps buffered per term between documents.
const PAIR_POSITIONS_KEPT: usize = 1 << 16;

thread_local! {
    /// [`bulk_pair_freq`]'s position buffers, reused across documents.
    static PAIR_POSITIONS: std::cell::RefCell<(Vec<i32>, Vec<i32>)> =
        const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

/// [`exact_pair_freq`]'s count over both terms' whole position lists: the
/// matches of `a`'s positions, as the lazy walk counts them.
#[inline(never)]
fn bulk_pair_freq<L: ExactLeg>(a: &mut L, b: &mut L, oa: i32, ob: i32) -> Result<i32> {
    PAIR_POSITIONS.with_borrow_mut(|(pa, pb)| {
        pa.clear();
        pb.clear();
        // `b` at `p - oa + ob` for each position `p` of `a`; positions wrap as
        // Java's `int` arithmetic does.
        let shift = ob.wrapping_sub(oa);
        // The shorter list whole, the longer only as far as the shorter's
        // last position can still match: a frequent word paired with one that
        // clusters early reads no more than the lazy walk (plus one block).
        if a.freq() <= b.freq() {
            a.positions_into(pa)?;
            let last = pa.last().map_or(i32::MIN, |&p| p.wrapping_add(shift));
            b.positions_until(pb, last)?;
        } else {
            b.positions_into(pb)?;
            let last = pb.last().map_or(i32::MIN, |&p| p.wrapping_sub(shift));
            a.positions_until(pa, last)?;
        }
        let (mut i, mut j, mut freq) = (0usize, 0usize, 0i32);
        while i < pa.len() && j < pb.len() {
            let target = pa[i].wrapping_add(shift);
            let p = pb[j];
            let behind = p < target;
            freq = freq.wrapping_add(i32::from(p == target));
            // ARITH: `i < pa.len()` and `j < pb.len()`, so neither overflows.
            #[allow(clippy::arithmetic_side_effects)]
            {
                j += usize::from(behind);
                i += usize::from(!behind);
            }
        }
        // A huge document's lists are not kept for the rest of the thread.
        for buf in [pa, pb] {
            if buf.capacity() > PAIR_POSITIONS_KEPT {
                buf.clear();
                buf.shrink_to(PAIR_POSITIONS_KEPT);
            }
        }
        Ok(freq)
    })
}

/// One `ImpactsDISI.advanceTarget` step of [`score_phrase`], out of line so
/// the per-document loop stays as tight as without it: the first document
/// at or after `doc` whose block can still compete with `min`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn skip_block(
    skip: &mut Option<ImpactSkip>,
    skip_up_to: &mut i32,
    skip_min: &mut u32,
    legs: &mut [PhraseLeg<'_>],
    doc: i32,
    min: f32,
    weight: f32,
    norms: Option<&FieldNormsCursor<'_, '_>>,
) -> Result<i32> {
    // A new threshold may make blocks skippable that were not: bounding
    // earns its keep again from scratch.
    if let Some(sk) = skip.as_mut().filter(|_| min.to_bits() != *skip_min) {
        sk.checked = 0;
        sk.skipped = 0;
    }
    if min > 0.0 && skip.as_ref().is_none_or(|sk| sk.pays()) {
        let sk = skip.get_or_insert_with(|| ImpactSkip::new(legs.len(), weight, norms));
        // `ImpactsDISI.setMinCompetitiveScore`: a new threshold bounds the
        // current block again.
        if min.to_bits() != *skip_min {
            sk.up_to = -1;
        }
        *skip_min = min.to_bits();
        let target = sk.advance_target(legs, doc, min)?;
        *skip_up_to = sk.up_to;
        Ok(target)
    } else {
        // Before the first threshold, or once bounding stopped paying: no
        // block is checked until the threshold changes, which the candidate
        // loop notices (it resets `skip_up_to`) the next time it reads it.
        *skip_min = min.to_bits();
        *skip_up_to = NO_MORE_DOCS;
        Ok(doc)
    }
}

/// `ImpactsDISI` over `ExactPhraseMatcher.mergeImpacts`: block boundaries
/// are the lead's (the rarest term's), a block's impacts every term's merged
/// by frequency. The same walk as `exec::phrase::PhraseScorer`'s.
struct ImpactSkip {
    /// `ImpactsDISI.upTo`.
    up_to: i32,
    /// `MaxScoreCache`, per level: the level's `docIdUpTo` and its bound.
    cache: [(i32, f32); 2],
    term_impacts: Vec<Vec<Impact>>,
    merged: Vec<Impact>,
    weight: f32,
    norm_table: Option<Box<[f32; 256]>>,
    /// Blocks bounded so far, and how many of them were skipped.
    checked: u32,
    skipped: u32,
}

impl ImpactSkip {
    fn new(n: usize, weight: f32, norms: Option<&FieldNormsCursor<'_, '_>>) -> Self {
        Self {
            up_to: -1,
            cache: [(-1, 0.0); 2],
            term_impacts: vec![Vec::new(); n],
            merged: Vec::new(),
            weight,
            norm_table: norms.map(|n| Box::new(*n.norm_inverse_table())),
            checked: 0,
            skipped: 0,
        }
    }

    /// Whether bounding blocks still skips enough to pay for itself: past
    /// the first 16 blocks, at least one in 16 must have been skipped. Where
    /// the phrase's blocks all compete (every block holds a document as good
    /// as the threshold), the per-document `maxFreq` check alone is cheaper.
    fn pays(&self) -> bool {
        self.checked < 16 || self.skipped.saturating_mul(16) >= self.checked
    }

    fn num_levels(lead: &PositionsCursor<'_>) -> usize {
        if !lead.docs().has_freqs() || lead.docs().level1_last_doc_id() == NO_MORE_DOCS {
            1
        } else {
            2
        }
    }

    fn doc_id_up_to(c: &PositionsCursor<'_>, level: usize) -> i32 {
        if !c.docs().has_freqs() {
            return NO_MORE_DOCS;
        }
        match level {
            0 => c.docs().level0_last_doc_id(),
            1 => c.docs().level1_last_doc_id(),
            _ => NO_MORE_DOCS,
        }
    }

    fn level_impacts(c: &mut PositionsCursor<'_>, level: usize, out: &mut Vec<Impact>) {
        out.clear();
        let c = c.docs_mut();
        if !c.has_freqs() {
            out.push(Impact { freq: 1, norm: 1 });
        } else if level == 0 && c.level0_last_doc_id() != NO_MORE_DOCS {
            out.extend_from_slice(c.level0_impacts());
        } else if level == 1 {
            out.extend_from_slice(c.level1_impacts());
        } else {
            out.push(Impact {
                freq: i32::MAX,
                norm: 1,
            });
        }
    }

    /// `MaxScoreCache.getMaxScoreForLevel`.
    fn level_max(&mut self, legs: &mut [PhraseLeg<'_>], level: usize) -> f32 {
        let level_up_to = Self::doc_id_up_to(&legs[0].cursor, level);
        if self.cache[level].0 >= level_up_to {
            return self.cache[level].1;
        }
        let mut used = 0;
        for leg in legs.iter_mut() {
            let c = &mut leg.cursor;
            let levels = Self::num_levels(c);
            let Some(term_level) = (0..levels).find(|&l| Self::doc_id_up_to(c, l) >= level_up_to)
            else {
                continue;
            };
            let out = &mut self.term_impacts[used];
            Self::level_impacts(c, term_level, out);
            if out.is_empty() || out[0] == crate::exec::phrase::DUMMY_IMPACT {
                continue;
            }
            used += 1;
        }
        crate::exec::phrase::merge_impacts(&self.term_impacts[..used], &mut self.merged);
        let max = crate::bulk_scorer::bound(self.norm_table.as_deref(), self.weight, &self.merged);
        self.cache[level] = (level_up_to, max);
        max
    }

    fn advance_shallow(&mut self, legs: &mut [PhraseLeg<'_>], target: i32) -> Result<i32> {
        for leg in legs.iter_mut() {
            leg.cursor
                .docs_mut()
                .advance_shallow(target)
                .map_err(blocktree::Error::Postings)?;
        }
        Ok(Self::doc_id_up_to(&legs[0].cursor, 0))
    }

    /// `ImpactsDISI.advanceTarget`: the first doc at or after `target` in a
    /// block that can still reach `min`.
    #[inline(never)]
    fn advance_target(
        &mut self,
        legs: &mut [PhraseLeg<'_>],
        mut target: i32,
        min: f32,
    ) -> Result<i32> {
        if target <= self.up_to {
            return Ok(target);
        }
        self.up_to = self.advance_shallow(legs, target)?;
        let mut max = self.level_max(legs, 0);
        self.checked = self.checked.saturating_add(1);
        loop {
            if max >= min {
                return Ok(target);
            }
            self.skipped = self.skipped.saturating_add(1);
            if self.up_to == NO_MORE_DOCS {
                return Ok(NO_MORE_DOCS);
            }
            // `MaxScoreCache.getSkipUpTo`.
            let levels = Self::num_levels(&legs[0].cursor);
            let mut level = levels - 1;
            let mut here = false;
            for l in 0..levels {
                if self.level_max(legs, l) >= min {
                    if l == 0 {
                        here = true;
                    } else {
                        level = l - 1;
                    }
                    break;
                }
            }
            target = if here {
                self.up_to.saturating_add(1)
            } else {
                let skip = Self::doc_id_up_to(&legs[0].cursor, level);
                if skip == NO_MORE_DOCS {
                    return Ok(NO_MORE_DOCS);
                }
                skip.saturating_add(1)
            };
            self.up_to = self.advance_shallow(legs, target)?;
            max = self.level_max(legs, 0);
        }
    }
}

/// The smallest `x >= 0` with `weight - weight / (1 + x) >= min` --
/// [`similarity::do_score`] with `x = freq * norm_inverse` -- or `None` when
/// no `x` reaches `min`.
///
/// Every step of that expression rounds monotonically in `x` (the add, the
/// divide and the subtract), so whether a document can compete is exactly
/// whether its `x` is at least this threshold. It only changes when the
/// collector's minimum does, so the binary search over the floats' bit
/// patterns (ordered like the values for `x >= 0`) is paid per threshold
/// rather than a divide per candidate document.
fn min_competitive_x(weight: f32, min: f32) -> Option<f32> {
    let score = |x: f32| weight - weight / (1.0 + x);
    if score(0.0) >= min {
        return Some(0.0);
    }
    let (mut lo, mut hi) = (0.0f32.to_bits(), f32::INFINITY.to_bits());
    if score(f32::from_bits(hi)) < min {
        return None;
    }
    // `score(lo) < min <= score(hi)`.
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if score(f32::from_bits(mid)) >= min {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(f32::from_bits(hi))
}

#[cfg(test)]
mod tests;
