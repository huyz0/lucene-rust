//! A segment of a [`VersionBuffer`]'s documents, its postings written
//! straight from the buffer's: they are in memory by term already, so no
//! term is looked up or copied into another buffer on the way.

use lucene_codecs::field_infos::IndexOptions;

use super::document_buffer::PostingsBeside;
use super::packed_fields::PackedFields;
use super::pending_postings::{PendingPostings, DROPPED};
use super::{explicit_error, Document, DocumentBuffer, DocumentVector, Error, Result};
use super::{ExplicitDocs, ExplicitDocument, ExplicitFields, IndexWriter};
use crate::concurrent_writer::VersionBuffer;

/// A document to write from a [`VersionBuffer`].
#[derive(Debug, Default)]
pub struct BufferedDocument {
    /// Its number in the buffer.
    pub number: i32,
    /// What it has beside the fields it was appended with. The buffer holds
    /// no terms of the fields indexed here.
    pub more: ExplicitFields,
    pub vectors: Vec<DocumentVector>,
}

/// The documents gathered for the segment, by their number in it.
#[derive(Default)]
struct Gathered {
    fields: PackedFields,
    /// The postings of what they have beside the buffer's fields.
    postings: PendingPostings,
    vectors: Vec<Vec<DocumentVector>>,
    /// By number in the buffer: [`PostingsBeside::kept`].
    kept: Vec<usize>,
}

impl IndexWriter<'_> {
    /// Writes `docs`, in ascending order of number, from `buffer` as one
    /// segment, for the next commit. What the writer had buffered itself is
    /// flushed before. The buffer is only read, and `docs` is asked for each
    /// document in turn.
    ///
    /// # Errors
    /// For documents out of order or not in the buffer; for a document the
    /// schema refuses, or fields of the buffer's that differ in this writer;
    /// unless explicit documents are enabled, or with an index sort or a
    /// parent field; and when the segment cannot be
    /// written. No segment is added then.
    pub fn write_buffered(
        &mut self,
        buffer: &VersionBuffer,
        docs: impl IntoIterator<Item = BufferedDocument>,
    ) -> Result<()> {
        if !self.cfg.takes_explicit() {
            return Err(explicit_error("explicit documents are not enabled"));
        }
        if self.cfg.sorts_documents() || self.cfg.parent_field.is_some() {
            return Err(explicit_error(
                "a version buffer's segment has no index sort or parent field",
            ));
        }
        self.flush()?;
        let gathered = self.gather(buffer, docs)?;
        let len = gathered.vectors.len();
        if len == 0 {
            return Ok(());
        }
        self.reserve_docs(len)?;
        let all = len == gathered.kept.len();
        let documents: Vec<Document> = std::iter::repeat_with(Document::default)
            .take(len)
            .collect();
        let custom_freq_terms = vec![Vec::new(); len];
        let buffered = DocumentBuffer {
            docs: &documents,
            custom_freq_terms: &custom_freq_terms,
            vectors: &gathered.vectors,
            explicit: ExplicitDocs::Packed(&gathered.fields),
            postings: Some(&gathered.postings),
            beside: Some(PostingsBeside {
                postings: buffer.postings(),
                kept: (!all).then_some(&gathered.kept),
            }),
            old_to_new: None,
            has_blocks: false,
            stored: None,
            limit: None,
            partition: None,
            graphs: &[],
        };
        let ticket = self.begin_segment(None);
        let created = crate::created_outputs::CreatedOutputs::new(self.dir);
        let written = self.cfg.build_and_write_segment(
            &created,
            &buffered,
            &ticket.segment_name,
            ticket.segment_id,
            None,
        );
        match written {
            Ok((segment, files)) => self.publish_segment(ticket, segment, files, None, None),
            Err(e) => {
                self.abandon_segment(ticket);
                let files = created.files().iter().cloned().collect::<Vec<_>>();
                // The error that stopped the build is the one to report.
                let _ = self.deleter.delete_new_files(&files);
                Err(e)
            }
        }
    }

    fn gather(
        &self,
        buffer: &VersionBuffer,
        docs: impl IntoIterator<Item = BufferedDocument>,
    ) -> Result<Gathered> {
        for theirs in &buffer.config().fields {
            let same = self.cfg.field_by_number(theirs.number).is_some_and(|ours| {
                ours.name == theirs.name
                    && ours.index_options == theirs.index_options
                    && ours.doc_values_type == theirs.doc_values_type
                    && ours.doc_values_skip_index_type == theirs.doc_values_skip_index_type
                    && ours.point_dimension_count == theirs.point_dimension_count
                    && ours.point_index_dimension_count == theirs.point_index_dimension_count
                    && ours.point_num_bytes == theirs.point_num_bytes
                    && ours.omit_norms == theirs.omit_norms
                    && ours.store_term_vectors == theirs.store_term_vectors
            });
            if !same {
                return Err(explicit_error(format!(
                    "field {:?} is not the version buffer's",
                    theirs.name
                )));
            }
        }
        let mut out = Gathered::default();
        let mut docs = docs.into_iter().peekable();
        buffer.for_each_document(|number, fields| {
            let Some(doc) = docs.next_if(|d| usize::try_from(d.number) == Ok(number)) else {
                out.kept.push(DROPPED);
                return Ok(());
            };
            let new = out.vectors.len();
            out.kept.push(new);
            let new = i32::try_from(new).map_err(|_| explicit_error("too many documents"))?;
            self.cfg.validate_explicit_vectors(&doc.vectors)?;
            out.vectors.push(doc.vectors);
            fields.append(doc.more);
            let mut checked = ExplicitDocument {
                stored: Vec::new(),
                fields: std::mem::take(fields),
            };
            self.cfg.validate_explicit(&checked)?;
            for inverted in &mut checked.fields.inverted {
                if inverted.terms.is_empty() {
                    continue;
                }
                let number = inverted.field_number;
                if buffer.postings().has_terms(number) {
                    return Err(explicit_error("a field with terms in the version buffer"));
                }
                let options = self
                    .cfg
                    .field_by_number(number)
                    .map_or(IndexOptions::None, |f| f.index_options);
                out.postings.add_field(new, inverted, options)?;
                std::mem::take(&mut inverted.terms).recycle();
            }
            out.fields.push(checked.fields);
            Ok(())
        })?;
        match docs.next() {
            None => Ok(out),
            Some(doc) => Err(Error::LiveSearch(format!(
                "document {} is not in the version buffer, or not in order",
                doc.number
            ))),
        }
    }
}
