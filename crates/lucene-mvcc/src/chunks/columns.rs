//! The doc values of a run of a buffer's documents, as a segment's reader
//! gives them.

use std::sync::Arc;

use lucene_search::directory_reader::SegmentReader;

use super::shared::Held;
use super::{aligned, Chunks};
use crate::buffer::Buffer;
use crate::{Error, Result};

/// Some fields' doc values of one run, its documents numbered from 0.
pub(crate) struct Columns {
    pub(crate) start: usize,
    pub(crate) reader: SegmentReader,
}

impl Columns {
    fn build(buffer: &Buffer, fields: &[i32], (start, end): (usize, usize)) -> Result<Self> {
        let docs = i32::try_from(start).map_err(|_| Error::Full)?
            ..i32::try_from(end).map_err(|_| Error::Full)?;
        let name = format!("_buffer_{start}_{end}");
        let (parts, values) = buffer.columns(docs, fields)?;
        // Commits go on while they are encoded.
        let reader =
            SegmentReader::from_lean_parts(name, parts, values)?.with_doc_values_encoded()?;
        Ok(Columns { start, reader })
    }

    pub(crate) fn len(&self) -> usize {
        usize::try_from(self.reader.max_doc).unwrap_or(0)
    }
}

impl Held for Columns {
    fn bytes(&self) -> usize {
        self.reader.encoded_doc_values_bytes()
    }
}

impl Chunks {
    /// The doc values `fields`, ascending, of the first `len` documents of
    /// `buffer`, whose cache this is; and of later ones, when a later
    /// snapshot had them made.
    pub(crate) fn columns(
        &self,
        buffer: &Buffer,
        fields: &[i32],
        len: usize,
    ) -> Result<Vec<Arc<Columns>>> {
        let docs = buffer.versions.len();
        aligned(self.columns.reach(fields).max(len))
            .into_iter()
            .take_while(|(start, _)| *start < len)
            .map(|run| {
                let make = || Columns::build(buffer, fields, run);
                self.columns.get(fields, run, docs, make)
            })
            .collect()
    }
}
