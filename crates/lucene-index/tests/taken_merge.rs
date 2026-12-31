//! A merge taken from the writer, run away from it and published later
//! (`IndexWriter::take_merge`): what the sources take while it runs reaches
//! the merged segment, nothing sweeps its files, and a rollback, a
//! `delete_all` or a failure leaves none of them behind.
#![allow(clippy::arithmetic_side_effects)] // Test arithmetic on small constants.

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::buffered_updates::{DocValuesUpdate, Term};
use lucene_index::index_writer::{
    Error, ExplicitDocument, IndexWriter, InvertedField, InvertedTerm, TakenMerge,
};
use lucene_index::merge_policy::MergePolicyConfig;
use lucene_index::segment_info::LuceneVersion;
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

fn segment_files(dir: &dyn Directory, segment: &str) -> Vec<String> {
    dir.list_all()
        .unwrap()
        .into_iter()
        .filter(|f| f.starts_with(&format!("{segment}.")) || f.starts_with(&format!("{segment}_")))
        .collect()
}

/// Merges as soon as a tier holds two segments.
fn policy() -> MergePolicyConfig {
    MergePolicyConfig {
        segments_per_tier: 2.0,
        max_merge_at_once: 10,
        ..MergePolicyConfig::default()
    }
}

/// Commits `segments` segments of `per` new rows each, rows numbered from `from`.
fn segments(w: &mut IndexWriter<'_>, f: &Ids, from: u32, segments: u32, per: u32) {
    for s in 0..segments {
        for i in 0..per {
            let row = from + s * per + i;
            index(w, f, row, i64::from(row));
        }
        w.commit().unwrap();
    }
}

/// Every check of the last commit passed (or could not apply).
fn check(dir: &dyn Directory) {
    for result in lucene_index::check_index::check_directory(dir).unwrap() {
        let failed: Vec<_> = result
            .checks
            .iter()
            .filter(|c| !c.passed() && !c.was_skipped())
            .collect();
        assert!(failed.is_empty(), "{}: {failed:?}", result.segment_name);
    }
}

fn segment_count(dir: &dyn Directory) -> usize {
    lucene_index::segment_infos::read_latest(dir)
        .unwrap()
        .segments
        .len()
}

#[test]
fn a_taken_merge_can_move_to_another_thread() {
    fn send<T: Send>() {}
    send::<TakenMerge>();
    send::<lucene_index::index_writer::RanMerge>();
    send::<lucene_index::index_writer::FailedMerge>();
}

#[test]
fn nothing_is_due_with_few_segments() {
    let tmp = TempDir::new("taken-merge-none");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 1, 5);
    assert!(w.take_merge(&policy()).unwrap().is_none());
    assert!(!w.merge_in_flight());
}

/// One operation stream on two writers: `taken` takes a merge whenever one
/// is due and publishes it a few operations later, run on another thread;
/// `inline` never merges. Both commit at the same points and must hold the
/// same live documents.
fn stream(seed: u64) {
    let (a, b) = (TempDir::new("taken-merge-a"), TempDir::new("taken-merge-b"));
    let (dir_a, dir_b) = (FsDirectory::open(&a), FsDirectory::open(&b));
    let (mut taken, f) = open(&dir_a);
    let (mut inline, g) = open(&dir_b);
    let mut rng = Rng(seed | 1);
    let mut published = 0;
    std::thread::scope(|s| {
        // The run goes on on its own thread while the writer takes
        // operations, commits and sweeps; it is joined to be published.
        type Run<'s> = std::thread::ScopedJoinHandle<
            's,
            Result<
                lucene_index::index_writer::RanMerge,
                Box<lucene_index::index_writer::FailedMerge>,
            >,
        >;
        let mut in_flight: Option<(Run<'_>, u64)> = None;
        for seq in 0..800i64 {
            let row = rng.next(60) as u32;
            index(&mut taken, &f, row, seq);
            index(&mut inline, &g, row, seq);
            if rng.next(19) == 0 {
                taken.delete_documents_by_term(&[term_of(row)]).unwrap();
                inline.delete_documents_by_term(&[term_of(row)]).unwrap();
            }
            if let Some((run, left)) = in_flight.take() {
                if left == 0 {
                    let ran = run
                        .join()
                        .unwrap()
                        .map_err(|e| format!("{:?}", e.error()))
                        .unwrap();
                    if taken.publish_merge(ran).unwrap() {
                        published += 1;
                    }
                    assert!(!taken.merge_in_flight());
                } else {
                    in_flight = Some((run, left - 1));
                }
            }
            if rng.next(11) == 0 {
                taken.commit().unwrap();
                inline.commit().unwrap();
                taken.delete_unused_files().unwrap();
                assert_eq!(live(&dir_a), live(&dir_b), "seed {seed} at {seq}");
                if in_flight.is_none() {
                    if let Some(merge) = taken.take_merge(&policy()).unwrap() {
                        assert!(taken.merge_in_flight());
                        let dir = &dir_a;
                        in_flight = Some((s.spawn(move || merge.run(dir)), rng.next(30)));
                    }
                }
            }
        }
        if let Some((run, _)) = in_flight {
            let ran = run
                .join()
                .unwrap()
                .map_err(|e| format!("{:?}", e.error()))
                .unwrap();
            taken.publish_merge(ran).unwrap();
        }
    });
    taken.commit().unwrap();
    inline.commit().unwrap();
    assert_eq!(live(&dir_a), live(&dir_b), "seed {seed}");
    assert!(published > 0, "seed {seed} published no merge");
    assert!(segment_count(&dir_a) < segment_count(&dir_b), "seed {seed}");
    check(&dir_a);
    drop(taken);
    // A fresh writer opens what the merges left.
    let (reopened, _) = open(&dir_a);
    drop(reopened);
    assert_eq!(live(&dir_a), live(&dir_b), "seed {seed} reopened");
}

#[test]
fn a_taken_merge_leaves_the_documents_no_merge_leaves() {
    for seed in [1, 7, 42, 1_000_003, 0xdead_beef] {
        stream(seed);
    }
}

#[test]
fn deletes_and_soft_updates_during_the_merge_reach_the_merged_segment() {
    let tmp = TempDir::new("taken-merge-late");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 10);
    let merge = w.take_merge(&policy()).unwrap().expect("three segments");
    assert_eq!(merge.sources().len(), 3);
    let merged = merge.merged_segment().to_string();
    // While it runs: one row replaced, one deleted, both applied and
    // committed to the sources.
    index(&mut w, &f, 3, 100);
    w.delete_documents_by_term(&[term_of(25)]).unwrap();
    w.commit().unwrap();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(w.publish_merge(ran).unwrap());
    w.commit().unwrap();
    let infos = lucene_index::segment_infos::read_latest(&dir).unwrap();
    assert!(infos.segments.iter().any(|s| s.segment_name == merged));
    // d0..d29 and the new d3, less the replaced d3 and the deleted d25.
    assert_eq!(live(&dir), 29);
    check(&dir);
}

#[test]
fn the_writer_merges_nothing_else_while_one_is_taken() {
    let tmp = TempDir::new("taken-merge-guards");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    assert!(matches!(
        w.take_merge(&policy()),
        Err(Error::MergeInFlight(_))
    ));
    assert!(matches!(w.force_merge(1), Err(Error::MergeInFlight(_))));
    w.set_merge_policy(Some(policy()));
    assert!(matches!(w.maybe_merge(), Err(Error::MergeInFlight(_))));
    // A commit with a policy set merges nothing of the taken sources.
    segments(&mut w, &f, 100, 2, 5);
    assert_eq!(segment_count(&dir), 5);
    w.set_merge_policy(None);
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    // A sweep between the run and the publish keeps the merged files.
    w.delete_unused_files().unwrap();
    assert!(w.publish_merge(ran).unwrap());
    w.commit().unwrap();
    assert_eq!(segment_count(&dir), 3);
    assert_eq!(live(&dir), 25);
    check(&dir);
    w.force_merge(1).unwrap();
}

#[test]
fn a_rollback_cancels_the_taken_merge_and_its_files_go() {
    let tmp = TempDir::new("taken-merge-rollback");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    let abort = merge.abort_handle();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(!segment_files(&dir, &name).is_empty());
    w.rollback();
    assert!(abort.is_aborted(), "a rollback aborts the run");
    assert!(!w.merge_in_flight());
    assert!(matches!(w.publish_merge(ran), Err(Error::MergeAborted)));
    assert!(
        segment_files(&dir, &name).is_empty(),
        "a refused publish deletes what the run wrote"
    );
    w.commit().unwrap();
    assert_eq!(live(&dir), 15);
    // The sources are free again.
    assert!(w.take_merge(&policy()).unwrap().is_some());
}

#[test]
fn delete_all_cancels_the_taken_merge() {
    let tmp = TempDir::new("taken-merge-delete-all");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    w.delete_all().unwrap();
    // Aborted before it ran: it fails at its first write.
    let failed = match merge.run(&dir) {
        Ok(_) => panic!("an aborted merge writes nothing"),
        Err(failed) => failed,
    };
    assert!(matches!(failed.error(), Error::MergeAborted));
    assert!(matches!(w.abandon_merge(failed), Error::MergeAborted));
    assert!(segment_files(&dir, &name).is_empty());
    index(&mut w, &f, 1, 1);
    w.commit().unwrap();
    assert_eq!(live(&dir), 1, "only the document added after delete_all");
}

#[test]
fn a_publish_waits_for_no_prepared_commit_and_is_refused_by_one() {
    let tmp = TempDir::new("taken-merge-prepared");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    index(&mut w, &f, 50, 50);
    w.prepare_commit().unwrap();
    assert!(matches!(
        w.take_merge(&policy()),
        Err(Error::MergeInFlight(_))
    ));
    assert!(matches!(
        w.publish_merge(ran),
        Err(Error::PreparedCommitPending(_))
    ));
    assert!(segment_files(&dir, &name).is_empty());
    w.finish_commit().unwrap();
    assert_eq!(live(&dir), 16);
    index(&mut w, &f, 51, 51);
    w.prepare_commit().unwrap();
    let refused = w.take_merge(&policy()).map(drop);
    assert!(
        matches!(refused, Err(Error::PreparedCommitPending(_))),
        "{refused:?}"
    );
    w.finish_commit().unwrap();
}

/// A directory whose third output fails.
struct Failing<'a> {
    inner: &'a dyn Directory,
    created: std::sync::atomic::AtomicUsize,
    panic: bool,
}

impl Failing<'_> {
    fn check(&self, _name: &str) -> lucene_store::Result<()> {
        if self
            .created
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            == 2
        {
            assert!(!self.panic, "a codec bug");
            return Err(lucene_store::Error::Io(std::io::Error::other("disk full")));
        }
        Ok(())
    }
}

impl Directory for Failing<'_> {
    fn list_all(&self) -> lucene_store::Result<Vec<String>> {
        self.inner.list_all()
    }
    fn open(&self, name: &str) -> lucene_store::Result<lucene_store::Input> {
        self.inner.open(name)
    }
    fn create_output(&self, name: &str) -> lucene_store::Result<lucene_store::FsIndexOutput> {
        self.check(name)?;
        self.inner.create_output(name)
    }
    fn create_output_with_estimate(
        &self,
        name: &str,
        estimate: Option<u64>,
    ) -> lucene_store::Result<lucene_store::FsIndexOutput> {
        self.check(name)?;
        self.inner.create_output_with_estimate(name, estimate)
    }
    fn sync(&self, names: &[String]) -> lucene_store::Result<()> {
        self.inner.sync(names)
    }
    fn rename(&self, source: &str, dest: &str) -> lucene_store::Result<()> {
        self.inner.rename(source, dest)
    }
    fn delete_file(&self, name: &str) -> lucene_store::Result<()> {
        self.inner.delete_file(name)
    }
    fn sync_meta_data(&self) -> lucene_store::Result<()> {
        self.inner.sync_meta_data()
    }
    fn obtain_lock(&self, name: &str) -> lucene_store::Result<Box<dyn lucene_store::Lock>> {
        self.inner.obtain_lock(name)
    }
}

#[test]
fn a_failed_run_is_abandoned_and_its_files_deleted() {
    let tmp = TempDir::new("taken-merge-fail");
    let fs = FsDirectory::open(&tmp);
    let (mut w, f) = open(&fs);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    let failing = Failing {
        inner: &fs,
        created: std::sync::atomic::AtomicUsize::new(0),
        panic: false,
    };
    let failed = match merge.run(&failing) {
        Ok(_) => panic!("the third file fails"),
        Err(failed) => failed,
    };
    let error = w.abandon_merge(failed);
    assert!(error.to_string().contains("disk full"), "{error}");
    assert!(!w.merge_in_flight());
    assert!(segment_files(&fs, &name).is_empty());
    // The sources are free again, and merge.
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let ran = merge
        .run(&fs)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(w.publish_merge(ran).unwrap());
    w.commit().unwrap();
    assert_eq!(live(&fs), 15);
    check(&fs);
}

#[test]
fn a_panicking_run_is_returned_as_a_failure() {
    let tmp = TempDir::new("taken-merge-panic");
    let fs = FsDirectory::open(&tmp);
    let (mut w, f) = open(&fs);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    let panicking = Failing {
        inner: &fs,
        created: std::sync::atomic::AtomicUsize::new(0),
        panic: true,
    };
    let failed = match merge.run(&panicking) {
        Ok(_) => panic!("the third file panics"),
        Err(failed) => failed,
    };
    assert!(
        matches!(failed.error(), Error::MergeThreadPanicked(m) if m.contains("a codec bug")),
        "{:?}",
        failed.error()
    );
    w.abandon_merge(failed);
    assert!(
        segment_files(&fs, &name).is_empty(),
        "the panicked run's files go"
    );
    assert!(!w.merge_in_flight());
}

#[test]
fn an_abort_from_another_thread_stops_the_run() {
    let tmp = TempDir::new("taken-merge-abort");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    merge.abort_handle().abort();
    let failed = match merge.run(&dir) {
        Ok(_) => panic!("aborted"),
        Err(failed) => failed,
    };
    assert!(matches!(w.abandon_merge(failed), Error::MergeAborted));
    assert!(w.take_merge(&policy()).unwrap().is_some());
}

#[test]
fn a_taken_flush_and_a_taken_merge_publish_in_either_order() {
    for merge_first in [true, false] {
        let tmp = TempDir::new("taken-merge-flush");
        let dir = FsDirectory::open(&tmp);
        let (mut w, f) = open(&dir);
        segments(&mut w, &f, 0, 3, 5);
        // A buffered replacement of a source row, taken as a flush.
        index(&mut w, &f, 2, 100);
        let flush = w.take_flush().unwrap().unwrap();
        let merge = w.take_merge(&policy()).unwrap().unwrap();
        // And a delete of another source row while both are out.
        w.delete_documents_by_term(&[term_of(7)]).unwrap();
        let built = flush.build(&dir).unwrap();
        let ran = merge
            .run(&dir)
            .map_err(|e| format!("{:?}", e.error()))
            .unwrap();
        if merge_first {
            assert!(w.publish_merge(ran).unwrap());
            w.publish_flush(built).unwrap();
        } else {
            w.publish_flush(built).unwrap();
            assert!(w.publish_merge(ran).unwrap());
        }
        w.commit().unwrap();
        // d0..d14 and the new d2, less the replaced d2 and the deleted d7.
        assert_eq!(live(&dir), 14, "merge first: {merge_first}");
        check(&dir);
    }
}

#[test]
fn a_lost_merge_is_cancelled_and_its_sources_merge_again() {
    let tmp = TempDir::new("taken-merge-lost");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let abort = merge.abort_handle();
    drop(merge);
    assert!(matches!(w.force_merge(1), Err(Error::MergeInFlight(_))));
    w.cancel_merge();
    assert!(abort.is_aborted());
    assert!(!w.merge_in_flight());
    w.cancel_merge(); // nothing in flight: a no-op
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(w.publish_merge(ran).unwrap());
    w.commit().unwrap();
    assert_eq!(live(&dir), 15);
    assert_eq!(segment_count(&dir), 1);
}

#[test]
fn another_writers_merge_is_refused_and_its_files_left_to_discard() {
    let (ta, tb) = (
        TempDir::new("taken-merge-own-a"),
        TempDir::new("taken-merge-own-b"),
    );
    let (da, db) = (FsDirectory::open(&ta), FsDirectory::open(&tb));
    let (mut a, f) = open(&da);
    let (mut b, g) = open(&db);
    segments(&mut a, &f, 0, 3, 5);
    segments(&mut b, &g, 0, 3, 5);
    let from_b = b.take_merge(&policy()).unwrap().unwrap();
    let name = from_b.merged_segment().to_string();
    let from_a = a.take_merge(&policy()).unwrap().unwrap();
    assert_eq!(name, from_a.merged_segment(), "both write _3");
    let ran_b = from_b
        .run(&db)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    // `a` refuses `b`'s merge and deletes nothing: the name is `a`'s too.
    let ran_a = from_a
        .run(&da)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(matches!(a.publish_merge(ran_b), Err(Error::MergeAborted)));
    assert!(!segment_files(&db, &name).is_empty());
    assert!(!segment_files(&da, &name).is_empty());
    assert!(a.publish_merge(ran_a).unwrap());
    a.commit().unwrap();
    assert_eq!(live(&da), 15);
    // `b` lost its merge: cancelled, and a second run of it discarded.
    b.cancel_merge();
    let again = b.take_merge(&policy()).unwrap().unwrap();
    let again_name = again.merged_segment().to_string();
    let ran = again
        .run(&db)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    drop(b);
    ran.discard(&db);
    assert!(segment_files(&db, &again_name).is_empty());
}

#[test]
fn close_cancels_the_taken_merge() {
    let tmp = TempDir::new("taken-merge-close");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    w.close().unwrap();
    let failed = match merge.run(&dir) {
        Ok(_) => panic!("closing aborts the merge"),
        Err(failed) => failed,
    };
    assert!(matches!(failed.error(), Error::MergeAborted));
    failed.discard(&dir);
    assert!(segment_files(&dir, &name).is_empty());
    assert_eq!(live(&dir), 15);
}

#[test]
fn a_refused_admission_takes_nothing() {
    let tmp = TempDir::new("taken-merge-admission");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let mut asked = Vec::new();
    let none = w
        .take_merge_with_admission(&policy(), |bytes, docs| {
            asked.push((bytes, docs));
            None::<()>
        })
        .unwrap();
    assert!(none.is_none());
    assert!(!w.merge_in_flight());
    assert_eq!(asked.len(), 1);
    assert!(asked[0].0 > 0);
    assert_eq!(asked[0].1, 15);
    let (merge, guard) = w
        .take_merge_with_admission(&policy(), |_, _| Some("guard"))
        .unwrap()
        .unwrap();
    assert_eq!(guard, "guard");
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    assert!(w.publish_merge(ran).unwrap());
}

#[test]
fn the_run_writes_the_compound_file() {
    let tmp = TempDir::new("taken-merge-compound");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    w.set_merge_compound_file_settings(Some(
        lucene_index::merge_policy::CompoundFileSettings::new(1.0, i64::MAX),
    ));
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    // Built by the run, before the publish takes the writer.
    assert!(
        dir.list_all().unwrap().contains(&format!("{name}.cfs")),
        "{:?}",
        segment_files(&dir, &name)
    );
    assert!(w.publish_merge(ran).unwrap());
    w.commit().unwrap();
    assert_eq!(live(&dir), 15);
    check(&dir);
}

#[test]
fn a_source_emptied_during_the_run_drops_the_merge() {
    let tmp = TempDir::new("taken-merge-emptied");
    let dir = FsDirectory::open(&tmp);
    let (mut w, f) = open(&dir);
    segments(&mut w, &f, 0, 3, 5);
    let merge = w.take_merge(&policy()).unwrap().unwrap();
    let name = merge.merged_segment().to_string();
    // Every document of the first source goes while the merge runs.
    for row in 0..5 {
        w.delete_documents_by_term(&[term_of(row)]).unwrap();
    }
    w.commit().unwrap();
    let ran = merge
        .run(&dir)
        .map_err(|e| format!("{:?}", e.error()))
        .unwrap();
    let published = w.publish_merge(ran).unwrap();
    w.commit().unwrap();
    assert_eq!(live(&dir), 10);
    if !published {
        assert!(
            segment_files(&dir, &name).is_empty(),
            "a dropped merge's files go"
        );
    }
    check(&dir);
}
