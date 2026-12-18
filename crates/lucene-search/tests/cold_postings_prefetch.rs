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
const PAGE: usize = 4096;

// A pager can be present while this fixture's 4 KiB pages are unsupported.
// In that case the directory reads through the cache and has no cold pages.
fn supports_fixture_pages() -> bool {
    #[cfg(target_os = "linux")]
    {
        lucene_store::paged_input::Pager::global().is_some_and(|pager| pager.supports(PAGE))
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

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
    if !supports_fixture_pages() {
        eprintln!("4 KiB demand paging is unavailable");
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
            page_size: PAGE,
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

#[test]
fn a_phrase_prefetch_warms_the_first_doc_and_position_pages() {
    use lucene_search::prefetch::prefetch_query;
    use lucene_search::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
    use lucene_store::is_resident;

    if !supports_fixture_pages() {
        return;
    }
    // Keep the dictionary small enough to be resident at open. Sparse
    // postings and variable positions put the middle terms on cold pages.
    let store = InMemoryBlobStore::default();
    {
        let dir = BlobDirectory::new(store.clone());
        let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        writer.set_use_compound_file(false);
        for doc in 0..1200 {
            let mut d = Document::new();
            let mut text = (0..160)
                .filter(|i| (i * 37 + doc * 17 + doc * i) % 11 < 5)
                .map(|i| format!("w{i:03}"))
                .collect::<Vec<_>>()
                .join(" ");
            if doc == 0 {
                text.push_str(" singleton");
            }
            d.add(TextField::new("body", text, Store::No));
            writer.add_fields_document(&d).unwrap();
        }
        writer.commit().unwrap();
    }
    let cache = PageCache::new(PageCacheConfig {
        page_size: PAGE,
        download_window: Some(PAGE),
        spill_min_bytes: None,
        ..PageCacheConfig::default()
    })
    .unwrap();
    let dir = CachedBlobDirectory::new(store, Arc::new(cache), "phrase");
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let segment = &segments[0];
    let field = segment.fields.field("body").unwrap();
    let meta = field.term_metadata(b"w080").unwrap().unwrap();
    let first_doc = &segment.doc_in.unwrap().bytes()[meta.doc_start_fp as usize..][..1];
    let first_pos = &segment.pos_in.unwrap().bytes()[meta.pos_start_fp as usize..][..1];
    assert!(!is_resident(first_doc));
    assert!(!is_resident(first_pos));
    let query = BooleanQuery::new().with_must([
        Clause::Phrase(PhraseQuery::new("body", ["w080", "w081"])),
        Clause::Term(TermQuery::new("body", "singleton")),
        Clause::Term(TermQuery::new("body", "absent")),
        Clause::Term(TermQuery::new("missing", "w080")),
    ]);
    // An input that is not open must neither be touched nor prevent
    // prefetching the other stream.
    let mut docs_only = opened.as_open_segments();
    docs_only[0].pos_in = None;
    prefetch_query(&docs_only, &query).unwrap();
    assert!(is_resident(first_doc));
    assert!(!is_resident(first_pos));
    let mut positions_only = opened.as_open_segments();
    positions_only[0].doc_in = None;
    prefetch_query(&positions_only, &query).unwrap();
    assert!(is_resident(first_pos));
}

#[test]
fn only_watched_range_reads_contribute_to_the_prefetch_counters() {
    let store = Slow::default();
    let observer = store.clone();
    store.put("postings", b"abcdefgh".to_vec()).unwrap();
    assert_eq!(observer.list().unwrap(), ["postings"]);
    assert_eq!(observer.size("postings").unwrap(), 8);
    assert_eq!(observer.get_range("postings", 0, 2).unwrap(), b"ab");
    store.watching.store(1, Ordering::SeqCst);
    assert_eq!(&*observer.get("postings").unwrap(), b"abcdefgh");
    assert_eq!(store.reads.load(Ordering::SeqCst), 0);
    assert_eq!(observer.get_range("postings", 2, 3).unwrap(), b"cde");
    assert_eq!(store.reads.load(Ordering::SeqCst), 1);
    assert_eq!(store.peak.load(Ordering::SeqCst), 1);
    assert_eq!(store.in_flight.load(Ordering::SeqCst), 0);
    store.delete("postings").unwrap();
    assert!(observer.list().unwrap().is_empty());
    assert!(observer.get("postings").is_err());
}
