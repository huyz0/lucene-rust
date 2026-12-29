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
    unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len * std::mem::size_of::<T>()) }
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

/// Appends one record; a write that fails is dropped (recording never fails a call).
pub(crate) fn record(name: &str, status: i32, args: &[Arg<'_>], outs: &[i64]) {
    let Some(sink) = sink() else { return };
    let mut rec = Vec::with_capacity(
        64 + args
            .iter()
            .map(|a| match a {
                Arg::B(b) => b.len() + 5,
                _ => 9,
            })
            .sum::<usize>(),
    );
    rec.extend_from_slice(&[0; 4]);
    rec.push(name.len() as u8);
    rec.extend_from_slice(name.as_bytes());
    // SAFETY: gettid has no preconditions.
    let tid = unsafe { libc::gettid() } as u64;
    rec.extend_from_slice(&tid.to_le_bytes());
    rec.extend_from_slice(&status.to_le_bytes());
    rec.push(args.len() as u8);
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
                rec.push(3);
                rec.extend_from_slice(&(b.len() as u32).to_le_bytes());
                rec.extend_from_slice(b);
            }
        }
    }
    rec.push(outs.len() as u8);
    for o in outs {
        rec.extend_from_slice(&o.to_le_bytes());
    }
    let len = (rec.len() - 4) as u32;
    rec[..4].copy_from_slice(&len.to_le_bytes());
    let mut f = sink
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = f.write_all(&rec);
}
