//! `weighted_avg` (`WeightedAvgAggregator` at OpenSearch 3.10.0): each
//! owning bucket's compensated sums of `value * weight` and of `weight` over
//! every value of every document with both, the weights read beside the values.

use super::*;
use crate::metric_aggs::compensated_add;

/// A `weighted_avg`'s weights: a leaf reading `weight` as a metric reads
/// its field, `weight_missing` included.
pub(super) fn weight_leaf<'a>(
    node: &AggNode,
    view: &SegmentView<'a, 'a>,
    globals: &Globals<'a>,
) -> Result<Option<Box<Leaf<'a>>>> {
    let AggNode::WeightedAvg {
        weight,
        weight_missing,
        weight_kind,
        ..
    } = node
    else {
        return Ok(None);
    };
    let metric = AggNode::Metric {
        field: weight.clone(),
        missing: *weight_missing,
        kind: *weight_kind,
        source: Source::DocValues,
        needs: metric_aggs::NEED_ALL,
        script: None,
    };
    let mut unused = State::Weighted(Vec::new());
    let sub_view = SegmentView {
        top: false,
        ..*view
    };
    Ok(Some(Box::new(open_leaf(
        &metric,
        &sub_view,
        globals,
        &mut unused,
    )?)))
}

/// One owning bucket's sums, each a `CompensatedSum`'s `value()` and
/// `delta()`, as the aggregator's `values`, `valueCompensations`,
/// `weights` and `weightCompensations` arrays hold them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeightedState {
    /// The sum of each value times its document's weight.
    pub sum: f64,
    sum_delta: f64,
    /// The sum of the weights, one for each value.
    pub weight: f64,
    weight_delta: f64,
}

/// What a document with more than one weight fails with
/// (`AggregationExecutionException`).
pub const MANY_WEIGHTS: &str = "Encountered more than one weight for a single document. Use a \
                                script to combine multiple weights-per-doc into a single value.";

impl WeightedState {
    /// `collect`'s loop for one document: each of its `values`, as doubles,
    /// times its one `weight`.
    pub fn collect(&mut self, values: impl Iterator<Item = f64>, weight: f64) {
        for v in values {
            compensated_add(&mut self.sum, &mut self.sum_delta, v * weight);
            compensated_add(&mut self.weight, &mut self.weight_delta, weight);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_value_counts_its_weight_once() {
        let mut s = WeightedState::default();
        s.collect([1.0, 3.0].into_iter(), 2.0);
        s.collect([10.0].into_iter(), 0.5);
        assert_eq!((s.sum, s.weight), (2.0 + 6.0 + 5.0, 4.5));
    }

    #[test]
    fn the_sums_are_compensated() {
        let mut s = WeightedState::default();
        s.collect([1.0].into_iter(), 1e16);
        for _ in 0..10 {
            s.collect([1.0].into_iter(), 1.0);
        }
        // Naive summation loses each 1.0 against 1e16.
        assert_eq!(s.sum, 1e16 + 10.0);
    }
}
