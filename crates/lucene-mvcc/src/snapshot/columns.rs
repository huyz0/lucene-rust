//! The columns of the documents a snapshot sees, for sorting and
//! aggregating them.

use std::sync::Arc;

use lucene_codecs::field_infos::DocValuesType;
use lucene_search::directory_reader::SegmentReader;
use lucene_search::query::Clause;
use lucene_util::fixed_bit_set::FixedBitSet;

use super::{matching, Snapshot, Source};
use crate::chunks::{slice, Request};
use crate::{Error, Result};

/// Some of a snapshot's documents as a segment: see [`Snapshot::columns`].
pub struct ColumnSegment {
    reader: SegmentReader,
    live: Option<Arc<FixedBitSet>>,
    doc_base: i32,
    /// The snapshot's part it is of.
    pub(super) part: usize,
}

impl ColumnSegment {
    /// Reads the doc values. A sealed segment's reader has all else it
    /// holds too, a buffer's only the fields asked for; neither knows which
    /// documents to leave out: [`Self::live`] says.
    pub fn reader(&self) -> &SegmentReader {
        &self.reader
    }

    /// The documents asked for, numbered as [`Self::reader`]'s; `None` for
    /// all of them.
    pub fn live(&self) -> Option<&FixedBitSet> {
        self.live.as_deref()
    }

    /// What to add to a document's number for [`Snapshot::key`]. The sum
    /// names one document among those [`Self::live`] shows. Others may share
    /// it: a run can hold documents committed after the snapshot, and the
    /// next segment starts where the snapshot's end.
    pub fn doc_base(&self) -> i32 {
        self.doc_base
    }
}

impl std::fmt::Debug for ColumnSegment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColumnSegment")
            .field("doc_base", &self.doc_base)
            .field("max_doc", &self.reader.max_doc)
            .finish_non_exhaustive()
    }
}

impl Snapshot {
    /// The doc values `fields` of the documents this snapshot sees, or of
    /// those `filter` matches, as segments: sealed ones, and runs of the
    /// buffered documents that later calls with the same fields share. A
    /// segment with none of the documents is left out.
    ///
    /// The documents are in the order [`Self::search`] breaks ties in. A
    /// segment without a value of a field may not have the field.
    ///
    /// # Errors
    /// [`Error::NoColumn`] for a field without doc values, and as
    /// [`Self::search`] for `filter`.
    pub fn columns(&self, fields: &[&str], filter: Option<&Clause>) -> Result<Vec<ColumnSegment>> {
        let mut numbers = Vec::with_capacity(fields.len());
        for &field in fields {
            let info = self.schema.field(field);
            let info = info.filter(|f| f.doc_values_type != DocValuesType::None);
            numbers.push(info.ok_or_else(|| Error::NoColumn(field.into()))?.number);
        }
        numbers.sort_unstable();
        numbers.dedup();
        let request = filter.map(|c| Request::new(&self.schema, c)).transpose()?;
        let mut out = Vec::new();
        for (at, (part, base)) in self.parts.iter().zip(self.doc_bases()).enumerate() {
            if part.mask.visible == 0 {
                continue;
            }
            let matched = match filter.zip(request.as_ref()) {
                None => None,
                Some((clause, request)) => {
                    let matched = matching(&self.schema, part, &part.mask, clause, request)?;
                    Some(Arc::new(matched))
                }
            };
            let bits = matched.as_ref().unwrap_or(&part.mask.bits);
            let mut add = |reader: &SegmentReader, live: Arc<FixedBitSet>, start: usize| {
                let live = match live.cardinality() {
                    0 => return,
                    n if i32::try_from(n) == Ok(reader.max_doc) => None,
                    _ => Some(live),
                };
                let start = i32::try_from(start).unwrap_or(i32::MAX);
                out.push(ColumnSegment {
                    reader: reader.clone(),
                    live,
                    doc_base: base.saturating_add(start),
                    part: at,
                });
            };
            match &part.source {
                Source::Sealed(s) => add(s.segment()?, Arc::clone(bits), 0),
                Source::Buffer(b) => {
                    for run in b.chunks.columns(b, &numbers, part.mask.len)? {
                        let live = slice(bits, run.start, run.len());
                        add(&run.reader, Arc::new(live), run.start);
                    }
                }
            }
        }
        Ok(out)
    }

    /// The caller's key of document `doc`: a [`ColumnSegment`]'s, its base
    /// added.
    ///
    /// # Errors
    /// [`Error::NoDocument`] for one this snapshot does not see.
    pub fn key(&self, doc: i32) -> Result<Vec<u8>> {
        let (part, local) = self.part_of(doc).ok_or(Error::NoDocument(doc))?;
        if !usize::try_from(local).is_ok_and(|d| part.mask.sees(d)) {
            return Err(Error::NoDocument(doc));
        }
        part.key(local)
    }
}
