//! Shards whose files only the JVM can read: a searchable snapshot's
//! `remote_snapshot` store, whose files live in a snapshot repository and
//! reach the node block by block through OpenSearch's file cache.
//!
//! The plugin binds such a shard under a key ([`ffi_store_bind_jvm_source`])
//! with its file names and lengths and a source handle. A reader opened at
//! that key gets a [`CachedBlobDirectory`] over a [`JvmBlobStore`]: pages
//! come in on first touch, as from any blob store, and each miss is one
//! upcall ([`RangeUpcall`]) that reads the range through the shard's own
//! Java `IndexInput`. The node's file cache stays the disk tier, with its
//! own budget and eviction; this side keeps the pages in memory, within the
//! pager's budget, and never writes them to disk.

use std::collections::HashMap;
use std::os::raw::c_char;
use std::sync::{Arc, OnceLock, RwLock};

use lucene_store::blob_directory::not_found;
use lucene_store::directory::{Directory, Input};
use lucene_store::page_cache::{PageCache, PageCacheConfig};
use lucene_store::paged_fs_directory::DEFAULT_LOCAL_PAGE_SIZE;
use lucene_store::{BlobStore, CachedBlobDirectory, Error, OutputSink};

use crate::error::{guard, set_last_error, FfiStatus};
use crate::raw::str_from_raw;

/// Reads `len` bytes of file `name` of source `source` from `offset` into
/// `out`: `(source, name, name_len, offset, out, len) -> bytes read`, fewer
/// than `len` only where the file ends, negative when the read failed.
///
/// It is called from any thread that misses a page: a pager handler thread,
/// or the faulting thread itself (inside a native call, from the pager's
/// `SIGBUS` handler). Java never reads pager-mapped memory (results come
/// back in owned buffers), so no thread in Java code waits on a fault.
pub type RangeUpcall = unsafe extern "C" fn(
    source: u64,
    name: *const u8,
    name_len: usize,
    offset: u64,
    out: *mut u8,
    len: usize,
) -> i64;

static RANGE_UPCALL: OnceLock<RangeUpcall> = OnceLock::new();

/// The largest read one upcall serves: the file cache's blocks are 8 MiB,
/// so a longer read would span them anyway.
const MAX_UPCALL: usize = 8 << 20;

/// A bound shard: its source handle and files.
#[derive(Clone)]
struct Source {
    handle: u64,
    files: Arc<HashMap<String, u64>>,
}

fn sources() -> &'static RwLock<HashMap<String, Source>> {
    static SOURCES: OnceLock<RwLock<HashMap<String, Source>>> = OnceLock::new();
    SOURCES.get_or_init(Default::default)
}

/// The memory tier every JVM-sourced shard shares. Pages are as small as a
/// local file's: a miss reads the node's file cache on local disk, not the
/// repository, except for the first read of a block.
fn page_cache() -> lucene_store::Result<Arc<PageCache>> {
    static CACHE: OnceLock<Arc<PageCache>> = OnceLock::new();
    if let Some(cache) = CACHE.get() {
        return Ok(cache.clone());
    }
    let cache = Arc::new(PageCache::new(PageCacheConfig {
        page_size: DEFAULT_LOCAL_PAGE_SIZE,
        download_window: Some(DEFAULT_LOCAL_PAGE_SIZE.saturating_mul(4)),
        max_request: 1 << 20,
        ..PageCacheConfig::default()
    })?);
    Ok(CACHE.get_or_init(|| cache).clone())
}

/// The directory a reader opens at `path`, when the path is bound to a JVM
/// source.
pub(crate) fn directory(path: &str) -> lucene_store::Result<Option<Box<dyn Directory>>> {
    let source = sources()
        .read()
        .unwrap_or_else(|p| p.into_inner())
        .get(path)
        .cloned();
    let Some(source) = source else {
        return Ok(None);
    };
    let store = JvmBlobStore {
        handle: source.handle,
        files: source.files,
    };
    Ok(Some(Box::new(CachedBlobDirectory::new(
        store,
        page_cache()?,
        path,
    ))))
}

/// Removes `path`'s binding, if any. Directories already open keep reading.
pub(crate) fn unbind(path: &str) {
    sources()
        .write()
        .unwrap_or_else(|p| p.into_inner())
        .remove(path);
}

/// A read-only [`BlobStore`] whose bytes come from the JVM.
struct JvmBlobStore {
    handle: u64,
    files: Arc<HashMap<String, u64>>,
}

fn read_only(what: &str) -> Error {
    Error::IllegalArgument(format!("{what}: a JVM-sourced shard is read-only"))
}

impl BlobStore for JvmBlobStore {
    fn list(&self) -> lucene_store::Result<Vec<String>> {
        Ok(self.files.keys().cloned().collect())
    }

    fn list_with_sizes(&self) -> lucene_store::Result<Option<Vec<(String, u64)>>> {
        Ok(Some(
            self.files.iter().map(|(n, l)| (n.clone(), *l)).collect(),
        ))
    }

    fn size(&self, name: &str) -> lucene_store::Result<u64> {
        self.files.get(name).copied().ok_or_else(|| not_found(name))
    }

    fn exists(&self, name: &str) -> lucene_store::Result<bool> {
        Ok(self.files.contains_key(name))
    }

    fn get(&self, name: &str) -> lucene_store::Result<Input> {
        let len = usize::try_from(self.size(name)?)
            .map_err(|_| Error::Corrupted(format!("{name}: too long to read whole")))?;
        let mut bytes = crate::raw::try_with_capacity::<u8>(len)
            .map_err(|_| Error::Corrupted(format!("{name}: cannot allocate {len} bytes")))?;
        bytes.resize(len, 0);
        let n = self.get_range_into(name, 0, &mut bytes)?;
        bytes.truncate(n);
        Ok(Input::Owned(bytes))
    }

    fn get_range(&self, name: &str, offset: u64, len: usize) -> lucene_store::Result<Vec<u8>> {
        let size = self.size(name)?;
        let len = len.min(usize::try_from(size.saturating_sub(offset)).unwrap_or(usize::MAX));
        let mut bytes = crate::raw::try_with_capacity::<u8>(len)
            .map_err(|_| Error::Corrupted(format!("{name}: cannot allocate {len} bytes")))?;
        bytes.resize(len, 0);
        let n = self.get_range_into(name, offset, &mut bytes)?;
        bytes.truncate(n);
        Ok(bytes)
    }

    fn get_range_into(
        &self,
        name: &str,
        offset: u64,
        out: &mut [u8],
    ) -> lucene_store::Result<usize> {
        let size = self.size(name)?;
        let upcall = RANGE_UPCALL
            .get()
            .ok_or_else(|| Error::IllegalArgument("no range upcall registered".into()))?;
        let want = out
            .len()
            .min(usize::try_from(size.saturating_sub(offset)).unwrap_or(usize::MAX));
        let mut done = 0usize;
        while done < want {
            let chunk = want.saturating_sub(done).min(MAX_UPCALL);
            let at = offset.saturating_add(done as u64);
            let dst = &mut out[done..done.saturating_add(chunk)];
            // SAFETY: the registered upcall's contract: it reads `name` for
            // its length and writes at most `chunk` bytes to `dst`, all live
            // for the call.
            let n = unsafe {
                upcall(
                    self.handle,
                    name.as_ptr(),
                    name.len(),
                    at,
                    dst.as_mut_ptr(),
                    chunk,
                )
            };
            let n = usize::try_from(n).map_err(|_| {
                Error::Io(std::io::Error::other(format!(
                    "{name}: the JVM failed to read {chunk} bytes at {at}"
                )))
            })?;
            if n > chunk {
                return Err(Error::Io(std::io::Error::other(format!(
                    "{name}: the JVM returned {n} bytes for a {chunk}-byte read at {at}"
                ))));
            }
            if n == 0 {
                break;
            }
            done = done.saturating_add(n);
        }
        Ok(done)
    }

    fn put(&self, name: &str, _bytes: Vec<u8>) -> lucene_store::Result<()> {
        Err(read_only(name))
    }

    fn writer(self: Arc<Self>, name: &str) -> lucene_store::Result<Box<dyn OutputSink>> {
        Err(read_only(name))
    }

    fn delete(&self, name: &str) -> lucene_store::Result<()> {
        Err(read_only(name))
    }
}

/// Registers the JVM's range upcall. Only the first registration counts
/// (the stub lives as long as the JVM); a second call is a no-op.
///
/// # Safety
/// `upcall` must have [`RangeUpcall`]'s contract and stay callable for the
/// life of the process, from any thread.
#[no_mangle]
pub unsafe extern "C" fn ffi_store_set_range_upcall(upcall: Option<RangeUpcall>) -> i32 {
    guard(|| {
        let upcall = upcall.ok_or(FfiStatus::NullPointer)?;
        let _ = RANGE_UPCALL.set(upcall);
        Ok(())
    })
}

/// Binds the key `path` to a shard the JVM reads: readers opened at it read
/// file by range through the range upcall with `source`. `files` is
/// `files_len` bytes of entries `name_len u32 BE | name (UTF-8) | length u64
/// BE`, every file of the shard. Rebinding replaces the binding for readers
/// opened afterwards; [`super::ffi_store_unbind`] removes it.
///
/// # Safety
/// `path` valid for `path_len` bytes, `files` for `files_len`.
#[no_mangle]
pub unsafe extern "C" fn ffi_store_bind_jvm_source(
    path: *const c_char,
    path_len: usize,
    source: u64,
    files: *const u8,
    files_len: usize,
) -> i32 {
    guard(|| {
        // SAFETY: caller contract.
        let path = unsafe { str_from_raw(path, path_len)? };
        if path.is_empty() {
            set_last_error("ffi_store_bind_jvm_source: empty path");
            return Err(FfiStatus::InvalidArgument);
        }
        if RANGE_UPCALL.get().is_none() {
            set_last_error("ffi_store_bind_jvm_source: no range upcall registered");
            return Err(FfiStatus::InvalidArgument);
        }
        let entries = if files_len == 0 {
            &[][..]
        } else if files.is_null() {
            return Err(FfiStatus::NullPointer);
        } else {
            // SAFETY: caller contract.
            unsafe { std::slice::from_raw_parts(files, files_len) }
        };
        let files = parse_files(entries).ok_or_else(|| {
            set_last_error("ffi_store_bind_jvm_source: malformed file list");
            FfiStatus::InvalidArgument
        })?;
        sources().write().unwrap_or_else(|p| p.into_inner()).insert(
            path.to_string(),
            Source {
                handle: source,
                files: Arc::new(files),
            },
        );
        Ok(())
    })
}

fn parse_files(mut bytes: &[u8]) -> Option<HashMap<String, u64>> {
    let mut files = HashMap::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes.split_first_chunk::<4>()?;
        let len = usize::try_from(u32::from_be_bytes(*len)).ok()?;
        let (name, rest) = rest.split_at_checked(len)?;
        let (size, rest) = rest.split_first_chunk::<8>()?;
        files.insert(
            std::str::from_utf8(name).ok()?.to_string(),
            u64::from_be_bytes(*size),
        );
        bytes = rest;
    }
    Some(files)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::arithmetic_side_effects)]
    use super::*;

    const DATA: &[u8] = b"0123456789abcdefghij";

    unsafe extern "C" fn upcall(
        source: u64,
        name: *const u8,
        name_len: usize,
        offset: u64,
        out: *mut u8,
        len: usize,
    ) -> i64 {
        // SAFETY: the upcall contract.
        let name = unsafe { std::slice::from_raw_parts(name, name_len) };
        if source == 7 || name != b"_0.cfs" {
            return -1;
        }
        let from = (offset as usize).min(DATA.len());
        let n = len.min(DATA.len() - from);
        // SAFETY: the upcall contract: `out` holds `len` bytes.
        unsafe { std::ptr::copy_nonoverlapping(DATA[from..].as_ptr(), out, n) };
        n as i64
    }

    fn entry(name: &str, len: u64) -> Vec<u8> {
        let mut e = (name.len() as u32).to_be_bytes().to_vec();
        e.extend_from_slice(name.as_bytes());
        e.extend_from_slice(&len.to_be_bytes());
        e
    }

    #[test]
    fn a_bound_path_reads_its_files_through_the_upcall() {
        // SAFETY: a function with the contract, alive for the process.
        assert_eq!(unsafe { ffi_store_set_range_upcall(Some(upcall)) }, 0);
        let files = entry("_0.cfs", DATA.len() as u64);
        let key = "jvm-source-test/a";
        // SAFETY: valid buffers.
        let rc = unsafe {
            ffi_store_bind_jvm_source(
                key.as_ptr().cast(),
                key.len(),
                1,
                files.as_ptr(),
                files.len(),
            )
        };
        assert_eq!(rc, 0);
        let dir = directory(key).unwrap().expect("bound");
        assert_eq!(dir.list_all().unwrap(), vec!["_0.cfs".to_string()]);
        assert_eq!(dir.file_length("_0.cfs").unwrap(), DATA.len() as u64);
        let input = dir.open("_0.cfs").unwrap();
        assert_eq!(&input[..], DATA);
        assert!(dir.create_output("x").is_err());

        let store = JvmBlobStore {
            handle: 1,
            files: Arc::new(parse_files(&files).unwrap()),
        };
        assert_eq!(store.list().unwrap(), ["_0.cfs"]);
        assert_eq!(&store.get("_0.cfs").unwrap()[..], DATA);
        assert!(store.get("missing").is_err());
        assert!(
            matches!(store.put("_0.cfs", Vec::new()), Err(Error::IllegalArgument(message)) if message.contains("read-only"))
        );
        assert_eq!(store.get_range("_0.cfs", 15, 100).unwrap(), b"fghij");
        assert!(store.get_range("missing", 0, 1).is_err());
        let failing = JvmBlobStore {
            handle: 7,
            files: store.files.clone(),
        };
        assert!(failing.get_range("_0.cfs", 0, 4).is_err());
        assert!(matches!(failing.get("_0.cfs"), Err(Error::Io(_))));

        unbind(key);
        assert!(directory(key).unwrap().is_none());
    }

    #[test]
    fn short_or_failed_reads_are_errors_not_zeros() {
        // SAFETY: a function with the contract, alive for the process.
        assert_eq!(unsafe { ffi_store_set_range_upcall(Some(upcall)) }, 0);
        // The list says the file is longer than the JVM can read.
        let long = entry("_0.cfs", DATA.len() as u64 + 100);
        let key = "jvm-source-test/short";
        // SAFETY: valid buffers.
        let rc = unsafe {
            ffi_store_bind_jvm_source(key.as_ptr().cast(), key.len(), 2, long.as_ptr(), long.len())
        };
        assert_eq!(rc, 0);
        assert!(directory(key)
            .unwrap()
            .expect("bound")
            .open("_0.cfs")
            .is_err());
        unbind(key);

        // A source the JVM closed (its store closed): every read fails.
        let files = entry("_0.cfs", DATA.len() as u64);
        let key = "jvm-source-test/closed";
        // SAFETY: valid buffers.
        let rc = unsafe {
            ffi_store_bind_jvm_source(
                key.as_ptr().cast(),
                key.len(),
                7,
                files.as_ptr(),
                files.len(),
            )
        };
        assert_eq!(rc, 0);
        assert!(directory(key)
            .unwrap()
            .expect("bound")
            .open("_0.cfs")
            .is_err());
        unbind(key);
    }

    #[test]
    fn bad_bindings_are_refused() {
        // SAFETY: a function with the contract, alive for the process.
        assert_eq!(unsafe { ffi_store_set_range_upcall(Some(upcall)) }, 0);
        // SAFETY: a null upcall is refused before use.
        assert_ne!(unsafe { ffi_store_set_range_upcall(None) }, 0);
        let bad = [0u8, 0, 0, 9, b'a'];
        let key = "jvm-source-test/bad";
        // SAFETY: valid buffers, or a null one the call refuses.
        unsafe {
            assert_ne!(
                ffi_store_bind_jvm_source(key.as_ptr().cast(), 0, 1, bad.as_ptr(), 0),
                0
            );
            assert_ne!(
                ffi_store_bind_jvm_source(key.as_ptr().cast(), key.len(), 1, std::ptr::null(), 4),
                0
            );
            assert_ne!(
                ffi_store_bind_jvm_source(
                    key.as_ptr().cast(),
                    key.len(),
                    1,
                    bad.as_ptr(),
                    bad.len()
                ),
                0
            );
            assert_eq!(
                ffi_store_bind_jvm_source(key.as_ptr().cast(), key.len(), 1, bad.as_ptr(), 0),
                0
            );
        }
        let dir = directory(key).unwrap().expect("bound");
        assert!(dir.list_all().unwrap().is_empty());
        assert!(dir.delete_file("a").is_err());
        unbind(key);
    }

    #[test]
    fn malformed_file_lists_are_refused() {
        assert!(parse_files(&[0, 0, 0, 9, b'a']).is_none());
        assert!(parse_files(&entry("a", 1)[..7]).is_none());
        assert_eq!(parse_files(&[]).unwrap().len(), 0);
    }
}
