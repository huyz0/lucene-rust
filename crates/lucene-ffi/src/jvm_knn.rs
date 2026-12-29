//! The whole-reader KNN entry points over [`lucene_engine::knn`], which holds
//! the request blob layout and the search.

use lucene_engine::knn::{decode, recall_stats_json, search};

use crate::error::{guard, set_last_error, FfiStatus};
use crate::jvm_reader::lookup;
use crate::raw::bytes_from_raw;

/// Train one shared Faiss model. Four newline-terminated fields (factory,
/// parameters, space and dimension) precede packed little-endian float rows.
///
/// # Safety
/// The input spans len readable bytes. Both output slots must be writable.
/// Release the returned allocation with ffi_jvm_free_bytes.
#[no_mangle]
pub unsafe extern "C" fn ffi_knn_train(
    request: *const u8,
    len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    guard(|| {
        if out_ptr.is_null() || out_len.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        // SAFETY: the caller keeps the request alive for the call.
        let input = unsafe { bytes_from_raw(request, len)? };
        let mut pieces = input.splitn(5, |&b| b == b'\n');
        let mut field = || {
            pieces
                .next()
                .and_then(|s| std::str::from_utf8(s).ok())
                .ok_or(FfiStatus::InvalidArgument)
        };
        let factory = field()?;
        let params = field()?;
        let space = field()?;
        let dim = field()?.parse().map_err(|_| FfiStatus::InvalidArgument)?;
        let data = pieces
            .next()
            .filter(|v| v.len().is_multiple_of(4))
            .ok_or(FfiStatus::InvalidArgument)?;
        let rows = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
            .collect();
        let model = lucene_index::faiss_vectors::train_template(factory, params, space, dim, rows)
            .map_err(|e| {
                set_last_error(e.to_string());
                FfiStatus::InvalidArgument
            })?;
        // SAFETY: output slots checked above and valid by contract.
        unsafe { crate::ffm_bridge::give(model, out_ptr, out_len) };
        Ok(())
    })
}

#[test]
fn training_returns_an_owned_template() {
    let mut bytes = b"IVF1,Flat\n\nl2\n2\n".to_vec();
    bytes.extend_from_slice(&[0; 8]);
    let mut ptr = std::ptr::null_mut();
    let mut len = 0;
    // SAFETY: the slices and both slots outlive the calls. Only the successful call transfers a buffer.
    unsafe {
        assert_ne!(ffi_knn_train(bytes.as_ptr(), 0, &mut ptr, &mut len), 0);
        assert_ne!(
            ffi_knn_train(bytes.as_ptr(), bytes.len(), std::ptr::null_mut(), &mut len),
            0
        );
        assert_eq!(
            ffi_knn_train(bytes.as_ptr(), bytes.len(), &mut ptr, &mut len),
            0
        );
        assert!(bytes_from_raw(ptr, len).unwrap().starts_with(b"IwFl"));
        crate::ffm_bridge::ffi_jvm_free_bytes(ptr, len);
        bytes[0] = b'X';
        assert_ne!(
            ffi_knn_train(bytes.as_ptr(), bytes.len(), &mut ptr, &mut len),
            0
        );
    }
}

/// Every tuner's statistics ([`recall_stats_json`]), UTF-8 JSON handed
/// back as an owned buffer (`ffi_jvm_free_bytes`).
///
/// # Safety
/// `out_ptr` and `out_len` valid for one write each.
#[no_mangle]
pub unsafe extern "C" fn ffi_knn_recall_stats(out_ptr: *mut *mut u8, out_len: *mut usize) -> i32 {
    guard(|| {
        if out_ptr.is_null() || out_len.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        let json = recall_stats_json().into_bytes();
        // SAFETY: caller contract.
        unsafe { crate::ffm_bridge::give(json, out_ptr, out_len) };
        Ok(())
    })
}

/// The reader's top `k` for the request in `request` (see [`lucene_engine::knn`]):
/// global doc ids into `out_docs`, scores into `out_scores`, best first,
/// `*out_count` of them.
///
/// # Safety
/// `request` valid for `request_len` bytes; `out_docs`/`out_scores` for
/// `buf_len` elements each, with `buf_len >= k`; `out_count` for one write.
/// An expanded nested search may need more than `k` (see the
/// [`lucene_engine::knn`]).
#[no_mangle]
pub unsafe extern "C" fn ffi_jvm_reader_knn(
    handle: u64,
    request: *const u8,
    request_len: usize,
    out_docs: *mut i32,
    out_scores: *mut f32,
    buf_len: usize,
    out_count: *mut usize,
) -> i32 {
    let rc = guard(|| {
        if out_docs.is_null() || out_scores.is_null() || out_count.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        // SAFETY: caller contract.
        let blob = unsafe { bytes_from_raw(request, request_len)? };
        let request = decode(blob)?;
        if buf_len < request.k {
            return Err(FfiStatus::BufferTooSmall);
        }
        let h = lookup(
            handle,
            "ffi_jvm_reader_knn: unknown or already-closed handle",
        )?;
        let hits = search(&h, &request, &[])?;
        // SAFETY: caller contract.
        unsafe { write_hits(&hits, out_docs, out_scores, buf_len, out_count) }
    });
    if crate::capture::on() {
        use crate::capture::{bytes, read_out, record, Arg::*};
        // SAFETY: the pointers are this call's own arguments and outputs, valid as
        // its contract requires; the outputs are read only after it wrote them.
        unsafe {
            record(
                "ffi_jvm_reader_knn",
                rc,
                &[U(handle), B(bytes(request, request_len)), U(buf_len as u64)],
                &[read_out(out_count as *const i64)],
            )
        };
    }
    rc
}

/// Writes `hits` out as [`ffi_jvm_reader_knn`] does, or the count they
/// need when they do not fit `buf_len`.
///
/// # Safety
/// As [`ffi_jvm_reader_knn`]'s outputs.
pub(crate) unsafe fn write_hits(
    hits: &[lucene_search::ScoreDoc],
    out_docs: *mut i32,
    out_scores: *mut f32,
    buf_len: usize,
    out_count: *mut usize,
) -> Result<(), FfiStatus> {
    if hits.len() > buf_len {
        // SAFETY: caller contract.
        unsafe { *out_count = hits.len() };
        set_last_error(format!(
            "KNN request: {} hits do not fit {buf_len}",
            hits.len()
        ));
        return Err(FfiStatus::BufferTooSmall);
    }
    // SAFETY: caller contract; `hits.len() <= buf_len`.
    unsafe {
        for (i, hit) in hits.iter().enumerate() {
            *out_docs.add(i) = hit.doc_id;
            *out_scores.add(i) = hit.score;
        }
        *out_count = hits.len();
    }
    Ok(())
}

#[test]
fn insufficient_space_reports_required_count_without_partial_hits() {
    let hits = [lucene_search::ScoreDoc {
        doc_id: 2,
        score: 0.5,
    }; 2];
    let (mut doc, mut score, mut count) = (-1, -1.0, 0);
    // SAFETY: each output points to one writable value, matching the capacity.
    let result = unsafe { write_hits(&hits, &mut doc, &mut score, 1, &mut count) };
    assert_eq!(result, Err(FfiStatus::BufferTooSmall));
    assert_eq!((doc, score, count), (-1, -1.0, hits.len()));
}
