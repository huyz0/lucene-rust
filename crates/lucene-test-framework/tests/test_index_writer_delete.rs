//! Lucene's `TestIndexWriterDelete`, the cases that need a limited disk:
//! `testDeletesOnDiskFull` and the delete half of `testUpdatesOnDiskFull`.
//! Whatever the free space, a commit that applies buffered deletes either
//! fails and leaves the previous commit as it was, or succeeds with every
//! delete applied: never a half-applied set.

use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_index::buffered_updates::Term;
use lucene_index::check_index::check_directory;
use lucene_index::index_writer::IndexWriter;
use lucene_index::merge_policy::log::LogDocMergePolicy;
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::{ByteBuffersDirectory, Directory};
use lucene_test_framework::store::mock_directory_wrapper::MockDirectoryWrapper;
use lucene_util::java_random::JavaRandom;
use std::sync::Arc;

const DOCS: usize = 120;

fn open(dir: &dyn Directory) -> IndexWriter<'_> {
    let content = FieldInfo {
        index_options: IndexOptions::DocsAndFreqsAndPositions,
        ..FieldInfo::new("content", 0)
    };
    let mut writer = IndexWriter::open(dir, vec![content], "Lucene104", LATEST).unwrap();
    writer.set_postings_field(Some("content")).unwrap();
    writer
}

fn doc(i: usize) -> Document {
    Document {
        fields: vec![StoredField {
            field_number: 0,
            value: FieldValue::String(format!("w{i}")),
        }],
    }
}

fn live_docs(dir: &dyn Directory) -> i32 {
    for result in check_directory(dir).unwrap() {
        assert!(result.all_passed(), "corrupt: {:?}", result.failures());
    }
    DirectoryReader::open(dir).unwrap().num_docs()
}

/// `testDeletesOnDiskFull`: the free space is raised until the deletes fit.
#[test]
fn deletes_on_disk_full() {
    let mut seed = 0;
    let mut failed_once = false;
    let mut succeeded_once = false;
    for extra in (0..40).map(|i| i * 256) {
        seed += 1;
        let dir =
            MockDirectoryWrapper::new(&mut JavaRandom::new(seed), ByteBuffersDirectory::new());
        dir.set_assert_no_unreferenced_files_on_close(false);
        {
            let mut writer = open(&dir);
            for i in 0..DOCS {
                writer.add_document(doc(i)).unwrap();
            }
            writer.commit().unwrap();
        }
        assert_eq!(live_docs(&dir), DOCS as i32);
        let start_size = dir.size_in_bytes().unwrap();
        dir.set_max_size_in_bytes(start_size + extra);

        let mut writer = open(&dir);
        let deletes: Vec<Term> = (0..DOCS)
            .step_by(2)
            .map(|i| Term::new("content", format!("w{i}").as_bytes()))
            .collect();
        let outcome = writer
            .delete_documents_by_term(&deletes)
            .and_then(|_| writer.commit().map(|_| ()));
        dir.set_max_size_in_bytes(0);
        match outcome {
            Ok(()) => {
                succeeded_once = true;
                drop(writer);
                assert_eq!(live_docs(&dir), (DOCS / 2) as i32, "free space {extra}");
            }
            Err(_) => {
                failed_once = true;
                writer.rollback();
                drop(writer);
                assert_eq!(live_docs(&dir), DOCS as i32, "free space {extra}");
            }
        }
    }
    assert!(
        failed_once,
        "no disk size was small enough to fail the commit"
    );
    assert!(succeeded_once, "no disk size was large enough to commit");
}

/// `testOnlyDeletesTriggersMergeOnClose` / `...OnFlush`: deleting documents
/// alone, with nothing new to flush, still lets the merge policy see the
/// segments the deletes shrank, so they merge into one.
#[test]
fn only_deletes_trigger_a_merge() {
    let dir = ByteBuffersDirectory::new();
    let mut writer = open(&dir);
    writer.set_max_buffered_docs(2).unwrap();
    let mut policy = LogDocMergePolicy::new();
    policy.set_min_merge_docs(1);
    writer.set_pluggable_merge_policy(Some(Arc::new(policy)));
    for i in 0..38 {
        writer.add_document(doc(i)).unwrap();
    }
    writer.commit().unwrap();
    let before = writer.segment_infos().segments.len();
    assert!(
        before > 1,
        "the buffer limit should have made several segments"
    );
    for i in 0..18 {
        writer
            .delete_documents_by_term(&[Term::new("content", format!("w{i}").as_bytes())])
            .unwrap();
    }
    // Lucene merges on close; here the writer's close is a commit
    writer.commit().unwrap();
    let after = writer.segment_infos().segments.len();
    drop(writer);
    assert_eq!(live_docs(&dir), 20);
    assert_eq!(
        after, 1,
        "{before} segments before, {after} after the deletes"
    );
}
