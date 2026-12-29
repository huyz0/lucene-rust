//! Backing inputs of a sparse doc-values index, and the documents it lists.

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{BinaryEntry, NumericEntry, Result};
use crate::indexed_disi;

/// The bytes of a segment's `.dvp` file, shared by every entry whose sparse
/// `IndexedDISI` lives there.
#[derive(Clone)]
pub struct DisiBytes(DisiBacking);

#[derive(Clone)]
enum DisiBacking {
    Bytes(std::sync::Arc<dyn AsRef<[u8]> + Send + Sync>),
    Input(std::sync::Arc<lucene_store::Input>),
}

impl DisiBytes {
    pub fn new(bytes: std::sync::Arc<dyn AsRef<[u8]> + Send + Sync>) -> Self {
        Self(DisiBacking::Bytes(bytes))
    }

    /// Keeps the source needed to stage a segment reader's sparse index.
    pub fn from_input(input: std::sync::Arc<lucene_store::Input>) -> Self {
        Self(DisiBacking::Input(input))
    }

    fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            DisiBacking::Bytes(bytes) => (**bytes).as_ref(),
            DisiBacking::Input(input) => input,
        }
    }
}

impl std::fmt::Debug for DisiBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DisiBytes({} bytes)", self.as_bytes().len())
    }
}

/// Where an entry's docs-with-field region (`IndexedDISI`) is: in `.dvd`
/// beside the values (format versions before 3), or in `.dvp` (from version
/// 3, Lucene 10.6). A version-3 entry whose `.dvp` was never attached reads
/// as an empty region, so a sparse lookup fails instead of misreading `.dvd`.
#[derive(Debug, Clone, Default)]
pub struct DisiLoc {
    pub(super) separate: bool,
    pub(super) bytes: Option<DisiBytes>,
}

impl DisiLoc {
    /// The entry's DISI lives in `.dvp`, held by `bytes`.
    pub fn in_separate_file(bytes: DisiBytes) -> Self {
        Self {
            separate: true,
            bytes: Some(bytes),
        }
    }

    /// Whether the region is in `.dvp` rather than `.dvd`.
    pub fn is_separate(&self) -> bool {
        self.separate
    }

    /// The separate sparse index's stageable input if opened by a segment
    /// reader. Embedded sparse indexes use the value input instead.
    pub fn separate_input(&self) -> Option<&std::sync::Arc<lucene_store::Input>> {
        match &self.bytes.as_ref()?.0 {
            DisiBacking::Input(input) => Some(input),
            DisiBacking::Bytes(_) => None,
        }
    }

    /// The bytes the entry's `docs_with_field_offset` indexes: `.dvp` for a
    /// version-3 entry, otherwise `data` (the `.dvd`).
    pub fn backing<'a>(&'a self, data: &'a [u8]) -> &'a [u8] {
        if !self.separate {
            return data;
        }
        self.bytes.as_ref().map_or(&[], DisiBytes::as_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn only_an_attached_input_can_stage_the_sparse_index() {
        let value_bytes = b"values";
        let embedded = DisiLoc::default();
        assert_eq!(embedded.backing(value_bytes), value_bytes);
        assert!(embedded.separate_input().is_none());
        let detached = DisiLoc {
            separate: true,
            bytes: None,
        };
        assert!(detached.backing(value_bytes).is_empty());
        assert!(detached.separate_input().is_none());
        let raw = DisiBytes::new(Arc::new(b"sparse".to_vec()));
        assert_eq!(format!("{raw:?}"), "DisiBytes(6 bytes)");
        let region = DisiLoc::in_separate_file(raw);
        assert_eq!(region.backing(value_bytes), b"sparse");
        assert!(region.separate_input().is_none());
        let input = Arc::new(lucene_store::Input::Owned(b"index".to_vec()));
        let staged = DisiLoc::in_separate_file(DisiBytes::from_input(input.clone()));
        assert!(Arc::ptr_eq(staged.separate_input().unwrap(), &input));
        assert_eq!(staged.backing(value_bytes), b"index");
    }
}

macro_rules! docs_with_field {
    ($entry:ty) => {
        impl $entry {
            /// The documents with a value, of the segment's `max_doc`: what
            /// `DocValuesIterator.intoBitSet` fills, at the cost of the
            /// region that lists them rather than of a lookup per document.
            pub fn docs_with_field(&self, data: &[u8], max_doc: usize) -> Result<FixedBitSet> {
                let mut docs = FixedBitSet::new(max_doc);
                if self.is_dense() {
                    docs.set_range(0, max_doc);
                } else if !self.is_empty_field() {
                    let region = self.docs_region(data)?;
                    docs = indexed_disi::doc_bits(region, self.dense_rank_power, max_doc)?;
                }
                Ok(docs)
            }
        }
    };
}

docs_with_field!(NumericEntry);
docs_with_field!(BinaryEntry);
