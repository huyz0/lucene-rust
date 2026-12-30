//! A hit's stored fields for the plugin's fetch phase and get API: the entry
//! points over [`lucene_engine::fetch`], which holds the blob layouts and the
//! decoding.

use crate::error::{set_last_error, FfiStatus};
use crate::jvm_reader;

// A page of hits does this lookup for every document. Build the diagnostic
// at compile time so even the successful path needs no formatted String.
macro_rules! handle {
    ($id:expr, $name:literal) => {
        jvm_reader::lookup($id, concat!($name, ": unknown or already-closed handle"))
    };
}

/// Segment `segment`'s document `doc` (segment-local) of `handle`'s reader,
/// encoded ([`lucene_engine::fetch::document_blob`]).
pub(crate) fn document_blob(h: u64, segment: i32, doc: i32) -> Result<Vec<u8>, FfiStatus> {
    document_blob_with(h, segment, doc, 0)
}

/// [`document_blob`] with the fetch `flags` of [`lucene_engine::fetch::SKIP_SOURCE`].
pub(crate) fn document_blob_with(
    h: u64,
    segment: i32,
    doc: i32,
    flags: u32,
) -> Result<Vec<u8>, FfiStatus> {
    lucene_engine::fetch::document_blob_with(
        &*handle!(h, "ffi_jvm_reader_document")?,
        segment,
        doc,
        flags,
    )
}

/// [`lucene_engine::fetch::doc_values_blob`] over `handle`'s reader.
pub(crate) fn doc_values_blob(
    h: u64,
    segment: i32,
    doc: i32,
    fields: &[i32],
) -> Result<Vec<u8>, FfiStatus> {
    lucene_engine::fetch::doc_values_blob(
        &*handle!(h, "ffi_jvm_reader_doc_values")?,
        segment,
        doc,
        fields,
    )
}

/// [`lucene_engine::fetch::source_blob`] over `handle`'s reader.
pub(crate) fn source_blob(
    h: u64,
    segment: i32,
    doc: i32,
    vectors: bool,
) -> Result<Vec<u8>, FfiStatus> {
    lucene_engine::fetch::source_blob(
        &*handle!(h, "ffi_jvm_reader_derived_source")?,
        segment,
        doc,
        vectors,
    )
}

/// [`lucene_engine::fetch::stored_value`] over `handle`'s reader.
pub(crate) fn stored_value(
    h: u64,
    segment: i32,
    doc: i32,
    ordinal: i32,
) -> Result<Vec<u8>, FfiStatus> {
    lucene_engine::fetch::stored_value(
        &*handle!(h, "ffi_jvm_reader_stored_value")?,
        segment,
        doc,
        ordinal,
    )
}

/// [`lucene_engine::fetch::prefetch_documents`] over `handle`'s reader.
pub(crate) fn prefetch_documents(h: u64, segment: i32, docs: &[i32]) -> Result<(), FfiStatus> {
    lucene_engine::fetch::prefetch_documents(
        &*handle!(h, "ffi_jvm_reader_prefetch_documents")?,
        segment,
        docs,
    )
}

/// [`document_blob`] into `out` (`cap` bytes, null when 0), its length into
/// `out_len` either way -- a too-small `out` is
/// [`FfiStatus::BufferTooSmall`], so a caller can size a second call.
///
/// # Safety
/// `out` must be valid for `cap` bytes (null when 0) and `out_len` writable.
#[no_mangle]
pub unsafe extern "C" fn ffi_jvm_reader_document(
    handle: u64,
    segment: i32,
    doc: i32,
    out: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> i32 {
    crate::error::guard(|| {
        if out_len.is_null() || (out.is_null() && cap > 0) {
            return Err(FfiStatus::NullPointer);
        }
        let encoded = document_blob(handle, segment, doc)?;
        // SAFETY: `out_len` is non-null and writable (caller contract).
        unsafe { *out_len = encoded.len() };
        if encoded.len() > cap {
            set_last_error(format!(
                "document: {} bytes, buffer holds {cap}",
                encoded.len()
            ));
            return Err(FfiStatus::BufferTooSmall);
        }
        // SAFETY: `out` is valid for `cap >= encoded.len()` bytes; `encoded`
        // is never empty (it holds the count).
        unsafe { std::ptr::copy_nonoverlapping(encoded.as_ptr(), out, encoded.len()) };
        Ok(())
    })
}

/// [`prefetch_documents`] of the `count` documents at `docs`.
///
/// # Safety
/// `docs` must be valid for `count` `i32` reads (null when 0).
#[no_mangle]
pub unsafe extern "C" fn ffi_jvm_reader_prefetch_documents(
    handle: u64,
    segment: i32,
    docs: *const i32,
    count: usize,
) -> i32 {
    let rc = crate::error::guard(|| {
        if docs.is_null() && count > 0 {
            return Err(FfiStatus::NullPointer);
        }
        let docs: &[i32] = if count == 0 {
            &[]
        } else {
            // SAFETY: caller contract, non-null checked above.
            unsafe { std::slice::from_raw_parts(docs, count) }
        };
        prefetch_documents(handle, segment, docs)
    });
    if crate::capture::on() {
        use crate::capture::{bytes, record, Arg::*};
        // SAFETY: the pointers are this call's own arguments and outputs, valid as
        // its contract requires; the outputs are read only after it wrote them.
        unsafe {
            record(
                "ffi_jvm_reader_prefetch_documents",
                rc,
                &[U(handle), I(i64::from(segment)), B(bytes(docs, count))],
                &[],
            )
        };
    }
    rc
}

const FETCH_BATCH_DOCS: usize = 32;
const FETCH_BATCH_BYTES: usize = 65536;

/// Write a bounded prefix of a leaf's fetch plan. The first little-endian u32
/// is the number of complete frames, each a little-endian u32 length followed
/// by the usual document blob. Ignore all output on error. Zero frames means
/// the first hit needs the single-document path.
///
/// `filter`, `filter_len` bytes (none when 0): the request's `_source` includes and excludes
/// ([`lucene_engine::source_filter::SourceFilter::decode`]); members they drop are left out of
/// each `_source`.
///
/// # Safety
/// The aligned input of count i32s and writable output of cap bytes must
/// be valid, disjoint and exclusively held during this call; `filter` must
/// hold `filter_len` readable bytes when `filter_len` is not 0.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ffi_jvm_reader_documents(
    handle: u64,
    segment: i32,
    docs: *const i32,
    count: usize,
    flags: u32,
    filter: *const u8,
    filter_len: usize,
    out: *mut u8,
    cap: usize,
) -> i32 {
    let rc = crate::error::guard(|| {
        if docs.is_null() || out.is_null() || (filter_len != 0 && filter.is_null()) {
            return Err(FfiStatus::NullPointer);
        }
        let filter = if filter_len == 0 {
            None
        } else {
            // SAFETY: caller supplies filter_len readable bytes, checked non-null above.
            let bytes = unsafe { std::slice::from_raw_parts(filter, filter_len) };
            Some(std::sync::Arc::new(
                lucene_engine::source_filter::SourceFilter::decode(bytes)
                    .ok_or(FfiStatus::InvalidArgument)?,
            ))
        };
        if !(1..=FETCH_BATCH_DOCS).contains(&count) || !(4..=FETCH_BATCH_BYTES).contains(&cap) {
            return Err(FfiStatus::InvalidArgument);
        }
        let reader = handle!(handle, "ffi_jvm_reader_documents")?;
        // SAFETY: caller supplies count readable i32s and cap disjoint writable
        // bytes. Initialise the output through raw writes only, never read it.
        let docs = unsafe { std::slice::from_raw_parts(docs, count) };
        use std::mem::MaybeUninit;
        // Keep counting after overflow. Only frames that fit become visible
        // to the caller, so no partially written field can escape.
        struct Sink<'a> {
            bytes: &'a mut [MaybeUninit<u8>],
            used: usize,
        }
        impl lucene_engine::fetch::Output for Sink<'_> {
            fn extend_from_slice(&mut self, src: &[u8]) {
                let end = self.used.saturating_add(src.len());
                if let Some(dst) = self.bytes.get_mut(self.used..end) {
                    dst.write_copy_of_slice(src);
                }
                self.used = end;
            }
            fn patch(&mut self, n: i32) {
                if let Some(dst) = self.bytes.get_mut(..4) {
                    dst.write_copy_of_slice(&n.to_le_bytes());
                }
            }
        }
        // SAFETY: existing caller contract guarantees cap exclusive bytes, with no
        // overlap with docs. The output can be uninitialised until each frame commits.
        let dst = unsafe { std::slice::from_raw_parts_mut(out.cast::<MaybeUninit<u8>>(), cap) };
        let mut at = 4usize;
        let mut frames = 0u32;
        for &doc in docs {
            lucene_util::memory::checkpoint().map_err(|e| lucene_engine::memory::exceeded(&e))?;
            if cap.saturating_sub(at) < 4 {
                break;
            }
            let (size, bytes) = dst[at..].split_at_mut(4);
            let sink = lucene_engine::fetch::encode_document_filtered(
                &reader,
                segment,
                doc,
                flags,
                filter.as_ref(),
                Sink { bytes, used: 0 },
            )?;
            if sink.used > sink.bytes.len() {
                break;
            }
            let len = u32::try_from(sink.used).map_err(|_| FfiStatus::InvalidArgument)?;
            size.write_copy_of_slice(&len.to_le_bytes());
            at = at.saturating_add(4).saturating_add(sink.used);
            frames = frames.saturating_add(1);
        }
        dst[..4].write_copy_of_slice(&frames.to_le_bytes());
        Ok(())
    });
    if crate::capture::on() {
        use crate::capture::{bytes, record, Arg::*};
        // SAFETY: the pointers are this call's own arguments and outputs, valid as
        // its contract requires; the outputs are read only after it wrote them.
        unsafe {
            record(
                "ffi_jvm_reader_documents",
                rc,
                &[
                    U(handle),
                    I(i64::from(segment)),
                    B(bytes(docs, count)),
                    U(u64::from(flags)),
                    B(bytes(filter, filter_len)),
                    U(cap as u64),
                ],
                &[],
            )
        };
    }
    rc
}

/// `source` (`source_len` bytes) with the members the `_source` filter (`filter`, `filter_len`
/// bytes, as [`ffi_jvm_reader_documents`] takes it) drops left out, written to `out` (`cap` bytes,
/// at least `source_len`) with its length in `*out_len`; `*out_len` is `u64::MAX` when the source is
/// to be kept as it is ([`lucene_engine::source_filter`]).
///
/// # Safety
/// `filter`, `source` and `out` must hold their lengths in bytes, `out` writable and disjoint from
/// the others, and `out_len` must be writable.
#[no_mangle]
pub unsafe extern "C" fn ffi_source_prefilter(
    filter: *const u8,
    filter_len: usize,
    source: *const u8,
    source_len: usize,
    out: *mut u8,
    cap: usize,
    out_len: *mut u64,
) -> i32 {
    crate::error::guard(|| {
        if filter.is_null() || source.is_null() || out.is_null() || out_len.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        if cap < source_len {
            return Err(FfiStatus::InvalidArgument);
        }
        // SAFETY: caller contract: each pointer spans its length; out is disjoint.
        let (filter, source) = unsafe {
            (
                std::slice::from_raw_parts(filter, filter_len),
                std::slice::from_raw_parts(source, source_len),
            )
        };
        let filter = lucene_engine::source_filter::SourceFilter::decode(filter)
            .ok_or(FfiStatus::InvalidArgument)?;
        let mut kept = crate::raw::try_with_capacity::<u8>(source_len)?;
        let len = if filter.filter(source, &mut kept) {
            // SAFETY: kept is no longer than source, so it fits in out's cap bytes.
            unsafe { std::ptr::copy_nonoverlapping(kept.as_ptr(), out, kept.len()) };
            kept.len() as u64
        } else {
            u64::MAX
        };
        // SAFETY: caller contract: out_len is writable.
        unsafe { out_len.write(len) };
        Ok(())
    })
}

#[cfg(test)]
mod tests;
