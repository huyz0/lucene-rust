//! The BINARY entry body of the `Substring90` doc-values format.

use lucene_store::DataOutput;

use super::{write_docs_with_field, DvData, WriteError, WriteResult};

/// A BINARY entry body in the `Substring90` layout: Lucene90's prefix
/// (data region, docs with a value, value count) with
/// [`crate::substring::MIN_LENGTH_MARKER`] as `minLength`, then the
/// substring metadata.
// ARITH: lengths and offsets of in-memory, append-only buffers.
#[allow(clippy::arithmetic_side_effects)]
pub(super) fn write_substring_entry_body<'v>(
    meta: &mut Vec<u8>,
    data: &mut DvData,
    doc_ids: &[i32],
    value: impl Fn(usize) -> &'v [u8],
    max_doc: i32,
    block_shift: u8,
) -> WriteResult<()> {
    let max_length = (0..doc_ids.len())
        .map(|i| value(i).len())
        .max()
        .unwrap_or(0) as i32;
    // Held until the field is built; a refusal writes nothing.
    let _permit = match crate::substring::write_reserve() {
        Some(reserve) => {
            let bytes = crate::substring::write_footprint(
                (0..doc_ids.len()).map(|i| value(i).len() as u64).sum(),
            );
            Some(
                reserve
                    .acquire(bytes)
                    .ok_or(WriteError::OutOfMemory(bytes))?,
            )
        }
        None => None,
    };
    let data_offset = data.len() as i64;
    let spilled = data.spilled() as i64;
    let substring_meta =
        crate::substring::write_data(&mut data.buf, spilled, doc_ids, value, max_doc, block_shift);
    meta.write_i64(data_offset);
    meta.write_i64(data.len() as i64 - data_offset);
    write_docs_with_field(meta, data, doc_ids, max_doc);
    meta.write_i32(doc_ids.len() as i32);
    meta.write_i32(crate::substring::MIN_LENGTH_MARKER);
    meta.write_i32(max_length);
    meta.extend_from_slice(&substring_meta);
    Ok(())
}
