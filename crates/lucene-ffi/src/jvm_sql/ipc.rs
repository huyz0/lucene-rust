//! A host search worker pulls one Arrow IPC stream, from its schema to the
//! end marker. Each pull crosses the normal JVM guard, so a shard read error
//! detected at the end of a downcall cannot publish the affected batch.

use super::{config, engine_for, lock};
use crate::error::{guard, set_last_error, FfiStatus};
use crate::ffm_bridge::{clear_out, give};
use crate::raw::{bytes_from_raw, str_from_raw};
use lucene_engine::handle::{RegistryTag, SlotMap};
use lucene_sql::arrow::array::RecordBatchReader;
use lucene_sql::arrow::ipc::writer::StreamWriter;
use std::os::raw::c_char;
use std::sync::{Arc, Mutex, OnceLock};

const MAX_CHUNK: usize = 8 << 20;

#[derive(Default)]
struct Chunk(Vec<u8>);

impl std::io::Write for Chunk {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_CHUNK.saturating_sub(self.0.len()) {
            return Err(std::io::Error::other(
                "SQL IPC message exceeds the byte limit",
            ));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Cursor {
    host: u64,
    reader: Box<dyn RecordBatchReader + Send>,
    writer: StreamWriter<Chunk>,
    remaining: usize,
    finished: bool,
}

fn failed(error: impl std::fmt::Display) -> FfiStatus {
    set_last_error(error.to_string());
    FfiStatus::Search
}

impl Cursor {
    fn open(host: u64, table: &[u8], sql: &str) -> Result<Self, FfiStatus> {
        let name = lucene_sql::statement::table_name(sql).map_err(|e| {
            set_last_error(e.to_string());
            FfiStatus::InvalidArgument
        })?;
        let engine = engine_for(host, table)?;
        if name != engine.snapshot().spec().name() {
            set_last_error("SQL table differs from the authorized mapping");
            return Err(FfiStatus::InvalidArgument);
        }
        let reader = engine.stream_blocking(sql).map_err(|e| {
            if let Some(stopped) = e.stopped() {
                return lucene_engine::memory::exceeded(stopped);
            }
            failed(e)
        })?;
        let writer = StreamWriter::try_new(Chunk::default(), &reader.schema()).map_err(failed)?;
        Ok(Self {
            host,
            reader,
            writer,
            remaining: config().max_rows,
            finished: false,
        })
    }

    fn pull(&mut self) -> Result<Vec<u8>, FfiStatus> {
        // Re-register the shard with this call's read-failure guard.
        lucene_engine::registry::lookup_jvm_reader(self.host, "SQL reader closed")?;
        lucene_util::memory::checkpoint().map_err(|e| lucene_engine::memory::exceeded(&e))?;
        if lucene_util::memory::past_deadline() {
            return Err(FfiStatus::Cancelled);
        }
        // try_new wrote the schema. Hand it off before pulling any batches.
        if self.writer.get_mut().0.is_empty() && !self.finished {
            match self.reader.next().transpose().map_err(failed)? {
                Some(batch) => {
                    self.remaining = self
                        .remaining
                        .checked_sub(batch.num_rows())
                        .ok_or_else(|| failed("SQL row limit exceeded"))?;
                    self.writer.write(&batch).map_err(failed)?;
                }
                None => {
                    self.writer.finish().map_err(failed)?;
                    self.finished = true;
                }
            }
        }
        Ok(std::mem::take(&mut self.writer.get_mut().0))
    }
}

type Streams = SlotMap<Arc<Mutex<Option<Cursor>>>>;

fn streams() -> &'static Mutex<Streams> {
    static STREAMS: OnceLock<Mutex<Streams>> = OnceLock::new();
    STREAMS.get_or_init(|| Mutex::new(SlotMap::new(RegistryTag::SqlStream)))
}

/// Opens a stream on the authorized JVM reader. The host holds the searcher
/// and request memory scope on this worker until close.
///
/// # Safety
/// Both inputs must be readable for the specified lengths and out writable.
#[no_mangle]
pub unsafe extern "C" fn ffi_jvm_sql_stream(
    host: u64,
    table: *const u8,
    table_len: usize,
    sql: *const c_char,
    sql_len: usize,
    out: *mut u64,
) -> i32 {
    let pending = Mutex::new(None);
    let rc = guard(|| {
        if out.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        // SAFETY: caller guarantees writable output and readable inputs.
        unsafe { *out = 0 };
        // SAFETY: caller contract.
        let table = unsafe { bytes_from_raw(table, table_len)? };
        // SAFETY: caller contract.
        let sql = unsafe { str_from_raw(sql, sql_len)? };
        *lock(&pending) = Some(Cursor::open(host, table, sql)?);
        Ok(())
    });
    if rc != 0 {
        return rc;
    }
    guard(|| {
        let handle = lock(streams()).insert_checked(Arc::new(Mutex::new(lock(&pending).take())))?;
        // SAFETY: checked before opening.
        unsafe { *out = handle };
        Ok(())
    })
}

/// One owned IPC chunk, or an empty buffer after the end marker. Free each
/// chunk with ffi_jvm_free_bytes. Close on any error.
///
/// # Safety
/// Non-null output pointers must each be valid for one write.
#[no_mangle]
pub unsafe extern "C" fn ffi_jvm_sql_next(handle: u64, out: *mut *mut u8, len: *mut usize) -> i32 {
    let bytes = Mutex::new(Vec::new());
    let rc = guard(|| {
        // SAFETY: caller contract.
        unsafe { clear_out(out, len)? };
        let stream = lock(streams())
            .get(handle)
            .cloned()
            .ok_or(FfiStatus::InvalidHandle)?;
        let mut slot = lock(&stream);
        let mut cursor = slot.take().ok_or(FfiStatus::InvalidHandle)?;
        *lock(&bytes) = cursor.pull()?;
        *slot = Some(cursor);
        Ok(())
    });
    if rc != 0 {
        return rc;
    }
    guard(|| {
        // SAFETY: clear_out validated the output slots; transfer once.
        unsafe { give(std::mem::take(&mut *lock(&bytes)), out, len) };
        Ok(())
    })
}

/// Releases the execution plan and any unconsumed batches.
#[no_mangle]
pub extern "C" fn ffi_jvm_sql_close(handle: u64) -> i32 {
    guard(|| {
        let stream = lock(streams())
            .remove(handle)
            .ok_or(FfiStatus::InvalidHandle)?;
        drop(stream);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::{Chunk, MAX_CHUNK};
    use std::io::Write;

    #[test]
    fn full_fragment_refuses_more_bytes_without_partial_writes() {
        let mut chunk = Chunk(vec![0; MAX_CHUNK - 1]);
        assert!(chunk.write_all(&[1, 2]).is_err());
        chunk.write_all(&[3]).unwrap();
        assert_eq!(chunk.0.len(), MAX_CHUNK);
        assert_eq!(chunk.0.last(), Some(&3));
        assert!(chunk.write_all(&[4]).is_err());
        chunk.flush().unwrap();
    }
}
