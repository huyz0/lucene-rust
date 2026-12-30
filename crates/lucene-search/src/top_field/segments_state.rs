//! What a sorted search's collector carries across the segments it searches,
//! and the merge of sliced collectors' pages.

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
