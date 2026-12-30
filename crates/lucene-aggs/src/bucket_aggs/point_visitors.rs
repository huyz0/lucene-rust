//! The points visitors that count a field's points by interval, and how a
//! points field's packed values decode.

use super::*;

/// How a points field's packed values read as its doc values do (the
/// sortable longs of a `double`, the sortable ints of a `float`).
#[derive(Debug, Clone, Copy)]
pub(super) enum PointDecode {
    Long8,
    Int4,
    Float4,
}

impl PointDecode {
    pub(super) fn of(kind: ValueKind, bytes: i32) -> Option<Self> {
        match (kind, bytes) {
            (ValueKind::Long | ValueKind::Double, 8) => Some(PointDecode::Long8),
            (ValueKind::Long, 4) => Some(PointDecode::Int4),
            (ValueKind::Float, 4) => Some(PointDecode::Float4),
            _ => None,
        }
    }

    pub(super) fn decode(self, packed: &[u8]) -> Option<i64> {
        match self {
            PointDecode::Long8 => {
                let b: [u8; 8] = packed.get(..8)?.try_into().ok()?;
                Some(i64::from_be_bytes(b) ^ i64::MIN)
            }
            PointDecode::Int4 | PointDecode::Float4 => {
                let b: [u8; 4] = packed.get(..4)?.try_into().ok()?;
                Some(i64::from(i32::from_be_bytes(b) ^ i32::MIN))
            }
        }
    }
}

/// Counts the points whose value `side` places in its interval
/// (`Ordering::Equal`); `side` must be monotone in the points' order.
pub(super) struct CountIn<'f> {
    pub(super) decode: PointDecode,
    pub(super) side: &'f dyn Fn(i64) -> std::cmp::Ordering,
    pub(super) count: u64,
}

impl lucene_codecs::points::IntersectVisitor for CountIn<'_> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> lucene_codecs::points::Relation {
        use lucene_codecs::points::Relation;
        use std::cmp::Ordering::Equal;
        match (self.decode.decode(min), self.decode.decode(max)) {
            (Some(a), Some(b)) => match ((self.side)(a), (self.side)(b)) {
                (Equal, Equal) => Relation::CellInsideQuery,
                (x, y) if x == y => Relation::CellOutsideQuery,
                _ => Relation::CellCrossesQuery,
            },
            _ => Relation::CellCrossesQuery,
        }
    }

    fn visit(&mut self, _doc_id: i32) {
        self.count += 1;
    }

    fn visit_many(&mut self, doc_ids: &[i32]) {
        self.count += doc_ids.len() as u64;
    }

    fn visit_with_value(&mut self, _doc_id: i32, packed: &[u8]) {
        if self
            .decode
            .decode(packed)
            .is_some_and(|v| (self.side)(v) == std::cmp::Ordering::Equal)
        {
            self.count += 1;
        }
    }
}

/// Counts the points per bucket of back-to-back intervals in one walk:
/// bucket `i` is `starts[i]..starts[i + 1]` (the last ends at `end`).
pub(super) struct CountInBuckets<'b> {
    pub(super) decode: PointDecode,
    pub(super) starts: &'b [i64],
    pub(super) end: i64,
    /// The bucket the last cell `compare` found inside one bucket falls in.
    pub(super) current: Option<usize>,
    /// The bucket the last visited value fell in, with its bounds
    /// `from..to`: a crossing leaf of a one-dimensional tree holds its values
    /// in order, so the next value nearly always falls in the same bucket.
    pub(super) last: Option<(usize, i64, i64)>,
    pub(super) counts: Vec<u64>,
    /// Only values in `lo..=hi` count: a points range query on the same field
    /// ahead of the histogram (OpenSearch's filter rewrite combines the two).
    pub(super) lo: i64,
    pub(super) hi: i64,
}

impl CountInBuckets<'_> {
    pub(super) fn bucket_of(&self, v: i64) -> Option<usize> {
        if v >= self.end {
            return None;
        }
        self.starts.partition_point(|&s| s <= v).checked_sub(1)
    }

    /// [`Self::bucket_of`], answered from [`Self::last`] when `v` falls in it.
    pub(super) fn value_bucket(&mut self, v: i64) -> Option<usize> {
        if let Some((b, from, to)) = self.last {
            if from <= v && v < to {
                return Some(b);
            }
        }
        let b = self.bucket_of(v)?;
        let from = *self.starts.get(b)?;
        let to = self
            .starts
            .get(b.wrapping_add(1))
            .copied()
            .unwrap_or(self.end);
        self.last = Some((b, from, to));
        Some(b)
    }

    pub(super) fn add(&mut self, bucket: Option<usize>, n: u64) {
        if let Some(c) = bucket.and_then(|b| self.counts.get_mut(b)) {
            *c = c.saturating_add(n);
        }
    }
}

impl lucene_codecs::points::IntersectVisitor for CountInBuckets<'_> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> lucene_codecs::points::Relation {
        use lucene_codecs::points::Relation;
        self.current = None;
        let (Some(a), Some(b)) = (self.decode.decode(min), self.decode.decode(max)) else {
            return Relation::CellCrossesQuery;
        };
        let below = |v: i64| self.starts.first().is_none_or(|&s| v < s);
        if below(b) || a >= self.end || b < self.lo || a > self.hi {
            return Relation::CellOutsideQuery;
        }
        match (self.bucket_of(a), self.bucket_of(b)) {
            (Some(x), Some(y)) if x == y && a >= self.lo && b <= self.hi => {
                self.current = Some(x);
                Relation::CellInsideQuery
            }
            _ => Relation::CellCrossesQuery,
        }
    }

    fn visit(&mut self, _doc_id: i32) {
        self.add(self.current, 1);
    }

    fn visit_many(&mut self, doc_ids: &[i32]) {
        self.add(self.current, doc_ids.len() as u64);
    }

    fn visit_inside_count(&mut self, count: i64) {
        self.add(self.current, u64::try_from(count).unwrap_or(0));
    }

    fn visit_with_value(&mut self, _doc_id: i32, packed: &[u8]) {
        let bucket = self
            .decode
            .decode(packed)
            .filter(|v| (self.lo..=self.hi).contains(v))
            .and_then(|v| self.value_bucket(v));
        self.add(bucket, 1);
    }

    fn visit_run(&mut self, doc_ids: &[i32], packed: &[u8]) {
        let bucket = self
            .decode
            .decode(packed)
            .filter(|v| (self.lo..=self.hi).contains(v))
            .and_then(|v| self.value_bucket(v));
        self.add(bucket, doc_ids.len() as u64);
    }
}

/// What [`count_from_points`] needs of a segment to count `node` from its
/// points: a top-level `date_histogram` or `range` without sub-aggregations
/// over a one-dimensional points field with one point per document (so the
/// points hold each document's one value), of a type the node reads -- its
/// reader, field number, field and decoding, and the kind it reads. `None`
/// when it cannot.
#[allow(clippy::type_complexity)]
pub(super) fn countable_points<'s>(
    node: &AggNode,
    seg: &OpenSegment<'s>,
) -> Option<(
    &'s lucene_codecs::points::PointsReader<'s>,
    i32,
    &'s lucene_codecs::points::PointsField,
    PointDecode,
    ValueKind,
)> {
    let (field, kind) = match node {
        // A `missing` value counts documents the points do not hold.
        AggNode::DateHistogram {
            field,
            subs,
            missing: None,
            script: None,
            ..
        } if subs.is_empty() => (field, ValueKind::Long),
        AggNode::Range {
            field,
            kind,
            subs,
            ranges,
            missing: None,
            script: None,
        } if subs.is_empty() && ranges.iter().all(|r| !r.0.is_nan() && !r.1.is_nan()) => {
            (field, *kind)
        }
        _ => return None,
    };
    let points = seg.points?;
    let num = points.field_number(field)?;
    let pf = points.reader.field(num)?;
    if pf.num_dims != 1 || i64::from(pf.doc_count) != pf.point_count {
        return None;
    }
    Some((
        &points.reader,
        num,
        pf,
        PointDecode::of(kind, pf.bytes_per_dim)?,
        kind,
    ))
}

/// What [`count_from_points`] counted: a `date_histogram`'s non-empty
/// buckets by key, or a `range`'s every range.
pub(super) enum PointCounts {
    Keyed(Vec<(i64, u64)>),
    Fixed(Vec<u64>),
}

/// `search.max_aggregation_rewrite_filters`' default (`SearchService`): at
/// most this many `date_histogram` buckets, empty ones included, are counted
/// from one segment's points; past it the segment is read document by
/// document, as OpenSearch then skips its filter rewrite.
pub const DEFAULT_REWRITE_FILTERS: usize = 3000;

/// Past `search.max_aggregation_rewrite_filters`, a segment whose points
/// hold at least this many documents per bucket is still counted from them.
/// One walk then costs less than reading every document: a 1M-document
/// segment with 10,000 to 200,000 one-hour-or-less buckets counted 17-28%
/// faster from its points, a 100,000-document one with 10,000 buckets 11%
/// faster; at 5 documents per bucket the two were level on 100,000
/// documents, and with fewer the documents won (1,000 documents with 57,600
/// buckets 7x). Only the time differs: the counts are the same.
const POINT_DOCS_PER_BUCKET: usize = 10;

/// Adjacent integral intervals can share the histogram visitor. Boundaries
/// and segment values must compare exactly as doubles, including at the ends.
fn adjacent(ranges: &[(f64, f64)], min: i64, max: i64) -> Option<(Vec<i64>, i64)> {
    const EXACT: i64 = 1 << 53;
    if ranges.len() < 2 || min < -EXACT || max > EXACT {
        return None;
    }
    let mut starts = Vec::with_capacity(ranges.len());
    let mut end = ranges.first()?.0;
    for &(lo, hi) in ranges {
        if lo != end || lo >= hi {
            return None;
        }
        starts.push(if lo == f64::NEG_INFINITY {
            i64::MIN
        } else if lo.fract() == 0.0 && lo.abs() <= EXACT as f64 {
            lo as i64
        } else {
            return None;
        });
        end = hi;
    }
    let end = if end == f64::INFINITY {
        i64::MAX
    } else if end.fract() == 0.0 && end.abs() <= EXACT as f64 {
        end as i64
    } else {
        return None;
    };
    Some((starts, end))
}

/// A top-level `date_histogram` or `range` without sub-aggregations, counted
/// from a segment's points -- valid when every document of the segment is a
/// match (the caller's check) and the field has one point per document, so
/// that the points hold each document's one value. `None` otherwise.
///
/// `max_filters` is `search.max_aggregation_rewrite_filters`
/// ([`Globals::with_rewrite_filters`]): with 0 nothing is counted, and a
/// `date_histogram` over more buckets than it in this segment is not
/// (`Helper.createRangesFromAgg`), unless the segment's points hold at least
/// [`POINT_DOCS_PER_BUCKET`] documents per bucket.
pub(super) fn count_from_points(
    node: &AggNode,
    seg: &OpenSegment<'_>,
    clip: Option<(i64, i64)>,
    max_filters: usize,
) -> Result<Option<PointCounts>> {
    if max_filters == 0 {
        return Ok(None);
    }
    // ARITH: a count of documents, divided by a non-zero constant.
    #[allow(clippy::arithmetic_side_effects)]
    let max_buckets =
        |docs: i32| max_filters.max(usize::try_from(docs).unwrap_or(0) / POINT_DOCS_PER_BUCKET);
    let Some((reader, num, pf, decode, kind)) = countable_points(node, seg) else {
        return Ok(None);
    };
    // A clip (a points range on the histogram's own field) applies to a
    // `date_histogram` over eight-byte points only.
    if clip.is_some() && (!matches!(node, AggNode::DateHistogram { .. }) || pf.bytes_per_dim != 8) {
        return Ok(None);
    }
    let (clip_lo, clip_hi) = clip.unwrap_or((i64::MIN, i64::MAX));
    let count = |side: &dyn Fn(i64) -> std::cmp::Ordering| -> Result<u64> {
        let mut v = CountIn {
            decode,
            side,
            count: 0,
        };
        // `PointRangeQuery`'s count: a cell inside the bucket by its size.
        let inside = reader.count_points(num, &mut v)?;
        Ok(v.count.saturating_add(u64::try_from(inside).unwrap_or(0)))
    };
    match node {
        AggNode::DateHistogram {
            rounding,
            hard_bounds,
            ..
        } => {
            let (Some(min), Some(max)) = (
                decode.decode(&pf.min_packed_value),
                decode.decode(&pf.max_packed_value),
            ) else {
                return Ok(None);
            };
            // The buckets cover `min..=max` back to back, so one walk of the
            // tree counts them all: a cell inside one bucket is counted by
            // its size, a leaf crossing a boundary value by value, each leaf
            // decoded once (as OpenSearch's filter rewrite walks the tree once
            // for all its ranges).
            // Only buckets that `hard_bounds` keep: those starting below the
            // lower bound are dropped below, those at or past the upper one
            // never built, and cells outside them never decoded.
            let (min, max) = (min.max(clip_lo), max.min(clip_hi));
            let first = hard_bounds.0.map_or(min, |m| min.max(m));
            let max_buckets = max_buckets(pf.doc_count);
            let mut starts = Vec::new();
            let mut end = i64::MIN;
            let mut at = first;
            while at <= max && !hard_bounds.1.is_some_and(|m| at >= m) {
                let Some((from, to)) = rounding.bucket(at) else {
                    return Ok(None);
                };
                // Back to back: every bucket after the first starts where the
                // last one ended.
                if starts.len() >= max_buckets
                    || to <= from
                    || from > at
                    || (!starts.is_empty() && from != at)
                {
                    return Ok(None);
                }
                starts.push(from);
                end = to;
                at = to;
            }
            if starts.is_empty() {
                return Ok(Some(PointCounts::Keyed(Vec::new())));
            }
            let mut v = CountInBuckets {
                decode,
                starts: &starts,
                end,
                current: None,
                last: None,
                counts: vec![0; starts.len()],
                lo: clip_lo,
                hi: clip_hi,
            };
            reader.count_points(num, &mut v)?;
            let out = starts
                .iter()
                .zip(v.counts)
                .filter(|&(&from, n)| {
                    n > 0
                        && !hard_bounds.1.is_some_and(|m| from >= m)
                        && !hard_bounds.0.is_some_and(|m| from < m)
                })
                .map(|(&from, n)| (from, n))
                .collect();
            Ok(Some(PointCounts::Keyed(out)))
        }
        AggNode::Range { ranges, .. } => {
            if matches!(kind, ValueKind::Long) {
                let bounds = decode
                    .decode(&pf.min_packed_value)
                    .zip(decode.decode(&pf.max_packed_value));
                if let Some((starts, end)) =
                    bounds.and_then(|(min, max)| adjacent(ranges, min, max))
                {
                    let mut visitor = CountInBuckets {
                        decode,
                        starts: &starts,
                        end,
                        current: None,
                        last: None,
                        counts: vec![0; starts.len()],
                        lo: i64::MIN,
                        hi: i64::MAX,
                    };
                    reader.count_points(num, &mut visitor)?;
                    return Ok(Some(PointCounts::Fixed(visitor.counts)));
                }
            }
            let mut out = Vec::with_capacity(ranges.len());
            for &(from, to) in ranges {
                out.push(count(&|v: i64| {
                    let d = metric_aggs::to_double(kind, v);
                    if d.is_nan() {
                        std::cmp::Ordering::Greater
                    } else if d < from {
                        std::cmp::Ordering::Less
                    } else if d < to {
                        std::cmp::Ordering::Equal
                    } else {
                        std::cmp::Ordering::Greater
                    }
                })?);
            }
            Ok(Some(PointCounts::Fixed(out)))
        }
        _ => Ok(None),
    }
}

/// The points range a clause is: itself, or the index side of an `IndexOrDocValuesQuery` (what
/// OpenSearch builds for a range on an indexed date or number; both sides match the same documents).
pub(super) fn points_range_of(
    clause: &lucene_search::query::Clause,
) -> Option<&lucene_search::query::PointsRangeQuery> {
    use lucene_search::extended_query::ExtendedQuery;
    use lucene_search::query::Clause;
    match clause {
        Clause::PointsRange(q) => Some(q),
        Clause::Extended(e) => match &**e {
            ExtendedQuery::IndexOrDocValues(q) => points_range_of(&q.index_query),
            _ => None,
        },
        _ => None,
    }
}

/// Adds [`count_from_points`]' counts to the top-level state.
pub(super) fn apply_counts(state: &mut State, counts: PointCounts) {
    match (state, counts) {
        (
            State::Keyed {
                ords, keys, docs, ..
            },
            PointCounts::Keyed(buckets),
        ) => {
            for (key, n) in buckets {
                let ord = keyed_ord(ords, keys, 0, key);
                *slot(docs, ord as usize) += n;
            }
        }
        (State::Fixed { docs, .. }, PointCounts::Fixed(counts)) => {
            for (i, n) in counts.into_iter().enumerate() {
                *slot(docs, i) += n;
            }
        }
        _ => {}
    }
}

#[test]
fn shared_range_walk_requires_exact_adjacent_intervals() {
    let ranges = [(f64::NEG_INFINITY, -5.0), (-5.0, 0.0), (0.0, f64::INFINITY)];
    assert_eq!(
        adjacent(&ranges, -10, 10),
        Some((vec![i64::MIN, -5, 0], i64::MAX))
    );
    assert!(adjacent(&ranges, -10, i64::MAX).is_none());
    assert!(adjacent(&[(0., 4.), (5., 8.)], 0, 9).is_none());
    assert!(adjacent(&[(0., 6.), (5., 8.)], 0, 9).is_none());
    assert!(adjacent(&[(0., 5.5), (5.5, 8.)], 0, 9).is_none());
}

#[test]
fn inside_cells_and_clipped_value_runs_contribute_once_per_document() {
    use lucene_codecs::points::{IntersectVisitor, Relation};
    let decode = PointDecode::of(ValueKind::Float, 4).unwrap();
    let pack = |v: i32| (v ^ i32::MIN).to_be_bytes();
    let mut single = CountIn {
        decode,
        side: &|v| v.cmp(&0),
        count: 0,
    };
    assert_eq!(single.compare(&[], &pack(0)), Relation::CellCrossesQuery);
    assert_eq!(
        single.compare(&pack(0), &pack(0)),
        Relation::CellInsideQuery
    );
    single.visit(0);
    single.visit_many(&[1, 2]);
    assert_eq!(single.count, 3);

    let mut buckets = CountInBuckets {
        decode,
        starts: &[-10, 0],
        end: 10,
        current: None,
        last: None,
        counts: vec![0, 0],
        lo: -3,
        hi: 6,
    };
    assert_eq!(
        buckets.compare(&pack(-3), &pack(-1)),
        Relation::CellInsideQuery
    );
    buckets.visit(0);
    buckets.visit_many(&[1, 2]);
    assert_eq!(buckets.compare(&[], &pack(4)), Relation::CellCrossesQuery);
    assert_eq!(buckets.current, None);
    assert_eq!(
        buckets.compare(&pack(-4), &pack(7)),
        Relation::CellCrossesQuery
    );
    buckets.visit_run(&[3, 4], &pack(-4));
    buckets.visit_run(&[5, 6], &pack(0));
    buckets.visit_run(&[7], &pack(6));
    buckets.visit_run(&[8, 9], &pack(7));
    assert_eq!(buckets.counts, [3, 3]);
    assert_eq!(adjacent(&[(1., 2.), (2., 3.5)], 0, 4), None);
}
