//! Records the calls a node makes into this library, for replay without a JVM.
//!
//! With `ACCELERATED_CAPTURE=<file>` in the node's environment, the entry
//! points that write an index (writer open, field registration, ingest,
//! apply, commit, force merge) and the ones that search it (query, sort,
//! aggregations, collapse, hybrid, k-NN, count, rescore) append one record per
//! call to `<file>`: the function's name, the calling thread, the status it
//! returned, its inputs (scalars and the bytes behind each pointer) and the
//! handles or ids it wrote. `benchmarks/osb-replay` replays such a file
//! against a fresh index and counts each search's instructions. Without the
//! variable, each entry point pays one load of an initialised `OnceLock`.
//!
//! Record layout (little endian): `u32` length of the rest, `u8` name length,
//! name, `u64` thread id, `i32` status, `u8` argument count, the arguments
//! (`u8` tag: 0 `u64`, 1 `i64`, 2 `f64` as 8 bytes; 3 bytes as `u32` length
//! and the bytes), `u8` output count, the outputs as `i64`.

use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

/// One input of a recorded call.
pub(crate) enum Arg<'a> {
    U(u64),
    I(i64),
    F(f64),
    B(&'a [u8]),
}

fn sink() -> Option<&'static Mutex<File>> {
    static SINK: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    SINK.get_or_init(|| {
        let path = std::env::var_os("ACCELERATED_CAPTURE")?;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(Mutex::new)
    })
    .as_ref()
}

/// Whether calls are being recorded.
#[inline]
pub(crate) fn on() -> bool {
    sink().is_some()
}

/// The bytes behind `ptr` (empty for null or a zero length).
///
/// # Safety
/// `ptr` must be null or valid for reads of `len` bytes for the call.
pub(crate) unsafe fn bytes<'a, T>(ptr: *const T, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: caller contract; `T` is a plain value type, read as bytes.
    unsafe {
        std::slice::from_raw_parts(
            ptr.cast::<u8>(),
            len.saturating_mul(std::mem::size_of::<T>()),
        )
    }
}

/// The value behind an output pointer, or 0 for null.
///
/// # Safety
/// `ptr` must be null or valid for one read.
pub(crate) unsafe fn read_out<T: Copy + Into<i64>>(ptr: *const T) -> i64 {
    if ptr.is_null() {
        0
    } else {
        // SAFETY: caller contract.
        unsafe { *ptr }.into()
    }
}

/// The calling thread's id in records: numbered in order of first record.
fn thread_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    thread_local!(static ID: u64 = NEXT.fetch_add(1, Ordering::Relaxed));
    ID.with(|id| *id)
}

/// Appends one record; a write that fails is dropped (recording never fails a call).
pub(crate) fn record(name: &str, status: i32, args: &[Arg<'_>], outs: &[i64]) {
    let Some(sink) = sink() else { return };
    let rec = encode(name, thread_id(), status, args, outs);
    let mut f = sink
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = f.write_all(&rec);
}

/// One record, as the module documentation lays it out. Names, argument
/// lists and output lists are the entry points' own, all far below 256;
/// a byte argument over 4 GiB is cut at that.
fn encode(name: &str, tid: u64, status: i32, args: &[Arg<'_>], outs: &[i64]) -> Vec<u8> {
    let small = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
    let mut rec = Vec::new();
    rec.extend_from_slice(&[0; 4]);
    let name = name
        .as_bytes()
        .get(..usize::from(small(name.len())))
        .unwrap_or_default();
    rec.push(small(name.len()));
    rec.extend_from_slice(name);
    rec.extend_from_slice(&tid.to_le_bytes());
    rec.extend_from_slice(&status.to_le_bytes());
    let args = args
        .get(..usize::from(small(args.len())))
        .unwrap_or_default();
    rec.push(small(args.len()));
    for a in args {
        match a {
            Arg::U(v) => {
                rec.push(0);
                rec.extend_from_slice(&v.to_le_bytes());
            }
            Arg::I(v) => {
                rec.push(1);
                rec.extend_from_slice(&v.to_le_bytes());
            }
            Arg::F(v) => {
                rec.push(2);
                rec.extend_from_slice(&v.to_le_bytes());
            }
            Arg::B(b) => {
                let len = u32::try_from(b.len()).unwrap_or(u32::MAX);
                rec.push(3);
                rec.extend_from_slice(&len.to_le_bytes());
                rec.extend_from_slice(b.get(..len as usize).unwrap_or(b));
            }
        }
    }
    let outs = outs
        .get(..usize::from(small(outs.len())))
        .unwrap_or_default();
    rec.push(small(outs.len()));
    for o in outs {
        rec.extend_from_slice(&o.to_le_bytes());
    }
    let len = u32::try_from(rec.len().saturating_sub(4)).unwrap_or(u32::MAX);
    if let Some(head) = rec.get_mut(..4) {
        head.copy_from_slice(&len.to_le_bytes());
    }
    rec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_holds_its_length_name_thread_status_arguments_and_outputs() {
        let rec = encode(
            "f",
            7,
            -2,
            &[Arg::U(1), Arg::I(-1), Arg::F(0.5), Arg::B(b"ab")],
            &[9],
        );
        let mut want = vec![];
        want.extend_from_slice(&[1, b'f']);
        want.extend_from_slice(&7u64.to_le_bytes());
        want.extend_from_slice(&(-2i32).to_le_bytes());
        want.push(4);
        want.push(0);
        want.extend_from_slice(&1u64.to_le_bytes());
        want.push(1);
        want.extend_from_slice(&(-1i64).to_le_bytes());
        want.push(2);
        want.extend_from_slice(&0.5f64.to_le_bytes());
        want.push(3);
        want.extend_from_slice(&2u32.to_le_bytes());
        want.extend_from_slice(b"ab");
        want.push(1);
        want.extend_from_slice(&9i64.to_le_bytes());
        assert_eq!(&rec[..4], &(want.len() as u32).to_le_bytes());
        assert_eq!(&rec[4..], &want[..]);
    }

    #[test]
    fn pointers_read_as_bytes_or_values_and_null_reads_as_nothing() {
        let v = [1i32, 2];
        // SAFETY: `v` is valid for two reads.
        assert_eq!(unsafe { bytes(v.as_ptr(), 2) }.len(), 8);
        // SAFETY: null is allowed.
        assert!(unsafe { bytes(std::ptr::null::<i32>(), 2) }.is_empty());
        // SAFETY: as above.
        assert_eq!(unsafe { read_out(&v[1] as *const i32) }, 2);
        // SAFETY: null is allowed.
        assert_eq!(unsafe { read_out(std::ptr::null::<i32>()) }, 0);
    }

    #[test]
    fn threads_get_distinct_ids_and_nothing_is_recorded_without_the_variable() {
        let here = thread_id();
        assert_eq!(here, thread_id());
        assert_ne!(here, std::thread::spawn(thread_id).join().unwrap());
        if std::env::var_os("ACCELERATED_CAPTURE").is_none() {
            assert!(!on());
            record("f", 0, &[], &[]);
        }
    }
}
