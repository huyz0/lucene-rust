//! The delete-by-term plus add half of `IndexWriter.updateDocument(Term, doc)`
//! over segments the caller has already opened:
//! [`crate::term_delete::resolve_and_apply_term_delete`] for every segment
//! with a [`SegmentDeleteSource`], then
//! [`crate::segment_writer::flush_stored_only_segment`] for the replacement
//! document. [`update_segments`] commits nothing: it returns the segment list
//! for [`crate::index_writer::IndexWriter::update_document_with_sources`] to
//! publish in one `segments_N`, so no reader sees one half without the other.
//!
//! Neither step syncs what it writes; the commit does
//! (`IndexWriter.startCommit`). A failure leaves the files of the steps
//! before it, which the caller deletes.

use lucene_codecs::blocktree::BlockTreeFields;
use lucene_codecs::field_infos::FieldInfo;
use lucene_codecs::postings::DocInput;
use lucene_codecs::stored_fields::Document;
use lucene_store::codec_util::ID_LENGTH;
use lucene_store::directory::Directory;
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::segment_info::LuceneVersion;
use crate::segment_infos::SegmentInfos;
use crate::segment_writer::{self, flush_stored_only_segment};
use crate::term_delete::{self, resolve_and_apply_term_delete};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    TermDelete(#[from] term_delete::Error),
    #[error(transparent)]
    SegmentWriter(#[from] segment_writer::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Everything needed to resolve `(field, term)` against one already-open
/// segment, for one call into [`update_segments`]. Mirrors the parameters
/// [`crate::term_delete::resolve_and_apply_term_delete`] already takes for a
/// single segment — this port has no reader pool/`ReaderPool` that opens and
/// caches these automatically, so (as with that function) the caller
/// supplies whatever it already has open.
pub struct SegmentDeleteSource<'a> {
    /// Must match a [`crate::segment_infos::SegmentCommitInfo::segment_name`]
    /// in the [`SegmentInfos`] passed to [`update_segments`]; segments with
    /// no matching source are left untouched (no delete resolved against
    /// them — e.g. because the caller hasn't opened them, or because they
    /// have no postings for `field` at all).
    pub segment_name: &'a str,
    pub fields: &'a BlockTreeFields,
    pub doc_in: Option<&'a DocInput<'a>>,
    pub live_docs: Option<&'a FixedBitSet>,
    pub max_doc: usize,
}

/// The replacement segment [`update_segments`] flushes.
pub struct NewSegment<'a> {
    pub name: &'a str,
    pub id: [u8; ID_LENGTH],
    pub codec_name: &'a str,
    pub lucene_version: LuceneVersion,
    pub fields: &'a [FieldInfo],
    pub docs: &'a [Document],
    pub use_compound_file: bool,
}

/// The term delete resolved against every segment with a source, then the
/// replacement document flushed as a new segment. Returns the segment list
/// the commit should publish; nothing is committed.
pub fn update_segments(
    dir: &dyn Directory,
    segment_infos: &SegmentInfos,
    delete_sources: &[SegmentDeleteSource],
    field: &str,
    term: &[u8],
    new_segment: NewSegment<'_>,
) -> Result<Vec<crate::segment_infos::SegmentCommitInfo>> {
    // ARITH: an in-memory `Vec` length plus the one new segment this call
    // flushes; `segments.len()` is at most `isize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    let capacity = segment_infos.segments.len() + 1;
    let mut updated_segments = Vec::with_capacity(capacity);
    for sci in &segment_infos.segments {
        match delete_sources
            .iter()
            .find(|src| src.segment_name == sci.segment_name)
        {
            Some(src) => {
                let updated = resolve_and_apply_term_delete(
                    dir,
                    sci,
                    src.fields,
                    src.doc_in,
                    src.live_docs,
                    src.max_doc,
                    field,
                    term,
                )?;
                updated_segments.push(updated);
            }
            None => updated_segments.push(sci.clone()),
        }
    }

    let new_sci = flush_stored_only_segment(
        dir,
        new_segment.name,
        new_segment.id,
        new_segment.codec_name,
        new_segment.lucene_version,
        new_segment.fields,
        new_segment.docs,
        new_segment.use_compound_file,
    )?;
    updated_segments.push(new_sci);
    Ok(updated_segments)
}

#[cfg(test)]
mod tests;
