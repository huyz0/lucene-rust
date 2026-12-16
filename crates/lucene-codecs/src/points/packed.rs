//! Packed one-dimensional point comparisons.

use super::{
    count_node, Error, IntersectCtx, IntersectVisitor, PointsReader, PointsScratch, RangeMatcher,
    Result, SliceInput,
};
use lucene_store::DataInput;

/// `ArrayUtil.getUnsignedComparator`'s specialisation, which
/// `PointRangeQuery`'s visitor compares with: a 4- or 8-byte value (`int`,
/// `float`, `long`, `double` points) is one unsigned big-endian integer
/// comparison, which orders exactly as the byte-wise one does. Compared as
/// `[u8]` slices, each point cost two `memcmp` calls -- a fifth of a
/// `num:[1000 TO 2000]` query.
#[derive(Clone, Copy)]
pub(super) struct FixedWidthRange {
    width: usize,
    lower: u64,
    upper: u64,
}

impl FixedWidthRange {
    pub(super) fn new(
        num_index_dims: usize,
        bytes_per_dim: usize,
        lower: &[u8],
        upper: &[u8],
    ) -> Option<Self> {
        if num_index_dims != 1 || !matches!(bytes_per_dim, 4 | 8) {
            return None;
        }
        Some(Self {
            width: bytes_per_dim,
            lower: Self::key(lower, bytes_per_dim)?,
            upper: Self::key(upper, bytes_per_dim)?,
        })
    }

    /// The first `width` (4 or 8) bytes, big-endian; `None` if too short.
    #[inline]
    fn key(bytes: &[u8], width: usize) -> Option<u64> {
        if width == 8 {
            Some(u64::from_be_bytes(bytes.get(..8)?.try_into().ok()?))
        } else {
            Some(u64::from(u32::from_be_bytes(
                bytes.get(..4)?.try_into().ok()?,
            )))
        }
    }

    /// Whether `packed` (at least `width` bytes) is inside the range; `None`
    /// if it is too short to say.
    #[inline]
    pub(super) fn contains(&self, packed: &[u8]) -> Option<bool> {
        let v = Self::key(packed, self.width)?;
        Some(self.lower <= v && v <= self.upper)
    }
}

impl RangeMatcher {
    pub(super) fn new(field: &super::PointsField, lower: &[u8], upper: &[u8]) -> Self {
        let (num_index_dims, bytes_per_dim) =
            (field.num_index_dims as usize, field.bytes_per_dim as usize);
        Self {
            lower: lower.to_vec(),
            upper: upper.to_vec(),
            num_index_dims,
            bytes_per_dim,
            fixed: FixedWidthRange::new(num_index_dims, bytes_per_dim, lower, upper),
        }
    }

    /// Inclusive last-byte bounds within a shared prefix. An inverted
    /// interval rejects the whole run. None requests ordinary point visits.
    pub fn byte_suffix_bounds(&self, prefix: &[u8]) -> Option<(u8, u8)> {
        let (&lo, lower) = self.lower.split_last()?;
        let (&hi, upper) = self.upper.split_last()?;
        if self.num_index_dims != 1 || prefix.len() != lower.len() {
            return None;
        }
        if prefix < lower || prefix > upper {
            return Some((u8::MAX, 0));
        }
        let start = if prefix == lower { lo } else { 0 };
        let end = if prefix == upper { hi } else { u8::MAX };
        Some((start, end))
    }

    /// Count one-dimensional values with a shared prefix and a one-byte
    /// suffix each. More than one suffix byte uses the ordinary visitor.
    pub fn count_byte_suffixes(&self, prefix: &[u8], suffixes: &[u8]) -> Option<usize> {
        let (start, end) = self.byte_suffix_bounds(prefix)?;
        if start == 0 && end == u8::MAX {
            return Some(suffixes.len());
        }
        Some(lucene_util::simd::byte_range::count(suffixes, start, end))
    }
}

impl PointsReader<'_> {
    /// `PointRangeQuery`'s `Weight.count` walk (its private `pointCount`),
    /// exact: a cell entirely inside the query adds its point count
    /// (`BKDPointTree.size()`) without reading a leaf, a cell outside adds
    /// nothing, and a leaf the query crosses is decoded and handed to the
    /// visitor value by value ([`IntersectVisitor::visit_with_value`]).
    /// Returns the inside cells' points; the visitor counts what it accepted
    /// of the crossing leaves.
    ///
    /// One-dimension fields only, the only ones Java runs `pointCount` on
    /// (`numDims == 1`): a multi-dimension leaf is related by its own box
    /// first, so it could be skipped or handed over whole through
    /// [`IntersectVisitor::visit_many`] -- where Java's counting visitor
    /// throws `UnsupportedOperationException` -- rather than value by value.
    ///
    /// # Errors
    /// [`Error::MultiDimensionCount`] for a field of more than one
    /// dimension, or corrupt index bytes.
    pub fn count_points<V: IntersectVisitor>(
        &self,
        field_number: i32,
        visitor: &mut V,
    ) -> Result<i64> {
        self.count_points_in(field_number, visitor, &mut PointsScratch::default())
    }

    /// [`Self::count_points`] with reusable traversal and leaf buffers.
    pub fn count_points_in<V: IntersectVisitor>(
        &self,
        field_number: i32,
        visitor: &mut V,
        scratch: &mut PointsScratch,
    ) -> Result<i64> {
        let field = self
            .field(field_number)
            .ok_or(Error::IllegalFieldNumber(field_number))?;
        if field.num_dims != 1 {
            return Err(Error::MultiDimensionCount {
                field_number,
                num_dims: field.num_dims,
            });
        }
        let inner_nodes = self.inner_nodes(field)?;
        let mut input = SliceInput::new(inner_nodes);

        let root_fp = input.read_vlong()?;
        let mut ctx = IntersectCtx::from_scratch(field, self.kdd, scratch);
        let result = count_node(&mut input, 1, root_fp, &mut ctx, visitor, 0);
        ctx.into_scratch(scratch);
        result
    }
}
