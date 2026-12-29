//! The sorted search that starts on the calling thread and hands what is left
//! to idle cores once it proves long.

use super::*;

/// A collector's state across the segments it has searched so far.
pub(super) struct SegmentsState {
    pub(super) tf: TopField,
    pub(super) max_score: f32,
}

impl SegmentsState {
    pub(super) fn new(run: &Run<'_, '_>) -> Self {
        Self {
            tf: TopField::new(run.sort, run.top_n, run.total_hits_threshold, run.after),
            max_score: f32::NEG_INFINITY,
        }
    }

    pub(super) fn finish(self, run: &Run<'_, '_>) -> TopFieldDocs {
        let mut out = self.tf.top_docs();
        if run.track && self.max_score.is_finite() {
            out.max_score = self.max_score;
        }
        out
    }
}

/// [`search_sorted_min_score`] that starts on the calling thread and hands
/// what is left to other threads only if it proves long: the first
/// `escalation.step` segments (in doc order) are searched by one collector;
/// once the search has run `escalation.after` and, by the share of documents
/// covered, has `escalation.min_left` still to go, `(escalation.slices)()`
/// collectors take the remaining segments, dealt largest first to the
/// lightest, and the parts merge as the sliced search's do. Otherwise one
/// collector, with what the first segments taught it, searches the rest. The
/// hits are the ones a single collector keeps; the total is a lower bound
/// where a part's is.
///
/// A search with no window, a tracked max score, a time-series ordering the
/// newest-N search serves, or fewer segments than the step is one collector.
///
/// # Errors
/// What [`search_sorted`] reports.
#[allow(clippy::too_many_arguments)]
pub fn search_sorted_escalating(
    segments: &[OpenSegment<'_>],
    readers: &[SegmentReader],
    query: &BooleanQuery,
    norms: &[Option<&HashMap<String, FieldNorms<'_>>>],
    sort: &[SortField],
    (top_n, total_hits_threshold): (usize, u64),
    after: Option<&FieldDoc>,
    min_score: Option<f32>,
    escalation: crate::index_searcher::Escalation,
) -> Result<TopFieldDocs> {
    let step = escalation.step.max(1);
    if top_n == 0 || segments.len() <= step {
        return search_sorted_min_score(
            segments,
            readers,
            query,
            norms,
            sort,
            top_n,
            total_hits_threshold,
            after,
            false,
            &[],
            min_score,
        );
    }
    // The arity checks, once.
    search_sorted(segments, readers, query, norms, sort, 0, 0, after)?;
    let rewritten = crate::multi_segment::rewrite_points_ranges(query, segments);
    let query = rewritten.as_ref().unwrap_or(query);
    let sort = &*reader_sort(segments, sort)?;
    let (merged, global) = merged_stats(segments, query, sort, min_score.is_some(), None, None)?;
    let query = merged.as_ref();
    let run = Run {
        segments,
        readers,
        query,
        norms,
        sort,
        top_n,
        total_hits_threshold,
        after,
        track: false,
        global: global.as_ref(),
        until: None,
        min_score,
        similarity: None,
        scorer_only: false,
        limit: None,
    };
    if let Some(top) = newest_n::search(&run)? {
        return Ok(top);
    }
    let order: Vec<usize> = (0..segments.len().min(readers.len())).collect();
    let sizes: Vec<u64> = order
        .iter()
        .map(|&i| u64::try_from(readers[i].max_doc).unwrap_or(0))
        .collect();
    let total: u64 = sizes.iter().sum();
    let started = std::time::Instant::now();
    let mut state = SegmentsState::new(&run);
    let (mut done, mut covered) = (0usize, 0u64);
    while done < order.len() {
        let end = done.saturating_add(step).min(order.len());
        search_segments_into(&run, &order[done..end], &mut state)?;
        covered = covered.saturating_add(sizes[done..end].iter().sum::<u64>());
        done = end;
        if order.len() - done > 1 && covered > 0 {
            let spent = started.elapsed();
            if spent >= escalation.after {
                let left = spent.as_nanos() * u128::from(total.saturating_sub(covered))
                    / u128::from(covered);
                if left >= escalation.min_left.as_nanos() && (escalation.slices)() > 1 {
                    break;
                }
            }
        }
    }
    let rest = &order[done..];
    if rest.is_empty() {
        return reported(sort, state.finish(&run));
    }
    let n = (escalation.slices)().min(rest.len()).max(1);
    if n < 2 {
        search_segments_into(&run, rest, &mut state)?;
        return reported(sort, state.finish(&run));
    }
    // Largest segment first onto the lightest slice.
    let mut by_size: Vec<usize> = rest.to_vec();
    by_size.sort_by_key(|&i| std::cmp::Reverse(sizes[i]));
    let mut slices: Vec<(u64, Vec<usize>)> = (0..n).map(|_| (0, Vec::new())).collect();
    for i in by_size {
        if let Some(lightest) = slices.iter_mut().min_by_key(|s| s.0) {
            lightest.0 = lightest.0.saturating_add(sizes[i]);
            lightest.1.push(i);
        }
    }
    let slices: Vec<Vec<usize>> = slices
        .into_iter()
        .map(|mut s| {
            // `LeafSlice` keeps its partitions by doc base.
            s.1.sort_unstable();
            s.1
        })
        .filter(|s| !s.is_empty())
        .collect();
    let mut parts = vec![state.finish(&run)];
    for part in crate::slices::run_slices_if(true, &slices, |slice| search_segments(&run, slice)) {
        parts.push(part?);
    }
    reported(sort, merge_top_docs(sort, top_n, parts))
}

/// `TopDocs.merge(sort, topN, shardHits)` for slices of one index: the hits
/// ordered by the sort's keys, ties by document; totals summed; the largest of
/// the parts' max scores (`MaxScoreCollector`'s reduce), NaN when none tracked one.
pub(super) fn merge_top_docs(
    sort: &[SortField],
    top_n: usize,
    parts: Vec<TopFieldDocs>,
) -> TopFieldDocs {
    let mut total = TotalHits {
        value: 0,
        relation: TotalHitsRelation::EqualTo,
    };
    let mut hits = Vec::new();
    let mut max_score = f32::NAN;
    for p in parts {
        max_score = max_score.max(p.max_score);
        total.value = total.value.saturating_add(p.total.value);
        if p.total.relation == TotalHitsRelation::GreaterThanOrEqualTo {
            total.relation = TotalHitsRelation::GreaterThanOrEqualTo;
        }
        hits.extend(p.hits);
    }
    let order = KeyOrder::new(sort);
    hits.sort_by(|a, b| compare_hits(&order, a, b));
    hits.truncate(top_n);
    hits.shrink_to_fit();
    TopFieldDocs {
        hits,
        total,
        max_score,
    }
}
