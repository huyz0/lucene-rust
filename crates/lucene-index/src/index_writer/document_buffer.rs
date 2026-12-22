//! What a segment is built from: one buffer of documents.

use super::pending_postings::PendingPostings;
use super::*;

/// Postings a [`crate::concurrent_writer::VersionBuffer`] holds, of the
/// documents a segment takes from it.
#[derive(Clone, Copy)]
pub(crate) struct PostingsBeside<'b> {
    pub(crate) postings: &'b PendingPostings,
    /// Each buffered document's number in the segment, ascending, or
    /// [`pending_postings::DROPPED`]; `None` when it takes all of them.
    pub(crate) kept: Option<&'b [usize]>,
}

/// A borrowed view of one buffer of documents -- the writer's own, or a
/// [`crate::concurrent_writer`] thread's -- to build a segment from.
pub(crate) struct DocumentBuffer<'b> {
    pub(crate) docs: &'b [Document],
    pub(crate) custom_freq_terms: &'b [Vec<(String, i32)>],
    pub(crate) vectors: &'b [Vec<DocumentVector>],
    /// Aligned with `docs` when the writer takes explicit documents; read only
    /// then.
    pub(crate) explicit: ExplicitDocs<'b>,
    /// The explicit documents' postings, inverted as they were buffered, in
    /// insertion-order doc ids (the flush renumbers them by `old_to_new`);
    /// their `InvertedField`s then hold no terms. `None` for a buffer whose
    /// `explicit` still carries every term.
    pub(crate) postings: Option<&'b PendingPostings>,
    /// Under an index sort, the flush's permutation: `old_to_new[d]` is
    /// where buffered document `d` lands -- what the insertion-order doc
    /// ids of `postings`, or of terms still in `explicit`, are remapped by.
    /// `explicit` is already permuted.
    pub(crate) old_to_new: Option<&'b [usize]>,
    /// More of the documents' postings, for other fields than `postings`.
    pub(crate) beside: Option<PostingsBeside<'b>>,
    pub(crate) has_blocks: bool,
    /// The stored fields, already compressed as the documents arrived; the
    /// documents in `docs` then hold no values.
    pub(crate) stored: Option<&'b FinishedStored>,
    /// Writes only some of the buffer's documents: see [`BufferLimit`].
    pub(crate) limit: Option<&'b BufferLimit>,
    /// The group the documents were added under
    /// ([`super::IndexWriter::set_segment_partitioning`]).
    pub(crate) partition: Option<&'b str>,
    /// Vector fields' graphs built as the documents arrived, in their
    /// order: written instead of built when they are the graph the flush
    /// would build ([`super::IndexWriter::build_vectors_output`]).
    pub(crate) graphs: &'b [BufferGraphField],
}

impl DocumentBuffer<'_> {
    /// `FlushInfo.estimatedSegmentSize`: the buffered documents' heap bytes
    /// (Java passes the flushing `DocumentsWriterPerThread`'s `bytesUsed`).
    pub(crate) fn estimated_bytes(&self) -> u64 {
        let docs = self
            .docs
            .iter()
            .map(document_ram_bytes)
            .chain(std::iter::once(self.explicit.ram_bytes()))
            .chain(self.postings.map(PendingPostings::bytes))
            .chain(self.beside.map(|b| b.postings.bytes()))
            .fold(0usize, usize::saturating_add);
        u64::try_from(docs).unwrap_or(u64::MAX)
    }
}
