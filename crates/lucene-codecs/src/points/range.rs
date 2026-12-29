//! The box of a `PointRangeQuery`, and the visitor that lists its documents.

use super::packed::FixedWidthRange;
use super::{IntersectVisitor, Relation};

/// `PointRangeQuery`'s inclusive box over one field: how a cell relates to
/// it and whether a point is inside, for a visitor that collects the
/// matches its own way. Made by [`super::PointsReader::range_matcher`].
#[derive(Clone)]
pub struct RangeMatcher {
    pub(super) lower: Vec<u8>,
    pub(super) upper: Vec<u8>,
    pub(super) num_index_dims: usize,
    pub(super) bytes_per_dim: usize,
    /// The bounds as integers, for the one-dimensional 4- and 8-byte shapes.
    pub(super) fixed: Option<FixedWidthRange>,
}

impl RangeMatcher {
    /// How the cell `[min_packed, max_packed]` relates to the box.
    pub fn compare(&self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        let mut crosses = false;
        for dim in 0..self.num_index_dims {
            // ARITH: `dim < num_index_dims`, so `hi <= num_index_dims *
            // bytes_per_dim` -- the length `range_matcher` verified for
            // `lower`/`upper`, the length `PointsReader::intersect` gives the
            // cell bounds it passes in, and a product `check_config` proved
            // fits an `i32`.
            #[allow(clippy::arithmetic_side_effects)]
            let (lo, hi) = (dim * self.bytes_per_dim, (dim + 1) * self.bytes_per_dim);
            if max_packed[lo..hi] < self.lower[lo..hi] || min_packed[lo..hi] > self.upper[lo..hi] {
                return Relation::CellOutsideQuery;
            }
            crosses |=
                min_packed[lo..hi] < self.lower[lo..hi] || max_packed[lo..hi] > self.upper[lo..hi];
        }
        if crosses {
            Relation::CellCrossesQuery
        } else {
            Relation::CellInsideQuery
        }
    }

    /// Whether the point `packed_value` (the field's packed value) is inside
    /// the box.
    #[inline]
    pub fn matches(&self, packed_value: &[u8]) -> bool {
        if let Some(inside) = self.fixed.and_then(|f| f.contains(packed_value)) {
            return inside;
        }
        for dim in 0..self.num_index_dims {
            // ARITH: same bound as `compare`; `packed_value` is
            // `num_dims * bytes_per_dim` long, which is at least as long as
            // the `num_index_dims * bytes_per_dim` scanned here.
            #[allow(clippy::arithmetic_side_effects)]
            let (lo, hi) = (dim * self.bytes_per_dim, (dim + 1) * self.bytes_per_dim);
            if packed_value[lo..hi] < self.lower[lo..hi]
                || packed_value[lo..hi] > self.upper[lo..hi]
            {
                return false;
            }
        }
        true
    }
}

/// `PointRangeQuery`'s `IntersectVisitor`, inclusive on both ends, into a
/// list of doc ids.
pub(super) struct RangeVisitor {
    pub(super) matcher: RangeMatcher,
    pub(super) docs: Vec<i32>,
}

impl IntersectVisitor for RangeVisitor {
    fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        self.matcher.compare(min_packed, max_packed)
    }

    fn visit(&mut self, doc_id: i32) {
        self.docs.push(doc_id);
    }

    fn visit_many(&mut self, doc_ids: &[i32]) {
        self.docs.extend_from_slice(doc_ids);
    }

    fn visit_range(&mut self, start: i32, count: usize) -> bool {
        // ARITH: the caller guarantees `start + count <= i32::MAX`.
        #[allow(clippy::arithmetic_side_effects)]
        self.docs.extend(start..start + count as i32);
        true
    }

    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        if self.matcher.matches(packed_value) {
            self.docs.push(doc_id);
        }
    }

    fn grow(&mut self, count: usize) {
        self.docs.reserve(count);
    }
}
