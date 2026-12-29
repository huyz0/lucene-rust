//! Which source's head comes next in a k-way merge: `PriorityQueue` over the
//! sources' indexes, so a step costs `log2(sources)` comparisons and not a
//! look at every source.

/// The sources still being read, the one with the smallest head on top.
/// `less(a, b)` compares two sources' current heads and must never call two
/// of them equal: a tie goes to the lower source.
pub struct Heads {
    heap: Vec<usize>,
}

impl Heads {
    /// The heads of `sources`, each of which has one.
    pub fn new(sources: impl Iterator<Item = usize>, less: impl Fn(usize, usize) -> bool) -> Self {
        let mut heads = Self {
            heap: sources.collect(),
        };
        for at in (0..heads.heap.len() / 2).rev() {
            heads.sift_down(at, &less);
        }
        heads
    }

    /// The source with the smallest head.
    pub fn top(&self) -> Option<usize> {
        self.heap.first().copied()
    }

    /// The top source moved on to its next head: `updateTop`.
    pub fn update_top(&mut self, less: impl Fn(usize, usize) -> bool) {
        self.sift_down(0, &less);
    }

    /// The top source has no more heads.
    pub fn drop_top(&mut self, less: impl Fn(usize, usize) -> bool) {
        if !self.heap.is_empty() {
            self.heap.swap_remove(0);
            self.sift_down(0, &less);
        }
    }

    /// Calls `f` for the top source and every other whose head is `tied` with
    /// it, looking no further than them and their children in the heap.
    pub fn for_each_tied(&self, tied: impl Fn(usize) -> bool, mut f: impl FnMut(usize)) {
        self.tied_from(0, &tied, &mut f);
    }

    // ARITH: `at` indexes `heap`, whose length is at most `isize::MAX / 8`.
    #[allow(clippy::arithmetic_side_effects)]
    fn tied_from(&self, at: usize, tied: &impl Fn(usize) -> bool, f: &mut impl FnMut(usize)) {
        if let Some(&source) = self.heap.get(at) {
            if tied(source) {
                f(source);
                self.tied_from(2 * at + 1, tied, f);
                self.tied_from(2 * at + 2, tied, f);
            }
        }
    }

    // ARITH: `at` indexes `heap`, whose length is at most `isize::MAX / 8`.
    #[allow(clippy::arithmetic_side_effects)]
    fn sift_down(&mut self, mut at: usize, less: &impl Fn(usize, usize) -> bool) {
        let heap = &mut self.heap[..];
        loop {
            let mut child = 2 * at + 1;
            if child >= heap.len() {
                return;
            }
            if child + 1 < heap.len() && less(heap[child + 1], heap[child]) {
                child += 1;
            }
            if !less(heap[child], heap[at]) {
                return;
            }
            heap.swap(child, at);
            at = child;
        }
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// The merge of `sources` and how many comparisons it took.
    fn merged(sources: &[Vec<u32>]) -> (Vec<(u32, usize)>, usize) {
        let at = vec![Cell::new(0usize); sources.len()];
        let compared = Cell::new(0);
        let less = |a: usize, b: usize| {
            compared.set(compared.get() + 1);
            (sources[a][at[a].get()], a) < (sources[b][at[b].get()], b)
        };
        let live = (0..sources.len()).filter(|&s| !sources[s].is_empty());
        let mut heads = Heads::new(live, less);
        let mut out = Vec::new();
        while let Some(s) = heads.top() {
            out.push((sources[s][at[s].get()], s));
            at[s].set(at[s].get() + 1);
            if at[s].get() == sources[s].len() {
                heads.drop_top(less);
            } else {
                heads.update_top(less);
            }
        }
        (out, compared.get())
    }

    #[test]
    fn heads_come_in_order_and_ties_by_source() {
        let sources: Vec<Vec<u32>> = (0..23u32)
            .map(|s| {
                let mut v: Vec<u32> = (0..s * 3 % 17).map(|i| (i * 7 + s * 5) % 11).collect();
                v.sort_unstable();
                v
            })
            .collect();
        let mut want: Vec<(u32, usize)> = sources
            .iter()
            .enumerate()
            .flat_map(|(s, v)| v.iter().map(move |&x| (x, s)))
            .collect();
        want.sort_unstable();
        assert_eq!(merged(&sources).0, want);
        assert!(merged(&[]).0.is_empty());
        assert!(merged(&[vec![], vec![]]).0.is_empty());
    }

    #[test]
    fn the_tied_heads_are_found_together() {
        let heads_of = [4, 1, 3, 1, 1, 9, 1, 2];
        let heads = Heads::new(0..8, |a, b| (heads_of[a], a) < (heads_of[b], b));
        let mut tied = Vec::new();
        heads.for_each_tied(|s| heads_of[s] == 1, |s| tied.push(s));
        tied.sort_unstable();
        assert_eq!(tied, [1, 3, 4, 6]);
    }

    #[test]
    fn a_step_compares_a_logarithm_of_the_sources() {
        let sources: Vec<Vec<u32>> = (0..128)
            .map(|s| (0..50).map(|i| i * 128 + s).collect())
            .collect();
        let (out, compared) = merged(&sources);
        assert_eq!(out.len(), 6_400);
        assert!(compared <= 6_400 * 14 + 256, "{compared}");
    }
}
