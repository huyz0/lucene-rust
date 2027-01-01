// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use std::sync::atomic::Ordering;

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

use super::*;
use crate::buffered_updates::{DeleteQuery, Term};
use crate::index_writer::{
    ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerm,
};
use crate::segment_info::LuceneVersion;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

#[derive(Clone)]
struct Fields {
    id: i32,
    body: i32,
    soft: i32,
}

fn open(dir: &FsDirectory, slots: usize, live: bool) -> (ConcurrentIndexWriter<'_>, Fields) {
    open_with(dir, slots, live, 16.0)
}

fn open_with(
    dir: &FsDirectory,
    slots: usize,
    live: bool,
    ram_mb: f64,
) -> (ConcurrentIndexWriter<'_>, Fields) {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_ram_buffer_size_mb(ram_mb).unwrap();
    w.enable_explicit_documents().unwrap();
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    let body = w
        .register_field(
            FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        )
        .unwrap();
    let soft = w
        .register_field(
            FieldInfo::new("__soft_deletes", 0)
                .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
                .with_soft_deletes_field(true),
        )
        .unwrap();
    let w = ConcurrentIndexWriter::new(w, slots).unwrap();
    if live {
        w.enable_live_search().unwrap();
    }
    (w, Fields { id, body, soft })
}

fn term(t: &str, positions: &[i32]) -> InvertedTerm {
    InvertedTerm {
        term: t.as_bytes().to_vec(),
        freq: i32::try_from(positions.len().max(1)).unwrap(),
        positions: positions.to_vec(),
        offsets: Vec::new(),
        payloads: Vec::new(),
    }
}

/// Document `i`: `_id` "d{i}", `body` "common" at 0 and, in every third
/// document, "rare" at 1 and 2. Its norm is its length.
fn doc(f: &Fields, i: i64) -> ExplicitDocument {
    let mut body = vec![term("common", &[0])];
    if i % 3 == 0 {
        body.push(term("rare", &[1, 2]));
    }
    let length = body.iter().map(|t| i64::from(t.freq)).sum();
    ExplicitDocument {
        stored: vec![
            StoredField {
                field_number: f.id,
                value: FieldValue::String(format!("d{i}")),
            },
            StoredField {
                field_number: f.body,
                value: FieldValue::Long(i),
            },
        ],
        fields: ExplicitFields {
            inverted: vec![
                InvertedField {
                    field_number: f.id,
                    terms: vec![term(&format!("d{i}"), &[])].into(),
                    norm: None,
                },
                InvertedField {
                    field_number: f.body,
                    terms: body.into(),
                    norm: Some(length),
                },
            ],
            ..ExplicitFields::default()
        },
    }
}

fn id(i: i64) -> Term {
    Term::new("_id", format!("d{i}").into_bytes())
}

fn soft_delete(i: i64) -> DocValuesUpdate {
    DocValuesUpdate::Numeric {
        term: id(i),
        field: "__soft_deletes".to_string(),
        value: Some(1),
    }
}

fn body(positions: bool, terms: &[&str]) -> LiveRequest {
    LiveRequest {
        fields: vec![LiveFieldRequest {
            field: "body".to_string(),
            terms: terms.iter().map(|t| t.as_bytes().to_vec()).collect(),
            positions,
            patterns: Vec::new(),
        }],
    }
}

/// Every buffered document's id, by buffer.
fn deleted_ids(snap: &LiveSnapshot) -> Vec<Vec<i32>> {
    snap.buffers.iter().map(|b| b.deleted.clone()).collect()
}

/// Buffered documents are read with the whole buffer's statistics, their
/// norms, and their occurrences only when asked for.
#[test]
fn buffered_documents_are_read_with_their_statistics() {
    let tmp = TempDir::new("live-read");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    for i in 0..30 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    let snap = w
        .live_snapshot(&body(false, &["rare", "absent", "rare"]), None)
        .unwrap();
    assert_eq!(snap.published, 0);
    assert_eq!(snap.buffers.len(), 1);
    let b = &snap.buffers[0];
    assert_eq!(b.max_doc, 30);
    assert!(b.deleted.is_empty());
    let field = &b.fields[0];
    assert_eq!(field.info.name, "body");
    assert_eq!(field.info.index_options, IndexOptions::DocsAndFreqs);
    assert_eq!(
        field.terms.len(),
        1,
        "a repeated term once, an absent one not"
    );
    let rare = &field.terms[0];
    let want: Vec<(i32, i32)> = (0..30).step_by(3).map(|d| (d, 2)).collect();
    assert_eq!(rare.docs, want);
    assert!(rare.positions.is_empty());
    assert_eq!(
        (
            field.num_terms,
            field.sum_doc_freq,
            field.sum_total_term_freq,
            field.doc_count
        ),
        (2, 40, 50, 30)
    );
    let norms = field.norms.as_ref().unwrap();
    assert_eq!(norms.len(), 30);
    assert!(norms
        .iter()
        .enumerate()
        .all(|(d, &n)| n == if d % 3 == 0 { 3 } else { 1 }));

    let snap = w.live_snapshot(&body(true, &["rare"]), None).unwrap();
    let field = &snap.buffers[0].fields[0];
    assert_eq!(
        field.info.index_options,
        IndexOptions::DocsAndFreqsAndPositions
    );
    assert_eq!(field.terms[0].positions, [1, 2].repeat(10));
    assert_eq!(
        field.terms[0].ends,
        (1..=10).map(|n| 2 * n).collect::<Vec<_>>()
    );

    let ids = LiveRequest {
        fields: vec![LiveFieldRequest {
            field: "_id".to_string(),
            terms: vec![b"d4".to_vec()],
            positions: true,
            patterns: Vec::new(),
        }],
    };
    let snap = w.live_snapshot(&ids, None).unwrap();
    let field = &snap.buffers[0].fields[0];
    assert_eq!(field.terms[0].docs, [(4, 1)]);
    assert!(field.norms.is_none(), "the field omits norms");
    assert_eq!(field.sum_total_term_freq, field.sum_doc_freq);
}

#[test]
fn live_id_across_slots_flush_and_deletes() {
    use crate::nrt::NrtSource;

    let tmp = TempDir::new("live-id");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 2, true);
    let [version, seq, primary] = ["_version", "_seq_no", "_primary_term"].map(|name| {
        w.register_field(FieldInfo::new(name, 0).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        ))
        .unwrap()
    });
    let source = w.register_field(FieldInfo::new("_source", 0)).unwrap();
    let make = |n: i64| {
        let mut d = doc(&f, 4);
        for (field_number, value) in [(version, n), (seq, n + 10), (primary, 3)] {
            d.fields.doc_values.push(StoredField {
                field_number,
                value: FieldValue::Long(value),
            });
        }
        d.stored.push(StoredField {
            field_number: source,
            value: FieldValue::Binary(n.to_le_bytes().to_vec()),
        });
        d
    };
    let lookup = || w.live_id(b"d4", true, None).unwrap();
    assert_eq!(lookup(), None);
    w.rotate_slots.store(true, Ordering::Relaxed);
    w.add_explicit_documents(vec![doc(&f, 4), make(1)]).unwrap();
    assert_eq!(
        w.live_id(b"d4", false, None).unwrap().unwrap(),
        LiveId {
            version: 1,
            seq_no: 11,
            primary_term: 3,
            source: None
        }
    );
    assert_eq!(w.live_id(b"missing", true, None).unwrap(), None);
    let batch = {
        let mut slot = write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    assert_eq!(lookup().unwrap().version, 1);
    w.complete_flush(batch).unwrap();
    assert_eq!(lookup().unwrap().source.unwrap(), 1i64.to_le_bytes());
    let reader = w.nrt_snapshot(true, true).unwrap().segment_infos.version;
    assert_eq!(w.live_id(b"d4", true, Some(reader)).unwrap(), None);
    assert_eq!(lookup().unwrap().version, 1);
    assert!(w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(8 << 20)));
    for n in 2..=30 {
        w.soft_update_explicit_documents(id(4), vec![make(n)], &[soft_delete(4)])
            .unwrap();
        assert_eq!(lookup().unwrap().source.unwrap(), n.to_le_bytes());
    }
    assert_eq!(w.live_id(b"d4", false, None).unwrap().unwrap().source, None);
    assert_eq!(w.drain_hot_tier().unwrap(), 1);
    assert_eq!(lookup().unwrap().version, 30);
    let mut tombstone = make(31);
    tombstone.fields.doc_values.push(StoredField {
        field_number: f.soft,
        value: FieldValue::Long(1),
    });
    w.soft_update_explicit_documents(id(4), vec![tombstone], &[soft_delete(4)])
        .unwrap();
    assert_eq!(lookup(), None);
    w.drain_hot_tier().unwrap();
    assert_eq!(lookup(), None);
    w.add_explicit_documents(vec![make(32)]).unwrap();
    assert_eq!(lookup().unwrap().version, 32);
    w.delete_documents_by_term(&[id(4)]).unwrap();
    assert_eq!(lookup(), None);
    w.add_explicit_documents(vec![make(33)]).unwrap();
    assert_eq!(lookup().unwrap().version, 33);
    w.delete_documents_by_query(&[DeleteQuery::Term(id(4))])
        .unwrap();
    assert!(matches!(
        w.live_id(b"d4", false, None),
        Err(Error::LiveIdUnresolved)
    ));
}

/// A soft update hides the copy it replaces, in its own buffer or in
/// another; a document added soft-deleted (a tombstone) and a delete by
/// term hide theirs. Each document is in the cut once.
#[test]
fn updates_tombstones_and_deletes_hide_buffered_documents() {
    let tmp = TempDir::new("live-deletes");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 2, true);
    w.rotate_slots.store(true, Ordering::Relaxed);
    // Slot 0 takes the even adds, slot 1 the odd ones.
    for i in 0..10 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    // d2 is in slot 0 (doc 1); its update lands in slot 0 (add 10).
    w.soft_update_explicit_documents(id(2), vec![doc(&f, 2)], &[soft_delete(2)])
        .unwrap();
    // d4 is in slot 0 (doc 2); its update lands in slot 1 (add 11), and
    // slot 0 has not applied it yet.
    w.soft_update_explicit_documents(id(4), vec![doc(&f, 4)], &[soft_delete(4)])
        .unwrap();
    // d5 is in slot 1 (doc 2).
    w.delete_documents_by_term(&[id(5)]).unwrap();
    // A tombstone, in slot 0 (add 12).
    let mut tombstone = doc(&f, 100);
    tombstone.fields.doc_values.push(StoredField {
        field_number: f.soft,
        value: FieldValue::Long(1),
    });
    w.add_explicit_documents(vec![tombstone]).unwrap();

    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    let max_docs: Vec<i32> = snap.buffers.iter().map(|b| b.max_doc).collect();
    assert_eq!(max_docs, [7, 6]);
    // Slot 0: d0 d2 d4 d6 d8 d2' tombstone; slot 1: d1 d3 d5 d7 d9 d4'.
    assert_eq!(deleted_ids(&snap), [vec![1, 2, 6], vec![2]]);

    // Once each slot adds again it has applied every delete itself.
    w.add_explicit_documents(vec![doc(&f, 200)]).unwrap();
    w.add_explicit_documents(vec![doc(&f, 201)]).unwrap();
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    assert_eq!(deleted_ids(&snap), [vec![1, 2, 6], vec![2]]);
}

/// A buffer taken for a flush is read until its segment is published,
/// and a delete issued meanwhile reaches it; then it is gone from the cut
/// unless the reader's commit lacks it, until a commit holding it is
/// released.
#[test]
fn a_buffer_being_flushed_stays_readable_until_published() {
    let tmp = TempDir::new("live-flushing");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let start = w.with_writer(|iw| iw.segment_infos().version);
    for i in 0..5 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    w.add_explicit_documents(vec![doc(&f, 5)]).unwrap();
    w.delete_documents_by_term(&[id(1)]).unwrap();
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    let max_docs: Vec<i32> = snap.buffers.iter().map(|b| b.max_doc).collect();
    assert_eq!(max_docs, [1, 5], "the slot, then the buffer being flushed");
    assert_eq!(deleted_ids(&snap), [vec![], vec![1]]);
    assert_eq!(snap.buffers[1].fields[0].terms[0].docs.len(), 5);

    // Another add leaves the cut's deletes as they were.
    w.add_explicit_documents(vec![doc(&f, 6)]).unwrap();
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    assert_eq!(deleted_ids(&snap), [vec![], vec![1]]);

    w.complete_flush(batch).unwrap();
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    assert_eq!(snap.published, 1);
    let max_docs: Vec<i32> = snap.buffers.iter().map(|b| b.max_doc).collect();
    assert_eq!(max_docs, [2]);

    // A reader of the commit before it still lacks the published buffer,
    // and reads it, with the deletes that reach it after publishing.
    w.delete_documents_by_term(&[id(3)]).unwrap();
    let snap = w
        .live_snapshot(&body(false, &["common"]), Some(start))
        .unwrap();
    let max_docs: Vec<i32> = snap.buffers.iter().map(|b| b.max_doc).collect();
    assert_eq!(max_docs, [2, 5], "the slot, then the published buffer");
    assert_eq!(deleted_ids(&snap), [vec![], vec![1, 3]]);

    // A commit holds every buffer; once released, an older reader is
    // refused rather than answered without them.
    w.commit().unwrap();
    let generation = w.with_writer(|iw| iw.segment_infos().version);
    let snap = w
        .live_snapshot(&body(false, &["common"]), Some(generation))
        .unwrap();
    assert!(snap.buffers.is_empty());
    assert!(w
        .live_snapshot(&body(false, &["common"]), Some(start))
        .is_ok());
    w.release_live(generation).unwrap();
    assert!(matches!(
        w.live_snapshot(&body(false, &["common"]), Some(start)),
        Err(Error::LiveSearch(_))
    ));
    assert!(matches!(
        w.live_snapshot(&body(false, &["common"]), Some(generation + 7)),
        Err(Error::LiveSearch(_))
    ));
}

/// Flushes slot 0 and publishes it.
fn flush(w: &ConcurrentIndexWriter<'_>) {
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    w.complete_flush(batch).unwrap();
}

/// A release keeps a buffer only while a view reads it, a reader whose
/// buffers are not all kept is refused, and a rollback drops every buffer.
#[test]
fn released_buffers_go_when_their_last_view_closes() {
    let tmp = TempDir::new("live-release");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let generation = || w.with_writer(|iw| iw.segment_infos().version);
    let req = body(false, &["common"]);
    let mut gens = Vec::new();
    for i in 0..2 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
        flush(&w);
        w.commit().unwrap();
        gens.push(generation());
    }
    // Reads the second publish only.
    let view = w.open_live_view(Some(gens[0])).unwrap();
    w.add_explicit_documents(vec![doc(&f, 2)]).unwrap();
    flush(&w);
    w.commit().unwrap();
    gens.push(generation());
    w.release_live(gens[2]).unwrap();
    // The second publish is kept for the view, the third is not: a reader
    // of the first commit would miss documents.
    assert!(matches!(
        w.live_snapshot(&req, Some(gens[0])),
        Err(Error::LiveSearch(_))
    ));
    assert_eq!(w.live_view_snapshot(&view, &req).unwrap().buffers.len(), 1);
    assert_eq!(w.live_flushes().retained.len(), 1);
    w.close_live_view(&view);
    assert!(w.live_flushes().retained.is_empty());

    w.add_explicit_documents(vec![doc(&f, 3)]).unwrap();
    flush(&w);
    let view = w.open_live_view(Some(gens[2])).unwrap();
    assert_eq!(view.buffers.len(), 1);
    w.rollback();
    assert!(w.live_flushes().retained.is_empty());
    // Back at that commit: its reader holds every document.
    assert!(w
        .live_snapshot(&req, Some(gens[2]))
        .unwrap()
        .buffers
        .is_empty());
    assert_eq!(
        deleted_ids(&w.live_view_snapshot(&view, &req).unwrap()),
        [vec![0]]
    );
    w.close_live_view(&view);
}

/// A view of a commit names the deletes its reader lacks, those issued
/// after the commit whether handed to the segments yet or not; a delete by
/// query refuses it, and a release drops the deletes no reader needs.
#[test]
fn a_view_of_a_commit_carries_the_deletes_issued_since() {
    let tmp = TempDir::new("live-commit-deletes");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let generation = || w.with_writer(|iw| iw.segment_infos().version);
    let deletes = |g: i64| {
        let view = w.open_live_view(Some(g)).unwrap();
        w.close_live_view(&view);
        let ids: Vec<String> = view
            .commit_deletes
            .iter()
            .map(|t| {
                assert_eq!(t.field, "_id");
                String::from_utf8(t.bytes.clone()).unwrap()
            })
            .collect();
        ids
    };
    for i in 0..3 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    // Before the commit: its segments have it applied.
    w.delete_documents_by_term(&[id(0)]).unwrap();
    w.commit().unwrap();
    let g0 = generation();
    assert!(deletes(g0).is_empty());

    w.soft_update_explicit_documents(id(1), vec![doc(&f, 1)], &[soft_delete(1)])
        .unwrap();
    w.delete_documents_by_term(&[id(2)]).unwrap();
    assert_eq!(deletes(g0), ["d1", "d2"]);
    // Handed to the published segments, they are still the reader's.
    flush(&w);
    assert_eq!(deletes(g0), ["d1", "d2"]);
    assert!(deletes_none(&w));

    w.commit().unwrap();
    let g1 = generation();
    w.soft_update_explicit_documents(id(1), vec![doc(&f, 1)], &[soft_delete(1)])
        .unwrap();
    assert_eq!(deletes(g1), ["d1"]);
    assert_eq!(deletes(g0), ["d1", "d2", "d1"]);

    // No reader of the first commit is left.
    w.release_live(g1).unwrap();
    assert!(w.open_live_view(Some(g0)).is_err());
    assert_eq!(deletes(g1), ["d1"]);
    let history = w.live_flushes().history.len();
    assert_eq!(history, 0, "the deletes before the second commit went");
    assert_eq!(w.live_flushes().history_bytes, 0);

    w.delete_documents_by_query(&[DeleteQuery::Term(id(1))])
        .unwrap();
    assert!(matches!(
        w.open_live_view(Some(g1)),
        Err(Error::LiveSearch(_))
    ));
    assert!(
        w.live_flushes().pins.is_empty(),
        "a refused view keeps nothing"
    );
    // A rollback goes back to the last commit, which can be viewed again.
    w.rollback();
    assert!(deletes(g1).is_empty());
}

/// An NRT snapshot is a reader's segment list as a commit is, with no
/// commit written: a view of its version reads the buffers it lacks and
/// names the deletes issued since, a snapshot that changed nothing keeps
/// the version, and releasing it lets older readers' buffers go.
#[test]
fn a_view_of_an_nrt_snapshot_reads_what_it_lacks() {
    use crate::nrt::NrtSource;
    let tmp = TempDir::new("live-nrt");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let generation = w.with_writer(|iw| iw.segment_infos().generation);
    let start = w.with_writer(|iw| iw.segment_infos().version);
    for i in 0..3 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    w.delete_documents_by_term(&[id(0)]).unwrap();
    let v0 = w.nrt_snapshot(true, true).unwrap().segment_infos.version;
    assert!(v0 > start);
    assert_eq!(
        w.with_writer(|iw| iw.segment_infos().generation),
        generation,
        "no commit"
    );
    let view = w.open_live_view(Some(v0)).unwrap();
    w.close_live_view(&view);
    assert!(view.buffers.is_empty(), "the snapshot holds every document");
    assert!(view.commit_deletes.is_empty(), "and the delete before it");

    w.soft_update_explicit_documents(id(1), vec![doc(&f, 1)], &[soft_delete(1)])
        .unwrap();
    w.add_explicit_documents(vec![doc(&f, 3)]).unwrap();
    let view = w.open_live_view(Some(v0)).unwrap();
    w.close_live_view(&view);
    let max_docs: Vec<i32> = view.buffers.iter().map(|b| b.max_doc).collect();
    assert_eq!(max_docs, [2]);
    let ids: Vec<&[u8]> = view.commit_deletes.iter().map(|t| &t.bytes[..]).collect();
    assert_eq!(ids, [b"d1"]);

    // A later snapshot holds them; one with nothing new is the same list.
    let v1 = w.nrt_snapshot(true, true).unwrap().segment_infos.version;
    assert!(v1 > v0);
    assert_eq!(
        w.nrt_snapshot(true, true).unwrap().segment_infos.version,
        v1
    );
    let view = w.open_live_view(Some(v1)).unwrap();
    w.close_live_view(&view);
    assert!(view.buffers.is_empty() && view.commit_deletes.is_empty());
    // The older reader still reads the published buffer until released.
    let view = w.open_live_view(Some(v0)).unwrap();
    w.close_live_view(&view);
    assert_eq!(view.buffers.len(), 1);
    w.release_live(v1).unwrap();
    assert!(matches!(
        w.open_live_view(Some(v0)),
        Err(Error::LiveSearch(_))
    ));
    // A commit after them keys its own list, above every snapshot's.
    w.add_explicit_documents(vec![doc(&f, 4)]).unwrap();
    w.commit().unwrap();
    let committed = w.with_writer(|iw| iw.segment_infos().version);
    assert!(committed > v1);
    let view = w.open_live_view(Some(committed)).unwrap();
    w.close_live_view(&view);
    assert!(view.buffers.is_empty());
}

/// A view of the buffers alone names no deletes: no reader needs them.
fn deletes_none(w: &ConcurrentIndexWriter<'_>) -> bool {
    let view = w.open_live_view(None).unwrap();
    w.close_live_view(&view);
    view.commit_deletes.is_empty()
}

/// A big document's stored fields are read from the compressed chunk the
/// buffer wrote, through its flush and publish, not from a second copy.
#[test]
fn a_big_document_is_read_from_its_compressed_chunk() {
    let tmp = TempDir::new("live-big");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    // Compressible, as `_source` is: a small part of it stays in memory.
    let source: String = (0..400_000)
        .map(|i| format!("{{\"k{}\":{i}}}", i % 50))
        .collect();
    for i in 0..5 {
        let mut d = doc(&f, i);
        if i == 2 {
            d.stored[0].value = FieldValue::String(source.clone());
        }
        w.add_explicit_documents(vec![d]).unwrap();
    }
    let view = w.open_live_view(None).unwrap();
    let read = |doc| w.live_document(&view, 0, doc).unwrap();
    assert_eq!(read(2)[0].value, FieldValue::String(source.clone()));
    assert_eq!(read(1)[0].value, FieldValue::String("d1".into()));
    assert_eq!(read(4)[1].value, FieldValue::Long(4));
    assert!(
        w.live_bytes() < source.len() / 2,
        "{} live bytes for a {} byte document",
        w.live_bytes(),
        source.len()
    );
    // Flushed and published, the view still reads it.
    w.commit().unwrap();
    assert_eq!(read(2)[0].value, FieldValue::String(source));
    assert_eq!(read(3)[0].value, FieldValue::String("d3".into()));
    w.close_live_view(&view);
}

/// A published buffer lets its stored-fields copy go and reads its
/// documents from the segment, compound or not, the same as before; a
/// lookup reads its `_source` there too.
#[test]
fn a_published_buffer_reads_stored_fields_from_its_segment() {
    for compound in [false, true] {
        let tmp = TempDir::new("live-published-stored");
        let dir = FsDirectory::open(tmp.path());
        let (w, f) = open(&dir, 1, true);
        w.with_writer(|iw| iw.set_use_compound_file(compound));
        let source = w.register_field(FieldInfo::new("_source", 0)).unwrap();
        let primary = ["_version", "_seq_no", "_primary_term"].map(|name| {
            w.register_field(FieldInfo::new(name, 0).with_doc_values(
                DocValuesType::Numeric,
                DocValuesSkipIndexType::None,
                -1,
            ))
            .unwrap()
        });
        let start = w.with_writer(|iw| iw.segment_infos().version);
        let body = |i: i64| format!("{{\"n\":{i},\"pad\":\"{}\"}}", "x".repeat(200));
        for i in 0..300 {
            let mut d = doc(&f, i);
            d.stored.push(StoredField {
                field_number: source,
                value: FieldValue::Binary(body(i).into_bytes()),
            });
            for (n, v) in primary.iter().zip([1, i, 1]) {
                d.fields.doc_values.push(StoredField {
                    field_number: *n,
                    value: FieldValue::Long(v),
                });
            }
            w.add_explicit_documents(vec![d]).unwrap();
        }
        let before = w.open_live_view(Some(start)).unwrap();
        let read = |view: &LiveView, doc| w.live_document(view, 0, doc).unwrap();
        let expected: Vec<_> = (0..300).map(|d| read(&before, d)).collect();
        let buffered = w.live_bytes();
        flush(&w);
        {
            let live = w.live_flushes();
            let f = live.retained.values().next().unwrap();
            assert!(f.published_stored.is_some(), "compound {compound}");
            assert_eq!(f.columns.stored.ram_bytes(), 0);
        }
        assert!(
            w.live_bytes() < buffered - 300 * 200,
            "{} live bytes after publish, {buffered} before",
            w.live_bytes()
        );
        let after = w.open_live_view(Some(start)).unwrap();
        for (d, fields) in (0..300).zip(&expected) {
            assert_eq!(&read(&before, d), fields, "doc {d}, compound {compound}");
            assert_eq!(&read(&after, d), fields, "doc {d}, compound {compound}");
        }
        assert!(w.live_document(&after, 0, 300).is_err());
        {
            let live = w.live_flushes();
            let sci = live
                .retained
                .values()
                .next()
                .unwrap()
                .segment
                .clone()
                .unwrap();
            assert!(super::published_stored::PublishedStored::open(&dir, &sci, 299).is_err());
            let p = super::published_stored::PublishedStored::open(&dir, &sci, 300).unwrap();
            assert!(
                !LiveColumns::default().stored_matches(&p, 300),
                "an empty copy differs"
            );
        }
        let hit = w.live_id(b"d7", true, Some(start)).unwrap().unwrap();
        assert_eq!(hit.source.unwrap(), body(7).into_bytes());
        assert_eq!(hit.seq_no, 7);
        w.close_live_view(&before);
        w.close_live_view(&after);
    }
}

/// Once published, a buffer's terms are read from its segment: a view reads
/// the same documents, occurrences, offsets, payloads and statistics as from
/// the buffer, a pattern the same terms, and a delete issued after the
/// publish, or an ID lookup, finds the same documents.
#[test]
fn a_published_buffer_reads_its_terms_from_its_segment() {
    for compound in [false, true] {
        let tmp = TempDir::new("live-published-terms");
        let dir = FsDirectory::open(tmp.path());
        let (w, f) = open(&dir, 1, true);
        w.with_writer(|iw| iw.set_use_compound_file(compound));
        let txt = w
            .register_field(
                FieldInfo::new("txt", 0)
                    .with_index_options(IndexOptions::DocsAndFreqsAndPositionsAndOffsets),
            )
            .unwrap();
        let primary = ["_version", "_seq_no", "_primary_term"].map(|name| {
            w.register_field(FieldInfo::new(name, 0).with_doc_values(
                DocValuesType::Numeric,
                DocValuesSkipIndexType::None,
                -1,
            ))
            .unwrap()
        });
        let start = w.with_writer(|iw| iw.segment_infos().version);
        for i in 0..400i64 {
            let mut d = doc(&f, i);
            for (n, v) in primary.iter().zip([1, i, 1]) {
                d.fields.doc_values.push(StoredField {
                    field_number: *n,
                    value: FieldValue::Long(v),
                });
            }
            let mut terms = Vec::new();
            for k in 0..(1 + i % 4) {
                let word = format!("w{}", (i * 7 + k * 13) % 50);
                let at = i32::try_from(k * 3).unwrap();
                let mut t = term(&word, &[at, at + 1]);
                t.offsets = vec![(at * 5, at * 5 + 4), (at * 5 + 6, at * 5 + 9)];
                if i % 5 == 0 {
                    t.payloads = vec![format!("p{i}").into_bytes(), Vec::new()];
                }
                terms.push(t);
            }
            terms.sort_by(|a, b| a.term.cmp(&b.term));
            terms.dedup_by(|a, b| a.term == b.term);
            d.fields.inverted.push(InvertedField {
                field_number: txt,
                terms: terms.into(),
                norm: Some(2),
            });
            w.add_explicit_documents(vec![d]).unwrap();
        }
        w.delete_documents_by_term(&[id(3)]).unwrap();
        let words: Vec<String> = (0..52).map(|n| format!("w{n}")).collect();
        let request = |positions: bool| LiveRequest {
            fields: vec![
                LiveFieldRequest {
                    field: "txt".to_string(),
                    terms: words.iter().map(|w| w.as_bytes().to_vec()).collect(),
                    positions,
                    patterns: Vec::new(),
                },
                LiveFieldRequest {
                    field: "body".to_string(),
                    terms: vec![b"rare".to_vec(), b"absent".to_vec()],
                    positions,
                    patterns: vec![LivePattern::Wildcard(
                        lucene_codecs::wildcard::WildcardPattern::prefix(b"comm"),
                    )],
                },
                LiveFieldRequest {
                    field: "_id".to_string(),
                    terms: vec![b"d1".to_vec(), b"d399".to_vec()],
                    positions,
                    patterns: vec![LivePattern::Wildcard(
                        lucene_codecs::wildcard::WildcardPattern::prefix(b"d2"),
                    )],
                },
            ],
        };
        let read = |view: &LiveView, positions: bool| {
            let snap = w.live_view_snapshot(view, &request(positions)).unwrap();
            format!("{:?}", snap.buffers)
        };
        let before = w.open_live_view(Some(start)).unwrap();
        let expected = [read(&before, false), read(&before, true)];
        let snap = w.live_view_snapshot(&before, &request(true)).unwrap();
        let payloads: Vec<u8> = snap.buffers[0].fields[0]
            .terms
            .iter()
            .flat_map(|t| t.payload_bytes.clone())
            .collect();
        assert!(payloads.windows(4).any(|p| p == b"p395"), "payloads read");
        flush(&w);
        {
            let live = w.live_flushes();
            let f = live.retained.values().next().unwrap();
            assert!(f.published_terms.is_some(), "compound {compound}");
            assert!(f.postings.bytes() > 0, "kept while a view writes chunks");
        }
        let after = w.open_live_view(Some(start)).unwrap();
        for (positions, want) in [false, true].into_iter().zip(&expected) {
            assert_eq!(&read(&before, positions), want, "compound {compound}");
            assert_eq!(&read(&after, positions), want, "compound {compound}");
        }
        // Issued after the publish: resolved against the segment's terms.
        w.delete_documents_by_term(&[id(5)]).unwrap();
        w.update_doc_values(id(6), &[soft_delete(6)]).unwrap();
        let later = w.open_live_view(Some(start)).unwrap();
        let snap = w
            .live_view_snapshot(&later, &body(false, &["common"]))
            .unwrap();
        assert_eq!(deleted_ids(&snap), [vec![3, 5, 6]], "compound {compound}");
        let hit = w.live_id(b"d7", false, Some(start)).unwrap().unwrap();
        assert_eq!(hit.seq_no, 7);
        assert!(w.live_id(b"d5", false, Some(start)).unwrap().is_none());
        for v in [&before, &after, &later] {
            w.close_live_view(v);
        }
        let live = w.live_flushes();
        let f = live.retained.values().next().unwrap();
        assert_eq!(f.postings.bytes(), 0, "gone with the last view");
    }
}

/// A view holds its buffers' documents and deletes as of its opening, and
/// its stored fields, through a flush, a publish and a release, until it is
/// closed.
#[test]
fn a_view_reads_its_buffers_as_of_its_opening() {
    let tmp = TempDir::new("live-view");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    for i in 0..9 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    w.delete_documents_by_term(&[id(4)]).unwrap();
    let view = w.open_live_view(None).unwrap();
    assert_eq!(view.buffers.len(), 1);
    assert_eq!(view.buffers[0].deleted, [4]);

    // Later documents and deletes are not in it.
    for i in 9..20 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    w.delete_documents_by_term(&[id(5)]).unwrap();
    let snap = w
        .live_view_snapshot(&view, &body(true, &["rare", "common"]))
        .unwrap();
    let b = &snap.buffers[0];
    assert_eq!((b.max_doc, b.deleted.clone()), (9, vec![4]));
    let field = &b.fields[0];
    assert_eq!(field.terms[0].docs.len(), 9, "common");
    assert_eq!(field.terms[1].docs, [(0, 2), (3, 2), (6, 2)], "rare");
    assert_eq!(field.terms[1].ends.len(), 3);
    assert_eq!(field.norms.as_ref().unwrap().len(), 9);
    assert_eq!(field.doc_count, 9, "statistics as of the view");

    let stored = w.live_document(&view, 0, 7).unwrap();
    assert_eq!(stored[0].value, FieldValue::String("d7".into()));
    assert_eq!(stored[1].value, FieldValue::Long(7));
    assert!(w.live_document(&view, 0, 9).is_err(), "past the view");
    assert!(w.live_document(&view, 1, 0).is_err());

    // Committed and released, the buffer stays while the view is open.
    let start = w.with_writer(|iw| iw.segment_infos().version);
    let old = w.open_live_view(Some(start)).unwrap();
    w.commit().unwrap();
    let generation = w.with_writer(|iw| iw.segment_infos().version);
    w.release_live(generation).unwrap();
    let snap = w
        .live_view_snapshot(&view, &body(false, &["common"]))
        .unwrap();
    assert_eq!(snap.buffers[0].fields[0].terms[0].docs.len(), 9);
    assert_eq!(
        w.live_document(&old, 0, 19).unwrap()[0].value,
        FieldValue::String("d19".into())
    );
    w.close_live_view(&view);
    w.close_live_view(&old);
    w.release_live(generation).unwrap();
    assert!(w.live_document(&view, 0, 7).is_err(), "released");
    let snap = w
        .live_view_snapshot(&view, &body(false, &["common"]))
        .unwrap();
    assert_eq!(
        snap.buffers[0].deleted.len(),
        9,
        "a dropped buffer reads as deleted"
    );
    assert!(w.live_bytes() < 1024);
}

/// Truncating a term's postings at a view's last document keeps its
/// occurrences and payloads in step.
#[test]
fn truncated_postings_keep_occurrences_and_payloads_in_step() {
    let mut p = LiveTerm {
        term: b"t".to_vec(),
        docs: vec![(0, 2), (3, 1), (5, 1)],
        ends: vec![2, 3, 4],
        positions: vec![1, 2, 4, 6],
        offsets: vec![(0, 1), (2, 3), (4, 5), (6, 7)],
        payload_bytes: b"abcdef".to_vec(),
        payload_lengths: vec![1, 2, 0, 3],
    };
    p.truncate(4);
    assert_eq!(p.docs, [(0, 2), (3, 1)]);
    assert_eq!(
        (&p.positions[..], &p.ends[..]),
        (&[1, 2, 4][..], &[2, 3][..])
    );
    assert_eq!(p.payload_lengths, [1, 2, 0]);
    assert_eq!(p.payload_bytes, b"abc");
    assert_eq!(p.offsets, [(0, 1), (2, 3), (4, 5)]);
    p.truncate(0);
    assert!(p.docs.is_empty() && p.ends.is_empty() && p.positions.is_empty());
    assert!(p.offsets.is_empty() && p.payload_lengths.is_empty() && p.payload_bytes.is_empty());
}

/// A writer that keeps no live-search columns, and a buffer a delete by
/// query reached, are refused rather than answered wrongly.
#[test]
fn what_the_buffers_cannot_answer_is_refused() {
    let tmp = TempDir::new("live-refused");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, false);
    w.add_explicit_documents(vec![doc(&f, 0)]).unwrap();
    assert!(!w.live_search());
    assert!(
        matches!(w.enable_live_search(), Err(Error::LiveSearch(_))),
        "too late once a document is buffered"
    );
    w.flush().unwrap();
    assert!(
        w.enable_live_search().is_err(),
        "no view would find the flushed document"
    );
    assert!(matches!(
        w.live_snapshot(&body(false, &["common"]), None),
        Err(Error::LiveSearch(_))
    ));

    let tmp = TempDir::new("live-by-query");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    w.add_explicit_documents(vec![doc(&f, 0)]).unwrap();
    assert!(w.live_bytes() > 0);
    w.delete_documents_by_query(&[DeleteQuery::Term(id(0))])
        .unwrap();
    assert!(matches!(
        w.live_snapshot(&body(false, &["common"]), None),
        Err(Error::LiveSearch(_))
    ));
}

/// What live search costs (`--ignored --nocapture`, release): adds with
/// and without its columns, and a snapshot of a frequent and a rare term.
#[test]
#[ignore]
fn live_search_cost() {
    const N: i64 = 200_000;
    for live in [false, true] {
        let tmp = TempDir::new("live-cost");
        let dir = FsDirectory::open(tmp.path());
        let (w, f) = open_with(&dir, 1, live, 4096.0);
        let docs: Vec<ExplicitDocument> = (0..N).map(|i| doc(&f, i)).collect();
        let t0 = std::time::Instant::now();
        for d in docs {
            w.add_explicit_documents(vec![d]).unwrap();
        }
        let add_ns = t0.elapsed().as_nanos() as f64 / N as f64;
        println!(
            "live={live} add_ns_per_doc={add_ns:.0} live_bytes={}",
            w.live_bytes()
        );
        if !live {
            continue;
        }
        for (t, positions) in [("common", false), ("rare", false), ("rare", true)] {
            let req = body(positions, &[t]);
            let rounds = 20;
            let t0 = std::time::Instant::now();
            for _ in 0..rounds {
                std::hint::black_box(w.live_snapshot(&req, None).unwrap());
            }
            let us = t0.elapsed().as_micros() as f64 / f64::from(rounds);
            println!("snapshot term={t} positions={positions} us={us:.0}");
        }
    }
}

/// A live writer of one slot holding 400 documents with norms, doc values
/// and points, all kept as columns.
fn columns_writer(dir: &FsDirectory) -> ConcurrentIndexWriter<'_> {
    columns_writer_with(dir, true)
}

/// [`columns_writer`]'s documents, live search on or off.
fn columns_writer_with(dir: &FsDirectory, live: bool) -> ConcurrentIndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    let body = w
        .register_field(FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs))
        .unwrap();
    let kw = w
        .register_field(
            FieldInfo::new("kw", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true)
                .with_doc_values(DocValuesType::SortedSet, DocValuesSkipIndexType::None, -1),
        )
        .unwrap();
    let price = w
        .register_field(
            FieldInfo::new("price", 0)
                .with_doc_values(
                    DocValuesType::SortedNumeric,
                    DocValuesSkipIndexType::None,
                    -1,
                )
                .with_points(1, 1, 8),
        )
        .unwrap();
    let loc = w
        .register_field(FieldInfo::new("loc", 0).with_points(2, 2, 4))
        .unwrap();
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    if live {
        w.enable_live_search().unwrap();
    }
    for i in 0..400i64 {
        let mut fields = ExplicitFields {
            inverted: vec![InvertedField {
                field_number: body,
                terms: vec![term("w", &[])].into(),
                norm: Some(1 + i % 7),
            }],
            ..ExplicitFields::default()
        };
        if i % 4 != 0 {
            let tag = format!("t{}", i % 9).into_bytes();
            fields.inverted.push(InvertedField {
                field_number: kw,
                terms: vec![InvertedTerm {
                    term: tag.clone(),
                    ..term("", &[])
                }]
                .into(),
                norm: None,
            });
            fields.doc_values.push(StoredField {
                field_number: kw,
                value: FieldValue::Binary(tag),
            });
        }
        if i % 3 != 2 {
            fields.doc_values.push(StoredField {
                field_number: price,
                value: FieldValue::Long(1000 - i),
            });
            fields.points.push(StoredField {
                field_number: price,
                value: FieldValue::Binary(
                    (((1000 - i) as u64) ^ 0x8000_0000_0000_0000)
                        .to_be_bytes()
                        .to_vec(),
                ),
            });
        }
        if i % 5 == 0 {
            let mut packed = ((i as u32) ^ 0x8000_0000).to_be_bytes().to_vec();
            packed.extend_from_slice(&((7 * i as u32) ^ 0x8000_0000).to_be_bytes());
            fields.points.push(StoredField {
                field_number: loc,
                value: FieldValue::Binary(packed),
            });
        }
        w.add_explicit_documents(vec![ExplicitDocument {
            stored: Vec::new(),
            fields,
        }])
        .unwrap();
    }
    w
}

/// The files of segment `name` in `dir`, by extension, their segment ids
/// zeroed and their footers cut.
fn segment_files(
    dir: &std::path::Path,
    sci: &crate::segment_infos::SegmentCommitInfo,
    name: &str,
) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.starts_with(&format!("{name}.")) || f.starts_with(&format!("{name}_")))
        .filter(|f| !f.ends_with(".si"))
        .map(|f| {
            let mut bytes = std::fs::read(dir.join(&f)).unwrap();
            // Headers carry the segment's random id, footers a checksum.
            let n = bytes.len().saturating_sub(8);
            bytes.truncate(n);
            for at in 0..bytes.len().saturating_sub(15) {
                if bytes[at..at + 16] == sci.segment_id {
                    bytes[at..at + 16].fill(0);
                }
            }
            (f[name.len()..].to_string(), bytes)
        })
        .collect();
    files.sort();
    files
}

/// A flushed segment is byte for byte the same with live search on as off:
/// what live search keeps beside a buffer (sealed postings blocks, columns,
/// bounds) changes nothing the flush writes.
#[test]
fn live_search_leaves_flushed_segments_unchanged() {
    let flushed = |live: bool, with_positions: bool| {
        let tmp = TempDir::new("live-flush-same");
        let dir = FsDirectory::open(tmp.path());
        {
            if with_positions {
                let (w, f) = open(&dir, 1, live);
                for i in 0..700 {
                    w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
                }
                w.commit().unwrap();
            } else {
                let w = columns_writer_with(&dir, live);
                w.commit().unwrap();
            }
        }
        let infos = crate::segment_infos::read_latest(&dir).unwrap();
        assert_eq!(infos.segments.len(), 1);
        let sci = &infos.segments[0];
        let files = segment_files(tmp.path(), sci, &sci.segment_name);
        assert!(files.iter().any(|(n, _)| n.ends_with(".doc")), "{files:?}");
        files
    };
    for with_positions in [false, true] {
        let (on, off) = (
            flushed(true, with_positions),
            flushed(false, with_positions),
        );
        let names: Vec<&str> = on.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            off.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()
        );
        for ((name, a), (_, b)) in on.iter().zip(&off) {
            assert!(a == b, "{name} differs with live search on");
        }
    }
}

/// A chunk written from the buffer's columns holds the files the decoded
/// documents give, for norms, doc values, points and field infos alike.
#[test]
fn chunks_from_columns_match_chunks_from_documents() {
    let tmp = TempDir::new("live-chunk-columns");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let id = w.live_slot_buffers()[0].id;
    assert!(
        read_slot(&w.slots[0]).live.chunk_columns(37, 301).is_some(),
        "the run is kept as columns"
    );
    let chunk = |name: &str, decode: bool| {
        DECODE_CHUNKS.with(|c| c.set(decode));
        let sci = w
            .live_buffer_segment(id, 37..301, HashMap::new(), &[], false, &dir, name)
            .unwrap();
        DECODE_CHUNKS.with(|c| c.set(false));
        sci
    };
    let read = |sci: &crate::segment_infos::SegmentCommitInfo, name: &str| {
        segment_files(tmp.path(), sci, name)
    };
    let from_columns = chunk("_c1", false);
    let decoded = chunk("_c2", true);
    let (a, b) = (read(&from_columns, "_c1"), read(&decoded, "_c2"));
    let names: Vec<&str> = a.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.iter().any(|n| n.ends_with(".kdd")), "{names:?}");
    assert!(names.iter().any(|n| n.ends_with(".dvd")), "{names:?}");
    assert!(names.iter().any(|n| n.ends_with(".nvd")), "{names:?}");
    assert_eq!(a, b);
}

/// A buffer taken for a flush is written as chunks without postings as it
/// was in its slot, until it is published and the views that read it as
/// chunks are closed.
#[test]
fn a_buffer_holding_blocks_is_written_not_built_in_memory() {
    let tmp = TempDir::new("live-lean-blocks");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let block = |n: usize| {
        (0..n)
            .map(|_| ExplicitDocument {
                stored: Vec::new(),
                fields: ExplicitFields::default(),
            })
            .collect::<Vec<_>>()
    };
    w.add_explicit_documents(block(3)).unwrap();
    let id = w.live_slot_buffers()[0].id;
    let lean = w
        .live_lean_segment(id, 37..301, HashMap::new(), &[], true, &dir, "_b")
        .unwrap();
    assert!(
        matches!(lean, super::LeanSegment::Written(..)),
        "a segment's block flag comes from its segment info"
    );
}

#[test]
fn a_flushing_buffer_is_written_as_lean_chunks_until_published() {
    let tmp = TempDir::new("live-flushing-lean");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let id = w.live_slot_buffers()[0].id;
    let lean = |name: &str| w.live_lean_segment(id, 37..301, HashMap::new(), &[], true, &dir, name);
    let parts = |s: super::LeanSegment| match s {
        super::LeanSegment::Parts(p, dv) => (*p, dv),
        super::LeanSegment::Written(..) => panic!("a run kept as columns is built in memory"),
    };
    let (in_slot, slot_dv) = parts(lean("_s").unwrap());
    let slot_view = w.open_live_view(None).unwrap();
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    let view = w.open_live_view(None).unwrap();
    assert!(view
        .buffers
        .iter()
        .any(|b| b.id == id && !b.in_slot && b.chunks));
    let (flushing, flushing_dv) = parts(lean("_f").unwrap());
    let named = |p: &crate::index_writer::LeanParts| {
        p.field_infos
            .iter()
            .map(|f| (f.number, f.name.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(named(&in_slot), named(&flushing));
    assert_eq!((in_slot.max_doc, flushing.max_doc), (264, 264));
    let unframed = |b: &Option<(Vec<u8>, Vec<u8>)>| b.as_ref().map(|(m, d)| (m.len(), d.len()));
    assert!(in_slot.norms.is_some() && in_slot.points.is_some());
    assert_eq!(unframed(&in_slot.norms), unframed(&flushing.norms));
    assert_eq!(
        in_slot.points.as_ref().map(|p| p.2.len()),
        flushing.points.as_ref().map(|p| p.2.len())
    );
    let fields: Vec<i32> = slot_dv.fields().collect();
    assert!(!fields.is_empty());
    assert_eq!(fields, flushing_dv.fields().collect::<Vec<_>>());
    for f in fields {
        let (a, b) = (
            slot_dv.encode(f, &[0; 16]).unwrap().unwrap(),
            flushing_dv.encode(f, &[0; 16]).unwrap().unwrap(),
        );
        assert_eq!((a.dvm, a.dvd), (b.dvm, b.dvd), "field {f}");
    }

    // Published, it is still written so while a view reading it as chunks
    // is open: one that saw it flushing, or in its slot.
    w.complete_flush(batch).unwrap();
    assert!(w.live_published_segment(id).is_some());
    lean("_p").unwrap();
    let later = w.open_live_view(None).unwrap();
    assert!(later.buffers.iter().all(|b| b.id != id || !b.chunks));
    w.close_live_view(&view);
    lean("_q").unwrap();
    w.close_live_view(&slot_view);
    assert!(
        lean("_r").is_err(),
        "read as its published segment from now on"
    );
    w.close_live_view(&later);
}

/// A multi-valued field's values come sorted (and, for SORTED_SET,
/// without repeats); a single-valued field gives its first value.
#[test]
fn a_documents_doc_values_take_the_segments_shape() {
    use super::LiveDocValue::{self, Bytes, Numbers};
    let longs = [
        FieldValue::Long(3),
        FieldValue::Long(-1),
        FieldValue::Long(3),
    ];
    let bytes = [
        FieldValue::Binary(b"b".to_vec()),
        FieldValue::Binary(b"a".to_vec()),
        FieldValue::Binary(b"b".to_vec()),
    ];
    let of = |kind, values: &[FieldValue]| LiveDocValue::of(kind, values.iter());
    assert_eq!(
        of(DocValuesType::SortedNumeric, &longs),
        Some(Numbers(vec![-1, 3, 3]))
    );
    assert_eq!(of(DocValuesType::Numeric, &longs), Some(Numbers(vec![3])));
    assert_eq!(
        of(DocValuesType::SortedSet, &bytes),
        Some(Bytes(vec![b"a".to_vec(), b"b".to_vec()]))
    );
    assert_eq!(
        of(DocValuesType::Sorted, &bytes),
        Some(Bytes(vec![b"b".to_vec()]))
    );
    assert_eq!(of(DocValuesType::SortedSet, &longs), None);
    assert_eq!(of(DocValuesType::None, &bytes), None);
}

/// One buffered document's doc values read the same in its slot, while
/// flushing and once published, as long as a view holds the buffer.
#[test]
fn a_buffered_documents_doc_values_read_in_every_state() {
    use super::LiveDocValue::{Bytes, Numbers};
    let tmp = TempDir::new("live-doc-values");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let cfg = w.cfg();
    let number = |name: &str| cfg.field_by_name(name).unwrap().number;
    let (kw, price, body) = (number("kw"), number("price"), number("body"));
    let fields = [kw, price, body];
    let check = |view: &LiveView| {
        let b = view.buffers.iter().position(|b| b.max_doc == 400).unwrap();
        let read = |doc| w.live_doc_values(view, b, doc, &fields).unwrap();
        assert_eq!(
            read(7),
            vec![
                (kw, Bytes(vec![b"t7".to_vec()])),
                (price, Numbers(vec![993]))
            ]
        );
        assert_eq!(read(4), vec![(price, Numbers(vec![996]))]);
        assert_eq!(read(11), vec![(kw, Bytes(vec![b"t2".to_vec()]))]);
        assert!(w.live_doc_values(view, b, 400, &fields).is_err());
    };
    let slot_view = w.open_live_view(None).unwrap();
    check(&slot_view);
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    let view = w.open_live_view(None).unwrap();
    check(&view);
    check(&slot_view);
    w.complete_flush(batch).unwrap();
    check(&view);
    w.close_live_view(&view);
    w.close_live_view(&slot_view);
}

/// A buffer's points' bounds take in each of its documents' points, per
/// indexed dimension, whether it is in its slot, flushing or published.
#[test]
fn a_buffers_point_bounds_read_in_every_state() {
    let tmp = TempDir::new("live-point-bounds");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let cfg = w.cfg();
    let number = |name: &str| cfg.field_by_name(name).unwrap().number;
    let (price, loc, body) = (number("price"), number("loc"), number("body"));
    let long = |v: u64| (v ^ 0x8000_0000_0000_0000).to_be_bytes().to_vec();
    let int = |v: u32| (v ^ 0x8000_0000).to_be_bytes().to_vec();
    let check = |view: &LiveView| {
        let b = view.buffers.iter().position(|b| b.max_doc == 400).unwrap();
        let p = w.live_point_bounds(view, b, price).unwrap().unwrap();
        assert_eq!((p.min, p.max, p.count), (long(601), long(1000), 267));
        let l = w.live_point_bounds(view, b, loc).unwrap().unwrap();
        assert_eq!(l.min, [int(0), int(0)].concat());
        assert_eq!(l.max, [int(395), int(7 * 395)].concat());
        assert_eq!(l.count, 80);
        assert_eq!(w.live_point_bounds(view, b, body).unwrap(), None);
        assert!(w
            .live_point_bounds(view, view.buffers.len(), price)
            .is_err());
    };
    let slot_view = w.open_live_view(None).unwrap();
    check(&slot_view);
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    let view = w.open_live_view(None).unwrap();
    check(&view);
    w.complete_flush(batch).unwrap();
    check(&view);
    check(&slot_view);
    w.close_live_view(&view);
    w.close_live_view(&slot_view);
}

/// A published buffer a view reads keeps its segment's files after a
/// merge replaced the segment and a commit dropped it, until the view is
/// closed and a release lets the buffer go.
#[test]
fn a_published_buffer_keeps_its_files_while_a_view_reads_it() {
    let tmp = TempDir::new("live-published-files");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let start = w.with_writer(|iw| iw.segment_infos().version);
    let mut ids = Vec::new();
    for i in 0..2 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
        ids.push(w.live_slot_buffers()[0].id);
        w.commit().unwrap();
    }
    let view = w.open_live_view(Some(start)).unwrap();
    assert_eq!(view.buffers.len(), 2);
    assert!(view.buffers.iter().all(|b| !b.chunks));
    let files = |id| {
        let name = w.live_published_segment(id).unwrap().segment_name;
        std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|f| f.starts_with(&format!("{name}.")) || f.starts_with(&format!("{name}_")))
            .collect::<Vec<_>>()
    };
    let held: Vec<String> = ids.iter().flat_map(|&id| files(id)).collect();
    assert!(!held.is_empty());
    w.with_writer(|iw| iw.force_merge(1)).unwrap();
    assert_eq!(w.with_writer(|iw| iw.segment_infos().segments.len()), 1);
    w.commit().unwrap();
    let generation = w.with_writer(|iw| iw.segment_infos().version);
    w.release_live(generation).unwrap();
    for name in &held {
        assert!(
            tmp.path().join(name).exists(),
            "{name} is pinned by the view"
        );
    }
    w.close_live_view(&view);
    assert!(w.live_flushes().retained.is_empty());
    for name in &held {
        assert!(!tmp.path().join(name).exists(), "{name} is unpinned");
    }
}

/// A writer of explicit documents with an `_id` and a 16-d dot-product
/// vector field `v`.
fn vector_writer(dir: &FsDirectory, live: bool) -> (ConcurrentIndexWriter<'_>, i32) {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_ram_buffer_size_mb(64.0).unwrap();
    w.enable_explicit_documents().unwrap();
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    w.register_field(FieldInfo::new("v", 0).with_vectors(
        16,
        lucene_codecs::field_infos::VectorEncoding::Float32,
        lucene_codecs::field_infos::VectorSimilarityFunction::DotProduct,
    ))
    .unwrap();
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    if live {
        w.enable_live_search().unwrap();
    }
    (w, id)
}

/// Unit vector `i` of 16 dimensions.
fn unit(i: i64) -> Vec<f32> {
    let mut v: Vec<f32> = (0..16)
        .map(|d| ((i * 31 + d * 7) % 23) as f32 - 11.0)
        .collect();
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= norm);
    v
}

/// Document `i`, with vector `i` unless `i` is a multiple of 5.
fn add_vector_doc(w: &ConcurrentIndexWriter<'_>, id: i32, i: i64) {
    let doc = ExplicitDocument {
        stored: Vec::new(),
        fields: ExplicitFields {
            inverted: vec![InvertedField {
                field_number: id,
                terms: vec![term(&format!("d{i}"), &[])].into(),
                norm: None,
            }],
            ..ExplicitFields::default()
        },
    };
    let vectors = if i % 5 == 0 {
        Vec::new()
    } else {
        vec![crate::index_writer::DocumentVector::float32("v", unit(i))]
    };
    w.add_explicit_documents_with_vectors_in(None, vec![doc], vec![vectors])
        .unwrap();
}

/// With live search on, the flush writes the graph kept over the buffer's
/// vectors, and the segment is byte for byte the one it writes with live
/// search off.
#[test]
fn live_search_flushes_the_vector_graph_it_kept() {
    let flushed = |live: bool| {
        let tmp = TempDir::new("live-flush-graph");
        let dir = FsDirectory::open(tmp.path());
        {
            let (w, id) = vector_writer(&dir, live);
            for i in 0..2500 {
                add_vector_doc(&w, id, i);
            }
            w.commit().unwrap();
        }
        let infos = crate::segment_infos::read_latest(&dir).unwrap();
        assert_eq!(infos.segments.len(), 1);
        let sci = &infos.segments[0];
        assert!(kept(&sci.segment_id), "the flush wrote the kept graph");
        let files = segment_files(tmp.path(), sci, &sci.segment_name);
        assert!(files.iter().any(|(n, _)| n.ends_with(".vex")), "{files:?}");
        files
    };
    let on = flushed(true);
    let off = flushed(false);
    let names: Vec<&str> = on.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        off.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()
    );
    for ((name, a), (_, b)) in on.iter().zip(&off) {
        assert!(a == b, "{name} differs with live search on");
    }
}

/// The `.vex` and `.vem` a flush writes for a graph built over `vectors`
/// (16-d dot product, in ordinal order, field 1) and then, when given,
/// renumbered by `old_to_new`: with a zero segment id and no checksum, as
/// [`segment_files`] reads files.
fn expected_graph_files(
    vectors: &[Vec<f32>],
    old_to_new: Option<&[i32]>,
    suffix: &str,
) -> (Vec<u8>, Vec<u8>) {
    use lucene_codecs::field_infos::{VectorEncoding, VectorSimilarityFunction};
    use lucene_codecs::{hnsw, hnsw_vectors, vectors as flat};
    let id = [0u8; 16];
    let count = i32::try_from(vectors.len()).unwrap();
    let field = flat::FlatVectorsField {
        field_number: 1,
        similarity: VectorSimilarityFunction::DotProduct,
        dimension: 16,
        docs: (0..count).collect(),
        values: flat::FieldVectorData::Float32(vectors.concat()),
    };
    let (vec, vemf) = flat::write_flat_vectors(&[field], count, &id, "").unwrap();
    let reader = flat::FlatVectorsReader::open(&vemf, &vec, &id, "").unwrap();
    let values = reader.float_vector_values(1).unwrap();
    let mut graph =
        hnsw::HnswGraphBuilder::new(values.ord_scorer(), 16, 100, hnsw::DEFAULT_RAND_SEED)
            .unwrap()
            .build(count)
            .unwrap();
    if let Some(map) = old_to_new {
        graph = graph.renumbered(map).unwrap();
    }
    let (mut vex, mut vem) = hnsw_vectors::write_hnsw_vectors(
        &[hnsw_vectors::HnswVectorsField {
            field_number: 1,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::DotProduct,
            dimension: 16,
            count,
            graph: Some(&graph),
            m: 16,
        }],
        &id,
        suffix,
    )
    .unwrap();
    vex.truncate(vex.len() - 8);
    vem.truncate(vem.len() - 8);
    (vex, vem)
}

/// Whether segment `id`'s flush wrote a graph its buffer kept.
fn kept(id: &[u8; 16]) -> bool {
    crate::index_writer::KEPT_GRAPHS
        .lock()
        .unwrap()
        .contains(id)
}

/// The one segment's files, and the vector format's segment suffix. Its
/// flush wrote the graph its buffer kept.
fn single_segment(dir: &FsDirectory, path: &std::path::Path) -> (Vec<(String, Vec<u8>)>, String) {
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    assert_eq!(infos.segments.len(), 1);
    let sci = &infos.segments[0];
    assert!(kept(&sci.segment_id), "the flush wrote the kept graph");
    let files = segment_files(path, sci, &sci.segment_name);
    let suffix = files
        .iter()
        .find_map(|(n, _)| n.strip_suffix(".vex"))
        .and_then(|n| n.strip_prefix('_'))
        .expect("a .vex")
        .to_string();
    (files, suffix)
}

fn file<'f>(files: &'f [(String, Vec<u8>)], ext: &str) -> &'f [u8] {
    &files.iter().find(|(n, _)| n.ends_with(ext)).unwrap().1
}

/// Without live search the buffer builds its graph as the vectors arrive
/// and the flush writes it: the graph `HnswGraphBuilder` builds over the
/// flushed vectors.
#[test]
fn a_flush_writes_the_graph_built_as_vectors_arrived() {
    let tmp = TempDir::new("flush-kept-graph");
    let dir = FsDirectory::open(tmp.path());
    {
        let (w, id) = vector_writer(&dir, false);
        for i in 0..3000 {
            add_vector_doc(&w, id, i);
        }
        w.commit().unwrap();
    }
    let (files, suffix) = single_segment(&dir, tmp.path());
    let vectors: Vec<Vec<f32>> = (0..3000).filter(|i| i % 5 != 0).map(unit).collect();
    let (vex, vem) = expected_graph_files(&vectors, None, &suffix);
    assert!(file(&files, ".vex") == vex.as_slice());
    assert!(file(&files, ".vem") == vem.as_slice());
}

/// Under an index sort the flush writes the graph built in arrival order,
/// renumbered to the sorted ordinals, as `Lucene99HnswVectorsWriter`'s
/// `writeSortingField` does.
#[test]
fn a_sorted_flush_renumbers_the_graph_built_as_vectors_arrived() {
    let tmp = TempDir::new("flush-sorted-graph");
    let dir = FsDirectory::open(tmp.path());
    const DOCS: i64 = 2500;
    // A permutation of the documents: 7919 is prime to 2500.
    let rank = |i: i64| (i * 7919) % DOCS;
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        w.set_ram_buffer_size_mb(64.0).unwrap();
        w.enable_explicit_documents().unwrap();
        let id = w
            .register_field(
                FieldInfo::new("_id", 0)
                    .with_index_options(IndexOptions::Docs)
                    .with_omit_norms(true),
            )
            .unwrap();
        let v = w
            .register_field(FieldInfo::new("v", 0).with_vectors(
                16,
                lucene_codecs::field_infos::VectorEncoding::Float32,
                lucene_codecs::field_infos::VectorSimilarityFunction::DotProduct,
            ))
            .unwrap();
        assert_eq!(v, 1);
        let r = w
            .register_field(FieldInfo::new("rank", 0).with_doc_values(
                DocValuesType::Numeric,
                DocValuesSkipIndexType::None,
                -1,
            ))
            .unwrap();
        w.set_index_sort(Some(&[crate::segment_info::IndexSortField::long(
            "rank", false, None,
        )]))
        .unwrap();
        let w = ConcurrentIndexWriter::new(w, 1).unwrap();
        for i in 0..DOCS {
            let doc = ExplicitDocument {
                stored: Vec::new(),
                fields: ExplicitFields {
                    inverted: vec![InvertedField {
                        field_number: id,
                        terms: vec![term(&format!("d{i}"), &[])].into(),
                        norm: None,
                    }],
                    doc_values: vec![StoredField {
                        field_number: r,
                        value: FieldValue::Long(rank(i)),
                    }],
                    ..ExplicitFields::default()
                },
            };
            let vectors = if i % 5 == 0 {
                Vec::new()
            } else {
                vec![crate::index_writer::DocumentVector::float32("v", unit(i))]
            };
            w.add_explicit_documents_with_vectors_in(None, vec![doc], vec![vectors])
                .unwrap();
        }
        w.commit().unwrap();
    }
    let (files, suffix) = single_segment(&dir, tmp.path());
    let arrived: Vec<i64> = (0..DOCS).filter(|i| i % 5 != 0).collect();
    let mut sorted = arrived.clone();
    sorted.sort_by_key(|&i| rank(i));
    let old_to_new: Vec<i32> = arrived
        .iter()
        .map(|i| i32::try_from(sorted.iter().position(|j| j == i).unwrap()).unwrap())
        .collect();
    let vectors: Vec<Vec<f32>> = arrived.iter().map(|&i| unit(i)).collect();
    let (vex, vem) = expected_graph_files(&vectors, Some(&old_to_new), &suffix);
    assert!(file(&files, ".vex") == vex.as_slice());
    assert!(file(&files, ".vem") == vem.as_slice());
}

/// A view holds each buffer's vector graph with the vectors it saw, and a
/// search of it finds a buffered vector as its own best match.
#[test]
fn a_view_holds_the_buffer_vector_graph() {
    let tmp = TempDir::new("live-view-graph");
    let dir = FsDirectory::open(tmp.path());
    let (w, id) = vector_writer(&dir, true);
    for i in 0..1000 {
        add_vector_doc(&w, id, i);
    }
    let view = w.open_live_view(None).unwrap();
    for i in 1000..1200 {
        add_vector_doc(&w, id, i);
    }
    let b = &view.buffers[0];
    let g = &b.vector_graphs[0];
    assert_eq!(g.count, 800, "every document but each fifth has a vector");
    assert_eq!(g.graph.len(), 960);
    let query = lucene_codecs::buffer_vectors::BufferQuery::Float32(unit(7));
    let hits = g.graph.search(&query, 3, g.count, None).unwrap();
    assert_eq!(hits[0].0, 7);
    // The documents after the view are not in it.
    let late = lucene_codecs::buffer_vectors::BufferQuery::Float32(unit(1101));
    let hits = g.graph.search(&late, 1, g.count, None).unwrap();
    assert!(hits[0].0 < 1000, "{hits:?}");
    let graph = std::sync::Arc::clone(&g.graph);
    w.close_live_view(&view);
    drop(view);
    w.flush().unwrap();
    // The flushed buffer, kept for views, reads its vectors from the
    // segment: its graph, and the vectors in it, are gone.
    // (An inserter task may still be finishing with it.)
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::sync::Arc::strong_count(&graph) > 1 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(
        std::sync::Arc::strong_count(&graph),
        1,
        "the flush, a view or an inserter still holds the graph"
    );
    let view = w.open_live_view(None).unwrap();
    assert!(view.buffers.iter().all(|b| b.vector_graphs.is_empty()));
    w.close_live_view(&view);
    w.commit().unwrap();
}

/// A writer whose `v` field is 64-d floats in the IVF format.
fn ivf_writer(dir: &FsDirectory) -> (ConcurrentIndexWriter<'_>, i32) {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_ram_buffer_size_mb(64.0).unwrap();
    w.enable_explicit_documents().unwrap();
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    w.register_field(FieldInfo::new("v", 0).with_vectors(
        64,
        lucene_codecs::field_infos::VectorEncoding::Float32,
        lucene_codecs::field_infos::VectorSimilarityFunction::DotProduct,
    ))
    .unwrap();
    w.set_knn_vectors_format_for_field(
        "v",
        lucene_codecs::per_field_knn_vectors::KnnVectorsFormat::ivf_quantized(64, 0, 0).unwrap(),
    );
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    w.enable_live_search().unwrap();
    (w, id)
}

/// Unit vector `i` of 64 dimensions, near one of 50 cluster means.
fn clustered(i: i64) -> Vec<f32> {
    let mut s = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 40) as f32 / (1u64 << 24) as f32 - 0.5
    };
    let c = i.rem_euclid(50) as u64;
    let mut v: Vec<f32> = (0..64u64)
        .map(|d| {
            let mean = ((c * 131 + d * 17) % 23) as f32 / 11.0 - 1.0;
            mean * 2.0 + next()
        })
        .collect();
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter_mut().for_each(|x| *x /= norm);
    v
}

fn add_clustered_doc(w: &ConcurrentIndexWriter<'_>, id: i32, i: i64) {
    let doc = ExplicitDocument {
        stored: Vec::new(),
        fields: ExplicitFields {
            inverted: vec![InvertedField {
                field_number: id,
                terms: vec![term(&format!("d{i}"), &[])].into(),
                norm: None,
            }],
            ..ExplicitFields::default()
        },
    };
    let vectors = vec![crate::index_writer::DocumentVector::float32(
        "v",
        clustered(i),
    )];
    w.add_explicit_documents_with_vectors_in(None, vec![doc], vec![vectors])
        .unwrap();
}

/// After a flush wrote an IVF field's clusters, the next buffer routes its
/// vectors to them, and a view's search of those lists finds the exact
/// neighbours. The buffer before that flush had none to route to.
#[test]
fn a_view_holds_the_buffer_ivf_lists() {
    let tmp = TempDir::new("live-view-ivf");
    let dir = FsDirectory::open(tmp.path());
    let (w, id) = ivf_writer(&dir);
    for i in 0..3000 {
        add_clustered_doc(&w, id, i);
    }
    let view = w.open_live_view(None).unwrap();
    assert!(view.buffers.iter().all(|b| b.vector_lists.is_empty()));
    w.close_live_view(&view);
    drop(view);
    w.flush().unwrap();
    for i in 3000..11_000 {
        add_clustered_doc(&w, id, i);
    }
    let view = w.open_live_view(None).unwrap();
    let b = view.buffers.iter().find(|b| b.in_slot).unwrap();
    let l = &b.vector_lists[0];
    assert_eq!(l.count, 8000);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while l.lists.assigned() < l.count && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(l.lists.assigned(), l.count, "the router finished");
    let score = |a: &[f32], b: &[f32]| {
        lucene_codecs::field_infos::VectorSimilarityFunction::DotProduct.score(a, b)
    };
    let mut found = 0usize;
    for qi in 0..20i64 {
        let q = clustered(100_000 + qi * 7);
        let mut want: Vec<(i32, f32)> = (0..8000)
            .map(|d| (d, score(&q, &clustered(i64::from(d) + 3000))))
            .collect();
        want.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let want: Vec<i32> = want.iter().take(10).map(|w| w.0).collect();
        let hits = l
            .lists
            .search(
                &lucene_codecs::buffer_vectors::BufferQuery::Float32(q),
                10,
                l.count,
                None,
                0,
            )
            .unwrap();
        found += hits.iter().filter(|h| want.contains(&h.0)).count();
    }
    assert!(found >= 180, "recall {found}/200");
    let lists = std::sync::Arc::clone(&l.lists);
    w.close_live_view(&view);
    drop(view);
    w.flush().unwrap();
    // The flushed buffer's lists went with it (a routing task may still be
    // returning).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::sync::Arc::strong_count(&lists) > 1 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(std::sync::Arc::strong_count(&lists), 1);
    assert!(!lists.schedule(), "retired");
    w.commit().unwrap();
}

/// A buffer with vectors stays readable as chunks after it leaves its slot
/// for a flush, and after its publish while a view reading it so is open:
/// the chunks hold its vectors (each fifth document has none).
#[test]
fn a_flushing_buffer_with_vectors_is_written_as_chunks() {
    let tmp = TempDir::new("live-flushing-vectors");
    let dir = FsDirectory::open(tmp.path());
    let (w, id) = vector_writer(&dir, true);
    for i in 0..1000 {
        add_vector_doc(&w, id, i);
    }
    let buffer = w.live_slot_buffers()[0].id;
    let slot_view = w.open_live_view(None).unwrap();
    let out = TempDir::new("live-flushing-vectors-out");
    let out_dir = FsDirectory::open(out.path());
    let vectors_bytes = |name: &str| {
        let s = w
            .live_lean_segment(buffer, 100..600, HashMap::new(), &[], false, &out_dir, name)
            .unwrap();
        assert!(matches!(s, super::LeanSegment::Written(..)));
        std::fs::read_dir(out.path())
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| {
                let n = e.file_name().into_string().unwrap();
                n.starts_with(&format!("{name}_")) && n.ends_with(".vec")
            })
            .map(|e| e.metadata().unwrap().len())
            .sum::<u64>()
    };
    let in_slot = vectors_bytes("_s");
    // 400 of documents 100..600 have a 16-dimension vector.
    assert!(in_slot >= 400 * 16 * 4, "{in_slot}");
    let batch = {
        let mut slot = super::write_slot(&w.slots[0]);
        w.begin_flush(0, &mut slot).unwrap()
    };
    let view = w.open_live_view(None).unwrap();
    assert!(view
        .buffers
        .iter()
        .any(|b| b.id == buffer && !b.in_slot && b.chunks));
    assert_eq!(vectors_bytes("_f"), in_slot);
    // With postings too: the flush only reads them.
    let with_postings = |name: &str| {
        w.live_buffer_segment(
            buffer,
            100..600,
            HashMap::from([(id, 500)]),
            &[],
            true,
            &out_dir,
            name,
        )
        .unwrap();
        with_postings_kinds(out.path(), name)
    };
    let slot_files = {
        // Written while in the slot, as reference: the same file kinds.
        let tmp2 = TempDir::new("live-flushing-vectors-ref");
        let d2 = FsDirectory::open(tmp2.path());
        let (w2, id2) = vector_writer(&d2, true);
        for i in 0..1000 {
            add_vector_doc(&w2, id2, i);
        }
        let b2 = w2.live_slot_buffers()[0].id;
        w2.live_buffer_segment(
            b2,
            100..600,
            HashMap::from([(id2, 500)]),
            &[],
            true,
            &out_dir,
            "_r",
        )
        .unwrap();
        with_postings_kinds(out.path(), "_r")
    };
    assert!(
        slot_files.contains("tim") && slot_files.contains("vec"),
        "{slot_files:?}"
    );
    assert_eq!(with_postings("_g"), slot_files);
    w.complete_flush(batch).unwrap();
    assert_eq!(vectors_bytes("_p"), in_slot);
    assert_eq!(with_postings("_q"), slot_files);
    w.close_live_view(&view);
    w.close_live_view(&slot_view);
}

fn with_postings_kinds(dir: &std::path::Path, name: &str) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with(&format!("{name}_")) || n.starts_with(&format!("{name}.")))
        .map(|n| n.rsplit('.').next().unwrap().to_owned())
        .collect()
}

/// Chunks written for searches of the buffers are views, not flushes: they
/// do not count towards `index.codec.adaptive_doc_values: auto`'s sample.
#[test]
fn live_chunks_do_not_feed_the_adaptive_sample() {
    let tmp = TempDir::new("live-adaptive-auto");
    let dir = FsDirectory::open(tmp.path());
    let mut iw = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    iw.enable_explicit_documents().unwrap();
    iw.set_adaptive_doc_values_auto();
    let ts = iw
        .register_field(FieldInfo::new("ts", 0).with_doc_values(
            DocValuesType::SortedNumeric,
            DocValuesSkipIndexType::None,
            -1,
        ))
        .unwrap();
    let w = ConcurrentIndexWriter::new(iw, 1).unwrap();
    w.enable_live_search().unwrap();
    let docs = (0..2_048i64)
        .map(|i| ExplicitDocument {
            stored: Vec::new(),
            fields: ExplicitFields {
                doc_values: vec![StoredField {
                    field_number: ts,
                    value: FieldValue::Long(i),
                }],
                ..ExplicitFields::default()
            },
        })
        .collect();
    w.add_explicit_documents(docs).unwrap();
    let id = w.live_slot_buffers()[0].id;
    // 40 chunks of 2,048 documents: more than the sample, were they counted.
    for n in 0..40 {
        w.live_buffer_segment(
            id,
            0..2_048,
            HashMap::new(),
            &[],
            n % 2 == 0,
            &dir,
            &format!("_c{n}"),
        )
        .unwrap();
    }
    assert_eq!(w.with_writer(|iw| iw.adaptive_doc_values_choice()), None);
}

/// A row updated again and again is held by the hot tier, only its latest
/// version is added, and every cut applies what is held: the version a search
/// reads is the last one acknowledged, and the versions it replaced were never
/// inverted.
#[test]
fn the_hot_tier_adds_only_the_latest_version_of_a_hot_row() {
    let tmp = TempDir::new("hot-tier");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    for i in 0..10 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    assert!(w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20)));
    assert!(!w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20)));
    for _ in 0..6 {
        w.soft_update_explicit_documents(id(2), vec![doc(&f, 2)], &[soft_delete(2)])
            .unwrap();
    }
    let st = w.hot_tier_stats().unwrap();
    // Two updates went through (not hot yet), the third was held, three more
    // replaced it.
    assert_eq!((st.written_through, st.admitted, st.coalesced), (2, 1, 3));
    assert_eq!(st.held_rows, 1);
    // Held: the buffer has the ten documents and the two written through.
    assert_eq!(w.pending_doc_count(), 12);
    // A live view is a cut: it applies the held version first.
    let view = w.open_live_view(None).unwrap();
    w.close_live_view(&view);
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.held_rows, st.drained), (0, 1));
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    assert_eq!(snap.buffers[0].max_doc, 13);
    // Every earlier version of d2 is hidden, the last one is not.
    assert_eq!(deleted_ids(&snap), [vec![2, 10, 11]]);
}

/// A flush and a commit drain the tier too, and a row updated once, as a bulk
/// update does, is never held.
#[test]
fn the_hot_tier_is_drained_by_flush_and_skips_rows_updated_once() {
    let tmp = TempDir::new("hot-tier-flush");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, false);
    for i in 0..50 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
    }
    w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20));
    for i in 0..50 {
        w.soft_update_explicit_documents(id(i), vec![doc(&f, i)], &[soft_delete(i)])
            .unwrap();
    }
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.admitted, st.held_rows, st.written_through), (0, 0, 50));
    for _ in 0..4 {
        w.soft_update_explicit_documents(id(7), vec![doc(&f, 7)], &[soft_delete(7)])
            .unwrap();
    }
    assert_eq!(w.hot_tier_stats().unwrap().held_rows, 1);
    w.commit().unwrap();
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.held_rows, st.drained), (0, 1));
    assert_eq!(w.drain_hot_tier().unwrap(), 0);
}

/// A writer with the sequence-number fields an engine registers, and an
/// update of row `i` that carries sequence number `seq`.
fn history_writer(
    dir: &FsDirectory,
    with_tombstone: bool,
    max_docs: Option<usize>,
) -> (ConcurrentIndexWriter<'_>, Fields, [i32; 4]) {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    if let Some(n) = max_docs {
        w.set_max_docs(n);
    }
    let numeric = |name: &str| {
        FieldInfo::new(name, 0).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        )
    };
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    let body = w
        .register_field(
            FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        )
        .unwrap();
    let soft = w
        .register_field(numeric("__soft_deletes").with_soft_deletes_field(true))
        .unwrap();
    let seq = w.register_field(numeric("_seq_no")).unwrap();
    let term = w.register_field(numeric("_primary_term")).unwrap();
    let version = w.register_field(numeric("_version")).unwrap();
    let tombstone = if with_tombstone {
        w.register_field(numeric("_tombstone")).unwrap()
    } else {
        -1
    };
    let source = w.register_field(FieldInfo::new("_source", 0)).unwrap();
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    (
        w,
        Fields { id, body, soft },
        [seq, term, version, tombstone.max(source)],
    )
}

fn history_doc(f: &Fields, ids: &[i32; 4], i: i64, seq: i64) -> ExplicitDocument {
    let mut d = doc(f, i);
    for (n, v) in [(ids[0], seq), (ids[1], 1), (ids[2], seq + 100)] {
        d.fields.doc_values.push(StoredField {
            field_number: n,
            value: FieldValue::Long(v),
        });
    }
    d
}

fn history() -> crate::hot_tier::HistoryStub {
    crate::hot_tier::HistoryStub {
        copy: vec!["_seq_no".to_string(), "_primary_term".to_string()],
        constants: vec![("_version".to_string(), 1), ("_tombstone".to_string(), 1)],
        source: Some(("_source".to_string(), b"superseded".to_vec())),
    }
}

/// The update the tier drops is replaced by a no-op that keeps its sequence
/// number and primary term, hidden by the soft-deletes field, with no id and
/// nothing inverted.
#[test]
fn a_dropped_update_leaves_a_no_op_with_its_sequence_number() {
    let tmp = TempDir::new("hot-tier-history");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, true, None);
    let held = crate::hot_tier::HeldOp::new(
        None,
        id(5),
        vec![history_doc(&f, &ids, 5, 77)],
        None,
        vec![soft_delete(5)],
    );
    let stub = w.history_stub(&history(), &held).unwrap();
    let values: Vec<(i32, i64)> = stub
        .fields
        .doc_values
        .iter()
        .map(|v| match v.value {
            FieldValue::Long(n) => (v.field_number, n),
            _ => unreachable!(),
        })
        .collect();
    let tombstone = w
        .field_infos()
        .iter()
        .find(|i| i.name == "_tombstone")
        .unwrap()
        .number;
    assert!(values.contains(&(ids[0], 77)), "{values:?}");
    assert!(values.contains(&(ids[1], 1)));
    assert!(values.contains(&(ids[2], 1)));
    assert!(values.contains(&(tombstone, 1)));
    assert!(values.contains(&(f.soft, 1)));
    assert!(stub.fields.inverted.is_empty() && stub.fields.points.is_empty());
    assert_eq!(stub.stored.len(), 1);
    assert!(matches!(&stub.stored[0].value, FieldValue::Binary(b) if b == b"superseded"));
}

/// Without a field the stub needs the dropped update is applied whole, so the
/// history is never short of a sequence number.
#[test]
fn a_dropped_update_is_applied_whole_when_no_no_op_can_be_built() {
    let tmp = TempDir::new("hot-tier-history-whole");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, false, None);
    let held = crate::hot_tier::HeldOp::new(
        None,
        id(5),
        vec![history_doc(&f, &ids, 5, 77)],
        None,
        vec![soft_delete(5)],
    );
    assert!(w.history_stub(&history(), &held).is_none());
    w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20).with_history(history()));
    for i in 0..6 {
        w.soft_update_explicit_documents(
            id(5),
            vec![history_doc(&f, &ids, 5, 10 + i)],
            &[soft_delete(5)],
        )
        .unwrap();
    }
    // Two written through, one held, three dropped and applied whole.
    assert_eq!(w.pending_doc_count(), 5);
    w.drain_hot_tier().unwrap();
    assert_eq!(w.pending_doc_count(), 6);
}

/// With the stub fields registered every dropped update leaves a stub: six
/// updates add six documents, one per sequence number.
#[test]
fn every_sequence_number_of_a_hot_row_is_in_the_buffer() {
    let tmp = TempDir::new("hot-tier-history-all");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, true, None);
    w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20).with_history(history()));
    for i in 0..6 {
        w.soft_update_explicit_documents(
            id(5),
            vec![history_doc(&f, &ids, 5, 10 + i)],
            &[soft_delete(5)],
        )
        .unwrap();
    }
    w.drain_hot_tier().unwrap();
    assert_eq!(w.pending_doc_count(), 6);
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.written_through, st.coalesced), (2, 3));
}

/// A failed apply is reported to every later write and cut, and the documents
/// a held update will add count against the limit when it is acknowledged.
#[test]
fn a_failed_held_update_is_reported_and_the_document_limit_is_checked_early() {
    let tmp = TempDir::new("hot-tier-failed");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, true, Some(3));
    w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20));
    let send = |seq: i64| {
        w.soft_update_explicit_documents(
            id(1),
            vec![history_doc(&f, &ids, 1, seq)],
            &[soft_delete(1)],
        )
    };
    for seq in 0..3 {
        send(seq).unwrap();
    }
    assert_eq!(w.hot_tier_stats().unwrap().held_rows, 1);
    // No more room for what it holds and what comes: refused now, not when
    // the held update is applied.
    let refused = send(9);
    assert!(
        matches!(refused, Err(crate::index_writer::Error::TooManyDocs(_))),
        "{refused:?} {:?} {}",
        w.hot_tier_stats(),
        w.pending_doc_count()
    );
    // A failure while applying sticks.
    w.hot_fail(&crate::index_writer::explicit_error("disk full"));
    let e = w.drain_hot_tier().unwrap_err().to_string();
    assert!(e.contains("disk full"), "{e}");
    assert!(send(10).is_err());
}

#[test]
fn unsupported_columns_keep_point_bounds_across_fallback() {
    let tmp = TempDir::new("point-column-fallback");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let cfg = w.cfg();
    let price = cfg.field_by_name("price").unwrap().number;
    let point = |n: u64| StoredField {
        field_number: price,
        value: FieldValue::Binary(n.to_be_bytes().to_vec()),
    };
    let mut chunk = chunk_fields::ChunkFields::default();
    let mut fields = ExplicitFields {
        registered: vec![price],
        points: vec![point(7)],
        ..Default::default()
    };
    chunk.record(0, &fields, &cfg);
    assert_eq!(chunk.range(0, 1, true).unwrap().0, [price]);
    assert!(chunk.range(1, 2, true).unwrap().1.is_empty());
    // An unknown field forces fallback. Its sibling still contributes to
    // the bounds, as do points in later documents.
    fields.points = vec![
        StoredField {
            field_number: i32::MAX,
            value: FieldValue::Int(1),
        },
        point(2),
    ];
    chunk.record(1, &fields, &cfg);
    assert!(chunk.gave_up());
    assert!(chunk.range(0, 2, true).is_none());
    chunk.give_up();
    fields.points = vec![point(11)];
    chunk.record(2, &fields, &cfg);
    let bounds = &chunk.all_bounds()[&price];
    assert_eq!(bounds.count, 3);
    assert_eq!(bounds.min, 2u64.to_be_bytes());
    assert_eq!(bounds.max, 11u64.to_be_bytes());
}

#[test]
fn refused_vector_soft_updates_leave_the_buffer_untouched() {
    let tmp = TempDir::new("vector-soft-update");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let result = w.soft_update_explicit_documents_with_vectors_in(
        None,
        id(1),
        vec![doc(&f, 1)],
        vec![vec![]],
        &[],
    );
    assert!(matches!(
        result,
        Err(crate::index_writer::Error::NoSoftDeletesSupplied)
    ));
    let err = w
        .soft_update_explicit_documents_with_vectors_in(
            None,
            id(1),
            vec![doc(&f, 1)],
            vec![],
            &[soft_delete(1)],
        )
        .unwrap_err();
    assert!(err.to_string().contains("one vector list per document"));
    assert_eq!(w.pending_doc_count(), 0);
    w.soft_update_explicit_documents_with_vectors_in(
        None,
        id(1),
        vec![doc(&f, 1)],
        vec![vec![]],
        &[soft_delete(1)],
    )
    .unwrap();
    assert_eq!(w.pending_doc_count(), 1);
}

#[test]
fn widening_norms_preserves_signed_bytes_and_zero_fills_gaps() {
    let mut c = NormColumn::Narrow(Vec::new());
    c.set(0, -128);
    c.set(1, 127);
    c.set(3, i64::MAX);
    c.set(1, i64::MIN);
    assert_eq!(c.get(0), Some(-128));
    assert_eq!(c.get(4), None);
    assert_eq!(c.to_vec_from(1, 5), [i64::MIN, 0, i64::MAX, 0]);
    assert!(c.ram_bytes() >= 4 * 8);
}

#[test]
fn soft_resets_do_not_clear_hard_deletes_or_allocate_absent_words() {
    let mut deleted = Deletes::default();
    deleted.soft.set(128, false);
    assert_eq!(deleted.soft.ram_bytes(), 0);
    deleted.soft.set(63, true);
    deleted.hard.set(63, true);
    deleted.soft.set(63, false);
    deleted.soft.set(64, true);
    assert_eq!(deleted.docs(64), [63]);
    assert_eq!(deleted.docs(65), [63, 64]);
    deleted.soft.set(64, false);
    assert_eq!(deleted.docs(65), [63]);
}

#[test]
fn live_stored_values_preserve_float_bits_and_shared_strings() {
    let mut arena = StoredArena::default();
    let fields = [
        FieldValue::Int(i32::MIN),
        FieldValue::Float(-0.0),
        FieldValue::Double(f64::from_bits(0x7ff8_0000_0000_0123)),
        FieldValue::Shared("你好".into()),
    ]
    .map(|value| StoredField {
        field_number: 7,
        value,
    });
    arena.push(&fields);
    let values = arena.document(0).unwrap();
    assert!(matches!(values[0].value, FieldValue::Int(i32::MIN)));
    assert!(matches!(values[1].value, FieldValue::Float(v) if v.to_bits() == (-0.0f32).to_bits()));
    assert!(
        matches!(values[2].value, FieldValue::Double(v) if v.to_bits() == 0x7ff8_0000_0000_0123)
    );
    assert!(matches!(&values[3].value, FieldValue::String(s) if s == "你好"));
    arena.bytes[4] = u8::MAX;
    assert!(arena.document(0).is_none());
}

#[test]
fn mixed_live_values_are_selected_by_the_requested_column_kind() {
    let values = [
        FieldValue::Int(-3),
        FieldValue::Long(7),
        FieldValue::Shared("b".into()),
        FieldValue::String("a".into()),
        FieldValue::Binary(b"b".to_vec()),
    ];
    assert_eq!(
        LiveDocValue::of(DocValuesType::SortedNumeric, values.iter()),
        Some(LiveDocValue::Numbers(vec![-3, 7]))
    );
    assert_eq!(
        LiveDocValue::of(DocValuesType::SortedSet, values.iter()),
        Some(LiveDocValue::Bytes(vec![b"a".to_vec(), b"b".to_vec()]))
    );
}

#[test]
fn delete_term_projection_ignores_unrelated_updates_and_refuses_queries() {
    let nodes = [
        Arc::new(DeleteNode::Queries(vec![])),
        Arc::new(DeleteNode::DocValuesUpdates(vec![
            DocValuesUpdate::Binary {
                term: id(0),
                field: "tag".into(),
                value: None,
            },
            DocValuesUpdate::Numeric {
                term: id(1),
                field: "price".into(),
                value: Some(7),
            },
            soft_delete(2),
        ])),
    ];
    assert_eq!(
        delete_terms(&nodes, Some("__soft_deletes")).unwrap(),
        [id(2)]
    );
    let query = Arc::new(DeleteNode::Queries(vec![DeleteQuery::Term(id(1))]));
    assert!(delete_terms(&[query], None).is_none());
}

#[test]
fn live_ranges_and_vector_requests_obey_the_view_cut() {
    let tmp = TempDir::new("live-view-cut");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    w.add_explicit_documents(vec![doc(&f, 0)]).unwrap();
    let view = w.open_live_view(None).unwrap();
    w.add_explicit_documents(vec![doc(&f, 1)]).unwrap();
    let snapshot = w
        .live_view_snapshot_from(&view, &body(false, &["common"]), &[1])
        .unwrap();
    assert_eq!(snapshot.buffers[0].max_doc, 1);
    assert!(snapshot.buffers[0].fields.is_empty());
    let vectors = w.live_document_vectors(&view, 0, 0, f.id).unwrap();
    assert!(vectors.own.is_empty() && vectors.children.is_empty());
    for (buffer, doc) in [(0, -1), (0, 1), (1, 0)] {
        assert!(w.live_document_vectors(&view, buffer, doc, f.id).is_err());
    }
    let id = view.buffers[0].id;
    for range in [-1..1, 1..1, 0..3] {
        assert!(matches!(
            w.live_lean_segment(id, range, HashMap::new(), &[], true, &dir, "_bad"),
            Err(Error::LiveSearch(_))
        ));
    }
    w.close_live_view(&view);
}

#[test]
fn vector_accounting_includes_document_slots_names_and_encoded_widths() {
    use crate::index_writer::DocumentVector;
    let docs = vec![
        vec![],
        vec![
            DocumentVector::byte("v", vec![1, 2, 3]),
            DocumentVector::float32("vec", vec![2., 3.]),
        ],
    ];
    assert_eq!(vectors_bytes(&docs), 2 * 24 + 1 + 3 + 3 + 2 * 4);
    assert!(
        matches!(buffer_vector(&docs[1][0].value),lucene_codecs::buffer_vectors::BufferVector::Byte(bytes) if bytes.as_slice() == [1,2,3])
    );
}

#[test]
fn incompatible_vectors_disable_the_index_for_the_rest_of_the_buffer() {
    use crate::index_writer::DocumentVector;
    for (live, ivf) in [(false, false), (true, false), (true, true)] {
        let tmp = TempDir::new("incompatible-buffer-vectors");
        let dir = FsDirectory::open(tmp.path());
        let (w, _) = if ivf {
            // IVF lists use the previous flush's clusters.
            let (w, id) = ivf_writer(&dir);
            for i in 0..3000 {
                add_clustered_doc(&w, id, i);
            }
            w.flush().unwrap();
            (w, id)
        } else {
            vector_writer(&dir, live)
        };
        let cfg = w.cfg();
        let number = cfg.vector_field_number("v").unwrap();
        let mut columns = LiveColumns::default();
        let valid = [DocumentVector::float32(
            "v",
            if ivf { vec![0.125; 64] } else { unit(1) },
        )];
        columns.record_vectors(0, &valid, &cfg, live);
        assert_eq!(columns.lists.len(), usize::from(ivf));
        assert_eq!(columns.graphs.len(), usize::from(!ivf));
        let wrong = [
            DocumentVector::float32("v", vec![1.0]),
            DocumentVector::float32("unknown", vec![1.0]),
        ];
        columns.record_vectors(1, &wrong, &cfg, live);
        columns.record_vectors(2, &valid, &cfg, live);
        assert!(columns.lists.is_empty() && columns.graphs.is_empty());
        assert_eq!(columns.no_graph, [number]);
    }
}

/// A view keeps saying whether its documents carry payloads, whatever comes
/// after it.
#[test]
fn a_later_payload_does_not_change_a_view() {
    let tmp = TempDir::new("live-payloads");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    w.add_explicit_documents(vec![doc(&f, 0)]).unwrap();
    let view = w.open_live_view(None).unwrap();
    let read = |view: &LiveView| {
        let mut snap = w
            .live_view_snapshot(view, &body(true, &["common"]))
            .unwrap();
        snap.buffers.remove(0).fields.remove(0)
    };
    let before = read(&view);
    let mut later = doc(&f, 1);
    let mut common = term("common", &[0]);
    common.payloads = vec![b"xy".to_vec()];
    later.fields.inverted[1].terms = vec![common].into();
    w.add_explicit_documents(vec![later]).unwrap();
    let after = read(&view);
    assert!(!before.info.store_payloads && !after.info.store_payloads);
    assert_eq!(before.terms, after.terms);
    let newer = w.open_live_view(None).unwrap();
    let newer = read(&newer);
    assert!(newer.info.store_payloads);
    assert_eq!(newer.terms[0].payload_bytes, b"xy");
}

/// A pending update that takes a mark back shows in an ID lookup as it does
/// in a view, before and after the buffer applies it; a document added with
/// its mark stays deleted.
#[test]
fn a_pending_reset_reads_the_same_everywhere() {
    let tmp = TempDir::new("live-reset");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    let [version, seq, primary] = ["_version", "_seq_no", "_primary_term"].map(|name| {
        w.register_field(FieldInfo::new(name, 0).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        ))
        .unwrap()
    });
    let make = |i: i64, dead: bool| {
        let mut d = doc(&f, i);
        let mut values = vec![(version, 1), (seq, i), (primary, 1)];
        if dead {
            values.push((f.soft, 1));
        }
        for (field_number, value) in values {
            d.fields.doc_values.push(StoredField {
                field_number,
                value: FieldValue::Long(value),
            });
        }
        d
    };
    let reset = |i: i64| {
        let DocValuesUpdate::Numeric { term, field, .. } = soft_delete(i) else {
            unreachable!()
        };
        w.update_doc_values(
            id(i),
            &[DocValuesUpdate::Numeric {
                term,
                field,
                value: None,
            }],
        )
        .unwrap();
    };
    let deleted = || deleted_ids(&w.live_snapshot(&body(false, &["common"]), None).unwrap());
    let found = |i: i64| {
        let id = format!("d{i}");
        w.live_id(id.as_bytes(), false, None).unwrap().is_some()
    };
    w.add_explicit_documents(vec![make(0, true), make(1, false)])
        .unwrap();
    w.update_doc_values(id(1), &[soft_delete(1)]).unwrap();
    // This add applies the mark to the buffer.
    w.add_explicit_documents(vec![make(2, false)]).unwrap();
    assert_eq!(deleted(), [vec![0, 1]]);
    assert_eq!([found(0), found(1), found(2)], [false, false, true]);
    reset(0);
    reset(1);
    for _ in 0..2 {
        assert_eq!(deleted(), [vec![0]]);
        assert_eq!([found(0), found(1)], [false, true]);
        w.add_explicit_documents(vec![make(3, false)]).unwrap();
    }
    w.commit().unwrap();
    assert_eq!(
        crate::segment_infos::read_latest(&dir).unwrap().segments[0].soft_del_count,
        1
    );
}

/// Closing a view, or a clone of it, again releases nothing more: another
/// view of the same buffer still reads it.
#[test]
fn a_second_close_of_a_view_does_nothing() {
    let tmp = TempDir::new("live-closed-twice");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    w.add_explicit_documents(vec![doc(&f, 0)]).unwrap();
    let (a, b) = (
        w.open_live_view(None).unwrap(),
        w.open_live_view(None).unwrap(),
    );
    w.commit().unwrap();
    w.release_live(w.with_writer(|iw| iw.segment_infos().version))
        .unwrap();
    w.close_live_view(&a);
    w.close_live_view(&a);
    w.close_live_view(&a.clone());
    assert_eq!(
        deleted_ids(&w.live_view_snapshot(&b, &body(false, &["common"])).unwrap()),
        [Vec::<i32>::new()]
    );
    w.close_live_view(&b);
    assert!(w.live_flushes().retained.is_empty());
}

/// Once a flush gives its charge back, the columns and postings a view keeps
/// for chunks are live search's to report, and go when it closes.
#[test]
fn published_chunk_columns_are_counted() {
    let tmp = TempDir::new("live-chunk-bytes");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let view = w.open_live_view(None).unwrap();
    flush(&w);
    let postings = || {
        w.live_flushes()
            .retained
            .values()
            .map(|f| f.postings.bytes())
            .sum::<usize>()
    };
    let columns = || {
        let chunks: usize = w
            .live_flushes()
            .retained
            .values()
            .map(|f| f.columns.chunk_ram_bytes())
            .sum();
        chunks + postings()
    };
    let (bytes, kept) = (w.live_bytes(), columns());
    w.close_live_view(&view);
    let freed = kept - columns();
    assert!(freed > 0);
    assert_eq!(bytes - w.live_bytes(), freed);
    assert_eq!(
        postings(),
        0,
        "its segment's postings are read in their place"
    );
}

/// A range past the buffer's end is refused before anything is sized by it.
#[test]
fn a_chunk_past_the_buffer_is_refused_unread() {
    let tmp = TempDir::new("live-chunk-range");
    let dir = FsDirectory::open(tmp.path());
    let w = columns_writer(&dir);
    let id = w.live_slot_buffers()[0].id;
    let chunk = |range| w.live_buffer_segment(id, range, HashMap::new(), &[], false, &dir, "_c");
    for range in [0..i32::MAX, 400..401, 5..5] {
        let e = chunk(range).unwrap_err().to_string();
        assert!(e.contains("of a buffer of 400"), "{e}");
    }
    chunk(0..400).unwrap();
}

/// The writer handed back holds no files for live search: a segment it
/// merges away is deleted with the commit that had it.
#[test]
fn the_writer_handed_back_keeps_no_files_for_views() {
    let tmp = TempDir::new("live-into-writer");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, true);
    for i in 0..2 {
        w.add_explicit_documents(vec![doc(&f, i)]).unwrap();
        w.commit().unwrap();
    }
    let mut w = w.into_writer().unwrap();
    let names: Vec<String> = w
        .segment_infos()
        .segments
        .iter()
        .map(|s| format!("{}.", s.segment_name))
        .collect();
    assert_eq!(names.len(), 2);
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    let left: Vec<String> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|f| names.iter().any(|n| f.starts_with(n.as_str())))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// What the hot tier acknowledged keeps its room under the document limit: a
/// plain add cannot take it, and applying what is held is never refused.
#[test]
fn held_documents_keep_their_room_under_the_limit() {
    let tmp = TempDir::new("hot-tier-limit");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, true, Some(3));
    w.enable_hot_tier(crate::hot_tier::HotTierConfig::with_budget(1 << 20));
    for seq in 0..3 {
        w.soft_update_explicit_documents(
            id(1),
            vec![history_doc(&f, &ids, 1, seq)],
            &[soft_delete(1)],
        )
        .unwrap();
    }
    assert_eq!(w.hot_tier_stats().unwrap().held_rows, 1);
    assert!(matches!(
        w.add_explicit_documents(vec![history_doc(&f, &ids, 2, 9)]),
        Err(crate::index_writer::Error::TooManyDocs(3))
    ));
    w.commit().unwrap();
    assert_eq!(w.hot_tier_stats().unwrap().held_rows, 0);
}

/// Live search switched on while an add waits for its slot: the document the
/// add buffers next is kept as live search reads it.
#[test]
fn an_add_waiting_for_its_slot_sees_live_search_switched_on() {
    let tmp = TempDir::new("live-switched-on");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 1, false);
    let slot = super::write_slot(&w.slots[0]);
    std::thread::scope(|s| {
        let add = s.spawn(|| w.add_explicit_documents(vec![doc(&f, 0)]).unwrap());
        // Long enough for the add to reach the slot; it passes either way.
        std::thread::sleep(std::time::Duration::from_millis(100));
        // What `enable_live_search` does with every slot held.
        w.live_flushes().keep_history(0);
        w.live.store(true, Ordering::Release);
        drop(slot);
        add.join().unwrap();
    });
    let snap = w.live_snapshot(&body(false, &["common"]), None).unwrap();
    assert_eq!(snap.buffers[0].max_doc, 1);
    let view = w.open_live_view(None).unwrap();
    assert_eq!(w.live_document(&view, 0, 0).unwrap().len(), 2);
    w.close_live_view(&view);
}

/// A no-op needs every copied field from one document of the dropped
/// update: a document with some of them is not it.
#[test]
fn a_no_op_copies_from_a_document_with_every_field() {
    let tmp = TempDir::new("hot-tier-history-partial");
    let dir = FsDirectory::open(tmp.path());
    let (w, f, ids) = history_writer(&dir, true, None);
    let whole = history_doc(&f, &ids, 5, 77);
    let mut partial = whole.clone();
    partial
        .fields
        .doc_values
        .retain(|v| v.field_number != ids[0]);
    let held = |docs| crate::hot_tier::HeldOp::new(None, id(5), docs, None, vec![soft_delete(5)]);
    let stub = w
        .history_stub(&history(), &held(vec![whole, partial.clone()]))
        .unwrap();
    assert!(stub
        .fields
        .doc_values
        .iter()
        .any(|v| v.field_number == ids[0]));
    assert!(w.history_stub(&history(), &held(vec![partial])).is_none());
}

/// Registers the version fields `live_id` reads and returns a maker of
/// root documents carrying them.
fn versioned(w: &ConcurrentIndexWriter<'_>, f: &Fields) -> impl Fn(i64) -> ExplicitDocument {
    let [version, seq, primary] = ["_version", "_seq_no", "_primary_term"].map(|name| {
        w.register_field(FieldInfo::new(name, 0).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        ))
        .unwrap()
    });
    let f = f.clone();
    move |i: i64| {
        let mut d = doc(&f, i);
        for (field_number, value) in [(version, 1), (seq, i), (primary, 1)] {
            d.fields.doc_values.push(StoredField {
                field_number,
                value: FieldValue::Long(value),
            });
        }
        d
    }
}

#[test]
fn live_id_skips_a_busy_slot_its_filter_rules_out() {
    let tmp = TempDir::new("live-id-busy");
    let dir = FsDirectory::open(tmp.path());
    let (w, f) = open(&dir, 2, true);
    let make = versioned(&w, &f);
    w.add_explicit_documents(vec![make(1)]).unwrap();
    let busy = w
        .slots
        .iter()
        .position(|s| read_slot(s).has_docs())
        .expect("a slot holds d1");
    // A writer adding to the slot holds its lock for the whole add.
    let held = write_slot(&w.slots[busy]);
    std::thread::scope(|s| {
        let (tx, rx) = std::sync::mpsc::channel();
        let w = &w;
        s.spawn(move || tx.send(w.live_id(b"d2", false, None).unwrap()).unwrap());
        let missed = rx.recv_timeout(std::time::Duration::from_secs(10));
        drop(held);
        assert_eq!(missed, Ok(None), "the lookup waited for the busy slot");
    });
    assert!(w.live_id(b"d1", false, None).unwrap().is_some());
}

#[test]
fn live_id_finds_every_id_added_concurrently_through_flushes() {
    let tmp = TempDir::new("live-id-concurrent");
    let dir = FsDirectory::open(tmp.path());
    // A small buffer, so slots flush while others add and look up.
    let (w, f) = open_with(&dir, 4, true, 0.25);
    let make = versioned(&w, &f);
    std::thread::scope(|s| {
        for t in 0..4i64 {
            let (w, make) = (&w, &make);
            s.spawn(move || {
                for n in 0..3_000i64 {
                    let i = n * 4 + t;
                    w.add_explicit_documents(vec![make(i)]).unwrap();
                    // As the engine does under the ID's lock: the add came first.
                    let id = format!("d{i}");
                    assert!(
                        w.live_id(id.as_bytes(), false, None).unwrap().is_some(),
                        "{id}"
                    );
                    let absent = format!("x{i}");
                    assert_eq!(w.live_id(absent.as_bytes(), false, None).unwrap(), None);
                }
            });
        }
    });
    for i in (0..12_000i64).step_by(997) {
        assert!(w
            .live_id(format!("d{i}").as_bytes(), false, None)
            .unwrap()
            .is_some());
    }
}

/// An ID lookup reads the log entries naming its ID and every entry by
/// anything else, in log order, and none once they are trimmed or cleared.
#[test]
fn an_id_lookup_reads_only_the_log_entries_that_can_reach_it() {
    use crate::concurrent_writer::DeleteLog;
    let mut log = DeleteLog::default();
    log.push(DeleteNode::terms(vec![id(1)]));
    log.index_by_id();
    log.push(DeleteNode::terms(vec![id(2)]));
    log.push(DeleteNode::DocValuesUpdates(vec![soft_delete(1)]));
    log.push(DeleteNode::terms(vec![Term::new("body", b"rare".to_vec())]));
    log.push(DeleteNode::terms(vec![id(1), id(2)]));
    log.push(DeleteNode::Queries(Vec::new()));
    let positions = |log: &DeleteLog, from, i: i64| {
        let want = log.since_for_id(from, format!("d{i}").as_bytes());
        want.iter()
            .map(|n| log.nodes.iter().position(|m| Arc::ptr_eq(m, n)).unwrap() + log.base)
            .collect::<Vec<_>>()
    };
    assert_eq!(positions(&log, 0, 1), [0, 2, 3, 4]);
    assert_eq!(positions(&log, 0, 2), [1, 3, 4]);
    assert_eq!(positions(&log, 2, 2), [3, 4]);
    assert_eq!(positions(&log, 0, 3), [3]);
    log.pop_front();
    log.pop_front();
    assert_eq!(positions(&log, 0, 1), [2, 3, 4]);
    assert_eq!(positions(&log, 0, 2), [3, 4]);
    log.clear_to(log.end());
    assert!(log.since_for_id(0, b"d1").is_empty());
    log.push(DeleteNode::terms(vec![id(1)]));
    assert_eq!(positions(&log, 0, 1), [6]);
    let without = DeleteLog::default();
    assert!(without.since_for_id(0, b"d1").is_empty());
}
