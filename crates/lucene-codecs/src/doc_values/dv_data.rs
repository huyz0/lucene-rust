//! The `.dvd` output of the doc-values writer.

use std::ops::{Deref, DerefMut};

use lucene_store::codec_util;
use lucene_store::index_output::FsIndexOutput;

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
