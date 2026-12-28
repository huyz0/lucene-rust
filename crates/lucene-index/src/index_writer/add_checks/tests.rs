#![cfg(test)]
// Test fixtures' own arithmetic; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

//! What the writer's public calls promise about the state they leave: which
//! documents a call reaches, what is refused before anything is buffered,
//! and what a policy is told.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::norms;
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_store::directory::{Directory, FsDirectory};
use lucene_util::test_support::TempDir;

use super::super::*;
use crate::document;
use crate::merge_policy::api;
use crate::merge_policy::{MergeContext, MergePolicy, MergeSegment, MergeTrigger};
use crate::segment_info::LuceneVersion;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

const ID: i32 = 0;
const SOFT: i32 = 1;
const SEQ: i32 = 2;
const MAX: usize = 32766;

fn columned(name: &str, number: i32, dv: DocValuesType) -> FieldInfo {
    FieldInfo::new(name, number).with_doc_values(dv, DocValuesSkipIndexType::None, -1)
}

/// A writer of explicit documents: `_id`, a soft-deletes marker of type
/// `marker` and `_seq_no`.
fn explicit(dir: &FsDirectory, marker: DocValuesType) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    w.register_field(
        FieldInfo::new("_id", ID)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true),
    )
    .unwrap();
    w.register_field(columned("__soft_deletes", SOFT, marker).with_soft_deletes_field(true))
        .unwrap();
    w.register_field(columned("_seq_no", SEQ, DocValuesType::Numeric))
        .unwrap();
    w.set_max_full_flush_merge_wait_millis(0);
    w
}

fn number(field_number: i32, v: i64) -> StoredField {
    StoredField {
        field_number,
        value: FieldValue::Long(v),
    }
}

/// `_id` "d{i}", `_seq_no` i, marked soft-deleted when `dead`.
fn row(i: i64, dead: bool) -> ExplicitDocument {
    let id = format!("d{i}");
    let mut doc_values = vec![number(SEQ, i)];
    if dead {
        doc_values.push(number(SOFT, 1));
    }
    ExplicitDocument {
        stored: vec![StoredField {
            field_number: ID,
            value: FieldValue::String(id.clone()),
        }],
        fields: ExplicitFields {
            inverted: vec![InvertedField {
                field_number: ID,
                terms: vec![InvertedTerm {
                    term: id.into_bytes(),
                    freq: 1,
                    positions: Vec::new(),
                    offsets: Vec::new(),
                    payloads: Vec::new(),
                }]
                .into(),
                norm: None,
            }],
            doc_values,
            ..ExplicitFields::default()
        },
    }
}

fn id(i: i64) -> Term {
    Term::new("_id", format!("d{i}").into_bytes())
}

fn mark(i: i64, value: Option<i64>) -> DocValuesUpdate {
    DocValuesUpdate::Numeric {
        term: id(i),
        field: "__soft_deletes".to_string(),
        value,
    }
}

fn max_docs(w: &IndexWriter<'_>, dir: &FsDirectory) -> Vec<i32> {
    let segments = &w.segment_infos().segments;
    segments
        .iter()
        .map(|sci| {
            let si = dir.open(&format!("{}.si", sci.segment_name)).unwrap();
            let si = segment_info::parse(&si, &sci.segment_id).unwrap();
            si.doc_count
        })
        .collect()
}

fn soft_counts(w: &IndexWriter<'_>) -> Vec<i32> {
    let segments = &w.segment_infos().segments;
    segments.iter().map(|s| s.soft_del_count).collect()
}

fn text(field_number: i32, s: &str) -> StoredField {
    StoredField {
        field_number,
        value: FieldValue::String(s.to_string()),
    }
}

/// `PendingSoftDeletes` hides a soft-deleted document from later packets'
/// doc-values updates: its mark is not taken back and its segment is not
/// written again. Within one packet the last update decides.
#[test]
fn doc_values_updates_do_not_reach_soft_deleted_documents() {
    let tmp = TempDir::new("contract-soft-mask");
    let dir = FsDirectory::open(tmp.path());
    let mut w = explicit(&dir, DocValuesType::Numeric);
    w.add_explicit_documents(vec![row(0, true)]).unwrap();
    w.add_explicit_documents(vec![row(1, false)]).unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [1]);
    w.update_doc_values(id(0), &[mark(0, None)]).unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [1], "an added mark stays");

    // Two versions of `d1`: the second update finds only the live one.
    w.soft_update_explicit_documents(id(1), vec![row(1, false)], &[mark(1, Some(1))])
        .unwrap();
    w.commit().unwrap();
    let first = w.segment_infos().segments[0].doc_values_gen;
    assert_eq!(soft_counts(&w), [2, 0]);
    w.soft_update_explicit_documents(id(1), vec![row(1, false)], &[mark(1, Some(1))])
        .unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [2, 1, 0]);
    assert_eq!(w.segment_infos().segments[0].doc_values_gen, first);

    // One packet: marked, then taken back.
    w.update_doc_values(id(1), &[mark(1, Some(1))]).unwrap();
    w.update_doc_values(id(1), &[mark(1, None)]).unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [2, 1, 0]);

    // Two packets applied together: the second does not see the document.
    w.update_doc_values(id(1), &[mark(1, Some(1))]).unwrap();
    w.add_explicit_documents(vec![row(5, false)]).unwrap();
    w.flush().unwrap();
    w.update_doc_values(id(1), &[mark(1, None)]).unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [2, 1, 1, 0]);
}

/// A document added with a mark in the same buffer is as unreachable as a
/// flushed one.
#[test]
fn a_buffered_mark_is_not_taken_back() {
    let tmp = TempDir::new("contract-buffered-mark");
    let dir = FsDirectory::open(tmp.path());
    let mut w = explicit(&dir, DocValuesType::Numeric);
    w.add_explicit_documents(vec![row(0, true), row(1, false)])
        .unwrap();
    w.update_doc_values(id(0), &[mark(0, None)]).unwrap();
    w.commit().unwrap();
    assert_eq!(soft_counts(&w), [1]);
}

/// Java's soft-delete count takes any doc-values type of the marker, and a
/// retention merge drops what it marks.
#[test]
fn a_sorted_numeric_marker_counts_and_is_reclaimed() {
    let tmp = TempDir::new("contract-sorted-numeric-marker");
    let dir = FsDirectory::open(tmp.path());
    let mut w = explicit(&dir, DocValuesType::SortedNumeric);
    for i in [0, 2] {
        let mut twice = row(i, true);
        twice.fields.doc_values.push(number(SOFT, 7));
        w.add_explicit_documents(vec![twice, row(i + 1, false)])
            .unwrap();
        w.commit().unwrap();
    }
    assert_eq!(soft_counts(&w), [1, 1]);
    w.set_soft_deletes_retention(Some(SoftDeletesRetention {
        seq_no_field: "_seq_no".to_string(),
        min_retained_seq_no: 100,
        prune_postings_field: None,
        prune_recovery_source_field: None,
        seq_no_sentinel: Vec::new(),
    }));
    w.force_merge(1).unwrap();
    assert_eq!(max_docs(&w, &dir), [2]);
    assert_eq!(soft_counts(&w), [0]);
}

/// What a policy was asked: the trigger, and each segment's deletes, all
/// and reclaimable.
type Asked = Vec<(MergeTrigger, Vec<(i32, i32)>)>;

/// Merges everything, on an explicit request only.
#[derive(Debug, Default)]
struct Recorder(Mutex<Asked>, api::CompoundFileSettings);

impl MergePolicy for Recorder {
    fn find_merges(
        &self,
        trigger: MergeTrigger,
        infos: &[MergeSegment],
        ctx: &dyn MergeContext,
    ) -> api::Result<Option<api::MergeSpecification>> {
        let deletes = infos
            .iter()
            .map(|s| Ok((ctx.num_deleted_docs(s), ctx.num_deletes_to_merge(s)?)))
            .collect::<api::Result<_>>()?;
        self.0.lock().unwrap().push((trigger, deletes));
        if trigger != MergeTrigger::Explicit {
            return Ok(None);
        }
        let mut spec = api::MergeSpecification::new();
        spec.add(api::OneMerge::new(infos.to_vec()));
        Ok(Some(spec))
    }

    fn find_forced_merges(
        &self,
        _: &[MergeSegment],
        _: i32,
        _: &HashMap<String, bool>,
        _: &dyn MergeContext,
    ) -> api::Result<Option<api::MergeSpecification>> {
        Ok(None)
    }

    fn find_forced_deletes_merges(
        &self,
        _: &[MergeSegment],
        _: &dyn MergeContext,
    ) -> api::Result<Option<api::MergeSpecification>> {
        Ok(None)
    }

    fn compound_file_settings(&self) -> api::CompoundFileSettings {
        self.1
    }

    fn compound_file_settings_mut(&mut self) -> &mut api::CompoundFileSettings {
        &mut self.1
    }
}

/// `maybeMerge()` asks with `EXPLICIT` and, once a merge ran, with
/// `MERGE_FINISHED`; `numDeletedDocs` counts soft deletes the retention
/// policy still keeps, `numDeletesToMerge` does not.
#[test]
fn a_policy_is_told_why_it_is_asked_and_every_delete() {
    let tmp = TempDir::new("contract-policy");
    let dir = FsDirectory::open(tmp.path());
    let mut w = explicit(&dir, DocValuesType::Numeric);
    w.set_soft_deletes_retention(Some(SoftDeletesRetention {
        seq_no_field: "_seq_no".to_string(),
        min_retained_seq_no: 0,
        prune_postings_field: None,
        prune_recovery_source_field: None,
        seq_no_sentinel: Vec::new(),
    }));
    w.add_explicit_documents(vec![row(0, true), row(1, false)])
        .unwrap();
    w.commit().unwrap();
    w.add_explicit_documents(vec![row(2, false)]).unwrap();
    w.commit().unwrap();
    let policy = Arc::new(Recorder::default());
    w.set_pluggable_merge_policy(Some(policy.clone()));
    w.maybe_merge().unwrap();
    let asked = std::mem::take(&mut *policy.0.lock().unwrap());
    assert_eq!(
        asked,
        [
            (MergeTrigger::Explicit, vec![(1, 0), (0, 0)]),
            (MergeTrigger::MergeFinished, vec![(1, 0)]),
        ]
    );
    w.add_explicit_documents(vec![row(3, false)]).unwrap();
    w.commit().unwrap();
    assert_eq!(policy.0.lock().unwrap()[0].0, MergeTrigger::FullFlush);
}

fn partitioned(dir: &FsDirectory) -> IndexWriter<'_> {
    let mut w = explicit(dir, DocValuesType::Numeric);
    w.set_segment_partitioning(Some(SegmentPartitioning::opensearch()));
    w
}

fn partitions(w: &IndexWriter<'_>) -> Vec<Option<String>> {
    let segments = &w.segment_infos().segments;
    segments
        .iter()
        .map(|s| w.partition_of(s).unwrap())
        .collect()
}

/// The partition named last is the one documents go to, whatever a flush
/// had to write in between -- a failed one included.
#[test]
fn a_flush_keeps_the_selected_partition() {
    let tmp = TempDir::new("contract-partition-kept");
    let dir = FsDirectory::open(tmp.path());
    let mut w = partitioned(&dir);
    for (i, p) in [(0, "a"), (1, "b")] {
        w.set_buffer_partition(Some(p)).unwrap();
        w.add_explicit_documents(vec![row(i, false)]).unwrap();
    }
    w.flush().unwrap();
    w.add_explicit_documents(vec![row(2, false)]).unwrap();
    w.commit().unwrap();
    let names: Vec<_> = partitions(&w).into_iter().flatten().collect();
    assert_eq!(names, ["b", "a", "b"]);
}

/// `force_merge_deletes` without a merge policy merges each partition's
/// segments among themselves.
#[test]
fn force_merge_deletes_keeps_partitions_apart() {
    let tmp = TempDir::new("contract-partition-deletes");
    let dir = FsDirectory::open(tmp.path());
    let mut w = partitioned(&dir);
    for (i, p) in [(0, "a"), (2, "b"), (4, "a")] {
        w.set_buffer_partition(Some(p)).unwrap();
        w.add_explicit_documents(vec![row(i, false), row(i + 1, false)])
            .unwrap();
        w.commit().unwrap();
    }
    w.delete_documents_by_term(&[id(0), id(2), id(4)]).unwrap();
    w.commit().unwrap();
    w.force_merge_deletes().unwrap();
    let mut merged: Vec<_> = partitions(&w).into_iter().zip(max_docs(&w, &dir)).collect();
    merged.sort();
    assert_eq!(merged, [(Some("a".into()), 2), (Some("b".into()), 1)]);
}

fn native(dir: &FsDirectory, fields: Vec<FieldInfo>) -> IndexWriter<'_> {
    IndexWriter::open(dir, fields, "Lucene104", VERSION).unwrap()
}

/// `SortedDocValuesWriter.addValue`: a dictionary value longer than a term
/// is refused by the add, whichever way the document comes in.
#[test]
fn too_long_dictionary_values_are_refused_by_the_add() {
    let long = |n: usize| "x".repeat(n);
    for dv in [DocValuesType::Sorted, DocValuesType::SortedSet] {
        let tmp = TempDir::new("contract-long-values");
        let dir = FsDirectory::open(tmp.path());
        let mut w = native(&dir, vec![columned("tag", 0, dv)]);
        w.set_doc_values_field(Some("tag")).unwrap();
        for (n, ok) in [(MAX, true), (MAX + 1, false)] {
            let values = [
                FieldValue::String(long(n)),
                FieldValue::Binary(long(n).into_bytes()),
            ];
            for value in values {
                let fields = vec![StoredField {
                    field_number: 0,
                    value,
                }];
                let added = w.add_document(Document { fields });
                assert_eq!(added.is_ok(), ok, "{dv:?} {n}");
            }
        }
        w.commit().unwrap();
        assert_eq!(max_docs(&w, &dir), [2]);

        let tmp = TempDir::new("contract-long-explicit");
        let dir = FsDirectory::open(tmp.path());
        let mut w = explicit(&dir, DocValuesType::Numeric);
        let tag = w.register_field(columned("tag", 0, dv)).unwrap();
        for (n, ok) in [(MAX, true), (MAX + 1, false)] {
            let mut doc = row(0, false);
            doc.fields.doc_values.push(StoredField {
                field_number: tag,
                value: FieldValue::Binary(long(n).into_bytes()),
            });
            assert_eq!(w.add_explicit_documents(vec![doc]).is_ok(), ok);
        }
    }
    let tmp = TempDir::new("contract-long-fields");
    let dir = FsDirectory::open(tmp.path());
    let mut w = native(&dir, Vec::new());
    for (n, ok) in [(MAX, true), (MAX + 1, false)] {
        let mut sorted = document::Document::new();
        sorted.add_boxed(Box::new(document::SortedDocValuesField::new("s", long(n))));
        assert_eq!(w.add_fields_document(&sorted).is_ok(), ok);
        let mut set = document::Document::new();
        set.add_boxed(Box::new(document::SortedSetDocValuesField::new(
            "ss",
            long(n),
        )));
        assert_eq!(w.add_fields_document(&set).is_ok(), ok);
        // BINARY has no dictionary and no such limit.
        let mut binary = document::Document::new();
        binary.add_boxed(Box::new(document::BinaryDocValuesField::new("b", long(n))));
        w.add_fields_document(&binary).unwrap();
    }
}

/// `FieldInfo.verifySameStoreTermVectors`: a field that stores term vectors
/// in one document stores them in every one.
#[test]
fn a_field_keeps_its_term_vector_option() {
    let field = |vectors: bool| {
        let mut ft = document::TextField::type_not_stored();
        if vectors {
            ft = document::FieldType::copy_of(&ft);
            ft.set_store_term_vectors(true).unwrap();
        }
        let mut doc = document::Document::new();
        doc.add_boxed(Box::new(document::Field::raw(
            "body",
            ft,
            document::FieldData::String("fox".into()),
        )));
        doc
    };
    for first in [true, false] {
        let tmp = TempDir::new("contract-term-vectors");
        let dir = FsDirectory::open(tmp.path());
        let mut w = native(&dir, Vec::new());
        w.add_fields_document(&field(first)).unwrap();
        w.add_fields_document(&field(first)).unwrap();
        let refused = w.add_fields_document(&field(!first)).unwrap_err();
        assert!(refused.to_string().contains("ector"), "{refused}");
    }
}

/// Every add counts against the document limit.
#[test]
fn custom_frequency_adds_count_against_the_document_limit() {
    let tmp = TempDir::new("contract-max-docs");
    let dir = FsDirectory::open(tmp.path());
    let score = FieldInfo::new("score", 1).with_index_options(IndexOptions::DocsAndCustomFreqs);
    let mut w = native(&dir, vec![FieldInfo::new("id", 0), score]);
    w.set_custom_freq_postings_field(Some("score")).unwrap();
    w.set_max_docs(1);
    let mut add = || {
        let doc = Document {
            fields: vec![text(0, "a")],
        };
        w.add_document_with_custom_freq_terms(doc, vec![("t".to_string(), 1)])
    };
    add().unwrap();
    assert!(matches!(add(), Err(Error::TooManyDocs { .. })));
}

/// A refused replacement of the doc-values fields leaves the ones buffered
/// documents have values for.
#[test]
fn a_refused_doc_values_field_leaves_the_others() {
    let tmp = TempDir::new("contract-dv-field");
    let dir = FsDirectory::open(tmp.path());
    let fields = vec![
        columned("n", 0, DocValuesType::Numeric),
        FieldInfo::new("plain", 1),
    ];
    let mut w = native(&dir, fields);
    w.set_doc_values_field(Some("n")).unwrap();
    w.add_document(Document {
        fields: vec![number(0, 7)],
    })
    .unwrap();
    assert!(w.set_doc_values_field(Some("missing")).is_err());
    assert!(w.set_doc_values_field(Some("plain")).is_err());
    w.commit().unwrap();
    let sci = &w.segment_infos().segments[0];
    assert_eq!(
        crate::index_writer::tests::read_base_numeric_column(&dir, sci, 0, 1),
        [Some(7)]
    );
}

/// Commit data set between a prepare and its finish belongs to the next
/// commit, as Java's separate `SegmentInfos` keeps it.
#[test]
fn commit_data_set_after_the_prepare_reaches_the_next_commit() {
    let tmp = TempDir::new("contract-commit-data");
    let dir = FsDirectory::open(tmp.path());
    let mut w = native(&dir, vec![FieldInfo::new("id", 0)]);
    let data = |v: &str| vec![("k".to_string(), v.to_string())];
    let committed = || crate::segment_infos::read_latest(&dir).unwrap().user_data;
    w.add_document(Document {
        fields: vec![text(0, "a")],
    })
    .unwrap();
    w.set_live_commit_data(data("a"));
    w.prepare_commit().unwrap();
    w.set_live_commit_data(data("b"));
    w.finish_commit().unwrap();
    assert_eq!(committed(), data("a"));
    assert_eq!(w.live_commit_data(), data("b"));
    w.commit().unwrap();
    assert_eq!(committed(), data("b"));
}

/// A field with text gets a norm whatever its values' order.
#[test]
fn a_norm_does_not_depend_on_the_first_value() {
    for vectors in [false, true] {
        let tmp = TempDir::new("contract-norm");
        let dir = FsDirectory::open(tmp.path());
        let body = FieldInfo::new("body", 0)
            .with_index_options(IndexOptions::DocsAndFreqs)
            .with_store_term_vectors(vectors);
        let mut w = native(&dir, vec![body]);
        w.set_postings_field(Some("body")).unwrap();
        if vectors {
            w.set_term_vector_field(Some("body")).unwrap();
        }
        let int = || StoredField {
            field_number: 0,
            value: FieldValue::Int(7),
        };
        for fields in [
            vec![int(), text(0, "fox wolf bear")],
            vec![text(0, "fox wolf bear"), int()],
            vec![int()],
        ] {
            w.add_document(Document { fields }).unwrap();
        }
        w.commit().unwrap();
        let sci = &w.segment_infos().segments[0];
        let nvm = dir.open(&format!("{}.nvm", sci.segment_name)).unwrap();
        let nvd = dir.open(&format!("{}.nvd", sci.segment_name)).unwrap();
        let (_, meta) = norms::parse_meta(&nvm, &sci.segment_id, "").unwrap();
        let norm = |doc| norms::norm_value(&nvd, meta.entry(0).unwrap(), doc).unwrap();
        assert!(norm(0).is_some());
        assert_eq!([norm(0), norm(2)], [norm(1), None]);
    }
}

/// A fixed field list cannot take a marker it does not name: accepting it
/// would leave the replaced document live.
#[test]
fn a_soft_update_needs_a_declared_marker() {
    let tmp = TempDir::new("contract-undeclared-marker");
    let dir = FsDirectory::open(tmp.path());
    let mut w = native(&dir, vec![FieldInfo::new("id", 0)]);
    let doc = Document {
        fields: vec![text(0, "a")],
    };
    let refused = w.soft_update_document(id(0), doc, &[mark(0, Some(1))]);
    assert!(matches!(
        refused,
        Err(Error::UnknownDocValuesUpdateField(_))
    ));
    assert_eq!(w.buffered_docs(), 0);
}

/// The stored-only immediate update refuses a writer that would index the
/// replacement.
#[test]
fn a_stored_only_update_refuses_an_indexing_writer() {
    let tmp = TempDir::new("contract-stored-only");
    let dir = FsDirectory::open(tmp.path());
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs);
    let mut w = native(&dir, vec![body]);
    let doc = || Document {
        fields: vec![text(0, "fox")],
    };
    w.set_postings_field(Some("body")).unwrap();
    let refused = w.update_document_with_sources(&[], "body", b"fox", doc());
    assert!(refused
        .unwrap_err()
        .to_string()
        .contains("stored fields only"));
    w.set_postings_field(None).unwrap();
    w.update_document_with_sources(&[], "body", b"fox", doc())
        .unwrap();
}
