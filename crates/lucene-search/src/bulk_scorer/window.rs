//! An inner window's match bits and score slots.

use super::INNER_WINDOW_SIZE;

/// `INNER_WINDOW_SIZE` in 64-bit words.
const WINDOW_WORDS: usize = INNER_WINDOW_SIZE as usize / 64;

/// An inner window's documents (bit `i` is the window's `i`-th): only the
/// words a window of a given length covers are read and cleared, and an
/// index is masked to the window, so it is never bounds-checked.
pub(super) struct WindowBits(Box<[u64; WINDOW_WORDS]>);

impl WindowBits {
    pub(super) fn new() -> Self {
        Self(Box::new([0; WINDOW_WORDS]))
    }

    #[inline]
    pub(super) fn set(&mut self, i: usize) {
        let i = i & (INNER_WINDOW_SIZE as usize - 1);
        self.0[i >> 6] |= 1u64 << (i & 63);
    }

    /// The words a window of `len` documents covers.
    #[inline]
    pub(super) fn words(&self, len: usize) -> &[u64] {
        &self.0[..len.div_ceil(64).min(WINDOW_WORDS)]
    }

    #[inline]
    pub(super) fn words_mut(&mut self, len: usize) -> &mut [u64] {
        let n = len.div_ceil(64).min(WINDOW_WORDS);
        &mut self.0[..n]
    }

    /// Calls `f` for each set bit below `len`, in order, clearing them.
    #[inline]
    pub(super) fn drain(&mut self, len: usize, mut f: impl FnMut(usize)) {
        for (w, word) in self.words_mut(len).iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            while bits != 0 {
                f((w << 6) | bits.trailing_zeros() as usize);
                bits &= bits.wrapping_sub(1);
            }
        }
    }
}

type WindowScores = Box<[f64; INNER_WINDOW_SIZE as usize]>;

thread_local! {
    /// Only fully drained windows return to the pool. An interrupted batch
    /// can leave nonzero scores, so its buffer is discarded on drop.
    static SCORE_BUFFERS: std::cell::RefCell<Vec<WindowScores>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// How many score buffers a thread keeps.
const KEPT_SCORE_BUFFERS: usize = 4;

/// A window's scores, from and back to the thread's kept buffers.
pub(super) struct PooledScores {
    buffer: Option<WindowScores>,
    dirty: bool,
}

impl PooledScores {
    pub(super) fn new() -> Self {
        let kept = SCORE_BUFFERS
            .try_with(|b| b.borrow_mut().pop())
            .ok()
            .flatten();
        Self {
            buffer: Some(kept.unwrap_or_else(|| Box::new([0.0; INNER_WINDOW_SIZE as usize]))),
            dirty: false,
        }
    }

    /// Start a window before any fallible reads. Recover if the caller reuses
    /// the scorer after an error instead of dropping it.
    pub(super) fn begin(&mut self, matches: &mut WindowBits) {
        if self.dirty {
            matches.0.fill(0);
            self.slots().fill(0.0);
        }
        self.dirty = true;
    }

    #[inline]
    pub(super) fn slots(&mut self) -> &mut [f64; INNER_WINDOW_SIZE as usize] {
        self.buffer.as_deref_mut().expect("held until drop")
    }

    /// Sparse windows reuse the last clause's batch. With at least a
    /// quarter window of hits, decoding match bits in fixed blocks pays
    /// for itself and avoids growing the scratch vectors to window size.
    pub(super) fn collect<C: super::ScoringCollector + ?Sized>(
        &mut self,
        matches: &mut WindowBits,
        len: usize,
        base: i32,
        collector: &mut C,
        scratch: &mut super::DocScores,
    ) -> usize {
        let count = matches
            .words(len)
            .iter()
            .map(|w| w.count_ones() as usize)
            .sum::<usize>();
        if count < INNER_WINDOW_SIZE as usize / 4 {
            scratch.docs.clear();
            scratch.scores.clear();
            self.drain(matches, len, |i, score| {
                // ARITH: this slot came from a document in [base, inner_max).
                scratch.docs.push(base + i as i32);
                scratch.scores.push(score as f32);
            });
            collect_batch(collector, &scratch.docs, &scratch.scores);
        } else {
            self.collect_dense(matches, len, base, collector);
        }
        count
    }

    fn collect_dense<C: super::ScoringCollector + ?Sized>(
        &mut self,
        matches: &mut WindowBits,
        len: usize,
        base: i32,
        collector: &mut C,
    ) {
        // expand_bitset emits at most 256 ids. Four words fit even when
        // every bit is set. The last word's unused bits are always zero.
        let slots = self.slots();
        let mut docs = [0; 256];
        let mut scores = [0.0; 256];
        for (block, words) in matches.words_mut(len).chunks_mut(4).enumerate() {
            // ARITH: block starts below inner_max and the window spans at most 4096 ids.
            let origin = base + (block * 256) as i32;
            let n = lucene_util::simd::expand_bitset(words, origin, &mut docs);
            words.fill(0);
            if n == 0 {
                continue;
            }
            let docs = &docs[..n];
            let scores = &mut scores[..n];
            for (&doc, score) in docs.iter().zip(scores.iter_mut()) {
                // ARITH: only bits for docs in [base, inner_max) were set.
                let slot = (doc - base) as usize & (INNER_WINDOW_SIZE as usize - 1);
                *score = std::mem::take(&mut slots[slot]) as f32;
            }
            collect_batch(collector, docs, scores);
        }
        self.dirty = false;
    }

    /// BooleanScorer resets a bucket when replaying the matching documents.
    /// The score can be zero, so the bitset alone determines membership.
    #[inline]
    pub(super) fn drain(
        &mut self,
        matches: &mut WindowBits,
        len: usize,
        mut emit: impl FnMut(usize, f64),
    ) {
        let slots = self.slots();
        matches.drain(len, |i| {
            let i = i & (INNER_WINDOW_SIZE as usize - 1);
            emit(i, std::mem::take(&mut slots[i]));
        });
        self.dirty = false;
    }
}

impl Drop for PooledScores {
    fn drop(&mut self) {
        if self.dirty {
            return;
        }
        if let Some(buffer) = self.buffer.take() {
            let _ = SCORE_BUFFERS.try_with(|b| {
                let mut kept = b.borrow_mut();
                if kept.len() < KEPT_SCORE_BUFFERS {
                    kept.push(buffer);
                }
            });
        }
    }
}

#[inline]
fn collect_batch<C: super::ScoringCollector + ?Sized>(
    collector: &mut C,
    docs: &[i32],
    scores: &[f32],
) {
    let from = collector.collect_many(docs, scores, 0);
    for (&doc, &score) in docs[from..].iter().zip(&scores[from..]) {
        collector.collect(doc, score);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bulk_scorer::DocScores;
    use crate::collector::ScoringCollector;

    #[derive(Default)]
    struct Hits(Vec<(i32, u32)>);

    impl ScoringCollector for Hits {
        fn collect(&mut self, doc: i32, score: f32) {
            self.0.push((doc, score.to_bits()));
        }

        fn collect_many(&mut self, docs: &[i32], scores: &[f32], base: i32) -> usize {
            assert_eq!(base, 0);
            assert_eq!(docs.len(), scores.len());
            // Leave a suffix for the scalar collector, even on a full block.
            let n = docs.len() / 2;
            for i in 0..n {
                self.collect(docs[i], scores[i]);
            }
            n
        }
    }

    #[test]
    fn replay_resets_only_matches_across_sparse_and_dense_windows() {
        let mut scores = PooledScores::new();
        let mut bits = WindowBits::new();
        let mut scratch = DocScores::default();
        let base = i32::MAX - INNER_WINDOW_SIZE;
        for len in [4096, 1, 1023, 1024, 1025, 4095, 65, 0] {
            scores.begin(&mut bits);
            let mut expected = Vec::new();
            for i in 0..len {
                if len == 4095 && (256..512).contains(&i) {
                    continue;
                }
                bits.set(i);
                // Repeated contributions, including a zero score. Narrow only once.
                for term in [16777216.0_f32, i as f32, -16777216.0] {
                    scores.slots()[i] += f64::from(term);
                }
                expected.push((base + i as i32, (i as f32).to_bits()));
            }
            let mut hits = Hits::default();
            assert_eq!(
                scores.collect(&mut bits, len, base, &mut hits, &mut scratch),
                expected.len()
            );
            assert_eq!(hits.0, expected);
            assert!(bits.0.iter().all(|&word| word == 0));
            assert!(scores.slots().iter().all(|s| s.to_bits() == 0));
        }
    }

    #[test]
    fn interrupted_windows_never_leak_scores_into_reuse() {
        let mut bits = WindowBits::new();
        let mut scores = PooledScores::new();
        scores.begin(&mut bits);
        bits.set(4095);
        scores.slots()[4095] += 8.0;
        // A postings error skipped replay. Retry on the same scorer.
        scores.begin(&mut bits);
        assert_eq!(scores.slots()[4095], 0.0);
        assert!(bits.0.iter().all(|&word| word == 0));
        bits.set(2);
        scores.slots()[2] += 42.0;
        drop(scores);
        // Another error dropped the scorer before any bucket was reset.
        assert_eq!(PooledScores::new().slots()[2], 0.0);
    }
}
