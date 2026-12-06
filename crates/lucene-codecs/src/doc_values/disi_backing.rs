//! Backing inputs of a sparse doc-values index.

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
