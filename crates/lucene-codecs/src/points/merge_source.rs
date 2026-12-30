//! Where a merge's points come from: a source segment's tree, a leaf at a
//! time, or points already gathered.

use lucene_store::data_input::{DataInput, SliceInput};

use super::{
    read_leaf_block_into, seek_leaf_block, walk_node, Error, LeafBuf, LeafSink, PointsField,
    PointsReader, Result,
};
use crate::bkd_writer::SortedPoints;

/// One source segment's points for one merged field, in its tree's leaf
/// order with doc ids already mapped into the merged segment and deleted
/// documents dropped -- what `BKDWriter.MergeReader` and
/// `PointsWriter.mergeOneField`'s visitor both walk. Point `i` is `docs[i]`
/// with value `values[i * stride..]`.
#[derive(Debug, Clone, Default)]
pub struct PointsMergeSource {
    pub docs: Vec<i32>,
    pub values: Vec<u8>,
}

/// One merged field for [`super::write_merged`], its points gathered, or for
/// [`super::write_merged_streaming`], still in the sources' files.
#[derive(Debug, Clone, Default)]
pub struct MergePointsField<S = PointsMergeSource> {
    pub field_number: i32,
    /// The merged field's name, which a `writeField` override may key on
    /// (`RandomCodec` seeds its split choices from its hash).
    pub field_name: String,
    pub num_dims: i32,
    pub num_index_dims: i32,
    pub bytes_per_dim: i32,
    /// The contributing sources, in merge order.
    pub sources: Vec<S>,
    /// `totMaxSize`/`maxPointCount`: the sum of the sources' `size()`,
    /// *including* points of deleted documents -- `BKDWriter` decides from it
    /// whether `add` buffers on heap or spills to a temp file, which decides
    /// the bytes.
    pub max_point_count: u64,
}

/// One source segment's points for one merged field, still in its files.
#[derive(Debug, Clone, Copy)]
pub struct PointsReaderSource<'a> {
    pub reader: &'a PointsReader<'a>,
    /// The field's number in that segment.
    pub field_number: i32,
    /// The merged doc id of each of its documents, negative for a deleted
    /// one.
    pub doc_map: &'a [i32],
}

/// What [`super::write_merged_streaming`] reads a field's points from.
pub trait PointsInput {
    type Cursor<'c>: SortedPoints<Error = Error>
    where
        Self: 'c;

    /// Its points in its tree's leaf order, `stride` bytes each.
    fn cursor(&self, field_number: i32, stride: usize) -> Result<Self::Cursor<'_>>;
}

impl PointsReaderSource<'_> {
    /// `size()`: deleted documents' points included.
    pub fn point_count(&self) -> u64 {
        self.reader
            .field(self.field_number)
            .and_then(|f| u64::try_from(f.point_count).ok())
            .unwrap_or(0)
    }

    /// Every live document's points.
    fn gather(&self) -> Result<PointsMergeSource> {
        let mut all = PointsMergeSource::default();
        let mut cursor = LeafCursor::open(self)?;
        // The count is file-derived, so a reservation the allocator refuses
        // is skipped rather than aborting: the vectors then simply grow.
        let points = usize::try_from(self.point_count()).unwrap_or(0);
        let _ = all.docs.try_reserve_exact(points);
        let _ = all
            .values
            .try_reserve_exact(points.saturating_mul(cursor.stride));
        while cursor.next_leaf()? {
            all.docs.extend_from_slice(&cursor.sink.leaf.docs);
            all.values.extend_from_slice(&cursor.sink.leaf.values);
        }
        Ok(all)
    }
}

impl MergePointsField<PointsReaderSource<'_>> {
    /// The field with its points in memory, for a writer that takes them so.
    pub fn gather(self) -> Result<MergePointsField> {
        let sources = self.sources.iter().map(PointsReaderSource::gather);
        Ok(MergePointsField {
            sources: sources.collect::<Result<_>>()?,
            field_number: self.field_number,
            field_name: self.field_name,
            num_dims: self.num_dims,
            num_index_dims: self.num_index_dims,
            bytes_per_dim: self.bytes_per_dim,
            max_point_count: self.max_point_count,
        })
    }
}

/// `BKDWriter.MergeReader`: a tree's points leaf by leaf, deleted documents
/// dropped, one leaf decoded at a time.
pub struct LeafCursor<'a> {
    field: &'a PointsField,
    kdd: SliceInput<'a>,
    leaves: std::vec::IntoIter<i64>,
    buf: LeafBuf,
    sink: MappedLeaf<'a>,
    stride: usize,
    /// The point after the current one.
    next: usize,
}

/// A decoded leaf's live points, under their merged doc ids.
struct MappedLeaf<'a> {
    doc_map: &'a [i32],
    leaf: PointsMergeSource,
}

impl LeafSink for MappedLeaf<'_> {
    #[inline]
    fn point(&mut self, doc_id: i32, packed_value: &[u8]) {
        let merged = usize::try_from(doc_id)
            .ok()
            .and_then(|doc| self.doc_map.get(doc).copied());
        if let Some(merged) = merged.filter(|&merged| merged >= 0) {
            self.leaf.docs.push(merged);
            self.leaf.values.extend_from_slice(packed_value);
        }
    }
}

impl<'a> LeafCursor<'a> {
    fn open(source: &PointsReaderSource<'a>) -> Result<Self> {
        let reader = source.reader;
        let field = reader
            .field(source.field_number)
            .ok_or(Error::IllegalFieldNumber(source.field_number))?;
        let leaves = decode_leaf_pointers(reader.inner_nodes(field)?, field)?;
        Ok(Self {
            field,
            kdd: SliceInput::new(reader.kdd),
            leaves: leaves.into_iter(),
            buf: LeafBuf::default(),
            sink: MappedLeaf {
                doc_map: source.doc_map,
                leaf: PointsMergeSource::default(),
            },
            stride: field.packed_bytes_length(),
            next: 0,
        })
    }

    /// Decodes the next leaf; `false` after the last.
    fn next_leaf(&mut self) -> Result<bool> {
        let Some(fp) = self.leaves.next() else {
            return Ok(false);
        };
        self.sink.leaf.docs.clear();
        self.sink.leaf.values.clear();
        self.next = 0;
        seek_leaf_block(&mut self.kdd, fp)?;
        read_leaf_block_into(&mut self.kdd, self.field, &mut self.buf, &mut self.sink)?;
        Ok(true)
    }
}

impl SortedPoints for LeafCursor<'_> {
    type Error = Error;

    #[inline]
    fn advance(&mut self) -> Result<bool> {
        while self.next >= self.sink.leaf.docs.len() {
            if !self.next_leaf()? {
                return Ok(false);
            }
        }
        self.next = self.next.saturating_add(1);
        Ok(true)
    }

    #[inline]
    // ARITH: `next - 1` indexes a decoded leaf, `stride` bytes a point.
    #[allow(clippy::arithmetic_side_effects)]
    fn point(&self) -> (&[u8], i32) {
        let at = self.next - 1;
        let value = &self.sink.leaf.values[at * self.stride..self.next * self.stride];
        (value, self.sink.leaf.docs[at])
    }
}

impl PointsInput for PointsReaderSource<'_> {
    type Cursor<'c>
        = LeafCursor<'c>
    where
        Self: 'c;

    fn cursor(&self, field_number: i32, stride: usize) -> Result<LeafCursor<'_>> {
        let cursor = LeafCursor::open(self)?;
        // A source whose points are not the merged field's width would be
        // cut into wrong-sized values.
        if cursor.stride != stride {
            return Err(Error::MergeSourceWidth {
                field_number,
                expected: stride,
                actual: cursor.stride,
            });
        }
        Ok(cursor)
    }
}

/// [`PointsMergeSource`]'s points in order.
pub struct GatheredCursor<'a> {
    source: &'a PointsMergeSource,
    stride: usize,
    next: usize,
}

impl SortedPoints for GatheredCursor<'_> {
    type Error = Error;

    #[inline]
    fn advance(&mut self) -> Result<bool> {
        let more = self.next < self.source.docs.len();
        self.next = self.next.saturating_add(usize::from(more));
        Ok(more)
    }

    #[inline]
    // ARITH: `next - 1` indexes `docs`, whose points are `stride` bytes each
    // (checked when the cursor was made).
    #[allow(clippy::arithmetic_side_effects)]
    fn point(&self) -> (&[u8], i32) {
        let at = self.next - 1;
        let value = &self.source.values[at * self.stride..self.next * self.stride];
        (value, self.source.docs[at])
    }
}

impl PointsInput for PointsMergeSource {
    type Cursor<'c> = GatheredCursor<'c>;

    fn cursor(&self, field_number: i32, stride: usize) -> Result<GatheredCursor<'_>> {
        if self.values.len() != self.docs.len().saturating_mul(stride) {
            return Err(Error::PackedValuesLength {
                field_number,
                points: self.docs.len(),
                stride,
                actual: self.values.len(),
            });
        }
        Ok(GatheredCursor {
            source: self,
            stride,
            next: 0,
        })
    }
}

/// Walks the packed binary tree in `.kdi` and returns every leaf's `.kdd`
/// file pointer, in left-to-right (in-order) order. See the module doc for
/// why this never seeks: a leaf is a node whose id is `>= num_leaves`
/// (`leafNodeOffset`), and the tree's root is node 1.
pub(super) fn decode_leaf_pointers(inner_nodes: &[u8], field: &PointsField) -> Result<Vec<i64>> {
    let mut input = SliceInput::new(inner_nodes);
    let mut leaves = Vec::with_capacity(leaf_pointer_capacity(field.num_leaves, inner_nodes.len()));
    // The root is always reached as if it were a "right" child of an
    // implicit level 0 baseline of 0 -- `BKDReader`'s constructor calls
    // `readNodeData(false)` for the root, which always reads one leading
    // FP-delta vlong regardless of leaf-ness.
    let root_fp = input.read_vlong()?;
    walk_node(&mut input, 1, root_fp, field, &mut leaves)?;
    Ok(leaves)
}

/// How many leaf pointers to reserve up front for a `.kdm` claiming
/// `num_leaves` leaves against a `.kdi` slice of `inner_nodes_len` bytes.
///
/// `numLeaves` is a `.kdm` vint bounded only by `> 0`, and eight bytes per
/// leaf of `i32::MAX` leaves is a 17 GB reservation -- an allocation failure,
/// which **aborts**, and no `catch_unwind` at the FFI boundary can intercept
/// an abort.
///
/// The packed index itself is the ceiling. Every leaf but the leftmost is
/// reached through a right-child FP-delta vlong of at least one byte, and the
/// root costs one such vlong too, so a `.kdi` slice of `b` bytes can describe
/// at most `b + 1` leaves. That looser bound is used rather than the tighter
/// `b / 2 + 1` (each of the `n - 1` inner nodes also costs a split-descriptor
/// vint) so an off-by-one in the accounting can only cost a reallocation,
/// never reject a real file: for a well-formed `.kdi` the `min` always picks
/// `num_leaves` and the reservation is exactly what it was before.
pub(super) fn leaf_pointer_capacity(num_leaves: i32, inner_nodes_len: usize) -> usize {
    // `read_field_meta` rejects `num_leaves <= 0`, so the `max(0)` is only
    // belt-and-braces for a hand-built `PointsField` in a test.
    debug_assert!(num_leaves > 0);
    (num_leaves.max(0) as usize).min(inner_nodes_len.saturating_add(1))
}

#[cfg(test)]
mod tests;
