//! Bounded whole-chunk reads for the per-thread stored document cache.

use super::{DecompressedChunk, Result, StoredFieldsReader};

impl StoredFieldsReader<'_> {
    /// [`Self::read_chunk`] for a chunk that is not sliced (no document of at least twice the chunk
    /// size) and holds at most `max_bytes` plain bytes; `None` for any other, which a caller reads
    /// document by document.
    ///
    /// # Errors
    /// Those of [`Self::read_chunk`].
    pub fn read_small_chunk(
        &self,
        doc_id: i32,
        max_bytes: usize,
    ) -> Result<Option<DecompressedChunk>> {
        self.read_small_chunk_reusing(doc_id, max_bytes, None)
    }

    /// Like [`Self::read_small_chunk`], recycling only the previous chunk's
    /// byte storage. Decode and validate the new header and payload afresh.
    ///
    /// # Errors
    /// Those of [`Self::read_chunk`].
    pub fn read_small_chunk_reusing(
        &self,
        doc_id: i32,
        max_bytes: usize,
        previous: Option<DecompressedChunk>,
    ) -> Result<Option<DecompressedChunk>> {
        let mut bytes = previous.map(|chunk| chunk.bytes).unwrap_or_default();
        let (header, mut input) = self.read_chunk_header(doc_id)?;
        let total = header.total_length() as usize;
        if header.sliced || total > max_bytes {
            return Ok(None);
        }
        bytes.clear();
        if total != 0 {
            // Adjacent chunks often differ by only a few bytes.
            if bytes.capacity() != 0 && bytes.capacity() < total {
                let rounded = total.checked_next_multiple_of(4096).unwrap_or(total);
                bytes.reserve_exact(rounded.min(max_bytes));
            }
            bytes = self.decompress_into(&header, &mut input, 0, total, bytes)?;
        }
        Ok(Some(DecompressedChunk { header, bytes }))
    }
}
