//! Lucene's `TestIndexWriterExceptions`, the cases that need only a writer
//! and a failing directory: random I/O exceptions while indexing and
//! committing, failures at a chosen file operation, and what an index looks
//! like after each. The property throughout is Lucene's: a failure surfaces
//! as an error, never corrupts the index, and never loses a commit that
//! succeeded.

use std::sync::Arc;

use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_index::check_index::check_directory;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::{ByteBuffersDirectory, Directory};
use lucene_test_framework::store::base_lock_factory::{add_doc, open_writer};
use lucene_test_framework::store::mock_directory_wrapper::{
    is_injected_io_exception, FailOn, FailureOp, MockDirectoryWrapper,
};
use lucene_util::java_random::JavaRandom;

fn mock(seed: i64) -> MockDirectoryWrapper {
    let mock = MockDirectoryWrapper::new(&mut JavaRandom::new(seed), ByteBuffersDirectory::new());
    mock.set_assert_no_unreferenced_files_on_close(false);
    mock
}

/// Number of documents a reader of the directory's last commit sees, after
/// checking every segment of that commit.
fn committed_docs(dir: &dyn Directory) -> i32 {
    if !dir
        .list_all()
        .unwrap()
        .iter()
        .any(|name| name.starts_with("segments_"))
    {
        return 0;
    }
    for result in check_directory(dir).expect("segments file must be readable") {
        assert!(
            result.all_passed(),
            "index is corrupt: {:?}",
            result.failures()
        );
    }
    DirectoryReader::open(dir).unwrap().num_docs()
}

/// `testRandomExceptions`: documents are added and committed while every
/// file operation may fail at random. Any failure is tolerated, but the
/// directory must still open, check clean, and hold at least every document
/// a successful commit reported.
#[test]
fn random_exceptions() {
    let mut total_failures = 0;
    for seed in 0..8 {
        let dir = mock(seed);
        let mut random = JavaRandom::new(seed + 100);
        let mut added = 0;
        let mut durable = 0;
        let mut failures = 0;
        for round in 0..6 {
            dir.set_random_io_exception_rate(0.0);
            let mut writer = match open_writer(&dir) {
                Ok(w) => w,
                Err(e) => panic!("open without faults must succeed: {e:?}"),
            };
            dir.set_random_io_exception_rate(0.02 + 0.03 * f64::from(round % 3));
            let batch = 1 + random.next_int_bounded(40);
            let mut batch_added = 0;
            let mut failed = false;
            for _ in 0..batch {
                if writer
                    .add_document(Document {
                        fields: vec![StoredField {
                            field_number: 0,
                            value: FieldValue::String("aaa".to_string()),
                        }],
                    })
                    .is_err()
                {
                    failed = true;
                    break;
                }
                batch_added += 1;
            }
            let committed = !failed && writer.commit().is_ok();
            dir.set_random_io_exception_rate(0.0);
            if committed {
                added += batch_added;
                durable = added;
            } else {
                failures += 1;
                writer.rollback();
                added = durable;
            }
            drop(writer);
            assert_eq!(committed_docs(&dir), durable, "seed {seed} round {round}");
        }
        total_failures += failures;
    }
    assert!(
        total_failures > 0,
        "no injected failure ever reached the writer"
    );
}

/// `testExceptionDuringSync` / `testExceptionsDuringCommit`: a failure in
/// `sync` or in publishing the `segments_N` fails the commit and leaves the
/// previous commit intact; after a rollback a later commit succeeds.
#[test]
fn failure_during_commit_keeps_the_previous_commit() {
    let mut reached = Vec::new();
    for (label, op) in [
        ("sync", FailureOp::Sync),
        ("rename", FailureOp::Rename),
        ("sync metadata", FailureOp::SyncMetaData),
    ] {
        let dir = mock(1);
        {
            let mut writer = open_writer(&dir).unwrap();
            for _ in 0..3 {
                add_doc(&mut writer);
            }
            writer.commit().unwrap();
            for _ in 0..4 {
                add_doc(&mut writer);
            }
            let fail = FailOn::once(move |ctx| ctx.op == op);
            dir.fail_on(Arc::clone(&fail) as Arc<_>);
            let result = writer.commit();
            if fail.fired() == 0 {
                // this directory never reaches that operation on commit
                continue;
            }
            reached.push(label);
            let err = result.expect_err(label);
            assert!(is_injected_io_exception(&err), "{label}: {err:?}");
            assert_eq!(committed_docs(&dir), 3, "{label}: previous commit lost");
            // As in Lucene, a commit that failed after it was prepared is
            // abandoned with `rollback`; the index goes on from the last
            // commit.
            writer.rollback();
        }
        let mut writer = open_writer(&dir).unwrap();
        for _ in 0..4 {
            add_doc(&mut writer);
        }
        writer.commit().unwrap_or_else(|e| panic!("{label}: {e:?}"));
        drop(writer);
        assert_eq!(committed_docs(&dir), 7, "{label}");
    }
    assert!(reached.contains(&"sync"), "{reached:?}");
}

/// `testExceptionJustBeforeFlush`: a failure creating a segment file while
/// flushing fails the flush; after the rollback the index still opens and
/// holds only what was committed.
#[test]
fn failure_creating_a_flush_file() {
    let dir = mock(2);
    let mut writer = open_writer(&dir).unwrap();
    for _ in 0..2 {
        add_doc(&mut writer);
    }
    writer.commit().unwrap();
    for _ in 0..5 {
        add_doc(&mut writer);
    }
    let fail = FailOn::once(|ctx| ctx.op == FailureOp::CreateOutput && ctx.name.starts_with("_"));
    dir.fail_on(Arc::clone(&fail) as Arc<_>);
    let flushed = writer.flush();
    assert_eq!(fail.fired(), 1, "the flush must create a segment file");
    let err = flushed.expect_err("flush");
    assert!(is_injected_io_exception(&err), "{err:?}");
    writer.rollback();
    drop(writer);
    assert_eq!(committed_docs(&dir), 2);
    let mut writer = open_writer(&dir).unwrap();
    add_doc(&mut writer);
    writer.commit().unwrap();
    drop(writer);
    assert_eq!(committed_docs(&dir), 3);
}
