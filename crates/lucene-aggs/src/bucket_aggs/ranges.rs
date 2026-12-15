//! Range boundaries and dense range/metric collection.
use super::*;
/// `RangeAggregator.maxTo`.
pub(super) fn max_to(ranges: &[(f64, f64)]) -> Vec<f64> {
    let mut out = Vec::with_capacity(ranges.len());
    for (i, &(_, to)) in ranges.iter().enumerate() {
        out.push(match i {
            0 => to,
            _ => java_math::java_max(to, out[i - 1]),
        });
    }
    out
}

/// Ranges [`collect_window`] places a value among by comparing it with each.
pub(super) const FEW_RANGES: usize = 16;

/// `RangeAggregator.MatchedRange`: the ranges `[start, end)` that may hold
/// `value`, searching from `low`.
pub(super) fn matched_range(
    ranges: &[(f64, f64)],
    low: usize,
    value: f64,
    max_to: &[f64],
) -> (usize, usize) {
    // Signed, as Java's ints are: `hi` may reach -1.
    let from = |i: i64| ranges[i as usize].0;
    let max = |i: i64| max_to[i as usize];
    let (mut lo, mut hi) = (low as i64, ranges.len() as i64 - 1);
    let mut mid = (lo + hi) >> 1;
    while lo <= hi {
        if value < from(mid) {
            hi = mid - 1;
        } else if value >= max(mid) {
            lo = mid + 1;
        } else {
            break;
        }
        mid = (lo + hi) >> 1;
    }
    if lo > hi {
        return (lo as usize, lo as usize);
    }
    let (mut start_lo, mut start_hi) = (lo, mid);
    while start_lo <= start_hi {
        let m = (start_lo + start_hi) >> 1;
        if value >= max(m) {
            start_lo = m + 1;
        } else {
            start_hi = m - 1;
        }
    }
    let (mut end_lo, mut end_hi) = (mid, hi);
    while end_lo <= end_hi {
        let m = (end_lo + end_hi) >> 1;
        if value < from(m) {
            end_hi = m - 1;
        } else {
            end_lo = m + 1;
        }
    }
    (start_lo as usize, (end_hi + 1) as usize)
}

/// For one owner and contiguous, unbounded ranges, count the crossed
/// internal boundaries and update the corresponding metric immediately.
/// This avoids building and rereading two intermediate document lists.
pub(super) fn dense_range_metric(
    node: &AggNode,
    leaf: &Leaf<'_>,
    docs: &[i32],
    owners: &[u32],
    counts: &mut Vec<u64>,
    children: &mut [State],
) -> bool {
    let AggNode::Range {
        kind: ValueKind::Long,
        ranges,
        subs,
        ..
    } = node
    else {
        return false;
    };
    let (
        [AggNode::Metric {
            kind: ValueKind::Double,
            ..
        }],
        [State::Metric(MetricCol::CountSum(metrics))],
        [metric],
    ) = (subs.as_slice(), children, leaf.subs.as_slice())
    else {
        return false;
    };
    if !(2..=8).contains(&ranges.len())
        || ranges[0].0 != f64::NEG_INFINITY
        || ranges.last().is_none_or(|r| r.1 != f64::INFINITY)
        || !ranges
            .windows(2)
            .all(|w| w[0].0 < w[0].1 && w[0].1 == w[1].0)
        || !owners.iter().all(|&v| v == 0)
    {
        return false;
    }
    let (Some(keys), Some(values)) = (leaf.whole_window(docs), metric.whole_window(docs)) else {
        return false;
    };
    accumulate(&ranges[1..], keys, values, counts, metrics);
    true
}

fn accumulate(
    bounds: &[(f64, f64)],
    keys: &[i64],
    values: &[i64],
    counts: &mut Vec<u64>,
    metrics: &mut Vec<metric_aggs::CountSum>,
) {
    use metric_aggs::MetricSlot;
    slot(counts, bounds.len());
    slot(metrics, bounds.len());
    for (&key, &raw) in keys.iter().zip(values) {
        let n = key as f64;
        let at = match bounds {
            [a, b, c] => usize::from(n >= a.0) + usize::from(n >= b.0) + usize::from(n >= c.0),
            _ => bounds.iter().map(|b| usize::from(n >= b.0)).sum(),
        };
        counts[at] = counts[at].saturating_add(1);
        metrics[at].one(metric_aggs::to_double(ValueKind::Double, raw));
    }
}

#[test]
fn ranges_include_the_lower_boundary_and_keep_document_order() {
    use metric_aggs::MetricSlot;
    let mut counts = Vec::new();
    let mut metrics = Vec::new();
    let vals = [1., 2., 3., 4., 5., 6.].map(|v: f64| v.to_bits() as i64);
    accumulate(
        &[(0., 5.), (5., 9.), (9., f64::INFINITY)],
        &[-1, 0, 5, 9, 4, 12],
        &vals,
        &mut counts,
        &mut metrics,
    );
    assert_eq!(counts, [1, 2, 1, 2]);
    assert_eq!(
        metrics.iter().map(|s| s.state().sum).collect::<Vec<_>>(),
        [1., 7., 3., 10.]
    );
    accumulate(
        &[(0., f64::INFINITY)],
        &[-1, 0],
        &vals,
        &mut counts,
        &mut metrics,
    );
    assert_eq!(counts, [2, 3, 1, 2]);
}
