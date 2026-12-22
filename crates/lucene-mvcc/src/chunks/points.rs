//! The points of a run of a buffer's documents, as the tree Lucene's points
//! queries walk.

use lucene_codecs::points::{self, PackedPointsField, PointsField, PointsReader};

use super::shared::Held;
use crate::{Error, Result};

/// The runs' files are read where they were written: nothing checks it.
const ID: [u8; 16] = [0; 16];

/// Some fields' points of one run, its documents numbered from 0.
#[derive(Debug)]
pub(crate) struct Points {
    index: Vec<u8>,
    data: Vec<u8>,
    /// Without the fields no document of the run has.
    fields: Vec<(i32, PointsField)>,
}

impl Points {
    /// The points `fields` of a run of `len` documents.
    pub(crate) fn build(mut fields: Vec<PackedPointsField>, len: usize) -> Result<Self> {
        fields.retain(|f| !f.docs.is_empty());
        let max_doc = i32::try_from(len).map_err(|_| Error::Full)?;
        let leaf = points::DEFAULT_MAX_POINTS_IN_LEAF_NODE;
        let corrupt = |e: points::Error| Error::Corrupt(e.to_string());
        let (meta, index, data) =
            points::write_packed(fields, leaf, max_doc, &ID, "").map_err(corrupt)?;
        let fields = points::open_meta(&meta, &index, &data, &ID, "").map_err(corrupt)?;
        Ok(Points {
            index,
            data,
            fields,
        })
    }

    pub(crate) fn reader(&self) -> PointsReader<'_> {
        PointsReader::with_meta(&self.index, &self.data, &self.fields)
    }
}

impl Held for Points {
    fn bytes(&self) -> usize {
        self.index.capacity().saturating_add(self.data.capacity())
    }
}
