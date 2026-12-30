//! [`FreqSumScorer`]'s batches for a synonym: a window of documents at a
//! time (under a threshold, inside one block whose impacts can compete),
//! each member's postings read straight through into the window's
//! frequencies, in the way `BooleanScorer` buckets a disjunction, instead of
//! a priority queue step per document.
//!
//! Every document of the window gets the frequency the queue would give it:
//! `boost * freq` per member on it, summed. The sum is read member by member
//! in term order here, in queue order there; the two orders agree to the bit
//! when there are at most two members (a float sum of two is commutative) or
//! every boost is `1` (whole frequencies add exactly), which is when
//! [`eligible`] lets a scorer take this path.

use super::FreqSumScorer;
use crate::bulk_scorer::DocScores;
use crate::Result;
use lucene_codecs::postings::NO_MORE_DOCS;
use lucene_util::fixed_bit_set::FixedBitSet;

/// Documents per window: 64 words of matches and their frequencies.
pub(super) const WINDOW: usize = 4096;

/// The window's matches and frequencies, reused across windows.
pub(super) struct Window {
    words: Box<[u64; WINDOW / 64]>,
    freqs: Box<[f32; WINDOW]>,
    /// One member's postings, a decoded block at a time.
    docs: Vec<i32>,
    member_freqs: Vec<i32>,
    /// The last window held under [`SPARSE_DOCS`] documents: merge the
    /// members' postings a document at a time ([`merged`]) instead.
    sparse: bool,
}

/// A window holding fewer documents than this costs more to scan (its 64
/// words) than to merge them a document at a time.
const SPARSE_DOCS: usize = 32;

impl Window {
    pub(super) fn new() -> Self {
        Self {
            words: Box::new([0; WINDOW / 64]),
            freqs: Box::new([0.0; WINDOW]),
            docs: Vec::new(),
            member_freqs: Vec::new(),
            sparse: false,
        }
    }
}

/// Documents of a member read a step at a time in each window before the
/// rest is read a decoded block at a time.
const STEPPED: usize = 16;

/// Adds frequency `f` for `doc` (`base <= doc < base + WINDOW`) to the
/// window; `first` when no other member has marked the window yet.
#[inline(always)]
fn add(
    words: &mut [u64; WINDOW / 64],
    freqs: &mut [f32; WINDOW],
    first: bool,
    base: i32,
    doc: i32,
    f: f32,
) {
    // ARITH: `base <= doc < base + WINDOW`.
    #[allow(clippy::arithmetic_side_effects)]
    let i = (doc - base) as usize;
    let (word, bit) = (i >> 6, 1u64 << (i & 63));
    if first || words[word] & bit == 0 {
        words[word] |= bit;
        freqs[i] = f;
    } else {
        freqs[i] += f;
    }
}

/// Whether a synonym's frequencies sum to the same bits in any member order:
/// see the module documentation.
pub(super) fn eligible(weights: &[f32]) -> bool {
    weights.len() <= 2 || weights.iter().all(|&w| w == 1.0)
}

/// The scorer's next documents below `up_to` with their scores, one window
/// at a time until a window holds a live document or the members pass
/// `up_to`. Leaves the scorer on its first document at or after the last
/// window's end, as document-at-a-time stepping would.
pub(super) fn next_docs_and_scores(
    s: &mut FreqSumScorer<'_>,
    window: &mut Window,
    up_to: i32,
    live_docs: Option<&FixedBitSet>,
    out: &mut DocScores,
) -> Result<()> {
    out.docs.clear();
    out.scores.clear();
    s.batch_freqs.clear();
    if window.sparse {
        merged(s, window, up_to, live_docs, out)?;
        return s.score_batch(out);
    }
    loop {
        let mut base = s.approx.doc_id();
        // Under a threshold, `ImpactsDISI`: the window starts at the first
        // block whose merged impacts can still compete, and ends with it.
        let target = s.competitive_target(base)?;
        if target > base {
            base = s.approx.advance(target)?;
        }
        if base >= up_to || base == NO_MORE_DOCS {
            return Ok(());
        }
        // ARITH: `base < up_to <= i32::MAX`, saturating past it.
        let mut end = up_to.min(base.saturating_add(WINDOW as i32));
        if s.impacts && s.min_competitive > 0.0 && s.up_to >= base {
            end = end.min(s.up_to.saturating_add(1));
        }
        let Window {
            words,
            freqs,
            docs,
            member_freqs,
            ..
        } = &mut *window;
        for (k, (m, &w)) in s.approx.subs.iter_mut().zip(&s.weights).enumerate() {
            let mut doc = m.cursor.doc_id();
            if doc < base {
                doc = m.cursor.advance(base).map_err(super::pe)?;
            }
            // `DisiWrapperFreq.freq()`: `boost * pe.freq()`. The first member
            // finds the window empty.
            let first = k == 0;
            // A few documents a step at a time: a sparse member's window
            // holds only these, and a block copy would cost more than them.
            let mut stepped = 0;
            while doc < end && stepped < STEPPED {
                add(words, freqs, first, base, doc, w * m.freq() as f32);
                doc = m.cursor.next_doc().map_err(super::pe)?;
                stepped += 1;
            }
            // A dense one: the rest a decoded block at a time, its
            // frequencies alongside.
            while m.cursor.doc_id() < end {
                m.cursor
                    .next_postings_at_most(end, usize::MAX, docs, member_freqs)
                    .map_err(super::pe)?;
                if docs.is_empty() {
                    break;
                }
                for (&doc, &freq) in docs.iter().zip(member_freqs.iter()) {
                    add(words, freqs, first, base, doc, w * freq as f32);
                }
            }
        }
        let mut found = 0usize;
        for (k, word) in window.words.iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            found += bits.count_ones() as usize;
            while bits != 0 {
                // ARITH: `k < 64` and a bit index under 64 stay in the window.
                #[allow(clippy::arithmetic_side_effects)]
                let i = (k << 6) | bits.trailing_zeros() as usize;
                bits &= bits.wrapping_sub(1);
                // ARITH: `i < WINDOW`, so `base + i < end`.
                #[allow(clippy::arithmetic_side_effects)]
                let doc = base + i as i32;
                if live_docs.is_none_or(|l| l.get_doc(doc)) {
                    out.docs.push(doc);
                    s.batch_freqs.push(window.freqs[i]);
                }
            }
        }
        s.approx.resync();
        // A window cut short by `up_to` or a block bound says nothing of
        // the density.
        // ARITH: `base < end <= base + WINDOW`.
        #[allow(clippy::arithmetic_side_effects)]
        if (end - base) as usize == WINDOW {
            window.sparse = found < SPARSE_DOCS;
        }
        if !out.docs.is_empty() {
            break;
        }
    }
    s.score_batch(out)
}

/// [`next_docs_and_scores`] over sparse members: the next documents below
/// `up_to` in order, each summing its members' `boost * freq` in member
/// order (as a window does), up to a batch. Goes back to windows once the
/// documents are dense again.
fn merged(
    s: &mut FreqSumScorer<'_>,
    window: &mut Window,
    up_to: i32,
    live_docs: Option<&FixedBitSet>,
    out: &mut DocScores,
) -> Result<()> {
    loop {
        let mut base = s.approx.doc_id();
        let target = s.competitive_target(base)?;
        if target > base {
            base = s.approx.advance(target)?;
        }
        if base >= up_to || base == NO_MORE_DOCS {
            return Ok(());
        }
        let mut end = up_to;
        if s.impacts && s.min_competitive > 0.0 && s.up_to >= base {
            end = end.min(s.up_to.saturating_add(1));
        }
        for m in &mut s.approx.subs {
            if m.cursor.doc_id() < base {
                m.cursor.advance(base).map_err(super::pe)?;
            }
        }
        let (mut seen, mut last) = (0usize, base);
        loop {
            let doc = s
                .approx
                .subs
                .iter()
                .map(|m| m.cursor.doc_id())
                .min()
                .unwrap_or(NO_MORE_DOCS);
            if doc >= end {
                break;
            }
            let mut f = 0.0f32;
            for (m, &w) in s.approx.subs.iter_mut().zip(&s.weights) {
                if m.cursor.doc_id() == doc {
                    f += w * m.freq() as f32;
                    m.cursor.next_doc().map_err(super::pe)?;
                }
            }
            seen += 1;
            last = doc;
            if live_docs.is_none_or(|l| l.get_doc(doc)) {
                out.docs.push(doc);
                s.batch_freqs.push(f);
                if out.docs.len() >= crate::exec::NEXT_DOCS_BATCH {
                    break;
                }
            }
        }
        s.approx.resync();
        // ARITH: `base <= last`, both doc ids.
        #[allow(clippy::arithmetic_side_effects)]
        let span = (last - base) as usize + 1;
        window.sparse = seen.saturating_mul(WINDOW) < SPARSE_DOCS.saturating_mul(span);
        if !out.docs.is_empty() {
            return Ok(());
        }
    }
}
