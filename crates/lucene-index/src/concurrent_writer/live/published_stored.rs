//! A published buffer's stored fields, read from the segment it was flushed
//! as.
//!
//! A buffer keeps a copy of each document's stored fields for live search
//! (its stored-fields chunks are compressed as it fills, and a search must
//! not wait for the flush). Once the buffer is published, the segment holds
//! the same fields under the same document numbers, so the copy goes and
//! reads decode the segment's `.fdt`, as a segment reader does. Without
//! this, a writer whose readers are not refreshed keeps every flushed
//! document's stored fields in memory until the next refresh.

use lucene_codecs::stored_fields::{self, StoredField, StoredFieldsReader};
use lucene_store::{Directory, Input};

use crate::compound_reader::CompoundReader;
use crate::index_writer::{format_suffix, segment_file_name, Result};
use crate::segment_info;
use crate::segment_infos::SegmentCommitInfo;

/// The stored-fields files of a published segment, their metadata parsed
/// once.
pub(in crate::concurrent_writer) struct PublishedStored {
    fdt: Input,
    fdx: Input,
    /// Bound to no bytes: each read rebinds it to `fdt` and `fdx`.
    meta: StoredFieldsReader<'static>,
}

impl PublishedStored {
    /// Opens the stored fields of `sci`, a segment of `dir` whose documents
    /// are a buffer's `max_doc` documents in the buffer's order. Fails when
    /// it holds another number of documents.
    pub(in crate::concurrent_writer) fn open(
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        max_doc: i32,
    ) -> Result<Self> {
        let name = sci.segment_name.as_str();
        let si = segment_info::parse_for_commit(&dir.open(&format!("{name}.si"))?, sci)?;
        let compound = if si.is_compound_file {
            Some(CompoundReader::open(dir, name, &sci.segment_id)?)
        } else {
            None
        };
        let (seg_dir, files): (&dyn Directory, Vec<String>) = match &compound {
            Some(c) => (c, c.member_files()),
            None => (dir, si.files.clone()),
        };
        let suffix = format_suffix(&files, name, "fdt").unwrap_or_default();
        let file = |ext: &str| segment_file_name(name, &suffix, ext);
        let fdt = seg_dir.open(&file("fdt"))?;
        let fdx = seg_dir.open(&file("fdx"))?;
        let fdm = seg_dir.open(&file("fdm"))?;
        let opened = stored_fields::open(&fdt, &fdx, &fdm, &sci.segment_id, &suffix)?;
        if opened.max_doc() != max_doc || si.doc_count != max_doc {
            return Err(crate::index_writer::Error::LiveSearch(format!(
                "segment {name} holds {} documents, its buffer {max_doc}",
                opened.max_doc()
            )));
        }
        let meta = opened.rebind(&[], &[]);
        Ok(PublishedStored { fdt, fdx, meta })
    }

    /// Document `doc`'s stored fields.
    pub(in crate::concurrent_writer) fn document(&self, doc: i32) -> Result<Vec<StoredField>> {
        Ok(self.meta.rebind(&self.fdt, &self.fdx).document(doc)?.fields)
    }
}
