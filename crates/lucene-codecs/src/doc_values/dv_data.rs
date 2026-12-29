//! The `.dvd` output of the doc-values writer, and how the writer finishes
//! its files.

use std::ops::{Deref, DerefMut};

use lucene_store::codec_util::{self, ID_LENGTH};
use lucene_store::index_output::FsIndexOutput;
use lucene_store::DataOutput;

use super::{
    DocValuesFiles, FieldsWriter, WriteError, WriteResult, DATA_META_CODEC, SKIP_INDEX_META_CODEC,
};
use crate::spill_output::SpillOutput;

/// The `.dvd` being written, and the `.dvp` beside it when the format keeps
/// sparse fields' `IndexedDISI` there
/// ([`VERSION_DISI_SEPARATE_FILE`](super::VERSION_DISI_SEPARATE_FILE)). It
/// derefs to the `.dvd`.
#[derive(Debug, Default)]
pub(super) struct DvData {
    dvd: SpillOutput,
    disi: Option<Vec<u8>>,
}

impl DvData {
    pub(super) fn new(dvd: Vec<u8>, disi: Option<Vec<u8>>) -> Self {
        Self {
            dvd: dvd.into(),
            disi,
        }
    }

    /// Appends one field's `IndexedDISI` and returns its `(offset, length)`
    /// in the file it lands in (`.dvp`, or `.dvd` before format 3).
    pub(super) fn write_disi(&mut self, bytes: &[u8]) -> (i64, i64) {
        let offset = match self.disi.as_mut() {
            Some(disi) => {
                let offset = disi.len();
                disi.extend_from_slice(bytes);
                offset
            }
            None => {
                let offset = self.len();
                self.extend_from_slice(bytes);
                offset
            }
        };
        (offset as i64, bytes.len() as i64)
    }

    /// Writes the footers: `.dvd` ([`SpillOutput`]'s `finish`), then `.dvp`.
    pub(super) fn finish(self) -> (Vec<u8>, Option<FsIndexOutput>, Option<Vec<u8>>) {
        let (dvd, out) = self.dvd.finish();
        let disi = self.disi.map(|mut disi| {
            codec_util::write_footer(&mut disi);
            disi
        });
        (dvd, out, disi)
    }
}

impl Deref for DvData {
    type Target = SpillOutput;
    fn deref(&self) -> &SpillOutput {
        &self.dvd
    }
}

impl DerefMut for DvData {
    fn deref_mut(&mut self) -> &mut SpillOutput {
        &mut self.dvd
    }
}

impl FieldsWriter<'_> {
    /// Writes the `.dvd` to `out`, field by field, instead of holding it:
    /// finish with [`Self::finish_streamed`].
    pub fn stream_data_to(&mut self, out: FsIndexOutput) {
        self.data.stream_to(out);
    }

    /// The finished `(dvm, dvd, dvs)`; `EmptyFieldList` when no field was written.
    ///
    /// For a format with a `.dvp` (`Lucene90DocValuesFormat::with_disi_file`)
    /// use [`Self::finish_files`]: this refuses rather than drop the file.
    pub fn finish(self) -> WriteResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        if self.format.disi_file {
            return Err(WriteError::DisiFileNotReturned);
        }
        let files = self.finish_files()?;
        Ok((files.dvm, files.dvd, files.dvs))
    }

    /// The finished files, `.dvp` included when the format writes one.
    pub fn finish_files(self) -> WriteResult<DocValuesFiles> {
        debug_assert!(!self.data.streams(), "a streamed writer finishes streamed");
        Ok(self.finish_streamed()?.0)
    }

    /// The finished files, and the output [`Self::stream_data_to`] was given,
    /// complete and to be closed: `dvd` is empty then.
    pub fn finish_streamed(self) -> WriteResult<(DocValuesFiles, Option<FsIndexOutput>)> {
        if self.written.is_empty() {
            return Err(WriteError::EmptyFieldList);
        }
        Ok(self.close_files())
    }

    pub(super) fn close_files(mut self) -> (DocValuesFiles, Option<FsIndexOutput>) {
        self.meta.write_i32(-1); // field list terminator
        codec_util::write_footer(&mut self.meta);
        codec_util::write_footer(&mut self.skip_index);
        let (dvd, dvd_out, dvp) = self.data.finish();
        let files = DocValuesFiles {
            dvm: self.meta,
            dvd,
            dvs: self.skip_index,
            dvp,
        };
        (files, dvd_out)
    }
}

pub(super) fn new_skip_index_output(
    segment_id: &[u8; ID_LENGTH],
    segment_suffix: &str,
    version: i32,
) -> Vec<u8> {
    let mut skip_index: Vec<u8> = Vec::new();
    codec_util::write_index_header(
        &mut skip_index,
        SKIP_INDEX_META_CODEC,
        version,
        segment_id,
        segment_suffix,
    );
    skip_index
}

pub(super) fn new_data_output_v(
    segment_id: &[u8; ID_LENGTH],
    segment_suffix: &str,
    version: i32,
) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    codec_util::write_index_header(
        &mut data,
        DATA_META_CODEC,
        version,
        segment_id,
        segment_suffix,
    );
    data
}
