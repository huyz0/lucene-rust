//! The disk HNSW and Faiss instances' files of a segment and their readers, moved out of `directory_reader` unchanged.

use super::*;

/// A disk HNSW instance's `.dhm`, `.dhc` and `.dhn`, and the reader over
/// them, opened on first search and shared by every search after it.
#[derive(Debug)]
pub(super) struct DiskHnswFiles {
    pub(super) meta: Arc<Input>,
    pub(super) codes: Arc<Input>,
    pub(super) nodes: Arc<Input>,
    pub(super) reader: OnceLock<Arc<lucene_disk_hnsw::DiskHnswReader>>,
}

/// A Faiss instance's `.faissm` and `.faissd`, and the reader over them,
/// opened on first search and shared by every search after it.
#[derive(Debug)]
pub(super) struct FaissFiles {
    pub(super) meta: Arc<Input>,
    pub(super) data: Arc<Input>,
    pub(super) reader: OnceLock<Arc<lucene_index::faiss_vectors::FaissReader>>,
}

impl SegmentReader {
    /// The disk HNSW layout of the instance field `field_number` was
    /// written with (`DiskHnswVectorsFormat`), opened once per segment;
    /// `None` when that instance has none or holds no layout for the field
    /// (a byte field, or a segment too small for a graph).
    ///
    /// # Errors
    /// Disk HNSW files that do not decode.
    pub fn disk_hnsw_for(
        &self,
        field_number: i32,
    ) -> crate::Result<Option<Arc<lucene_disk_hnsw::DiskHnswReader>>> {
        if self.hides_index(field_number) {
            return Ok(None);
        }
        let named = self.vectors_instance_of(field_number);
        for f in self
            .vectors
            .iter()
            .filter(|f| named.as_deref().is_none_or(|n| n == f.suffix))
        {
            let Some(disk) = &f.disk_hnsw else {
                continue;
            };
            let reader = match disk.reader.get() {
                Some(reader) => reader.clone(),
                // A failed open is not kept: the next search tries again.
                None => {
                    let opened = Arc::new(lucene_index::disk_hnsw_vectors::open(
                        &disk.meta,
                        disk.codes.clone(),
                        disk.nodes.clone(),
                        &self.segment_id,
                        &f.suffix,
                    )?);
                    disk.reader.get_or_init(|| opened).clone()
                }
            };
            if reader.field(field_number).is_some() {
                return Ok(Some(reader));
            }
        }
        Ok(None)
    }

    /// The Faiss indexes of the instance field `field_number` was written
    /// with (`FaissEngineVectorsFormat`), opened once per segment; `None`
    /// when that instance has none or holds no index for the field (a byte
    /// field, or a segment too small for an index).
    ///
    /// # Errors
    /// Faiss files that do not decode.
    pub fn faiss_for(
        &self,
        field_number: i32,
    ) -> crate::Result<Option<Arc<lucene_index::faiss_vectors::FaissReader>>> {
        if self.hides_index(field_number) {
            return Ok(None);
        }
        let named = self.vectors_instance_of(field_number);
        for f in self
            .vectors
            .iter()
            .filter(|f| named.as_deref().is_none_or(|n| n == f.suffix))
        {
            let Some(faiss) = &f.faiss else {
                continue;
            };
            let reader = match faiss.reader.get() {
                Some(reader) => reader.clone(),
                // A failed open is not kept: the next search tries again.
                None => {
                    let infos = &self.field_infos.fields;
                    let opened = Arc::new(lucene_index::faiss_vectors::FaissReader::open(
                        &faiss.meta,
                        &faiss.data,
                        &self.segment_id,
                        &f.suffix,
                        &|number| {
                            infos
                                .iter()
                                .find(|i| i.number == number)
                                .map(|i| i.vector_similarity_function)
                        },
                    )?);
                    faiss.reader.get_or_init(|| opened).clone()
                }
            };
            if reader.field(field_number).is_some() {
                return Ok(Some(reader));
            }
        }
        Ok(None)
    }
}
