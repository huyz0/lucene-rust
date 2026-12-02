//! A first search over a cold reader read by range: the postings files'
//! headers and footers, which `open_segments` checks once a segment, are
//! fetched for every segment at once rather than one segment after another.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use lucene_index::document::{Document, Store, TextField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::{
    BlobDirectory, BlobStore, CachedBlobDirectory, InMemoryBlobStore, Input, PageCache,
    PageCacheConfig, Result,
};

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};
const SEGMENTS: usize = 6;

/// A store whose ranged reads each take a while, recording the most in
/// flight at once while `watching` is set.
#[derive(Clone, Default)]
struct Slow {
    inner: InMemoryBlobStore,
    watching: Arc<AtomicUsize>,
    in_flight: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
}

impl BlobStore for Slow {
    fn list(&self) -> Result<Vec<String>> {
        self.inner.list()
    }
    fn get(&self, name: &str) -> Result<Input> {
        self.inner.get(name)
    }
    fn get_range(&self, name: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        if self.watching.load(Ordering::SeqCst) == 1 {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(30));
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
        }
        self.inner.get_range(name, offset, len)
    }
    fn size(&self, name: &str) -> Result<u64> {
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

#[test]
fn a_cold_first_search_checks_every_segment_s_postings_in_one_round() {
    if !lucene_store::demand_paging_available() {
        eprintln!("no userfaultfd here: postings are read whole, nothing to prefetch");
        return;
    }
    let store = Slow::default();
    {
        let dir = BlobDirectory::new(store.inner.clone());
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        // Compound, as most segments are: the open checks the `.cfs`'s own
        // ends, not the postings files' inside it.
        w.set_use_compound_file(true);
        for s in 0..SEGMENTS {
            for i in 0..40_000 {
                let mut d = Document::new();
                let n = s * 40_000 + i;
                d.add(TextField::new(
                    "body",
                    format!("alpha w{} u{} v{}", n % 7, n % 131, n % 1009),
                    Store::No,
                ));
                w.add_fields_document(&d).unwrap();
            }
            w.commit().unwrap();
        }
    }
    let cache = Arc::new(
        PageCache::new(PageCacheConfig {
            page_size: 4096,
            spill_min_bytes: None,
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    let dir = CachedBlobDirectory::new(store.clone(), cache, "idx");
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(reader.segment_readers().len(), SEGMENTS);
    store.watching.store(1, Ordering::SeqCst);
    let opened = reader.open_segments().unwrap();
    store.watching.store(0, Ordering::SeqCst);
    assert_eq!(opened.as_open_segments().len(), SEGMENTS);
    let (reads, peak) = (
        store.reads.load(Ordering::SeqCst),
        store.peak.load(Ordering::SeqCst),
    );
    // The batch fetches the pages validation would fault, no more: one
    // ranged read a segment, as one segment after another costs.
    assert_eq!(reads, SEGMENTS, "{reads} ranged reads");
    // One segment after another would never have two reads in flight.
    assert!(
        peak >= SEGMENTS / 2,
        "at most {peak} of {reads} reads in flight at once"
    );
}
