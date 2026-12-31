//! Running a concurrent segment search's slices.
//!
//! Lucene hands each slice to its executor and waits for them all. Here the
//! first slice runs on the calling thread while rayon's pool takes the rest:
//! the handoff to a pool thread (a wake-up, for a pool that has gone to sleep
//! between requests) then overlaps work rather than preceding it, which is
//! what a slice doing little -- a rare term, a small segment -- would
//! otherwise pay for in full.

/// Below this many estimated matches ([`estimated_matches`]) a search's slices
/// run one after another on the calling thread: the work is smaller than the
/// wake-up of a pool thread asleep between requests, which rayon's scope waits
/// for even when the caller could have run the slice itself. Lucene's
/// `TaskExecutor` has the caller run any task not yet started; rayon cannot
/// take a spawned job back, so the choice is made before spawning.
pub const SEQUENTIAL_BELOW: u64 = 4_096;

/// One part of a concurrent search's slice (`LeafReaderContextPartition`): a
/// segment, by its index in the searcher's segments, and the documents
/// `[min_doc, max_doc)` of it the slice scores. A whole segment is `0` to
/// [`NO_MORE_DOCS`](lucene_codecs::postings::NO_MORE_DOCS), as Java's
/// `createForEntireSegment` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partition {
    pub segment: usize,
    pub min_doc: i32,
    pub max_doc: i32,
}

impl Partition {
    /// All of segment `segment`.
    pub fn whole(segment: usize) -> Self {
        Self {
            segment,
            min_doc: 0,
            max_doc: lucene_codecs::postings::NO_MORE_DOCS,
        }
    }

    /// Whether this covers the whole of a segment of `max_doc` documents
    /// (`None`: of unknown size, whole only from `0` to the end).
    pub fn is_whole(&self, max_doc: Option<i32>) -> bool {
        self.min_doc == 0
            && (self.max_doc == lucene_codecs::postings::NO_MORE_DOCS
                || max_doc.is_some_and(|m| self.max_doc >= m))
    }
}

/// Whether `slices` cover each of `segments` segments exactly once: every
/// segment's partitions in range, disjoint and together the whole of it, as
/// `IndexSearcher.LeafSlice`s do. `max_docs[i]` is segment `i`'s `maxDoc`.
pub fn partitions_cover(slices: &[Vec<Partition>], max_docs: &[i32]) -> bool {
    let mut by_segment: Vec<Vec<(i32, i32)>> = vec![Vec::new(); max_docs.len()];
    for p in slices.iter().flatten() {
        let Some(parts) = by_segment.get_mut(p.segment) else {
            return false;
        };
        let max = max_docs[p.segment];
        let end = if p.max_doc == lucene_codecs::postings::NO_MORE_DOCS {
            max
        } else {
            p.max_doc
        };
        if p.min_doc < 0 || p.min_doc > end || end > max {
            return false;
        }
        parts.push((p.min_doc, end));
    }
    by_segment.iter_mut().zip(max_docs).all(|(parts, &max)| {
        parts.sort_unstable();
        let mut next = 0;
        for &(lo, hi) in parts.iter() {
            if lo != next {
                return false;
            }
            next = hi;
        }
        next == max
    })
}

/// Whether `slices` visit their segments last first, as OpenSearch's
/// `ContextIndexSearcher` does on a time-series shard sorted by its timestamp
/// ascending: the plugin hands each slice over in its visit order. `LeafSlice`
/// keeps every other slice by doc base, so slices whose segments all run
/// strictly downwards are that visit; a slice of one segment says nothing
/// either way. A collector keeps the first of equal keys it sees, so the
/// visit order decides which ties a sorted or collapsed search returns.
pub fn visits_last_first(slices: &[Vec<usize>]) -> bool {
    slices.iter().any(|s| s.len() > 1) && slices.iter().all(|s| s.windows(2).all(|w| w[0] > w[1]))
}

/// [`run_slices`], or the slices in turn on this thread when `parallel` is
/// false -- the same results in the same order.
pub fn run_slices_if<T: Send>(
    parallel: bool,
    slices: &[Vec<usize>],
    f: impl Fn(&[usize]) -> T + Sync,
) -> Vec<T> {
    if parallel {
        run_slices(slices, f)
    } else {
        slices.iter().map(|s| f(s)).collect()
    }
}

/// An upper bound on how many documents `query` matches over `segments`,
/// from the term dictionaries alone: a term's `docFreq`, a conjunction's
/// smallest required clause, a disjunction's clauses summed, and every other
/// clause -- or a term whose dictionary cannot be read -- as all of each
/// segment's documents. Deciding whether to hand slices to other threads,
/// and [`crate::terminate::cannot_reach`], whose answer is only right while
/// this never falls below the true count.
pub fn estimated_matches(
    segments: &[crate::multi_segment::OpenSegment<'_>],
    query: &crate::query::BooleanQuery,
) -> u64 {
    use crate::query::Clause;
    fn all(segments: &[crate::multi_segment::OpenSegment<'_>]) -> u64 {
        segments
            .iter()
            .map(|s| u64::try_from(s.max_doc.unwrap_or(i32::MAX)).unwrap_or(0))
            .fold(0, u64::saturating_add)
    }
    fn clause(segments: &[crate::multi_segment::OpenSegment<'_>], c: &Clause) -> u64 {
        match c {
            Clause::Term(t) => segments
                .iter()
                .map(
                    |s| match s.fields.field(&t.field).map(|f| f.try_seek_exact(&t.term)) {
                        None | Some(Ok(None)) => 0,
                        Some(Ok(Some(st))) => u64::try_from(st.doc_freq).unwrap_or(0),
                        Some(Err(_)) => u64::try_from(s.max_doc.unwrap_or(i32::MAX)).unwrap_or(0),
                    },
                )
                .fold(0, u64::saturating_add),
            Clause::MatchNoDocs(_) => 0,
            Clause::Boolean(b) => boolean(segments, b),
            Clause::ConstantScore(c) => clause(segments, &c.inner),
            Clause::Boost(b) => clause(segments, &b.inner),
            _ => all(segments),
        }
    }
    fn boolean(
        segments: &[crate::multi_segment::OpenSegment<'_>],
        b: &crate::query::BooleanQuery,
    ) -> u64 {
        let required = b.must.iter().chain(&b.filter);
        match required.map(|c| clause(segments, c)).min() {
            Some(min) => min,
            None => b
                .should
                .iter()
                .map(|c| clause(segments, c))
                .fold(0, u64::saturating_add),
        }
    }
    boolean(segments, query)
}

/// How many documents a boolean query of terms is expected to match over
/// `segments`, taking its terms as independent: per segment, its documents
/// times each required term's fraction of them, the chance that at least
/// `minimum_should_match` (two or more) optional terms match, and one minus
/// each prohibited term's fraction. A lone required boolean is read through.
/// `None` for any other shape, a plain disjunction included. Unlike
/// [`estimated_matches`] this is no bound: correlated terms match more. It
/// sizes work only, never a result.
pub fn independent_term_matches(
    segments: &[crate::multi_segment::OpenSegment<'_>],
    query: &crate::query::BooleanQuery,
) -> Option<u64> {
    use crate::query::{Clause, TermQuery};
    fn terms(cs: &[Clause]) -> Option<Vec<&TermQuery>> {
        cs.iter()
            .map(|c| match c {
                Clause::Term(t) => Some(t),
                _ => None,
            })
            .collect()
    }
    let query = match (query.must.as_slice(), query.filter.as_slice()) {
        ([Clause::Boolean(inner)], []) if query.should.is_empty() && query.must_not.is_empty() => {
            inner
        }
        _ => query,
    };
    let required = query.must.len() + query.filter.len();
    let at_least = if query.should.is_empty() {
        0
    } else if query.minimum_should_match >= 2 {
        query.minimum_should_match
    } else {
        return None;
    };
    // `BooleanQuery.rewrite`: a minimum above the optional clauses matches
    // nothing.
    if at_least > query.should.len() {
        return Some(0);
    }
    if required + at_least == 0 || required + at_least + query.must_not.len() < 2 {
        return None;
    }
    let must = terms(&query.must)?;
    let filter = terms(&query.filter)?;
    let should = terms(&query.should)?;
    let not = terms(&query.must_not)?;
    let mut total = 0.0f64;
    for s in segments {
        let docs = f64::from(s.max_doc?.max(1));
        let fraction = |t: &TermQuery| -> Option<f64> {
            let df = match s.fields.field(&t.field).map(|f| f.try_seek_exact(&t.term)) {
                None | Some(Ok(None)) => 0,
                Some(Ok(Some(st))) => st.doc_freq,
                Some(Err(_)) => return None,
            };
            Some((f64::from(df) / docs).min(1.0))
        };
        let mut expected = docs;
        for t in must.iter().chain(&filter) {
            expected *= fraction(t)?;
        }
        for t in &not {
            expected *= 1.0 - fraction(t)?;
        }
        if at_least > 0 {
            // `exactly[k]`: the chance that exactly `k` of the optional terms
            // seen so far match, `k` capped at `at_least` (meaning "or more").
            let mut exactly = vec![0.0f64; at_least + 1];
            exactly[0] = 1.0;
            for t in &should {
                let p = fraction(t)?;
                for k in (0..=at_least).rev() {
                    let stay = if k == at_least {
                        exactly[k]
                    } else {
                        exactly[k] * (1.0 - p)
                    };
                    let from_below = if k > 0 { exactly[k - 1] * p } else { 0.0 };
                    exactly[k] = stay + from_below;
                }
            }
            expected *= exactly[at_least];
        }
        total += expected;
    }
    // Float to integer casts saturate.
    Some(total.ceil() as u64)
}

/// `f` over every slice, the results in slice order.
pub fn run_slices<T: Send>(slices: &[Vec<usize>], f: impl Fn(&[usize]) -> T + Sync) -> Vec<T> {
    let Some((first, rest)) = slices.split_first() else {
        return Vec::new();
    };
    if rest.is_empty() {
        return vec![f(first)];
    }
    let mut out: Vec<Option<T>> = std::iter::repeat_with(|| None).take(slices.len()).collect();
    let (head, tail) = out.split_at_mut(1);
    let f = &f;
    // Under the test framework's asserting searcher, each slice handed to
    // another thread runs under the asserting wrappers too (the switch is
    // thread-local), seeded from this thread's searcher random.
    #[cfg(any(test, feature = "asserting"))]
    let seeds: Vec<Option<i64>> = rest
        .iter()
        .map(|_| crate::exec::asserting::next_seed())
        .collect();
    #[cfg(not(any(test, feature = "asserting")))]
    let seeds: Vec<Option<i64>> = vec![None; rest.len()];
    // The request's memory scope goes with each slice to its pool thread.
    let memory = lucene_util::memory::current();
    let memory = memory.as_ref();
    rayon::in_place_scope(|scope| {
        for ((slot, slice), seed) in tail.iter_mut().zip(rest).zip(seeds) {
            scope.spawn(move |_| {
                let _memory = memory.map(|m| lucene_util::memory::enter(std::sync::Arc::clone(m)));
                #[cfg(any(test, feature = "asserting"))]
                let _asserting = seed.map(crate::exec::asserting::AssertingGuard::new);
                #[cfg(not(any(test, feature = "asserting")))]
                let _ = seed;
                *slot = Some(f(slice));
            });
        }
        if let Some(slot) = head.first_mut() {
            *slot = Some(f(first));
        }
    });
    // Every slot is filled once the scope returns (a panicking slice
    // resumes its panic there instead).
    out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions_must_cover_every_segment_once() {
        let whole = Partition::whole;
        let part = |segment, min_doc, max_doc| Partition {
            segment,
            min_doc,
            max_doc,
        };
        assert!(partitions_cover(
            &[vec![whole(0)], vec![whole(1)]],
            &[10, 5]
        ));
        assert!(partitions_cover(
            &[vec![part(0, 0, 4), whole(1)], vec![part(0, 4, 10)]],
            &[10, 5]
        ));
        // A segment missing, a gap, an overlap, past the end, twice whole.
        assert!(!partitions_cover(&[vec![whole(0)]], &[10, 5]));
        assert!(!partitions_cover(
            &[vec![part(0, 0, 4), part(0, 5, 10)]],
            &[10]
        ));
        assert!(!partitions_cover(
            &[vec![part(0, 0, 6), part(0, 4, 10)]],
            &[10]
        ));
        assert!(!partitions_cover(&[vec![part(0, 0, 11)]], &[10]));
        assert!(!partitions_cover(&[vec![whole(0)], vec![whole(0)]], &[10]));
        assert!(!partitions_cover(&[vec![whole(2)]], &[10]));
        assert!(whole(0).is_whole(Some(10)) && part(0, 0, 10).is_whole(Some(10)));
        assert!(!part(0, 0, 9).is_whole(Some(10)) && !part(0, 0, 10).is_whole(None));
    }

    #[test]
    fn only_slices_that_all_run_downwards_visit_last_first() {
        // OpenSearch's time-series visit: one slice, or every slice, reversed.
        assert!(visits_last_first(&[vec![2, 1, 0]]));
        assert!(visits_last_first(&[vec![1, 0], vec![3, 2]]));
        assert!(visits_last_first(&[vec![1, 0], vec![2]]));
        // `LeafSlice`'s order, slices of one segment, and slices handed over
        // in no particular order.
        assert!(!visits_last_first(&[]));
        assert!(!visits_last_first(&[vec![0, 1, 2]]));
        assert!(!visits_last_first(&[vec![2], vec![1], vec![0]]));
        assert!(!visits_last_first(&[vec![1, 0], vec![2, 3]]));
        assert!(!visits_last_first(&[vec![2, 0, 1]]));
        assert!(!visits_last_first(&[vec![1, 1]]));
    }

    #[test]
    fn every_slice_runs_under_the_asserting_switch_its_caller_holds() {
        use crate::exec::asserting::{active, AssertingGuard};
        let slices: Vec<Vec<usize>> = (0..6).map(|i| vec![i]).collect();
        assert!(run_slices(&slices, |_| active()).iter().all(|a| !a));
        let _guard = AssertingGuard::new(3);
        assert!(run_slices(&slices, |_| active()).iter().all(|a| *a));
    }

    #[test]
    fn every_slice_runs_once_and_answers_in_order() {
        let slices: Vec<Vec<usize>> = (0..5).map(|i| vec![i, i + 10]).collect();
        let got = run_slices(&slices, |s| s.iter().sum::<usize>());
        assert_eq!(got, vec![10, 12, 14, 16, 18]);
        assert_eq!(run_slices(&[vec![3]], |s| s[0]), vec![3]);
        assert!(run_slices(&[], |s: &[usize]| s.len()).is_empty());
    }

    #[test]
    fn sequential_slices_answer_as_parallel_ones_do() {
        let slices: Vec<Vec<usize>> = (0..4).map(|i| vec![i, i * 3]).collect();
        let sum = |s: &[usize]| s.iter().sum::<usize>();
        assert_eq!(
            run_slices_if(false, &slices, sum),
            run_slices_if(true, &slices, sum)
        );
        assert_eq!(run_slices_if(false, &slices, sum), vec![0, 4, 8, 12]);
    }
}
