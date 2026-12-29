// Test code: see `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_store::{Directory, FsDirectory};
use lucene_util::test_support::TempDir;

use crate::buffered_updates::{DocValuesUpdate, Term};
use crate::document::{Document, LongPoint, NumericDocValuesField, Store, StringField};
use crate::index_writer::{Error, IndexWriter};
use crate::merge_policy::upgrade::LATEST;

fn open(dir: &dyn Directory) -> IndexWriter<'_> {
    IndexWriter::open(dir, Vec::new(), "Lucene104", LATEST).unwrap()
}

fn doc(id: &str) -> Document {
    let mut doc = Document::new();
    doc.add(StringField::new("id", id, Store::No));
    doc
}

fn add(w: &mut IndexWriter<'_>, id: &str) -> crate::index_writer::Result<()> {
    w.add_fields_document(&doc(id)).map(|_| ())
}

#[test]
fn a_document_removed_by_delete_all_leaves_room_for_another() {
    let tmp = TempDir::new("max-docs-delete-all");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    add(&mut w, "a").unwrap();
    w.commit().unwrap();
    w.set_max_docs(1);
    assert!(matches!(add(&mut w, "b"), Err(Error::TooManyDocs(1))));
    w.delete_all().unwrap();
    add(&mut w, "b").unwrap();
    assert!(matches!(add(&mut w, "c"), Err(Error::TooManyDocs(1))));
}

#[test]
fn a_document_restored_by_a_rollback_counts_again() {
    let tmp = TempDir::new("max-docs-rollback");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    add(&mut w, "a").unwrap();
    w.commit().unwrap();
    w.set_max_docs(1);
    w.delete_all().unwrap();
    add(&mut w, "b").unwrap();
    w.try_rollback().unwrap();
    assert!(matches!(add(&mut w, "c"), Err(Error::TooManyDocs(1))));
}

#[test]
fn documents_imported_from_another_index_are_counted() {
    let other = TempDir::new("max-docs-import-source");
    let source = FsDirectory::open(other.path());
    let mut from = open(&source);
    add(&mut from, "x").unwrap();
    add(&mut from, "y").unwrap();
    from.commit().unwrap();
    drop(from);
    for merged in [false, true] {
        let tmp = TempDir::new("max-docs-import");
        let dir = FsDirectory::open(tmp.path());
        let mut w = open(&dir);
        add(&mut w, "a").unwrap();
        w.commit().unwrap();
        w.set_max_docs(1);
        // Counts the documents before the import.
        assert!(matches!(add(&mut w, "c"), Err(Error::TooManyDocs(1))));
        w.set_max_docs(3);
        if merged {
            w.add_indexes_merged(&[&source]).unwrap();
        } else {
            w.add_indexes(&[&source]).unwrap();
        }
        assert!(
            matches!(add(&mut w, "c"), Err(Error::TooManyDocs(3))),
            "merged {merged}"
        );
    }
}

#[test]
fn a_fully_deleted_segment_leaves_room_and_keeps_its_generations() {
    let tmp = TempDir::new("max-docs-dropped");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    add(&mut w, "a").unwrap();
    w.commit().unwrap();
    w.set_max_docs(1);
    assert!(matches!(add(&mut w, "b"), Err(Error::TooManyDocs(1))));
    w.delete_documents_by_term(&[Term::new("id", "a")]).unwrap();
    drop(w.nrt_snapshot(true, true).unwrap());
    add(&mut w, "b").unwrap();

    let tmp = TempDir::new("generation-dropped");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    for id in ["a", "b", "c"] {
        add(&mut w, id).unwrap();
    }
    w.commit().unwrap();
    let delete = |w: &mut IndexWriter<'_>, ids: &[&str]| {
        let terms: Vec<Term> = ids.iter().map(|id| Term::new("id", *id)).collect();
        w.delete_documents_by_term(&terms).unwrap();
        let snapshot = w.nrt_snapshot(true, true).unwrap();
        snapshot.segment_infos.segments.first().map(|s| s.del_gen)
    };
    let first = delete(&mut w, &["a"]).unwrap();
    assert_eq!(delete(&mut w, &["b", "c"]), None, "dropped");
    w.try_rollback().unwrap();
    let second = delete(&mut w, &["b"]).unwrap();
    assert!(second > first, "{second} names other deletes than {first}");
}

#[test]
fn a_soft_delete_count_is_not_taken_from_before_a_rollback() {
    let tmp = TempDir::new("soft-count-rollback");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    w.enable_explicit_documents().unwrap();
    w.register_field(
        FieldInfo::new("soft", 0)
            .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
            .with_soft_deletes_field(true),
    )
    .unwrap();
    for id in ["a", "b", "c"] {
        add(&mut w, id).unwrap();
    }
    w.commit().unwrap();
    let soft = DocValuesUpdate::Numeric {
        term: Term::new("id", "a"),
        field: "soft".to_string(),
        value: Some(1),
    };
    w.soft_update_fields_documents(Term::new("id", "a"), &[doc("d")], &[soft])
        .unwrap();
    assert_eq!(w.commit().unwrap().segments[0].soft_del_count, 1);
    w.delete_documents_by_term(&[Term::new("id", "a")]).unwrap();
    w.prepare_commit().unwrap();
    w.try_rollback().unwrap();
    w.delete_documents_by_term(&[Term::new("id", "b")]).unwrap();
    assert_eq!(w.commit().unwrap().segments[0].soft_del_count, 1);
    for r in crate::check_index::check_directory(&dir).unwrap() {
        assert!(r.all_passed(), "{:?}", r.failures());
    }
}

#[test]
fn an_update_refuses_a_field_that_is_more_than_its_doc_values() {
    let tmp = TempDir::new("dv-only-update");
    let dir = FsDirectory::open(tmp.path());
    let mut w = open(&dir);
    let mut d = doc("a");
    d.add(LongPoint::new("n", &[1]).unwrap());
    d.add(NumericDocValuesField::new("n", 1));
    d.add(NumericDocValuesField::new("alone", 1));
    d.add(StringField::new("s", "1", Store::No));
    d.add(NumericDocValuesField::new("s", 1));
    w.add_fields_document(&d).unwrap();
    w.commit().unwrap();
    for (field, also) in [("n", "points"), ("s", "postings")] {
        let e = w
            .update_numeric_doc_value(Term::new("id", "a"), field, 2)
            .unwrap_err();
        assert!(e.to_string().contains(also), "{e}");
    }
    w.update_numeric_doc_value(Term::new("id", "a"), "alone", 2)
        .unwrap();
    let vector = FieldInfo {
        vector_dimension: 2,
        index_options: IndexOptions::None,
        ..FieldInfo::new("v", 9)
    };
    let e = super::super::add_checks::doc_values_only(&vector).unwrap_err();
    assert!(e.to_string().contains("vectors"), "{e}");
}
