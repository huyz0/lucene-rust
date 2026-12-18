//! Local backing for exact scores over sparse fixed-width binary values.

#![cfg(target_os = "linux")]
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use lucene_index::document::{BinaryDocValuesField, Document, Store, StringField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::reader::segment::LocalFixedBinaryCursor;
use lucene_store::{
    BlobStore, CachedBlobDirectory, Directory, FsDirectory, InMemoryBlobStore, PageCache,
    PageCacheConfig,
};
use lucene_util::test_support::TempDir;

const DOCS: i32 = 2048;
const WIDTH: usize = 256;
const PAGE: usize = 4096;

fn fixture(compound: bool, minor: i32) -> InMemoryBlobStore {
    let temp = TempDir::new("local-binary-fixture");
    let dir = FsDirectory::open(&temp);
    let mut writer = IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor,
            bugfix: 0,
        },
    )
    .unwrap();
    writer.set_use_compound_file(compound);
    for id in 0..DOCS {
        let mut doc = Document::new();
        doc.add(StringField::new("id", id.to_string(), Store::No));
        doc.add(BinaryDocValuesField::new("other", vec![0; WIDTH]));
        if id % 2 == 0 {
            let mut bytes = vec![0; WIDTH];
            bytes[..4].copy_from_slice(&id.to_be_bytes());
            doc.add(BinaryDocValuesField::new("vector", bytes));
        }
        writer.add_fields_document(&doc).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let store = InMemoryBlobStore::new();
    let names = dir.list_all().unwrap();
    assert_eq!(names.iter().any(|name| name.ends_with(".cfs")), compound);
    for name in names {
        store.put(&name, dir.open(&name).unwrap().to_vec()).unwrap();
    }
    store
}

#[test]
fn sparse_binary_stages_only_its_column_in_loose_and_compound_segments() {
    if !lucene_store::demand_paging_available() {
        eprintln!("demand paging is unavailable");
        return;
    }
    for (compound, version) in [(false, 5), (true, 5), (false, 6), (true, 6)] {
        let store = fixture(compound, version);
        let temp = TempDir::new("local-binary-tier");
        let cache = Arc::new(
            PageCache::new(PageCacheConfig {
                disk_dir: Some(temp.to_path_buf()),
                disk_budget: 4 * PAGE as u64,
                local_input_budget: 1 << 20,
                page_size: PAGE,
                max_request: 4 * PAGE,
                download_window: Some(PAGE),
                ..PageCacheConfig::default()
            })
            .unwrap(),
        );
        let dir = CachedBlobDirectory::new(store, cache.clone(), "exact");
        let reader = DirectoryReader::open(&dir).unwrap();
        let segment = &reader.segment_readers()[0];
        assert_eq!(segment.max_doc, DOCS);
        let before = cache.stats();
        assert_eq!(before.local_input_bytes, 0);
        let column = segment
            .local_fixed_binary_column("vector")
            .unwrap()
            .unwrap();
        let staged = cache.stats();
        let payload = (DOCS as u64 / 2) * WIDTH as u64;
        assert!(staged.local_input_bytes >= payload);
        assert!(staged.local_input_bytes < payload + 2 * PAGE as u64);
        assert!(staged.requests > before.requests);
        let count = staged.requests;
        let verify = |values: &mut LocalFixedBinaryCursor<'_>| {
            for id in (0..DOCS).step_by(77) {
                let found = values.advance_exact(id).unwrap();
                assert_eq!(found, id % 2 == 0);
                if found {
                    assert_eq!(&values.binary_value()[..4], &id.to_be_bytes());
                    assert_eq!(values.binary_value().len(), WIDTH);
                }
            }
        };
        verify(&mut column.cursor());
        assert_eq!(
            cache.stats().requests,
            count,
            "local scoring fetched a page"
        );
        drop(column);
        let warm = segment
            .local_fixed_binary_column("vector")
            .unwrap()
            .unwrap();
        verify(&mut warm.cursor());
        assert_eq!(cache.stats().requests, count, "warm scoring fetched a page");
        drop(warm);
        drop(reader);
        assert_eq!(cache.stats().local_input_bytes, 0);
    }
}

#[test]
fn a_finished_exact_cursor_cannot_block_a_later_column() {
    if !lucene_store::demand_paging_available() {
        eprintln!("demand paging is unavailable");
        return;
    }
    let store = fixture(true, 6);
    let temp = TempDir::new("local-binary-quota");
    let cache = Arc::new(
        PageCache::new(PageCacheConfig {
            disk_dir: Some(temp.to_path_buf()),
            disk_budget: 4 * PAGE as u64,
            local_input_budget: (DOCS as u64) * (WIDTH as u64) + (4 * PAGE as u64),
            page_size: PAGE,
            max_request: 4 * PAGE,
            download_window: Some(PAGE),
            ..PageCacheConfig::default()
        })
        .unwrap(),
    );
    let dir = CachedBlobDirectory::new(store, cache, "exact-quota");
    let reader = DirectoryReader::open(&dir).unwrap();
    let segment = &reader.segment_readers()[0];

    let column = segment
        .local_fixed_binary_column("vector")
        .unwrap()
        .unwrap();
    {
        let mut active = column.cursor();
        assert!(active.advance_exact(2).unwrap());
        let error = segment.local_fixed_binary_column("other");
        assert!(matches!(
            error,
            Err(lucene_search::Error::Store(error)) if error.is_local_input_capacity()
        ));
        assert!(active.advance_exact(4).unwrap());
        assert_eq!(&active.binary_value()[..4], &4_i32.to_be_bytes());
        assert!(active.advance_exact(2).unwrap());
    }
    drop(column);

    let later = segment.local_fixed_binary_column("other").unwrap().unwrap();
    let mut values = later.cursor();
    assert!(values.advance_exact(1).unwrap());
    assert_eq!(values.binary_value(), &[0; WIDTH]);
}

#[test]
fn missing_and_non_binary_columns_are_absent_but_variable_width_is_an_error() {
    use lucene_index::document::NumericDocValuesField;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        lucene_index::merge_policy::upgrade::LATEST,
    )
    .unwrap();
    for bytes in [vec![1], vec![2, 3]] {
        let mut doc = Document::new();
        doc.add(NumericDocValuesField::new("rank", 42));
        doc.add(BinaryDocValuesField::new("payload", bytes));
        writer.add_fields_document(&doc).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let segment = &reader.segment_readers()[0];
    assert!(segment
        .local_fixed_binary_column("missing")
        .unwrap()
        .is_none());
    assert!(segment.local_fixed_binary_column("rank").unwrap().is_none());
    assert!(
        matches!(segment.local_fixed_binary_column("payload"),Err(lucene_search::Error::IllegalState(message)) if message.contains("fixed-width"))
    );
}
