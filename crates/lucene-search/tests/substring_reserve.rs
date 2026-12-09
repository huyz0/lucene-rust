//! The memory a substring field asks for: each block a query decompresses,
//! and the gram map a flush builds. A refusal fails the search or the flush;
//! a grant gives the same hits as no reserve, and every byte comes back.

#![allow(clippy::arithmetic_side_effects)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lucene_codecs::doc_values::Lucene90DocValuesFormat;
use lucene_codecs::substring::{with_write_reserve, Reserve};
use lucene_index::document::{BinaryDocValuesField, Document};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{SubstringKind, SubstringQuery};
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::query::{BooleanQuery, Clause};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const DOCS: usize = 400;

/// A reserve that counts what is held now, what it was asked for in all, and
/// the most held at once; `limit` refuses a request over it.
#[derive(Clone, Default)]
struct Meter {
    held: Arc<AtomicU64>,
    asked: Arc<AtomicU64>,
    peak: Arc<AtomicU64>,
}

struct Held(Arc<AtomicU64>, u64);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Ordering::SeqCst);
    }
}

impl Meter {
    fn reserve(&self, limit: u64) -> Reserve {
        let m = self.clone();
        Reserve::new(move |bytes| {
            m.asked.fetch_add(1, Ordering::SeqCst);
            if bytes > limit {
                return None;
            }
            let now = m.held.fetch_add(bytes, Ordering::SeqCst) + bytes;
            m.peak.fetch_max(now, Ordering::SeqCst);
            Some(Box::new(Held(Arc::clone(&m.held), bytes)))
        })
    }
}

fn version() -> LuceneVersion {
    LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    }
}

fn write(dir: &std::path::Path) -> Result<(), lucene_index::index_writer::Error> {
    let fs = FsDirectory::open(dir);
    let mut w = IndexWriter::open(&fs, Vec::new(), "Lucene104", version()).unwrap();
    w.set_doc_values_format_for_field("msg", Lucene90DocValuesFormat::rust_substring(3));
    for i in 0..DOCS {
        let mut doc = Document::new();
        doc.add(BinaryDocValuesField::new(
            "msg",
            format!("{i} connection timeout {}", i % 7).into_bytes(),
        ));
        w.add_fields_document(&doc).unwrap();
    }
    w.commit().map(|_| ())
}

fn count(dir: &std::path::Path, q: SubstringQuery) -> lucene_search::Result<u64> {
    let reader = DirectoryReader::open(&FsDirectory::open(dir)).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms: Vec<SegmentNorms<'_, '_>> = segments.iter().map(|_| None).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let query = BooleanQuery {
        must: vec![Clause::from(q)],
        ..BooleanQuery::default()
    };
    searcher.count(&query)
}

fn query() -> SubstringQuery {
    SubstringQuery::new("msg", SubstringKind::Contains, "timeout 3", false).unwrap()
}

#[test]
fn a_granted_query_finds_what_an_unreserved_one_does_and_gives_every_block_back() {
    let dir = TempDir::new("reserve");
    write(dir.path()).unwrap();
    let plain = count(dir.path(), query()).unwrap();
    assert!(plain > 0);
    let meter = Meter::default();
    let got = count(dir.path(), query().with_reserve(meter.reserve(u64::MAX))).unwrap();
    assert_eq!(got, plain);
    assert!(meter.asked.load(Ordering::SeqCst) > 1, "a block each");
    assert_eq!(meter.held.load(Ordering::SeqCst), 0, "all returned");
    // One block at a time: never more than a block's longest case.
    let one_block = lucene_codecs::substring::max_block_bytes(3) as u64;
    assert!(meter.peak.load(Ordering::SeqCst) <= one_block);
}

#[test]
fn a_refused_block_fails_the_search() {
    let dir = TempDir::new("reserve");
    write(dir.path()).unwrap();
    let meter = Meter::default();
    assert!(count(dir.path(), query().with_reserve(meter.reserve(0))).is_err());
    assert_eq!(meter.held.load(Ordering::SeqCst), 0);
}

#[test]
fn a_flush_asks_for_its_gram_map_and_gives_it_back() {
    let dir = TempDir::new("reserve");
    let meter = Meter::default();
    with_write_reserve(meter.reserve(u64::MAX), || write(dir.path())).unwrap();
    assert!(meter.asked.load(Ordering::SeqCst) >= 1);
    assert!(meter.peak.load(Ordering::SeqCst) > 0);
    assert_eq!(meter.held.load(Ordering::SeqCst), 0);
    assert!(count(dir.path(), query()).unwrap() > 0);
}

#[test]
fn a_refused_flush_fails_and_asks_nothing_after_the_scope() {
    let dir = TempDir::new("reserve");
    let meter = Meter::default();
    let refused = with_write_reserve(meter.reserve(0), || write(dir.path()));
    assert!(refused.is_err());
    assert_eq!(meter.held.load(Ordering::SeqCst), 0);
    // Outside the scope no reserve is asked.
    let asked = meter.asked.load(Ordering::SeqCst);
    let other = TempDir::new("reserve");
    write(other.path()).unwrap();
    assert_eq!(meter.asked.load(Ordering::SeqCst), asked);
}
