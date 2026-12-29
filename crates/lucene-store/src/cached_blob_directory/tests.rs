#![cfg(test)]
// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use crate::page_cache::{PageCacheConfig, UnitLayout};
use crate::{DataOutput, InMemoryBlobStore};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A store that counts ranged reads.
#[derive(Clone, Default)]
struct Counting {
    inner: InMemoryBlobStore,
    ranges: Arc<AtomicUsize>,
    wholes: Arc<AtomicUsize>,
    sizes: Arc<AtomicUsize>,
}

impl BlobStore for Counting {
    fn list(&self) -> Result<Vec<String>> {
        self.inner.list()
    }
    fn get(&self, name: &str) -> Result<Input> {
        self.wholes.fetch_add(1, Ordering::Relaxed);
        self.inner.get(name)
    }
    fn get_range(&self, name: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        self.ranges.fetch_add(1, Ordering::Relaxed);
        self.inner.get_range(name, offset, len)
    }
    fn size(&self, name: &str) -> Result<u64> {
        self.sizes.fetch_add(1, Ordering::Relaxed);
        self.inner.size(name)
    }
    fn list_with_sizes(&self) -> Result<Option<Vec<(String, u64)>>> {
        self.inner.list_with_sizes()
    }
    fn put(&self, name: &str, bytes: Vec<u8>) -> Result<()> {
        self.inner.put(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<()> {
        self.inner.delete(name)
    }
}

/// A store whose ranged reads only go into the caller's buffer.
#[derive(Clone, Default)]
struct IntoOnly {
    inner: InMemoryBlobStore,
    largest: Arc<AtomicUsize>,
}

impl BlobStore for IntoOnly {
    fn list(&self) -> Result<Vec<String>> {
        self.inner.list()
    }
    fn get(&self, name: &str) -> Result<Input> {
        self.inner.get(name)
    }
    fn get_range(&self, _: &str, _: u64, _: usize) -> Result<Vec<u8>> {
        Err(Error::Io(std::io::Error::other("an owned ranged read")))
    }
    fn get_range_into(&self, name: &str, offset: u64, out: &mut [u8]) -> Result<usize> {
        self.largest.fetch_max(out.len(), Ordering::Relaxed);
        let bytes = self.inner.get_range(name, offset, out.len())?;
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }
    fn list_with_sizes(&self) -> Result<Option<Vec<(String, u64)>>> {
        self.inner.list_with_sizes()
    }
    fn put(&self, name: &str, bytes: Vec<u8>) -> Result<()> {
        self.inner.put(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<()> {
        self.inner.delete(name)
    }
}

#[test]
fn pages_are_read_into_buffers_the_cache_holds() {
    let tmp = lucene_util::test_support::TempDir::new("cached-blob-into");
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        max_request: 256 * 1024,
        max_inflight_bytes: 256 * 1024,
        disk_dir: Some(tmp.path().join("cache")),
        ..PageCacheConfig::default()
    };
    for demand_paging in [true, false] {
        let cache = Arc::new(
            PageCache::new(PageCacheConfig {
                demand_paging,
                ..config.clone()
            })
            .unwrap(),
        );
        let store = IntoOnly::default();
        let d = CachedBlobDirectory::new(store.clone(), cache, "idx");
        let big = data(1_000_000, 7);
        put(&d, "_0.doc", &big);
        let input = d.open("_0.doc").unwrap();
        assert!(input[..] == big[..]);
        let largest = store.largest.load(Ordering::Relaxed);
        assert!(largest > 0 && largest <= 256 * 1024, "{largest}");
    }
}

#[test]
fn the_default_ranged_read_into_a_buffer_stops_at_the_object_end() {
    let store = InMemoryBlobStore::new();
    store.put("f", data(100, 1)).unwrap();
    let mut out = [0u8; 50];
    assert_eq!(store.get_range_into("f", 90, &mut out).unwrap(), 10);
    assert_eq!(out[..10], data(100, 1)[90..]);
    assert_eq!(store.get_range_into("f", 0, &mut out).unwrap(), 50);
    assert!(store.get_range_into("missing", 0, &mut out).is_err());
}

fn data(len: usize, seed: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 131 + seed) % 251) as u8).collect()
}

fn put(d: &dyn Directory, name: &str, bytes: &[u8]) {
    let mut out = d.create_output(name).unwrap();
    out.write_bytes(bytes);
    out.close().unwrap();
}

fn dir(
    tag: &str,
    page: usize,
) -> (
    CachedBlobDirectory<Counting>,
    Counting,
    lucene_util::test_support::TempDir,
) {
    let tmp = lucene_util::test_support::TempDir::new(tag);
    let cache = Arc::new(
        PageCache::new(PageCacheConfig {
            page_size: page,
            disk_dir: Some(tmp.path().join("cache")),
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    let store = Counting::default();
    (
        CachedBlobDirectory::new(store.clone(), cache, "idx"),
        store,
        tmp,
    )
}

#[test]
fn large_files_are_fetched_by_page_and_reads_see_the_written_bytes() {
    let (d, store, _tmp) = dir("cached-blob-pages", 64 * 1024);
    let big = data(1_000_000, 3);
    put(&d, "_0.doc", &big);
    put(&d, "_0.tip", &data(70_000, 4));
    put(&d, "small.bin", &data(100, 5));
    assert_eq!(d.list_all().unwrap(), ["_0.doc", "_0.tip", "small.bin"]);
    assert_eq!(d.file_length("_0.doc").unwrap(), 1_000_000);
    let input = d.open("_0.doc").unwrap();
    assert_eq!(input.len(), big.len());
    input.will_need(500_000, 10).unwrap();
    assert_eq!(input[500_005], big[500_005]);
    assert_eq!(input[999_999], big[999_999]);
    assert!(input[..] == big[..]);
    // A second open shares the open file.
    let again = d.open("_0.doc").unwrap();
    assert!(again[..] == big[..]);
    assert_eq!(d.open("_0.tip").unwrap()[..], data(70_000, 4)[..]);
    assert_eq!(d.open("small.bin").unwrap()[..], data(100, 5)[..]);
    assert_eq!(d.read_at("small.bin", 90, 50).unwrap(), data(100, 5)[90..]);
    assert_eq!(
        store.wholes.load(Ordering::Relaxed),
        0,
        "no whole-object reads"
    );
    // Dropped and reopened: every page comes from the disk tier.
    drop((input, again));
    let before = store.ranges.load(Ordering::Relaxed);
    assert!(d.open("_0.doc").unwrap()[..] == big[..]);
    assert_eq!(store.ranges.load(Ordering::Relaxed), before);
    assert!(d.cache().stats().disk_hits > 0);
    assert!(format!("{d:?}").contains("idx"));
    assert_eq!(d.store().list().unwrap().len(), 3);
}

#[test]
fn prefetched_files_open_without_further_requests() {
    let (d, store, _tmp) = dir("cached-blob-prefetch", 64 * 1024);
    let big = data(1_000_000, 3);
    put(&d, "_0.doc", &big);
    put(&d, "_0.tip", &data(70_000, 4));
    put(&d, "_0.si", &data(100, 5));
    let names = ["_0.doc", "_0.tip", "_0.si"].map(String::from);
    d.prefetch_files(&names).unwrap();
    let fetched = store.ranges.load(Ordering::Relaxed);
    assert!(fetched > 0);
    // Header and footer of the large file, the pinned and the small
    // files whole: opening them and reading both ends asks for nothing.
    let doc = d.open("_0.doc").unwrap();
    assert_eq!(doc[..16], big[..16]);
    assert_eq!(doc[big.len() - 16..], big[big.len() - 16..]);
    assert_eq!(d.open("_0.tip").unwrap()[..], data(70_000, 4)[..]);
    assert_eq!(d.open("_0.si").unwrap()[..], data(100, 5)[..]);
    assert_eq!(store.ranges.load(Ordering::Relaxed), fetched);
    // A missing file is an error; an open one is skipped.
    assert!(d.prefetch_files(&["nope".to_string()]).is_err());
    d.prefetch_files(&names).unwrap();
    assert_eq!(store.ranges.load(Ordering::Relaxed), fetched);
}

#[test]
fn lengths_come_from_the_listing_and_a_prefetched_codec_serves_the_open() {
    let (d, store, _tmp) = dir("cached-blob-lengths", 16 * 1024);
    let plain = data(150_000, 9);
    put(&d, "_0.fdt", &encode(&plain));
    put(&d, "_0.si", &data(100, 5));
    assert_eq!(d.list_all().unwrap(), ["_0.fdt", "_0.si"]);
    let sizes = store.sizes.load(Ordering::Relaxed);
    d.prefetch_files_decoded(&["_0.fdt".to_string()], &XorDecoder)
        .unwrap();
    let fetched = store.ranges.load(Ordering::Relaxed);
    // The codec the prefetch built (its header read once) and both
    // decoded ends: opening the file and reading them asks the store
    // for nothing more.
    let input = d.open_decoded("_0.fdt", &XorDecoder).unwrap().unwrap();
    assert!(input[..16] == plain[..16]);
    assert!(input[plain.len() - 16..] == plain[plain.len() - 16..]);
    assert_eq!(d.file_length("_0.si").unwrap(), 100);
    assert_eq!(store.ranges.load(Ordering::Relaxed), fetched);
    assert_eq!(store.sizes.load(Ordering::Relaxed), sizes, "lengths listed");
    // A name written again is not served its old length.
    d.delete_file("_0.si").unwrap();
    put(&d, "_0.si", &data(300, 6));
    assert_eq!(d.file_length("_0.si").unwrap(), 300);
    assert_eq!(d.read_at("_0.si", 0, 400).unwrap(), data(300, 6));
    assert_eq!(d.read_at("_0.si", 290, 400).unwrap(), data(300, 6)[290..]);
}

#[test]
fn writes_renames_and_deletes_reach_the_store_and_drop_cached_pages() {
    let (d, _store, _tmp) = dir("cached-blob-writes", 4096);
    put(&d, "pending_segments_1", &data(10_000, 1));
    assert_eq!(
        d.open("pending_segments_1").unwrap()[..],
        data(10_000, 1)[..]
    );
    d.rename("pending_segments_1", "segments_1").unwrap();
    assert!(d.open("pending_segments_1").is_err());
    assert_eq!(d.open("segments_1").unwrap()[..], data(10_000, 1)[..]);
    d.sync(&["segments_1".to_string()]).unwrap();
    d.sync_meta_data().unwrap();
    d.delete_file("segments_1").unwrap();
    assert!(d.open("segments_1").unwrap_err().is_no_such_file());
    assert_eq!(d.cache().disk_bytes(), 0);
    let mut tmp = d.create_temp_output("_0", "x").unwrap();
    tmp.write_bytes(b"t");
    let name = crate::IndexOutput::name(&tmp).to_string();
    tmp.close().unwrap();
    assert_eq!(&d.open(&name).unwrap()[..], b"t");
    assert!(d.pending_deletions().unwrap().is_empty());
    assert!(d.open("missing").unwrap_err().is_no_such_file());
    assert!(d.delete_file("missing").unwrap_err().is_no_such_file());
    let lock = d.obtain_lock("write.lock").unwrap();
    assert!(d.obtain_lock("write.lock").is_err());
    drop(lock);
}

#[test]
fn a_file_deleted_while_open_stays_readable_until_its_inputs_close() {
    let (d, store, _tmp) = dir("cached-blob-pending", 4096);
    let bytes = data(100_000, 2);
    put(&d, "_0.doc", &bytes);
    let input = d.open("_0.doc").unwrap();
    assert_eq!(input[10], bytes[10]);
    d.delete_file("_0.doc").unwrap();
    assert_eq!(d.list_all().unwrap(), Vec::<String>::new());
    assert!(d.open("_0.doc").unwrap_err().is_no_such_file());
    assert!(d.file_length("_0.doc").is_err());
    assert!(d.read_at("_0.doc", 0, 1).is_err());
    assert!(d.delete_file("_0.doc").is_err());
    assert!(d.rename("_0.doc", "_1.doc").is_err());
    assert!(d.create_output("_0.doc").is_err());
    assert_eq!(d.pending_deletions().unwrap().len(), 1);
    // Still in the store, and every page still readable.
    assert_eq!(store.inner.list().unwrap(), ["_0.doc"]);
    assert!(input[..] == bytes[..]);
    drop(input);
    assert!(d.pending_deletions().unwrap().is_empty());
    assert!(store.inner.list().unwrap().is_empty());
    // Dropping the directory deletes what is pending by then.
    put(&d, "_2.doc", &bytes);
    let input = d.open("_2.doc").unwrap();
    d.delete_file("_2.doc").unwrap();
    drop(input);
    drop(d);
    assert!(store.inner.list().unwrap().is_empty());
}

/// A toy codec: units of 4200 stored bytes, the first 4096 of which are
/// the plaintext XORed with the unit index, after a 7-byte header.
struct Xor {
    plain_len: u64,
}

const UNIT: u64 = 4200;
const PLAIN: u64 = 4096;

impl PageCodec for Xor {
    fn layout(&self) -> UnitLayout {
        UnitLayout {
            origin: 7,
            stored_unit: UNIT,
            plain_unit: PLAIN,
            plain_len: self.plain_len,
        }
    }
    fn decode(&self, first: u64, stored: &[u8], out: &mut [u8]) -> Result<()> {
        for (k, (s, o)) in stored
            .chunks(UNIT as usize)
            .zip(out.chunks_mut(PLAIN as usize))
            .enumerate()
        {
            let key = (first + k as u64) as u8;
            if s.len() < o.len() {
                return Err(Error::Corrupted("short unit".into()));
            }
            for (b, x) in o.iter_mut().zip(s) {
                *b = x ^ key;
            }
        }
        Ok(())
    }
}

struct XorDecoder;

impl PageDecoder for XorDecoder {
    fn identity(&self) -> Option<Cow<'static, str>> {
        Some("xor".into())
    }

    fn codec(
        &self,
        name: &str,
        stored_len: u64,
        dir: &dyn Directory,
    ) -> Result<Arc<dyn PageCodec>> {
        if dir.read_at(name, 0, 7)? != b"header!" {
            return Err(Error::Corrupted("no header".into()));
        }
        let body = stored_len - 7;
        let units = body.div_ceil(UNIT);
        let plain_len = body - units * (UNIT - PLAIN);
        Ok(Arc::new(Xor { plain_len }))
    }
}

fn encode(plain: &[u8]) -> Vec<u8> {
    let mut out = b"header!".to_vec();
    for (i, c) in plain.chunks(PLAIN as usize).enumerate() {
        out.extend(c.iter().map(|b| b ^ i as u8));
        out.extend(std::iter::repeat_n(0xEE, (UNIT - PLAIN) as usize));
    }
    out
}

#[test]
fn decoded_files_get_pages_of_whole_units() {
    // 16 KiB pages hold four units: 16 KiB of plaintext per page.
    let (d, store, _tmp) = dir("cached-blob-decoded", 16 * 1024);
    let plain = data(150_000, 9);
    put(&d, "_0.fdt", &encode(&plain));
    let input = d.open_decoded("_0.fdt", &XorDecoder).unwrap().unwrap();
    assert_eq!(input.len(), plain.len());
    assert!(input[..] == plain[..]);
    // The cache holds stored (encoded) bytes, never decoded ones.
    assert_eq!(d.cache().disk_bytes(), d.file_length("_0.fdt").unwrap() - 7);
    assert!(store.ranges.load(Ordering::Relaxed) >= 2);
    put(&d, "bad", b"nothead");
    assert!(d.open_decoded("bad", &XorDecoder).unwrap().is_err());
    assert!(d.open_decoded("missing", &XorDecoder).unwrap().is_err());
    // A plain open of the same file gets the stored bytes.
    assert_eq!(&d.open("_0.fdt").unwrap()[..7], b"header!");
}

/// A store whose objects each have a settable version, over a shared
/// in-memory map so two directories can see different contents.
#[derive(Clone, Default)]
struct Versioned {
    inner: InMemoryBlobStore,
    versions: Arc<Mutex<HashMap<String, String>>>,
}

impl Versioned {
    fn set(&self, name: &str, bytes: Vec<u8>, version: &str) {
        self.inner.put(name, bytes).unwrap();
        lock_ignoring_poison(&self.versions).insert(name.to_string(), version.to_string());
    }
}

impl BlobStore for Versioned {
    fn list(&self) -> Result<Vec<String>> {
        self.inner.list()
    }
    fn get(&self, name: &str) -> Result<Input> {
        self.inner.get(name)
    }
    fn get_range(&self, name: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        self.inner.get_range(name, offset, len)
    }
    fn size(&self, name: &str) -> Result<u64> {
        self.inner.size(name)
    }
    fn version(&self, name: &str) -> Result<Option<String>> {
        Ok(lock_ignoring_poison(&self.versions).get(name).cloned())
    }
    fn list_with_sizes(&self) -> Result<Option<Vec<(String, u64)>>> {
        self.inner.list_with_sizes()
    }
    fn put(&self, name: &str, bytes: Vec<u8>) -> Result<()> {
        self.inner.put(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<()> {
        self.inner.delete(name)
    }
}

fn cache_in(tmp: &lucene_util::test_support::TempDir, config: PageCacheConfig) -> Arc<PageCache> {
    Arc::new(
        PageCache::new(PageCacheConfig {
            disk_dir: Some(tmp.path().join("cache")),
            ..config
        })
        .unwrap(),
    )
}

#[test]
fn a_store_version_keeps_same_length_contents_of_one_name_apart() {
    let tmp = lucene_util::test_support::TempDir::new("cached-blob-version");
    let cache = cache_in(
        &tmp,
        PageCacheConfig {
            page_size: 64 * 1024,
            ..PageCacheConfig::default()
        },
    );
    let (old, new) = (data(300_000, 1), data(300_000, 2));
    // Two directories share the cache and a namespace, over stores whose
    // `_0.doc` differs in content only (the same name and length).
    let (a, b) = (Versioned::default(), Versioned::default());
    a.set("_0.doc", old.clone(), "gen-1");
    b.set("_0.doc", new.clone(), "gen-2");
    let da = CachedBlobDirectory::new(a.clone(), Arc::clone(&cache), "idx");
    let db = CachedBlobDirectory::new(b, Arc::clone(&cache), "idx");
    let held = da.open("_0.doc").unwrap();
    assert!(held[..] == old[..]);
    assert!(
        db.open("_0.doc").unwrap()[..] == new[..],
        "no pages of gen-1"
    );
    // The object replaced under the same name and length, behind the
    // directory's back: the new version is seen on the next open.
    a.set("_0.doc", new.clone(), "gen-2");
    let fresh = da.open("_0.doc").unwrap();
    assert!(fresh[..] == new[..], "not shared with the gen-1 input");
    assert!(held[..] == old[..], "the open gen-1 input is intact");
    // Both inputs stay tracked: a delete waits for the older one too.
    drop(fresh);
    da.delete_file("_0.doc").unwrap();
    assert!(da.pending_deletions().unwrap().contains("_0.doc"));
    assert!(held[..] == old[..]);
    drop(held);
    assert!(da.pending_deletions().unwrap().is_empty());
    // Unversioned stores keep the key they always had (one namespace,
    // name and length is one file), which is the poisoning a version
    // exists to prevent.
    let (c, d) = (Versioned::default(), Versioned::default());
    c.inner.put("_1.doc", old.clone()).unwrap();
    d.inner.put("_1.doc", new.clone()).unwrap();
    let dc = CachedBlobDirectory::new(c, Arc::clone(&cache), "plain");
    let dd = CachedBlobDirectory::new(d, Arc::clone(&cache), "plain");
    assert!(dc.open("_1.doc").unwrap()[..] == old[..]);
    assert!(dd.open("_1.doc").unwrap()[..] == old[..], "shared key");
}

#[test]
fn a_version_change_drops_the_cached_length_and_a_text_cannot_alias_the_key() {
    let tmp = lucene_util::test_support::TempDir::new("cached-blob-version-len");
    let cache = cache_in(&tmp, PageCacheConfig::default());
    let store = Versioned::default();
    store.set("f.bin", data(100, 1), "v1");
    let dir = CachedBlobDirectory::new(store.clone(), cache, "idx");
    assert_eq!(dir.open("f.bin").unwrap().len(), 100);
    store.set("f.bin", data(150, 1), "v2");
    assert_eq!(dir.open("f.bin").unwrap().len(), 150);
    assert_eq!(dir.file_length("f.bin").unwrap(), 150);
    let key = |v: Option<&str>| {
        dir.cached_file("f.bin", 5, None, v)
            .unwrap()
            .0
            .geom
            .key
            .clone()
    };
    assert_ne!(key(None), key(Some("")));
    assert_ne!(key(Some("a\u{0}pv1:b")), key(Some("a")));
    assert_eq!(key(Some("x")), key(Some("x")));
}

fn spill_dir(
    tag: &str,
    config: PageCacheConfig,
) -> (
    CachedBlobDirectory<Counting>,
    Counting,
    lucene_util::test_support::TempDir,
) {
    let tmp = lucene_util::test_support::TempDir::new(tag);
    let cache = cache_in(&tmp, config);
    let store = Counting::default();
    (
        CachedBlobDirectory::new(store.clone(), cache, "idx"),
        store,
        tmp,
    )
}

#[cfg(unix)]
#[test]
fn spilling_a_compound_member_bounds_disk_space_and_reads() {
    let page = 4096;
    let start = page + 17;
    let end = 3 * page - 7;
    let config = PageCacheConfig {
        page_size: page,
        download_window: Some(16 * page),
        max_request: page,
        local_input_budget: (end - start) as u64,
        ..PageCacheConfig::default()
    };
    let (dir, store, _tmp) = spill_dir("cached-blob-spill-member", config);
    let archive = data(16 * page, 11);
    put(&dir, "_0.cfs", &archive);
    let spill = |start, end| dir.stage_local("_0.cfs", start as u64..end as u64);
    assert!(spill(start, archive.len() + 1).is_err());
    assert!(spill(start, end + 1).is_err());
    assert_eq!(store.ranges.load(Ordering::Relaxed), 0);
    let local = spill(start, end).unwrap();
    assert_eq!(&local[..], &archive[start..end]);
    assert_eq!(store.ranges.load(Ordering::Relaxed), 2);
    assert_eq!(store.wholes.load(Ordering::Relaxed), 0);
    assert_eq!(dir.cache().stats().local_input_bytes, (end - start) as u64);
    assert!(spill(end, end).unwrap().is_empty());
    drop(local);
    assert_eq!(dir.cache().stats().local_input_bytes, 0);
}

#[cfg(target_os = "linux")]
#[test]
fn diskless_local_ranges_reserve_only_the_selected_bytes_and_release_them() {
    let page = 4096;
    let start = page + 5;
    let end = 3 * page - 19;
    let len = end - start;
    let config = PageCacheConfig {
        page_size: page,
        max_request: page,
        heap_budget: len as u64,
        ..PageCacheConfig::default()
    };
    let cache = Arc::new(PageCache::new(config).unwrap());
    let store = Counting::default();
    let dir = CachedBlobDirectory::new(store.clone(), cache, "diskless");
    let all = data(8 * page, 13);
    put(&dir, "_0.dvd", &all);
    let file = dir
        .cached_file("_0.dvd", all.len() as u64, None, None)
        .unwrap()
        .0;
    let refusal = file.heap_range(start as u64..(end + 1) as u64).unwrap_err();
    assert!(refusal.is_local_input_capacity());
    assert_eq!(store.ranges.load(Ordering::Relaxed), 0);

    let local = file.heap_range(start as u64..end as u64).unwrap();
    assert_eq!(&local[..], &all[start..end]);
    assert_eq!(dir.cache().stats().heap_open_bytes, len as u64);
    assert_eq!(store.ranges.load(Ordering::Relaxed), 2);
    assert_eq!(store.wholes.load(Ordering::Relaxed), 0);
    drop(local);
    assert_eq!(dir.cache().stats().heap_open_bytes, 0);
}

#[cfg(target_os = "linux")]
#[test]
fn local_heap_staging_holds_the_callers_shared_reservation() {
    struct Charge(Arc<AtomicUsize>);
    impl Drop for Charge {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }

    let reserved = Arc::new(AtomicUsize::new(0));
    let counter = reserved.clone();
    let mut cache = PageCache::new(PageCacheConfig::default()).unwrap();
    cache.set_local_heap_admission(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Charge(counter.clone())))
    });
    let store = Counting::default();
    let dir = CachedBlobDirectory::new(store, Arc::new(cache), "budgeted");
    let bytes = data(64, 3);
    put(&dir, "_0.dvd", &bytes);
    let file = dir.cached_file("_0.dvd", 64, None, None).unwrap().0;
    let local = file.heap_range(12..32).unwrap();
    assert_eq!(&local[..], &bytes[12..32]);
    assert_eq!(reserved.load(Ordering::Relaxed), 1);
    drop(local);
    assert_eq!(reserved.load(Ordering::Relaxed), 0);
}

#[test]
fn local_slice_resolves_nested_offsets_and_checks_member_bounds() {
    let bytes = Arc::new(Input::Owned(data(128, 7)));
    let compound = Arc::new(Input::slice_of(&bytes, 35, 75).unwrap());
    let member = Arc::new(Input::slice_of(&compound, 19, 40).unwrap());
    let range = Input::local_slice(&member, 6, 23).unwrap();
    assert_eq!(&*range, &bytes[60..83]);
    assert!(Input::local_slice(&member, 39, 2).is_err());
    assert!(Input::local_slice(&member, usize::MAX, 2).is_err());
    assert!(Input::local_slice(&member, 40, 0).unwrap().is_empty());
}

#[test]
fn explicit_local_staging_requires_a_disk_tier() {
    let cache = Arc::new(PageCache::new(PageCacheConfig::default()).unwrap());
    let d = CachedBlobDirectory::new(Counting::default(), cache, "idx");
    let error = d.stage_local("_0.dhn", 0..1).unwrap_err();
    assert!(matches!(error, Error::Io(e) if e.kind() == std::io::ErrorKind::Unsupported));
}

#[cfg(unix)]
#[test]
fn local_staging_checks_page_bounds_and_pinning_before_reading() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        max_request: 4096,
        ..PageCacheConfig::default()
    };
    let (d, store, _tmp) = spill_dir("cached-blob-spill-page-bound", config);
    let pinned = d.stage_local("_0.nvd", 0..1).unwrap_err();
    assert!(pinned.to_string().contains("requires an unpinned file"));
    let page = d.stage_local("_0.dhn", 0..1).unwrap_err();
    assert!(page.to_string().contains("cannot fit a 65536-byte page"));
    assert_eq!(store.sizes.load(Ordering::Relaxed), 0);
    assert_eq!(store.ranges.load(Ordering::Relaxed), 0);
}

#[cfg(unix)]
#[test]
fn deferred_input_keeps_an_immutable_blob_until_the_reader_closes() {
    let config = PageCacheConfig {
        page_size: 4096,
        local_input_budget: 8192,
        demand_paging: false,
        spill_min_bytes: Some(4096),
        ..PageCacheConfig::default()
    };
    let (dir, store, _tmp) = spill_dir("cached-blob-deferred-delete", config);
    let dir = dir.with_deferred_local_inputs();
    let bytes = data(8192, 17);
    put(&dir, "_0.dhn", &bytes);
    put(&dir, "_1.doc", &bytes);
    let loader = dir.defer_local("_0.dhn", None).unwrap().unwrap();
    assert_eq!(store.ranges.load(Ordering::Relaxed), 0);
    dir.delete_file("_0.dhn").unwrap();
    assert!(dir.pending_deletions().unwrap().contains("_0.dhn"));
    let input = loader.load().unwrap();
    assert_eq!(&input[..], bytes.as_slice());
    assert_eq!(dir.cache().stats().local_input_bytes, 8192);
    assert_eq!(dir.cache().stats().spill_open_bytes, 0);
    let ordinary = dir.open("_1.doc").unwrap();
    assert_eq!(dir.cache().stats().spill_open_bytes, 8192);
    assert_eq!(&ordinary[..], bytes.as_slice());
    drop(loader);
    assert!(dir.pending_deletions().unwrap().is_empty());
    assert_eq!(&input[..], bytes.as_slice());
    drop(input);
    assert_eq!(dir.cache().stats().local_input_bytes, 0);
}

#[cfg(unix)]
#[test]
fn paired_staging_refunds_both_reservations_after_a_failed_read() {
    let config = PageCacheConfig {
        page_size: 4096,
        local_input_budget: 16_384,
        ..PageCacheConfig::default()
    };
    let (dir, store, _tmp) = spill_dir("cached-blob-deferred-pair", config);
    let dir = dir.with_deferred_local_inputs();
    let bytes = data(8192, 17);
    put(&dir, "_0.dhc", &bytes);
    put(&dir, "_0.dhn", &bytes);
    let codes = dir.defer_local("_0.dhc", None).unwrap().unwrap();
    let nodes = dir.defer_local("_0.dhn", None).unwrap().unwrap();
    // Simulate a backend failure after both lengths have been resolved.
    store.delete("_0.dhn").unwrap();
    assert!(codes.load_pair(&nodes).is_err());
    assert!(store.ranges.load(Ordering::Relaxed) > 0);
    assert_eq!(dir.cache().stats().spill_opens, 1);
    assert_eq!(dir.cache().stats().local_input_bytes, 0);
}

#[cfg(unix)]
#[test]
fn without_demand_paging_large_files_are_mapped_from_a_spill_file_not_held_whole() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        demand_paging: false,
        spill_min_bytes: Some(200_000),
        ..PageCacheConfig::default()
    };
    let (d, store, tmp) = spill_dir("cached-blob-spill", config);
    let big = data(1_000_003, 3);
    put(&d, "_0.doc", &big);
    put(&d, "_0.nvd", &data(400_000, 4)); // pinned: stays in the heap
    put(&d, "_0.si", &data(100_000, 5)); // pinned, under it
    put(&d, "_1.doc", &data(150_000, 6)); // under it
    let doc = d.open("_0.doc").unwrap();
    assert!(doc[..] == big[..]);
    let stats = d.cache().stats();
    assert_eq!(
        (stats.spill_opens, stats.spill_open_bytes),
        (1, big.len() as u64)
    );
    assert_eq!(d.open("_0.nvd").unwrap()[..], data(400_000, 4)[..]);
    assert_eq!(
        d.cache().stats().spill_opens,
        1,
        "pinned files stay in the heap"
    );
    put(&d, "_2.doc", &data(300_000, 8));
    assert_eq!(d.open("_2.doc").unwrap()[..], data(300_000, 8)[..]);
    assert_eq!(d.cache().stats().spill_opens, 2);
    assert_eq!(d.open("_0.si").unwrap()[..], data(100_000, 5)[..]);
    assert_eq!(d.open("_1.doc").unwrap()[..], data(150_000, 6)[..]);
    assert_eq!(
        d.cache().stats().spill_opens,
        2,
        "small files stay in the heap"
    );
    // A second open shares the mapping; dropping every input returns
    // the budget, and nothing is left on disk but the tier's slabs.
    let again = d.open("_0.doc").unwrap();
    assert_eq!(d.cache().stats().spill_opens, 2);
    drop((doc, again));
    assert_eq!(d.cache().stats().spill_open_bytes, 0);
    let leftovers = std::fs::read_dir(tmp.path().join("cache"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("spill-")
        })
        .count();
    assert_eq!(leftovers, 0);
    assert_eq!(store.wholes.load(Ordering::Relaxed), 0);
}

#[cfg(unix)]
#[test]
fn the_spill_budget_fails_an_open_that_would_pass_it_and_heap_is_used_only_when_configured() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        demand_paging: false,
        spill_min_bytes: Some(1),
        spill_budget: 600_000,
        ..PageCacheConfig::default()
    };
    let (d, _store, _tmp) = spill_dir("cached-blob-spill-budget", config);
    put(&d, "_0.doc", &data(500_000, 1));
    put(&d, "_1.doc", &data(500_000, 2));
    let first = d.open("_0.doc").unwrap();
    let err = d.open("_1.doc").unwrap_err();
    assert!(err.to_string().contains("spill budget"), "{err}");
    drop(first);
    assert_eq!(d.open("_1.doc").unwrap().len(), 500_000, "budget returned");
    // `None`, or no disk tier: read whole, as before.
    let tmp = lucene_util::test_support::TempDir::new("cached-blob-heap");
    for (disk, min) in [(true, None), (false, Some(1))] {
        let cache = Arc::new(
            PageCache::new(PageCacheConfig {
                demand_paging: false,
                disk_dir: disk.then(|| tmp.path().join("heap")),
                spill_min_bytes: min,
                ..PageCacheConfig::default()
            })
            .unwrap(),
        );
        let dir = CachedBlobDirectory::new(Counting::default(), cache, "idx");
        put(&dir, "_0.doc", &data(2_000_000, 1));
        assert_eq!(dir.open("_0.doc").unwrap().len(), 2_000_000);
        assert_eq!(dir.cache().stats().spill_opens, 0);
    }
}

#[cfg(unix)]
#[test]
fn a_decoded_file_is_never_spilled_as_plaintext() {
    let config = PageCacheConfig {
        page_size: 16 * 1024,
        demand_paging: false,
        spill_min_bytes: Some(1),
        ..PageCacheConfig::default()
    };
    let (d, _store, _tmp) = spill_dir("cached-blob-spill-decoded", config);
    let plain = data(150_000, 9);
    put(&d, "_0.fdt", &encode(&plain));
    let input = d.open_decoded("_0.fdt", &XorDecoder).unwrap().unwrap();
    assert!(input[..] == plain[..]);
    assert_eq!(d.cache().stats().spill_opens, 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_demand_filled_decoded_slice_uses_heap_even_with_a_disk_quota() {
    let page = 16 * 1024;
    if !crate::paged_input::Pager::global().is_some_and(|pager| pager.supports(page)) {
        eprintln!("demand paging is unavailable");
        return;
    }
    let start = page + 13;
    let len = page * 2;
    let config = PageCacheConfig {
        page_size: page,
        local_input_budget: 1 << 20,
        heap_budget: len as u64,
        ..PageCacheConfig::default()
    };
    let (dir, _, _tmp) = spill_dir("cached-decoded-range-no-spill", config);
    let plain = data(150_000, 9);
    put(&dir, "_0.fdt", &encode(&plain));
    let input = Arc::new(dir.open_decoded("_0.fdt", &XorDecoder).unwrap().unwrap());
    assert!(crate::paged_input::is_paged(&input));
    let local = Input::local_slice(&input, start, len).unwrap();
    assert_eq!(&*local, &plain[start..start + len]);
    assert_eq!(dir.cache().stats().heap_open_bytes, len as u64);
    assert_eq!(dir.cache().stats().local_input_bytes, 0);
    assert!(!dir.cache().evict_idle_local_heap_inputs());
    assert_eq!(&*local, &plain[start..start + len]);
    drop(local);
    assert!(dir.cache().evict_idle_local_heap_inputs());
    assert_eq!(dir.cache().stats().heap_open_bytes, 0);
}

#[test]
fn the_heap_budget_bounds_files_held_whole_and_returns_on_drop() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        demand_paging: false,
        spill_min_bytes: None,
        heap_budget: 300_000,
        ..PageCacheConfig::default()
    };
    let (d, store, _tmp) = spill_dir("cached-blob-heap-budget", config);
    put(&d, "_0.doc", &data(200_000, 1));
    put(&d, "_1.doc", &data(200_000, 2));
    put(&d, "_2.si", &data(50_000, 3)); // pinned
    let first = d.open("_0.doc").unwrap();
    assert!(first[..] == data(200_000, 1)[..]);
    let stats = d.cache().stats();
    assert_eq!((stats.heap_opens, stats.heap_open_bytes), (1, 200_000));
    // Refused before one byte is fetched.
    let ranges = store.ranges.load(Ordering::Relaxed);
    let err = d.open("_1.doc").unwrap_err();
    assert!(err.to_string().contains("heap budget"), "{err}");
    assert_eq!(store.ranges.load(Ordering::Relaxed), ranges);
    // A shared open of the same file counts once.
    let again = d.open("_0.doc").unwrap();
    assert_eq!(d.cache().stats().heap_open_bytes, 200_000);
    // A pinned file counts against it too.
    assert_eq!(d.open("_2.si").unwrap().len(), 50_000);
    drop((first, again));
    assert_eq!(d.cache().stats().heap_open_bytes, 0);
    assert_eq!(d.open("_1.doc").unwrap().len(), 200_000, "returned");
}

#[test]
fn demand_paged_opens_are_counted_and_availability_matches_the_pager() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        ..PageCacheConfig::default()
    };
    let (d, _store, _tmp) = spill_dir("cached-blob-demand-count", config);
    put(&d, "_0.doc", &data(500_000, 1));
    let input = d.open("_0.doc").unwrap();
    let stats = d.cache().stats();
    if crate::page_cache::demand_paging_available() {
        assert_eq!((stats.demand_paged_opens, stats.heap_opens), (1, 0));
    } else {
        assert_eq!(stats.demand_paged_opens, 0);
    }
    assert_eq!(input.len(), 500_000);
}

#[test]
fn an_unbounded_heap_budget_reads_whole_files_uncounted_as_before() {
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        demand_paging: false,
        spill_min_bytes: None,
        ..PageCacheConfig::default()
    };
    let (d, _store, _tmp) = spill_dir("cached-blob-heap-unbounded", config);
    put(&d, "_0.doc", &data(200_000, 1));
    let input = d.open("_0.doc").unwrap();
    assert!(input[..] == data(200_000, 1)[..]);
    let stats = d.cache().stats();
    assert_eq!((stats.heap_opens, stats.heap_open_bytes), (0, 0));
}

fn bundled(n: &str) -> bool {
    let ext = n.rsplit_once('.').map_or("", |(_, e)| e);
    crate::page_cache::DEFAULT_PINNED_EXTENSIONS.contains(&ext)
}

/// A second directory over `store` with an empty cache, as a node that has
/// just started.
fn fresh(
    store: &Counting,
    tmp: &lucene_util::test_support::TempDir,
) -> CachedBlobDirectory<Counting> {
    let cache = Arc::new(
        PageCache::new(PageCacheConfig {
            page_size: 64 * 1024,
            disk_dir: Some(tmp.path().join("cache2")),
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    CachedBlobDirectory::new(store.clone(), cache, "idx")
}

fn read_all(d: &CachedBlobDirectory<Counting>, names: &[&str]) {
    for n in names {
        let input = d.open(n).unwrap();
        assert_eq!(input.len() as u64, d.file_length(n).unwrap());
    }
}

#[test]
fn an_open_bundle_serves_the_small_files_without_ranged_reads() {
    let (writer, store, tmp) = dir("bundle-prime", 64 * 1024);
    put(&writer, "segments_1", &data(300, 1));
    put(&writer, "_0.si", &data(200, 2));
    put(&writer, "_0.fnm", &data(150, 3));
    put(&writer, "_0.doc", &data(400_000, 4));
    let written = crate::open_bundle::write_open_bundle(&store, &bundled, 1 << 20).unwrap();
    assert_eq!(
        written.files, 3,
        "segments_N and the pinned small files only"
    );

    let plain = fresh(&store, &tmp);
    let before = store.ranges.load(Ordering::Relaxed);
    read_all(&plain, &["segments_1", "_0.si", "_0.fnm"]);
    let unprimed = store.ranges.load(Ordering::Relaxed) - before;
    assert!(unprimed >= 3, "{unprimed}");

    let tmp2 = lucene_util::test_support::TempDir::new("bundle-prime-2");
    let primed = fresh(&store, &tmp2);
    let stats = primed.prime_from_open_bundle().unwrap();
    assert!(stats.found);
    assert_eq!((stats.primed, stats.stale), (3, 0));
    let before = store.ranges.load(Ordering::Relaxed);
    read_all(&primed, &["segments_1", "_0.si", "_0.fnm"]);
    assert_eq!(
        store.ranges.load(Ordering::Relaxed),
        before,
        "served from the bundle"
    );
    let si = primed.open("_0.si").unwrap();
    assert_eq!(&si[..], &data(200, 2)[..]);
}

#[test]
fn a_bundle_entry_whose_file_changed_is_not_used() {
    let (writer, store, tmp) = dir("bundle-stale", 64 * 1024);
    put(&writer, "segments_1", &data(300, 1));
    put(&writer, "_0.si", &data(200, 2));
    crate::open_bundle::write_open_bundle(&store, &bundled, 1 << 20).unwrap();
    // The file is replaced by one of another length after the bundle.
    store.delete("_0.si").unwrap();
    store.put("_0.si", data(250, 9)).unwrap();
    let d = fresh(&store, &tmp);
    let stats = d.prime_from_open_bundle().unwrap();
    assert_eq!((stats.primed, stats.stale), (1, 1));
    let si = d.open("_0.si").unwrap();
    assert_eq!(&si[..], &data(250, 9)[..]);
}

#[test]
fn a_missing_or_damaged_bundle_leaves_everything_to_ranged_reads() {
    let (writer, store, tmp) = dir("bundle-damaged", 64 * 1024);
    put(&writer, "segments_1", &data(300, 1));
    let d = fresh(&store, &tmp);
    let stats = d.prime_from_open_bundle().unwrap();
    assert!(!stats.found);
    crate::open_bundle::write_open_bundle(&store, &bundled, 1 << 20).unwrap();
    let mut bytes = store.get(crate::open_bundle::OPEN_BUNDLE_NAME).unwrap()[..].to_vec();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    store
        .put(crate::open_bundle::OPEN_BUNDLE_NAME, bytes)
        .unwrap();
    let stats = d.prime_from_open_bundle().unwrap();
    assert!(!stats.found && stats.primed == 0);
    assert_eq!(&d.open("segments_1").unwrap()[..], &data(300, 1)[..]);
}

#[test]
fn opening_a_large_file_fetches_its_header_and_footer_pages_without_the_window() {
    if !crate::page_cache::demand_paging_available() {
        return;
    }
    let tmp = lucene_util::test_support::TempDir::new("bundle-headfoot");
    let cache = Arc::new(
        PageCache::new(PageCacheConfig {
            page_size: 64 * 1024,
            download_window: Some(1 << 20),
            disk_dir: Some(tmp.path().join("cache")),
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    let store = Counting::default();
    let d = CachedBlobDirectory::new(store.clone(), Arc::clone(&cache), "idx");
    put(&d, "_0.fdt", &data(4_000_000, 7));
    let fresh_cache = Arc::new(
        PageCache::new(PageCacheConfig {
            page_size: 64 * 1024,
            download_window: Some(1 << 20),
            disk_dir: Some(tmp.path().join("cache2")),
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    let d = CachedBlobDirectory::new(store.clone(), Arc::clone(&fresh_cache), "idx");
    let input = d.open("_0.fdt").unwrap();
    assert_eq!(input.len(), 4_000_000);
    let held = fresh_cache.disk_bytes();
    assert!(
        held <= 2 * 64 * 1024,
        "only the two end pages, not a window: {held}"
    );
}

#[test]
fn staged_ranges_serve_the_opening_reads_without_a_ranged_request() {
    let (d, store, _tmp) = dir("cached-blob-staged", 64 * 1024);
    let big = data(1_000_000, 3);
    put(&d, "_0.doc", &big);
    put(&d, "_0.si", &data(100, 5));
    let ranges_before = store.ranges.load(Ordering::Relaxed);
    // The writer sent the head and the tail of the large file and the
    // small one whole.
    let head = 256 * 1024;
    assert!(d.stage_range("_0.doc", 1_000_000, 0, &big[..head]));
    assert!(d.stage_range(
        "_0.doc",
        1_000_000,
        1_000_000 - head as u64,
        &big[1_000_000 - head..]
    ));
    assert!(d.stage_range("_0.si", 100, 0, &data(100, 5)));
    let names = ["_0.doc", "_0.si"].map(String::from);
    d.prefetch_files(&names).unwrap();
    assert_eq!(store.ranges.load(Ordering::Relaxed), ranges_before);
    let doc = d.open("_0.doc").unwrap();
    assert_eq!(doc[..16], big[..16]);
    assert_eq!(doc[big.len() - 16..], big[big.len() - 16..]);
    assert_eq!(d.open("_0.si").unwrap()[..], data(100, 5)[..]);
    #[cfg(target_os = "linux")]
    let paged = crate::paged_input::Pager::global().is_some_and(|p| p.supports(64 * 1024));
    #[cfg(not(target_os = "linux"))]
    let paged = false;
    if paged {
        assert_eq!(
            store.ranges.load(Ordering::Relaxed),
            ranges_before,
            "the opening pages came from the staged ranges"
        );
    } else {
        // Read-through needs the unstaged middle at open, before any access there.
        assert!(store.ranges.load(Ordering::Relaxed) > ranges_before);
    }
    // A page the ranges do not cover still comes from the store.
    assert_eq!(doc[500_005], big[500_005]);
    assert!(store.ranges.load(Ordering::Relaxed) > ranges_before);
}

#[test]
fn a_staged_range_for_another_length_is_ignored_and_forgetting_drops_it() {
    let (d, store, _tmp) = dir("cached-blob-staged-stale", 64 * 1024);
    let one = data(1_000, 6);
    put(&d, "_1.si", &one);
    let before = store.ranges.load(Ordering::Relaxed);
    assert!(d.stage_range("_1.si", 999, 0, &[9; 999]));
    d.prefetch_files(&["_1.si".to_string()]).unwrap();
    assert!(
        store.ranges.load(Ordering::Relaxed) > before,
        "stale length ignored"
    );
    assert_eq!(d.open("_1.si").unwrap()[..], one[..]);
}

#[test]
fn a_file_is_resident_when_the_disk_tier_holds_all_its_pages() {
    let (d, _store, _tmp) = dir("cached-blob-resident", 64 * 1024);
    put(&d, "_0.si", &data(100, 5));
    put(&d, "_0.doc", &data(300_000, 3));
    put(&d, "_1.si", &data(100, 6));
    assert!(!d.is_resident("_0.si").unwrap(), "nothing read yet");
    d.prefetch_files(&["_0.si".to_string()]).unwrap();
    assert!(d.is_resident("_0.si").unwrap());
    assert!(!d.is_resident("_1.si").unwrap(), "another file");
    assert!(!d.is_resident("_0.doc").unwrap(), "a large file not read");
    // A file read whole is resident.
    assert_eq!(d.open("_0.doc").unwrap()[..], data(300_000, 3)[..]);
    assert!(d.is_resident("_0.doc").unwrap());
    // A name that does not exist is an error, as for any open.
    assert!(d.is_resident("nope").is_err());
}

/// [`Counting`], with a version for every object: what a store whose
/// objects are written once reports.
#[derive(Clone, Default)]
struct CountingVersioned(Counting);

impl BlobStore for CountingVersioned {
    fn list(&self) -> Result<Vec<String>> {
        self.0.list()
    }
    fn get(&self, name: &str) -> Result<Input> {
        self.0.get(name)
    }
    fn get_range(&self, name: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        self.0.get_range(name, offset, len)
    }
    fn size(&self, name: &str) -> Result<u64> {
        self.0.size(name)
    }
    fn version(&self, name: &str) -> Result<Option<String>> {
        Ok(Some(format!("blob/{name}")))
    }
    fn list_with_sizes(&self) -> Result<Option<Vec<(String, u64)>>> {
        self.0.list_with_sizes()
    }
    fn put(&self, name: &str, bytes: Vec<u8>) -> Result<()> {
        self.0.put(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<()> {
        self.0.delete(name)
    }
}

#[test]
fn a_kept_tier_serves_a_restarted_cache_without_a_request() {
    let tmp = lucene_util::test_support::TempDir::new("cached-blob-kept");
    let config = PageCacheConfig {
        page_size: 64 * 1024,
        disk_dir: Some(tmp.path().join("cache")),
        disk_keep: Some("store-a".to_owned()),
        demand_paging: false,
        spill_min_bytes: None,
        ..PageCacheConfig::default()
    };
    let big = data(300_000, 3);
    let store = CountingVersioned::default();
    put(
        &CachedBlobDirectory::new(
            store.clone(),
            Arc::new(PageCache::new(PageCacheConfig::default()).unwrap()),
            "idx",
        ),
        "_0.doc",
        &big,
    );
    let unversioned = Counting::default();
    unversioned.put("_0.doc", big.clone()).unwrap();

    let cache = Arc::new(PageCache::new(config.clone()).unwrap());
    assert_eq!(
        cache.kept_tier().unwrap().empty_because.as_deref(),
        Some("no saved index")
    );
    let d = CachedBlobDirectory::new(store.clone(), Arc::clone(&cache), "idx");
    assert!(d.open("_0.doc").unwrap()[..] == big[..]);
    let plain = CachedBlobDirectory::new(unversioned.clone(), Arc::clone(&cache), "plain");
    assert!(plain.open("_0.doc").unwrap()[..] == big[..]);
    let saved = cache.save_disk(&is_versioned_key).unwrap().unwrap();
    assert_eq!(saved.bytes, 300_000, "only the versioned file's pages");
    drop((d, plain, cache));

    let fetched = store.0.ranges.load(Ordering::Relaxed);
    let cache = Arc::new(PageCache::new(config).unwrap());
    assert_eq!(cache.kept_tier().unwrap().bytes, 300_000);
    let d = CachedBlobDirectory::new(store.clone(), Arc::clone(&cache), "idx");
    assert!(d.open("_0.doc").unwrap()[..] == big[..]);
    assert_eq!(
        store.0.ranges.load(Ordering::Relaxed),
        fetched,
        "no ranged read"
    );
    assert_eq!(cache.stats().fetched_pages, 0);
    assert_eq!(cache.stats().disk_rejected_pages, 0);
    // A cache without a kept tier saves nothing.
    let plain = PageCache::new(PageCacheConfig::default()).unwrap();
    assert!(plain.save_disk(&is_versioned_key).unwrap().is_none());
    assert!(plain.kept_tier().is_none());
}

#[test]
fn only_keys_made_with_a_version_are_versioned() {
    assert!(is_versioned_key("ns\u{0}f\u{0}10\u{0}p\u{0}v3:abc"));
    assert!(!is_versioned_key("ns\u{0}f\u{0}10\u{0}p"));
    assert!(!is_versioned_key("ns\u{0}f\u{0}10\u{0}p\u{0}v4:abc"));
    assert!(!is_versioned_key("ns\u{0}f\u{0}10\u{0}p\u{0}v0:"));
    assert!(!is_versioned_key("ns\u{0}f\u{0}10\u{0}p\u{0}vx:abc"));
    assert!(!is_versioned_key("v3abc"));
}

/// Decodes a file by adding a constant to every byte, one unit per page.
/// The constant is no part of the file, so `named` says whether the decoder
/// tells it.
struct Add {
    n: u8,
    named: bool,
    unit: u64,
}

struct Adding(u8, UnitLayout);

impl PageCodec for Adding {
    fn layout(&self) -> UnitLayout {
        self.1
    }
    fn decode(&self, _: u64, stored: &[u8], out: &mut [u8]) -> Result<()> {
        for (o, s) in out.iter_mut().zip(stored) {
            *o = s.wrapping_add(self.0);
        }
        Ok(())
    }
}

impl PageDecoder for Add {
    fn identity(&self) -> Option<Cow<'static, str>> {
        self.named.then(|| format!("add {}", self.n).into())
    }
    fn codec(&self, _: &str, stored_len: u64, _: &dyn Directory) -> Result<Arc<dyn PageCodec>> {
        Ok(Arc::new(Adding(
            self.n,
            UnitLayout {
                origin: 0,
                stored_unit: self.unit,
                plain_unit: self.unit,
                plain_len: stored_len,
            },
        )))
    }
}

#[test]
fn a_file_open_through_one_decoder_is_not_shared_with_another() {
    let (d, _store, _tmp) = dir("cached-blob-decoders", 64 * 1024);
    let stored = data(300_000, 4);
    put(&d, "_0.doc", &stored);
    let plus = |n: u8| -> Vec<u8> { stored.iter().map(|b| b.wrapping_add(n)).collect() };
    let names = ["_0.doc".to_string()];
    for named in [false, true] {
        let add = |n| Add {
            n,
            named,
            unit: 4096,
        };
        let one = d.open_decoded("_0.doc", &add(1)).unwrap().unwrap();
        let two = d.open_decoded("_0.doc", &add(2)).unwrap().unwrap();
        assert!(one[..] == plus(1)[..], "named {named}");
        assert!(two[..] == plus(2)[..], "named {named}");
        drop((one, two));
        // Nor is the codec a prefetch through another decoder built.
        d.prefetch_files_decoded(&names, &add(3)).unwrap();
        let four = d.open_decoded("_0.doc", &add(4)).unwrap().unwrap();
        assert!(four[..] == plus(4)[..], "named {named}");
    }
    // Pages cut elsewhere are other pages.
    let wide = Add {
        n: 5,
        named: true,
        unit: 40_000,
    };
    let five = d.open_decoded("_0.doc", &wide).unwrap().unwrap();
    assert!(five[..] == plus(5)[..]);
}

#[test]
fn a_bundle_entry_of_a_replaced_object_is_not_used() {
    let tmp = lucene_util::test_support::TempDir::new("bundle-version");
    let store = Versioned::default();
    store.set("segments_1", data(300, 1), "v1");
    store.set("_0.si", data(200, 2), "v1");
    crate::open_bundle::write_open_bundle(&store, &bundled, 1 << 20).unwrap();
    // Replaced after the bundle, by content of the same length.
    store.set("_0.si", data(200, 9), "v2");
    let cache = cache_in(&tmp, PageCacheConfig::default());
    let d = CachedBlobDirectory::new(store, cache, "idx");
    let stats = d.prime_from_open_bundle().unwrap();
    assert_eq!((stats.primed, stats.stale), (1, 1));
    assert_eq!(&d.open("_0.si").unwrap()[..], &data(200, 9)[..]);
}

#[test]
fn a_commit_leaves_a_replaced_object_out_of_the_bundle() {
    let tmp = lucene_util::test_support::TempDir::new("bundle-version-commit");
    let store = Versioned::default();
    store.set("_0.si", data(200, 2), "v1");
    let d = CachedBlobDirectory::new(
        store.clone(),
        cache_in(&tmp, PageCacheConfig::default()),
        "idx",
    );
    let commit = |n: u32| {
        put(&d, &format!("pending_segments_{n}"), &data(300, 1));
        d.rename(&format!("pending_segments_{n}"), &format!("segments_{n}"))
            .unwrap();
        let bytes = store.get(crate::open_bundle::OPEN_BUNDLE_NAME).unwrap();
        crate::open_bundle::parse_open_bundle(&bytes)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };
    assert_eq!(commit(1), ["_0.si", "segments_1"]);
    store.set("_0.si", data(200, 9), "v2");
    assert_eq!(commit(2), ["segments_2"]);
}

#[test]
fn bytes_pushed_for_a_replaced_object_are_dropped() {
    let tmp = lucene_util::test_support::TempDir::new("staged-version");
    let store = Versioned::default();
    let (old, new) = (data(100, 1), data(100, 2));
    store.set("_0.si", old.clone(), "v1");
    let d = CachedBlobDirectory::new(
        store.clone(),
        cache_in(&tmp, PageCacheConfig::default()),
        "idx",
    );
    assert!(d.stage_range("_0.si", 100, 0, &old));
    assert_eq!(&d.open("_0.si").unwrap()[..], &old[..]);
    store.set("_0.si", new.clone(), "v2");
    assert_eq!(&d.open("_0.si").unwrap()[..], &new[..]);
}

/// A refused duplicate create leaves the file's deferred readers protected:
/// a delete still waits for them.
#[cfg(unix)]
#[test]
fn a_refused_create_keeps_deferred_readers_protected() {
    let config = PageCacheConfig {
        page_size: 4096,
        local_input_budget: 8192,
        ..PageCacheConfig::default()
    };
    let (dir, _store, _tmp) = spill_dir("cached-blob-refused-create", config);
    let dir = dir.with_deferred_local_inputs();
    let bytes = data(8192, 17);
    put(&dir, "_0.dhn", &bytes);
    let loader = dir.defer_local("_0.dhn", None).unwrap().unwrap();
    assert!(dir.create_output("_0.dhn").is_err());
    dir.delete_file("_0.dhn").unwrap();
    assert!(dir.pending_deletions().unwrap().contains("_0.dhn"));
    assert_eq!(&loader.load().unwrap()[..], bytes.as_slice());
}

/// A file moved onto a name still pending delete is not deleted with it.
#[test]
fn a_file_moved_onto_a_pending_name_stays() {
    let (dir, _store, _tmp) = dir("cached-blob-pending-name", 64 * 1024);
    let dir = dir.with_open_bundle(false);
    put(&dir, "_0.doc", b"old");
    put(&dir, "_0.tmp", b"new");
    let open = dir.open("_0.doc").unwrap();
    dir.delete_file("_0.doc").unwrap();
    assert!(dir.pending_deletions().unwrap().contains("_0.doc"));
    dir.rename("_0.tmp", "_0.doc").unwrap();
    drop(open);
    assert!(dir.pending_deletions().unwrap().is_empty());
    assert_eq!(&*dir.open("_0.doc").unwrap(), b"new");
}
