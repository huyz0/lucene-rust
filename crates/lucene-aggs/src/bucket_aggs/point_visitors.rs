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
