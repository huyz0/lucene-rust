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

    /// Sets bit `i`; whether it was already set.
    #[inline]
    pub(super) fn test_and_set(&mut self, i: usize) -> bool {
        let i = i & (INNER_WINDOW_SIZE as usize - 1);
        let (word, bit) = (i >> 6, 1u64 << (i & 63));
        let was = self.0[word] & bit != 0;
        self.0[word] |= bit;
        was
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
    /// Score buffers of finished [`MaxScore`]s. A slot's content is only read
    /// after the window's first write to it (see [`WindowBits::test_and_set`]),
    /// so a reused buffer needs no clearing, and a segment's scorer costs no
    /// 32 KiB zero fill.
    static SCORE_BUFFERS: std::cell::RefCell<Vec<WindowScores>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// How many score buffers a thread keeps.
const KEPT_SCORE_BUFFERS: usize = 4;

/// A window's scores, from and back to the thread's kept buffers.
pub(super) struct PooledScores(Option<WindowScores>);

impl PooledScores {
    pub(super) fn new() -> Self {
        let kept = SCORE_BUFFERS
            .try_with(|b| b.borrow_mut().pop())
            .ok()
            .flatten();
        Self(Some(kept.unwrap_or_else(|| {
            Box::new([0.0; INNER_WINDOW_SIZE as usize])
        })))
    }
}

impl std::ops::Deref for PooledScores {
    type Target = [f64; INNER_WINDOW_SIZE as usize];
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.0.as_deref().expect("held until drop")
    }
}

impl std::ops::DerefMut for PooledScores {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_deref_mut().expect("held until drop")
    }
}

impl Drop for PooledScores {
    fn drop(&mut self) {
        if let Some(buffer) = self.0.take() {
            let _ = SCORE_BUFFERS.try_with(|b| {
                let mut kept = b.borrow_mut();
                if kept.len() < KEPT_SCORE_BUFFERS {
                    kept.push(buffer);
                }
            });
        }
    }
}
