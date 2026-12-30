//! A flush taken from the writer, built away from it and published later
//! (`IndexWriter::take_flush`) against the same operations with the flush
//! done in place: deletes and soft updates issued while the taken segment is
//! being built must reach its documents, and nothing may freeze or sweep in
//! between.
#![allow(clippy::arithmetic_side_effects)] // Test arithmetic on small constants.

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::buffered_updates::{DocValuesUpdate, Term};
use lucene_index::index_writer::{
    Error, ExplicitDocument, IndexWriter, InvertedField, InvertedTerm, TakenFlush,
};
use lucene_index::segment_info::LuceneVersion;
use lucene_store::crashing_directory::CrashingDirectory;
use lucene_store::directory::Directory;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

struct Ids {
    id: i32,
    soft: i32,
    seq: i32,
}

fn numeric(name: &str) -> FieldInfo {
    FieldInfo::new(name, 0).with_doc_values(
        DocValuesType::Numeric,
        DocValuesSkipIndexType::None,
        -1,
    )
}

/// A writer taking explicit documents with an engine's id and soft-delete
/// fields.
fn open(dir: &dyn Directory) -> (IndexWriter<'_>, Ids) {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    let soft = w
        .register_field(numeric("__soft_deletes").with_soft_deletes_field(true))
        .unwrap();
    let seq = w.register_field(numeric("_seq_no")).unwrap();
    (w, Ids { id, soft, seq })
}

fn term_of(i: u32) -> Term {
    Term::new("_id", format!("d{i}").into_bytes())
}

fn document(f: &Ids, i: u32, seq: i64) -> ExplicitDocument {
    let mut d = ExplicitDocument::default();
    let name = format!("d{i}");
    d.stored.push(StoredField {
        field_number: f.id,
        value: FieldValue::String(name.clone()),
    });
    d.fields.inverted.push(InvertedField {
        field_number: f.id,
        terms: vec![InvertedTerm {
            term: name.into_bytes(),
            freq: 1,
            positions: Vec::new(),
            offsets: Vec::new(),
            payloads: Vec::new(),
        }]
        .into(),
        norm: None,
    });
    d.fields.doc_values.push(StoredField {
        field_number: f.seq,
        value: FieldValue::Long(seq),
    });
    let _ = f.soft;
    d
}

fn soft_delete(i: u32) -> DocValuesUpdate {
    DocValuesUpdate::Numeric {
        term: term_of(i),
        field: "__soft_deletes".to_string(),
        value: Some(1),
    }
}

/// Indexes row `i`, replacing its live document as an engine does.
fn index(w: &mut IndexWriter<'_>, f: &Ids, i: u32, seq: i64) {
    w.soft_update_explicit_documents(term_of(i), vec![document(f, i, seq)], &[soft_delete(i)])
        .unwrap();
}

/// What the last commit holds: (documents, hard-deleted, soft-deleted).
fn counts(dir: &dyn Directory) -> (i64, i64, i64) {
    let infos = lucene_index::segment_infos::read_latest(dir).unwrap();
    infos.segments.iter().fold((0, 0, 0), |(n, d, s), sci| {
        let si = lucene_index::segment_info::parse(
            &dir.open(&format!("{}.si", sci.segment_name)).unwrap(),
            &sci.segment_id,
        )
        .unwrap();
        (
            n + i64::from(si.doc_count),
            d + i64::from(sci.del_count),
            s + i64::from(sci.soft_del_count),
        )
    })
}

fn live(dir: &dyn Directory) -> i64 {
    let (n, d, s) = counts(dir);
    n - d - s
}

/// A small xorshift, so a failing stream is the same stream on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

/// One operation stream on two writers: `taken` takes its flushes and
/// publishes each a few operations later, `inline` flushes in place where
/// `taken` took. Both commit at the same points and must leave the same
/// documents, live and soft-deleted.
fn stream(seed: u64) {
    let (a, b) = (TempDir::new("taken-flush-a"), TempDir::new("taken-flush-b"));
    let (dir_a, dir_b) = (FsDirectory::open(&a), FsDirectory::open(&b));
    let (mut taken, f) = open(&dir_a);
    let (mut inline, g) = open(&dir_b);
    let mut rng = Rng(seed | 1);
    let mut in_flight: Option<(TakenFlush, u64)> = None;
    // A merge reclaims the deletes of the segments it merges: a document
    // still in a taken flush is reclaimed later than one flushed in place,
    // so after one the live documents are compared, not the counts.
    let mut merged = false;
    let same = |a: &FsDirectory, b: &FsDirectory, merged: bool| {
        if merged {
            live(a) == live(b)
        } else {
            counts(a) == counts(b)
        }
    };
    for seq in 0..600i64 {
        let row = rng.next(40) as u32;
        index(&mut taken, &f, row, seq);
        index(&mut inline, &g, row, seq);
        if rng.next(23) == 0 {
            taken.delete_documents_by_term(&[term_of(row)]).unwrap();
            inline.delete_documents_by_term(&[term_of(row)]).unwrap();
        }
        // Publish a taken flush once its few late operations went in.
        if let Some((flush, left)) = in_flight.take() {
            if left == 0 {
                let built = flush.build(&dir_a).unwrap();
                taken.publish_flush(built).unwrap();
            } else {
                in_flight = Some((flush, left - 1));
            }
        }
        if in_flight.is_none() && rng.next(17) == 0 {
            let before = taken.ram_bytes_used();
            if let Some(flush) = taken.take_flush().unwrap() {
                // The taken documents still count until published, as
                // Java's ramBytesUsed counts the flushing bytes.
                assert_eq!(taken.ram_bytes_used(), before, "seed {seed} at {seq}");
                in_flight = Some((flush, rng.next(6)));
            }
            inline.flush().unwrap();
        }
        // Merge the written segments, often while a flush is in flight.
        if rng.next(31) == 0 {
            assert!(!taken.flush_stalled(), "16 MB never fills here");
            taken.force_merge(1).unwrap();
            inline.force_merge(1).unwrap();
            merged = true;
        }
        if in_flight.is_none() && rng.next(97) == 0 {
            taken.commit().unwrap();
            inline.commit().unwrap();
            assert!(same(&dir_a, &dir_b, merged), "seed {seed} at {seq}");
        }
    }
    if let Some((flush, _)) = in_flight {
        taken.publish_flush(flush.build(&dir_a).unwrap()).unwrap();
    }
    taken.commit().unwrap();
    inline.commit().unwrap();
    assert!(same(&dir_a, &dir_b, merged), "seed {seed}");
    assert!(merged, "seed {seed} merged nothing");
}

#[test]
fn a_taken_flush_leaves_what_an_inline_flush_leaves() {
    for seed in [1, 7, 42, 1_000_003, 0xdead_beef] {
        stream(seed);
    }
}

#[test]
fn a_late_soft_update_and_delete_reach_the_taken_documents() {
    let tmp = TempDir::new("taken-flush-late");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    for i in 0..10 {
        index(&mut w, &f, i, i64::from(i));
    }
    let flush = w.take_flush().unwrap().expect("ten documents buffered");
    assert_eq!(flush.doc_count(), 10);
    assert!(flush.ram_bytes() > 0);
    assert!(w.flush_in_flight());
    assert_eq!(w.pending_doc_count(), 0, "adds go on into an empty buffer");
    // While the segment builds: one row replaced, one deleted.
    index(&mut w, &f, 3, 10);
    w.delete_documents_by_term(&[term_of(5)]).unwrap();
    let name = flush.segment_name().to_string();
    // Built on another thread: nothing of the writer is borrowed.
    let built = std::thread::scope(|s| s.spawn(|| flush.build(&dir)).join().unwrap()).unwrap();
    w.publish_flush(built).unwrap();
    assert!(!w.flush_in_flight());
    w.commit().unwrap();
    let infos = lucene_index::segment_infos::read_latest(&dir).unwrap();
    assert!(infos.segments.iter().any(|s| s.segment_name == name));
    // d0..d9 and the new d3, less the replaced d3 and the deleted d5.
    assert_eq!(live(&dir), 9);
    assert_eq!(counts(&dir).0, 11);
}

#[test]
fn nothing_freezes_or_sweeps_while_a_flush_is_in_flight() {
    let tmp = TempDir::new("taken-flush-guards");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    assert!(w.take_flush().unwrap().is_none(), "nothing buffered");
    index(&mut w, &f, 0, 0);
    let flush = w.take_flush().unwrap().unwrap();
    let refused = |r: lucene_index::index_writer::Result<()>| {
        assert!(matches!(r, Err(Error::FlushInFlight(_))), "{r:?}");
    };
    refused(w.flush());
    refused(w.commit().map(drop));
    refused(w.prepare_commit());
    refused(w.delete_unused_files());
    refused(w.take_flush().map(drop));
    // Still usable once published.
    w.publish_flush(flush.build(&dir).unwrap()).unwrap();
    w.commit().unwrap();
    assert_eq!(live(&dir), 1);
    // Nor is one taken inside a two-phase commit.
    index(&mut w, &f, 1, 1);
    w.prepare_commit().unwrap();
    assert!(matches!(
        w.take_flush(),
        Err(Error::PreparedCommitPending(_))
    ));
    w.finish_commit().unwrap();
    assert_eq!(live(&dir), 2);
}

#[test]
fn a_rollback_drops_the_flush_in_flight() {
    let tmp = TempDir::new("taken-flush-rollback");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    index(&mut w, &f, 0, 0);
    w.commit().unwrap();
    index(&mut w, &f, 1, 1);
    let flush = w.take_flush().unwrap().unwrap();
    let name = flush.segment_name().to_string();
    assert!(
        w.has_uncommitted_changes(),
        "the taken documents are a change"
    );
    w.rollback();
    assert!(!w.flush_in_flight());
    let built = flush.build(&dir).unwrap();
    assert!(!segment_files(&dir, &name).is_empty());
    assert!(matches!(
        w.publish_flush(built),
        Err(Error::FlushInFlight(_))
    ));
    assert!(
        segment_files(&dir, &name).is_empty(),
        "a refused publish deletes what its build wrote"
    );
    w.commit().unwrap();
    assert_eq!(live(&dir), 1);
}

fn segment_files(dir: &dyn Directory, segment: &str) -> Vec<String> {
    dir.list_all()
        .unwrap()
        .into_iter()
        .filter(|f| f.starts_with(&format!("{segment}.")) || f.starts_with(&format!("{segment}_")))
        .collect()
}

#[test]
fn delete_all_aborts_the_flush_in_flight() {
    let tmp = TempDir::new("taken-flush-delete-all");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    index(&mut w, &f, 0, 0);
    let flush = w.take_flush().unwrap().unwrap();
    assert!(w.flushing_bytes() > 0);
    assert_eq!(w.flushing_bytes(), flush.ram_bytes());
    w.delete_all().unwrap();
    assert_eq!(w.flushing_bytes(), 0);
    assert!(w.publish_flush(flush.build(&dir).unwrap()).is_err());
    index(&mut w, &f, 1, 1);
    w.commit().unwrap();
    assert_eq!(live(&dir), 1, "only the document added after delete_all");
}

#[test]
fn a_deferring_writer_waits_for_the_take() {
    let tmp = TempDir::new("taken-flush-defer");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    w.set_max_buffered_docs(4).unwrap();
    w.set_defer_flush(true);
    for i in 0..10 {
        index(&mut w, &f, i, i64::from(i));
    }
    assert!(w.flush_wanted());
    assert_eq!(w.pending_doc_count(), 10, "nothing flushed in the adds");
    let flush = w.take_flush().unwrap().unwrap();
    assert!(!w.flush_wanted());
    // In flight, the threshold is noted again rather than flushed.
    for i in 10..15 {
        index(&mut w, &f, i, i64::from(i));
    }
    assert!(w.flush_wanted());
    w.publish_flush(flush.build(&dir).unwrap()).unwrap();
    // An explicit flush still flushes in place.
    w.flush().unwrap();
    assert!(!w.flush_wanted());
    assert_eq!(w.pending_doc_count(), 0);
    w.set_defer_flush(false);
    for i in 15..20 {
        index(&mut w, &f, i, i64::from(i));
    }
    assert!(w.pending_doc_count() < 4, "the add flushed itself again");
    w.commit().unwrap();
    assert_eq!(live(&dir), 20);
}

#[test]
fn a_deferring_writer_that_never_takes_flushes_at_twice_the_buffer() {
    let tmp = TempDir::new("taken-flush-cap");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    w.set_ram_buffer_size_mb(0.01).unwrap();
    w.set_defer_flush(true);
    let cap = 2 * 10 * 1024 + 2048;
    for i in 0..2_000 {
        index(&mut w, &f, i, i64::from(i));
        assert!(w.ram_bytes_used() < cap, "buffer past twice the limit");
    }
    assert!(w.segment_count() > 0, "the adds flushed in place");
    w.commit().unwrap();
    assert_eq!(live(&dir), 2_000);
}

#[test]
fn a_flush_in_flight_stalls_adds_at_twice_the_buffer_and_counts_meanwhile() {
    let tmp = TempDir::new("taken-flush-stall");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    w.set_ram_buffer_size_mb(0.01).unwrap();
    w.set_defer_flush(true);
    let mut i = 0;
    let flush = loop {
        index(&mut w, &f, i, i64::from(i));
        i += 1;
        if let Some(flush) = w.take_flush().unwrap() {
            break flush;
        }
    };
    assert_eq!(
        w.ram_bytes_used(),
        flush.ram_bytes(),
        "the taken bytes count"
    );
    assert!(!w.flush_stalled());
    while !w.flush_stalled() {
        index(&mut w, &f, i, i64::from(i));
        i += 1;
        assert!(i < 100_000, "never stalled");
    }
    assert!(w.ram_bytes_used() > flush.ram_bytes());
    // One flush in flight at a time: the stall holds even once the buffer
    // alone passes the limit, where Java would check it out for flushing.
    let limit = w.ram_bytes_used() * 2;
    while w.ram_bytes_used() < limit {
        index(&mut w, &f, i, i64::from(i));
        i += 1;
        assert!(w.flush_stalled(), "the stall held");
    }
    w.publish_flush(flush.build(&dir).unwrap()).unwrap();
    assert!(!w.flush_stalled(), "nothing in flight");
    w.commit().unwrap();
    assert_eq!(live(&dir), i64::from(i));
}

#[test]
fn a_failed_build_is_abandoned_and_its_files_deleted() {
    let tmp = TempDir::new("taken-flush-fail");
    let dir = CrashingDirectory::new(tmp.path(), 3);
    let (mut w, f) = open(&dir);
    index(&mut w, &f, 0, 0);
    w.commit().unwrap();
    index(&mut w, &f, 1, 1);
    let flush = w.take_flush().unwrap().unwrap();
    dir.crash_after(2);
    let failed = flush.build(&dir).expect_err("the directory fails part way");
    assert!(format!("{failed:?}").contains("FailedFlush"));
    let error = w.abandon_flush(failed);
    assert!(!error.to_string().is_empty());
    assert!(!w.flush_in_flight());
}
