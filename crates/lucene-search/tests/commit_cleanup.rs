use std::sync::Arc;

use lucene_index::document::{Document, Store, StringField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::merge_policy::log::LogDocMergePolicy;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::{ByteBuffersDirectory, Directory, FsDirectory};
use lucene_util::test_support::TempDir;

const ACTIVE_PENDING: &str = "pending_segments_2";

fn writer_with_buffered_document(dir: &dyn Directory) -> IndexWriter<'_> {
    let mut writer = IndexWriter::open(
        dir,
        Vec::new(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )
    .unwrap();
    let document = |id: &str| {
        let mut doc = Document::new();
        doc.add(StringField::new("id", id, Store::Yes));
        doc
    };
    writer.add_fields_document(&document("old")).unwrap();
    writer.commit().unwrap();
    writer.add_fields_document(&document("new")).unwrap();
    writer
}

fn assert_visible(dir: &dyn Directory, docs: i32, new_frequency: i64) {
    let reader = DirectoryReader::open(dir).unwrap();
    assert_eq!(reader.num_docs(), docs);
    assert_eq!(reader.doc_freq("id", b"old").unwrap(), 1);
    assert_eq!(reader.doc_freq("id", b"new").unwrap(), new_frequency);
}

fn assert_publish_after_cleanup(dir: &dyn Directory) {
    let mut writer = writer_with_buffered_document(dir);
    writer.prepare_commit().unwrap();
    let orphans = ["pending_segments_1", "_ff.fdt"];
    for name in orphans {
        dir.create_output(name).unwrap().close().unwrap();
    }

    writer.delete_unused_files().unwrap();
    let files = dir.list_all().unwrap();
    for name in orphans {
        assert!(
            !files.iter().any(|file| file == name),
            "{name} survived cleanup"
        );
    }
    assert!(files.iter().any(|file| file == ACTIVE_PENDING));
    assert_visible(dir, 1, 0);

    writer.finish_commit().unwrap();
    assert_visible(dir, 2, 1);
}

#[test]
fn cleanup_preserves_the_prepared_commit_for_publication() {
    assert_publish_after_cleanup(&ByteBuffersDirectory::new());
    let temp = TempDir::new("commit-cleanup");
    assert_publish_after_cleanup(&FsDirectory::open(temp.path()));
}

#[test]
fn rollback_reclaims_the_prepared_commit_after_cleanup() {
    let dir = ByteBuffersDirectory::new();
    let mut writer = writer_with_buffered_document(&dir);
    writer.prepare_commit().unwrap();
    writer.delete_unused_files().unwrap();
    assert!(dir
        .list_all()
        .unwrap()
        .iter()
        .any(|file| file == ACTIVE_PENDING));

    writer.try_rollback().unwrap();
    assert!(!dir
        .list_all()
        .unwrap()
        .iter()
        .any(|file| file == ACTIVE_PENDING));
    assert_visible(&dir, 1, 0);
}

#[test]
fn nrt_delete_after_prepare_reaches_only_the_next_commit() {
    let dir = ByteBuffersDirectory::new();
    let mut writer = writer_with_buffered_document(&dir);
    let snapshot = writer.nrt_snapshot(true, true).unwrap();
    writer.prepare_commit().unwrap();
    // Without the deferred delete, the two segments are candidates for a merge.
    let mut merge_policy = LogDocMergePolicy::new();
    merge_policy.set_merge_factor(2).unwrap();
    writer.set_pluggable_merge_policy(Some(Arc::new(merge_policy)));

    assert!(writer
        .try_delete_document(&snapshot.segment_infos, 1)
        .unwrap()
        .is_some());
    drop(snapshot);
    writer.delete_unused_files().unwrap();
    assert_visible(&dir, 1, 0);

    let published = writer.finish_commit().unwrap();
    let reopened = DirectoryReader::open(&dir).unwrap();
    assert_eq!(published.id, reopened.segment_infos.id);
    assert_eq!(published.generation, reopened.segment_infos.generation);
    assert_eq!(
        published.segments.len(),
        reopened.segment_infos.segments.len()
    );
    assert_visible(&dir, 2, 1);
    writer.commit().unwrap();
    assert_visible(&dir, 1, 0);
}
