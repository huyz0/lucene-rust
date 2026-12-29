// Test code: see `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::buffered_updates::Term;
use crate::concurrent_writer::ConcurrentIndexWriter;
use crate::index_writer::DISABLE_AUTO_FLUSH_MB;
use crate::segment_info::LuceneVersion;
use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

fn writer(dir: &dyn Directory) -> IndexWriter<'_> {
    let fields = vec![FieldInfo {
        index_options: IndexOptions::Docs,
        omit_norms: true,
        ..FieldInfo::new("id", 0)
    }];
    let mut w = IndexWriter::open(
        dir,
        fields,
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )
    .unwrap();
    w.set_postings_field(Some("id")).unwrap();
    w.set_max_buffered_docs(1000).unwrap();
    w.set_ram_buffer_size_mb(DISABLE_AUTO_FLUSH_MB).unwrap();
    w
}

fn doc(id: &str) -> Document {
    Document {
        fields: vec![StoredField {
            field_number: 0,
            value: FieldValue::String(id.to_string()),
        }],
    }
}

fn live_docs(infos: &SegmentInfos, dir: &FsDirectory) -> i32 {
    infos
        .segments
        .iter()
        .map(|s| {
            let si = crate::segment_info::parse(
                &dir.open(&format!("{}.si", s.segment_name)).unwrap(),
                &s.segment_id,
            )
            .unwrap();
            si.doc_count - s.del_count
        })
        .sum()
}

/// A snapshot holds what is flushed but not committed, with buffered deletes
/// applied; `nrt_is_current` turns false on any change and true again after
/// a snapshot; versions only grow, across snapshots and commits.
#[test]
fn a_snapshot_sees_uncommitted_segments_and_deletes() {
    let tmp = TempDir::new("nrt-snapshot");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    for i in 0..10 {
        w.add_document(doc(&format!("d{i}"))).unwrap();
    }
    w.commit().unwrap();
    let committed = w.segment_infos().version;

    // Unchanged since the commit: the commit's own version.
    let s0 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(s0.segment_infos.version, committed);
    assert!(w.nrt_is_current(&s0.segment_infos));

    w.add_document(doc("x")).unwrap();
    assert!(!w.nrt_is_current(&s0.segment_infos));
    w.delete_documents_by_term(&[Term::new("id", "d3")])
        .unwrap();
    let s1 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(s1.segment_infos.segments.len(), 2, "the flushed segment");
    assert_eq!(live_docs(&s1.segment_infos, &dir), 10);
    assert!(s1.segment_infos.version > s0.segment_infos.version);
    assert!(w.nrt_is_current(&s1.segment_infos));
    assert!(!w.nrt_is_current(&s0.segment_infos));
    // Nothing committed: a reader of the directory still sees 10 documents.
    let latest = crate::segment_infos::read_latest(&dir).unwrap();
    assert_eq!(latest.segments.len(), 1);

    // An unchanged view keeps its version.
    let s2 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(s2.segment_infos.version, s1.segment_infos.version);

    // A commit is written above every snapshot's version.
    w.commit().unwrap();
    assert!(w.segment_infos().version > s2.segment_infos.version);
    let s3 = w.nrt_snapshot(true, false).unwrap();
    assert!(s3.segment_infos.version >= s2.segment_infos.version);
    assert!(!s3.hold.files().is_empty());
    assert!(format!("{:?}", s3.hold).contains("files"));
}

/// A delete applied to a committed segment changes that segment in place,
/// with no commit: the snapshot is a new view and gets a new version, or
/// `openIfChanged` takes it for the committed one and returns nothing.
/// Seen to fail when a view matching the writer's in-memory segment list
/// took the last commit's version.
#[test]
fn a_delete_in_a_committed_segment_gets_a_new_version() {
    let tmp = TempDir::new("nrt-delete-committed");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    for i in 0..10 {
        w.add_document(doc(&format!("d{i}"))).unwrap();
    }
    w.commit().unwrap();
    let s0 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(s0.segment_infos.version, w.segment_infos().version);
    w.delete_documents_by_term(&[Term::new("id", "d3")])
        .unwrap();
    let s1 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(s1.segment_infos.segments.len(), 1);
    assert_eq!(live_docs(&s1.segment_infos, &dir), 9);
    assert!(s1.segment_infos.version > s0.segment_infos.version);
}

/// The pin is the point: a snapshot's segments are merged away and their
/// commit superseded, and the files stay until the reader lets go -- then
/// the writer's next operation reclaims them.
///
/// Seen to fail with pinning disabled (`pin_segment_files` returning no
/// files): the merge's commit deletes them at once.
#[test]
fn a_snapshots_files_outlive_a_merge_until_it_is_dropped() {
    let tmp = TempDir::new("nrt-hold");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    for i in 0..3 {
        w.add_document(doc(&format!("a{i}"))).unwrap();
        w.commit().unwrap();
    }
    let snap = w.nrt_snapshot(true, false).unwrap();
    // The three segments' files, as the directory lists them -- not as the
    // hold says, so the check below does not trust what it is checking.
    let pinned: Vec<String> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|f| {
            ["_0.", "_0_", "_1.", "_1_", "_2.", "_2_"]
                .iter()
                .any(|p| f.starts_with(p))
        })
        .collect();
    assert!(pinned.iter().any(|f| f.ends_with(".si")), "{pinned:?}");
    assert!(snap.hold.files().iter().all(|f| pinned.contains(f)));
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    assert_eq!(w.segment_infos().segments.len(), 1);
    let on_disk = |f: &String| tmp.path().join(f).exists();
    assert!(
        pinned.iter().all(on_disk),
        "a pinned file was deleted while a reader held it"
    );

    drop(snap);
    // Released at the writer's next operation.
    w.delete_unused_files().unwrap();
    let merged = &w.segment_infos().segments[0].segment_name;
    assert!(
        pinned
            .iter()
            .filter(|f| !f.starts_with(&format!("{merged}.")))
            .all(|f| !on_disk(f)),
        "released files must be reclaimed"
    );
}

/// The two `NrtSource`s: a single-threaded writer behind a mutex, and the
/// concurrent writer, whose slots' buffers and delete log also count as
/// changes.
#[test]
fn both_writers_are_nrt_sources() {
    let tmp = TempDir::new("nrt-mutex");
    let dir = FsDirectory::open(&tmp);
    let w = Mutex::new(writer(&dir));
    w.lock().unwrap().add_document(doc("a")).unwrap();
    let src: &dyn NrtSource = &w;
    assert!(std::ptr::eq(
        src.directory() as *const dyn Directory as *const u8,
        &dir as *const FsDirectory as *const u8
    ));
    let snap = src.nrt_snapshot(true, true).unwrap();
    assert_eq!(snap.segment_infos.segments.len(), 1);
    assert!(src.nrt_is_current(&snap.segment_infos).unwrap());
    w.lock().unwrap().add_document(doc("b")).unwrap();
    assert!(!src.nrt_is_current(&snap.segment_infos).unwrap());

    let tmp2 = TempDir::new("nrt-concurrent");
    let dir2 = FsDirectory::open(&tmp2);
    let cw = ConcurrentIndexWriter::new(writer(&dir2), 2).unwrap();
    cw.add_document(doc("a")).unwrap();
    cw.add_document(doc("b")).unwrap();
    let src: &dyn NrtSource = &cw;
    let snap = src.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&snap.segment_infos, &dir2), 2);
    assert!(src.nrt_is_current(&snap.segment_infos).unwrap());
    cw.delete_documents_by_term(&[Term::new("id", "a")])
        .unwrap();
    assert!(!src.nrt_is_current(&snap.segment_infos).unwrap());
    let snap2 = src.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&snap2.segment_infos, &dir2), 1);
    cw.add_document(doc("c")).unwrap();
    assert!(!src.nrt_is_current(&snap2.segment_infos).unwrap());
    assert!(std::ptr::eq(
        src.directory() as *const dyn Directory as *const u8,
        &dir2 as *const FsDirectory as *const u8
    ));
}

/// A snapshot of a writer with no segments pins no files: dropping its
/// hold returns nothing to release, and the next snapshot (and commit) go
/// on as usual.
#[test]
fn a_snapshot_of_an_empty_writer_pins_nothing() {
    let tmp = TempDir::new("nrt-empty");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    let snap = w.nrt_snapshot(true, false).unwrap();
    assert!(snap.segment_infos.segments.is_empty());
    assert!(snap.hold.files().is_empty());
    drop(snap);
    w.add_document(doc("a")).unwrap();
    let snap = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&snap.segment_infos, &dir), 1);
    assert!(!snap.hold.files().is_empty());
    drop(snap);
    w.commit().unwrap();
}

/// A merge policy whose every answer is an error: a snapshot that gets as
/// far as `getReader`'s point-in-time merges must report it.
#[derive(Debug, Default)]
struct RefusingPolicy(crate::merge_policy::CompoundFileSettings);

impl crate::merge_policy::MergePolicy for RefusingPolicy {
    fn find_merges(
        &self,
        _trigger: crate::merge_policy::MergeTrigger,
        _infos: &[crate::merge_policy::MergeSegment],
        _ctx: &dyn crate::merge_policy::MergeContext,
    ) -> crate::merge_policy::api::Result<Option<crate::merge_policy::MergeSpecification>> {
        Err(crate::merge_policy::api::Error::IllegalArgument(
            "no merges today".into(),
        ))
    }
    fn find_forced_merges(
        &self,
        _infos: &[crate::merge_policy::MergeSegment],
        _max_segment_count: i32,
        _segments_to_merge: &std::collections::HashMap<String, bool>,
        _ctx: &dyn crate::merge_policy::MergeContext,
    ) -> crate::merge_policy::api::Result<Option<crate::merge_policy::MergeSpecification>> {
        Ok(None)
    }
    fn find_forced_deletes_merges(
        &self,
        _infos: &[crate::merge_policy::MergeSegment],
        _ctx: &dyn crate::merge_policy::MergeContext,
    ) -> crate::merge_policy::api::Result<Option<crate::merge_policy::MergeSpecification>> {
        Ok(None)
    }
    fn compound_file_settings(&self) -> crate::merge_policy::CompoundFileSettings {
        self.0
    }
    fn compound_file_settings_mut(&mut self) -> &mut crate::merge_policy::CompoundFileSettings {
        &mut self.0
    }
}

/// Every exit of a snapshot that can fail does, and says so rather than
/// handing out a view: the flush of the buffered documents (a directory that
/// has lost power), `getReader`'s merges (a policy that refuses), and the
/// release of a dropped reader's pins (the delete of a merged-away file).
#[test]
fn a_snapshot_reports_a_failing_flush_merge_or_release() {
    use lucene_store::crashing_directory::CrashingDirectory;

    // The flush: the first file it creates fails.
    let tmp = TempDir::new("nrt-flush-fails");
    let dir = CrashingDirectory::new(tmp.path(), 7);
    let mut w = writer(&dir);
    w.add_document(doc("a")).unwrap();
    dir.crash_after(1);
    assert!(w.nrt_snapshot(true, false).is_err());
    assert!(dir.crashed(), "the flush never reached the directory");
    drop(w);

    // The merges: flushed, then refused by the policy.
    let tmp = TempDir::new("nrt-merge-fails");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    w.set_pluggable_merge_policy(Some(std::sync::Arc::new(RefusingPolicy::default())));
    w.set_max_full_flush_merge_wait_millis(500);
    w.add_document(doc("a")).unwrap();
    let e = w.nrt_snapshot(true, false).unwrap_err();
    assert!(e.to_string().contains("no merges today"), "{e}");
    // Without the point-in-time merges the same writer snapshots fine.
    w.set_max_full_flush_merge_wait_millis(0);
    let snap = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&snap.segment_infos, &dir), 1);
    drop(snap);
    // Explicit merge requests use independent policy methods. Declining
    // both must leave the already-flushed document visible.
    w.force_merge(1).unwrap();
    w.force_merge_deletes().unwrap();
    let after = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&after.segment_infos, &dir), 1);
    drop(after);
    drop(w);

    // The release: a dropped snapshot's last hold on merged-away files is let
    // go at the next snapshot, whose delete fails.
    let tmp = TempDir::new("nrt-release-fails");
    let dir = CrashingDirectory::new(tmp.path(), 11);
    let mut w = writer(&dir);
    for i in 0..2 {
        w.add_document(doc(&format!("a{i}"))).unwrap();
        w.commit().unwrap();
    }
    let snap = w.nrt_snapshot(true, false).unwrap();
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    drop(snap);
    dir.crash_after(1);
    assert!(w.nrt_snapshot(true, false).is_err());
    assert!(
        dir.crash_point().is_some_and(|p| p.starts_with("delete")),
        "{:?}",
        dir.crash_point()
    );
}

/// A refresh after deletes alone (no document buffered) leaves the writer
/// with nothing pending: the reader it opened is current, as Java's
/// `nrtIsCurrent` says. Seen to fail before the flush dropped the private
/// buffer's no-op entries.
#[test]
fn a_delete_only_snapshot_is_current() {
    let tmp = TempDir::new("nrt-delete-only");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    for i in 0..8 {
        w.add_document(doc(&format!("d{i}"))).unwrap();
    }
    let s0 = w.nrt_snapshot(true, false).unwrap();
    assert!(w.nrt_is_current(&s0.segment_infos));
    w.delete_documents_by_term(&[Term::new("id", "d4")])
        .unwrap();
    assert!(!w.nrt_is_current(&s0.segment_infos));
    let s1 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&s1.segment_infos, &dir), 7);
    assert!(w.nrt_is_current(&s1.segment_infos));
    // The next document still lands, and is not deleted.
    w.add_document(doc("d4")).unwrap();
    let s2 = w.nrt_snapshot(true, false).unwrap();
    assert_eq!(live_docs(&s2.segment_infos, &dir), 8);
}

#[test]
fn advancing_the_version_moves_the_next_snapshot_above_it() {
    let tmp = TempDir::new("nrt-advance-version");
    let dir = FsDirectory::open(tmp.path());
    let mut w = writer(&dir);
    w.add_document(doc("a")).unwrap();
    let first = w.nrt_snapshot(true, false).unwrap().segment_infos.version;
    // Unchanged view, unchanged version.
    assert_eq!(
        w.nrt_snapshot(true, false).unwrap().segment_infos.version,
        first
    );
    // Java: `setVersion(100)` then `changed()`, so the next reader is 101.
    w.advance_segment_infos_version(100);
    let advanced = w.nrt_snapshot(true, false).unwrap().segment_infos.version;
    assert_eq!(advanced, 101);
    // A lower version changes nothing.
    w.advance_segment_infos_version(50);
    assert_eq!(
        w.nrt_snapshot(true, false).unwrap().segment_infos.version,
        advanced
    );
    // The next commit stays above every version handed out.
    w.commit().unwrap();
    assert!(w.segment_infos().version > advanced);
}

/// `advanceSegmentInfosCounter`: the next segment is named from the new
/// counter, a lower one changes nothing, and the commit keeps it.
#[test]
fn advancing_the_counter_names_the_next_segment_from_it() {
    let tmp = TempDir::new("nrt-advance-counter");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir);
    w.add_document(doc("a")).unwrap();
    w.commit().unwrap();
    let before = w.segment_infos_counter();
    w.advance_segment_infos_counter(before + 100);
    w.advance_segment_infos_counter(before);
    assert_eq!(w.segment_infos_counter(), before + 100);
    w.add_document(doc("b")).unwrap();
    w.commit().unwrap();
    let names: Vec<&str> = w
        .segment_infos()
        .segments
        .iter()
        .map(|s| s.segment_name.as_str())
        .collect();
    let expected = format!("_{}", lucene_util::base36::to_base36(before + 100));
    assert!(names.contains(&expected.as_str()), "{names:?}");
    assert_eq!(
        crate::segment_infos::read_latest(&dir).unwrap().counter,
        before + 101
    );
}

/// Raising the version is a change no segment shows: a reader below the new
/// version is no longer current, until it is refreshed.
#[test]
fn a_reader_below_a_raised_version_is_not_current() {
    let tmp = TempDir::new("nrt-raised-version");
    let dir = FsDirectory::open(tmp.path());
    let mut w = writer(&dir);
    w.add_document(doc("a")).unwrap();
    let s0 = w.nrt_snapshot(true, false).unwrap().segment_infos;
    w.advance_segment_infos_version(100);
    assert!(!w.nrt_is_current(&s0));
    let s1 = w.nrt_snapshot(true, false).unwrap().segment_infos;
    assert_eq!(s1.version, 101);
    assert!(w.nrt_is_current(&s1));
    assert!(!w.nrt_is_current(&s0));
}

/// So is commit data: the next view carries it, under a higher version.
#[test]
fn a_reader_with_older_commit_data_is_not_current() {
    let tmp = TempDir::new("nrt-commit-data");
    let dir = FsDirectory::open(tmp.path());
    let mut w = writer(&dir);
    let label = |v: &str| vec![("label".to_string(), v.to_string())];
    w.add_document(doc("a")).unwrap();
    w.set_live_commit_data(label("A"));
    w.commit().unwrap();
    let s0 = w.nrt_snapshot(true, false).unwrap().segment_infos;
    assert!(w.nrt_is_current(&s0));
    w.set_live_commit_data(label("B"));
    w.commit().unwrap();
    assert!(!w.nrt_is_current(&s0));
    let s1 = w.nrt_snapshot(true, false).unwrap().segment_infos;
    assert_eq!(s1.user_data, label("B"));
    assert!(s1.version > s0.version);
    assert!(w.nrt_is_current(&s1));
    // As is a reader opened from that commit.
    let committed = crate::segment_infos::read_latest(&dir).unwrap();
    assert!(w.nrt_is_current(&committed));
}

/// A rollback gives back the committed segments, not the generations written
/// since: another delete after it is another view.
#[test]
fn deletes_before_and_after_a_rollback_are_different_views() {
    let tmp = TempDir::new("nrt-rollback-generation");
    let dir = FsDirectory::open(tmp.path());
    let mut w = writer(&dir);
    for id in ["a", "b", "c"] {
        w.add_document(doc(id)).unwrap();
    }
    w.commit().unwrap();
    w.delete_documents_by_term(&[Term::new("id", "a")]).unwrap();
    let s0 = w.nrt_snapshot(true, true).unwrap().segment_infos;
    w.release_nrt_holds().unwrap();
    w.try_rollback().unwrap();
    w.delete_documents_by_term(&[Term::new("id", "b")]).unwrap();
    let s1 = w.nrt_snapshot(true, true).unwrap().segment_infos;
    assert_ne!(s0.segments[0].del_gen, s1.segments[0].del_gen);
    assert!(s1.version > s0.version);
    assert!(w.nrt_is_current(&s1));
    assert!(!w.nrt_is_current(&s0));
}
