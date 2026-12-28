// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

//! What a failure, a panic or a delay in the middle of an operation leaves
//! behind: every ticket retired, every acknowledged operation kept or
//! reported, and nothing waiting forever.

use std::sync::mpsc;
use std::time::Duration;

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_store::{FsDirectory, FsIndexOutput, Input};
use lucene_util::test_support::TempDir;

use super::*;
use crate::hot_tier::HotTierConfig;
use crate::index_writer::{
    ExplicitDocument, ExplicitFields, InvertedField, InvertedTerm, SegmentPartitioning,
};
use crate::merge_policy::MergePolicyConfig;
use crate::segment_info::LuceneVersion;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// A directory whose next `create_output` of a file ending in `suffix` fails
/// (once), or waits while `gate` is shut.
struct FaultyDirectory {
    inner: FsDirectory,
    suffix: Mutex<Option<&'static str>>,
    shut: Mutex<bool>,
    opened: Condvar,
    /// How many outputs waited at the gate.
    waited: AtomicUsize,
}

impl FaultyDirectory {
    fn leaked(tmp: &TempDir) -> &'static Self {
        Box::leak(Box::new(FaultyDirectory {
            inner: FsDirectory::open(tmp),
            suffix: Mutex::new(None),
            shut: Mutex::new(false),
            opened: Condvar::new(),
            waited: AtomicUsize::new(0),
        }))
    }

    fn fail_next(&self, suffix: &'static str) {
        *lock(&self.suffix) = Some(suffix);
    }

    fn shut(&self, shut: bool) {
        *lock(&self.shut) = shut;
        self.opened.notify_all();
    }
}

impl Directory for FaultyDirectory {
    fn list_all(&self) -> lucene_store::Result<Vec<String>> {
        self.inner.list_all()
    }
    fn open(&self, name: &str) -> lucene_store::Result<Input> {
        self.inner.open(name)
    }
    fn create_output(&self, name: &str) -> lucene_store::Result<FsIndexOutput> {
        let mut shut = lock(&self.shut);
        if *shut {
            self.waited.fetch_add(1, Ordering::SeqCst);
        }
        while *shut {
            shut = self.opened.wait(shut).unwrap();
        }
        drop(shut);
        let mut suffix = lock(&self.suffix);
        if suffix.is_some_and(|s| name.ends_with(s)) {
            *suffix = None;
            return Err(std::io::Error::other(format!("cannot create {name}")).into());
        }
        self.inner.create_output(name)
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

const ID: i32 = 0;
const GROUP: i32 = 1;

/// A writer of explicit documents: `_id`, `group` (a second indexed key),
/// the soft-deletes marker and an updatable binary column.
fn single(dir: &'static dyn Directory) -> IndexWriter<'static> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    for (name, number) in [("_id", ID), ("group", GROUP)] {
        let field = FieldInfo::new(name, 0)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true);
        assert_eq!(w.register_field(field).unwrap(), number);
    }
    w.register_field(
        FieldInfo::new("__soft_deletes", 0)
            .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
            .with_soft_deletes_field(true),
    )
    .unwrap();
    w.register_field(FieldInfo::new("blob", 0).with_doc_values(
        DocValuesType::Binary,
        DocValuesSkipIndexType::None,
        -1,
    ))
    .unwrap();
    w.set_merge_policy(Some(MergePolicyConfig {
        max_merge_at_once: 2,
        segments_per_tier: 2.0,
        floor_segment_size: 1 << 30,
        ..MergePolicyConfig::default()
    }));
    w.set_max_full_flush_merge_wait_millis(0);
    w
}

fn indexed(field_number: i32, term: &str) -> InvertedField {
    InvertedField {
        field_number,
        terms: vec![InvertedTerm {
            term: term.as_bytes().to_vec(),
            freq: 1,
            positions: Vec::new(),
            offsets: Vec::new(),
            payloads: Vec::new(),
        }]
        .into(),
        norm: None,
    }
}

fn doc(id: &str) -> ExplicitDocument {
    ExplicitDocument {
        stored: vec![StoredField {
            field_number: ID,
            value: FieldValue::String(id.to_string()),
        }],
        fields: ExplicitFields {
            inverted: vec![indexed(ID, id), indexed(GROUP, "g")],
            ..ExplicitFields::default()
        },
    }
}

fn id(id: &str) -> Term {
    Term::new("_id", id.as_bytes().to_vec())
}

fn soft(term: Term) -> DocValuesUpdate {
    DocValuesUpdate::Numeric {
        term,
        field: "__soft_deletes".to_string(),
        value: Some(1),
    }
}

/// Updates row `name` three times: the first two go through, the last is
/// held by the hot tier.
fn hold(w: &ConcurrentIndexWriter<'_>, name: &str) {
    for _ in 0..3 {
        w.soft_update_explicit_documents(id(name), vec![doc(name)], &[soft(id(name))])
            .unwrap();
    }
    assert_eq!(w.hot_tier_stats().unwrap().held_rows, 1);
}

/// The live documents of the latest commit, by hard and soft deletes.
fn live_count(dir: &dyn Directory) -> i32 {
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    infos
        .segments
        .iter()
        .map(|sci| {
            let si = dir.open(&format!("{}.si", sci.segment_name)).unwrap();
            let si = crate::segment_info::parse(&si, &sci.segment_id).unwrap();
            si.doc_count - sci.del_count - sci.soft_del_count
        })
        .sum()
}

/// Runs `f` on its own thread and fails the test, instead of hanging it,
/// when it does not end.
fn within_deadline<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(v) => v,
        Err(_) => panic!("{what} did not end"),
    }
}

/// One add can take two buffers for a flush: another partition's, evicted
/// from the slot, and its own when it fills. When the first cannot be built,
/// the second is still written: its documents were acknowledged and later
/// flushes wait for its ticket.
#[test]
fn a_failed_eviction_does_not_strand_the_flush_behind_it() {
    let tmp = TempDir::new("failed-eviction");
    let dir = FaultyDirectory::leaked(&tmp);
    let mut iw = single(dir);
    iw.set_segment_partitioning(Some(SegmentPartitioning::opensearch()));
    iw.set_max_buffered_docs(2).unwrap();
    let w = Arc::new(ConcurrentIndexWriter::new(iw, 1).unwrap());
    w.add_explicit_documents_in(Some("a".into()), vec![doc("a0")])
        .unwrap();
    dir.fail_next(".fnm");
    let failed = w.add_explicit_documents_in(Some("b".into()), vec![doc("b0"), doc("b1")]);
    assert!(failed.is_err(), "the eviction's build failed");
    let w2 = Arc::clone(&w);
    within_deadline("a commit after a failed eviction", move || {
        w2.add_explicit_documents_in(Some("b".into()), vec![doc("b2")])
            .unwrap();
        w2.commit().unwrap();
        w2.rollback();
    });
    // `a0` is lost with its build; `b0`, `b1` and `b2` are not.
    assert_eq!(live_count(dir), 3);
}

/// A delete by term taken for a cut survives the failure of an earlier
/// delete by document ID to write its live docs.
#[test]
fn a_term_delete_survives_a_failed_document_id_delete() {
    let tmp = TempDir::new("failed-try-delete");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    for name in ["a", "b", "c"] {
        w.add_explicit_documents(vec![doc(name)]).unwrap();
    }
    w.commit().unwrap();
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    assert!(w.try_delete_document(&infos, 0).unwrap().is_some());
    w.delete_documents_by_term(&[id("b")]).unwrap();
    dir.fail_next(".liv");
    assert!(w.commit().is_err());
    w.commit().unwrap();
    assert_eq!(live_count(dir), 1, "both deletes are in the retried commit");
}

/// The same failure while a segment is published loses neither its
/// documents nor the deletes its ticket froze, and the packet left behind is
/// applied before a merge reads the segments.
#[test]
fn a_flushed_segment_survives_a_failed_document_id_delete() {
    let tmp = TempDir::new("failed-try-delete-flush");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    for name in ["a", "b", "c"] {
        w.add_explicit_documents(vec![doc(name)]).unwrap();
    }
    w.commit().unwrap();
    w.add_explicit_documents(vec![doc("d")]).unwrap();
    w.commit().unwrap();
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    assert!(w.try_delete_document(&infos, 0).unwrap().is_some());
    w.delete_documents_by_term(&[id("b")]).unwrap();
    for name in ["b", "e"] {
        w.add_explicit_documents(vec![doc(name)]).unwrap();
    }
    dir.fail_next(".liv");
    assert!(w.flush().is_err());
    w.maybe_merge().unwrap();
    w.commit().unwrap();
    // `c`, `d`, `e` and the `b` added after the delete.
    assert_eq!(live_count(dir), 4);
}

/// A refresh asking while an acknowledged document is being built into its
/// segment is told the reader is behind.
#[test]
fn a_reader_is_not_current_while_a_flush_is_building() {
    let tmp = TempDir::new("building-not-current");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    w.add_explicit_documents(vec![doc("a")]).unwrap();
    w.commit().unwrap();
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    assert!(crate::nrt::NrtSource::nrt_is_current(&w, &infos).unwrap());
    w.add_explicit_documents(vec![doc("b")]).unwrap();
    dir.shut(true);
    std::thread::scope(|scope| {
        let flush = scope.spawn(|| w.flush_next_buffer().unwrap());
        while dir.waited.load(Ordering::SeqCst) == 0 {
            std::thread::yield_now();
        }
        let current = crate::nrt::NrtSource::nrt_is_current(&w, &infos).unwrap();
        let uncommitted = w.has_uncommitted_changes();
        dir.shut(false);
        assert!(flush.join().unwrap());
        assert!(!current, "`b` is in no reader yet");
        assert!(uncommitted);
    });
}

/// A rollback drops the updates the hot tier holds, as it drops the buffers.
#[test]
fn a_rollback_discards_held_updates() {
    let tmp = TempDir::new("rollback-held");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    w.enable_hot_tier(HotTierConfig::with_budget(1 << 20));
    w.add_explicit_documents(vec![doc("keep")]).unwrap();
    w.commit().unwrap();
    hold(&w, "x");
    assert!(w.has_uncommitted_changes());
    w.rollback();
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.held_rows, st.drained), (0, 0));
    assert_eq!(st.bytes, st.sketch_bytes, "their memory is given back");
    assert!(!w.has_uncommitted_changes());
    w.commit().unwrap();
    assert_eq!(live_count(dir), 1);
}

/// An update by another field's term reaches a held row's document.
#[test]
fn an_update_by_another_field_reaches_held_rows() {
    let tmp = TempDir::new("held-other-field");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    w.enable_hot_tier(HotTierConfig::with_budget(1 << 20));
    hold(&w, "x");
    let group = Term::new("group", b"g".to_vec());
    w.soft_update_explicit_documents(group.clone(), vec![doc("y")], &[soft(group)])
        .unwrap();
    w.commit().unwrap();
    assert_eq!(live_count(dir), 1, "only `y` is left");
}

/// An update by term with rich documents lands after what is held of the row.
#[test]
fn a_rich_update_lands_after_held_updates() {
    let tmp = TempDir::new("held-rich-update");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    w.enable_hot_tier(HotTierConfig::with_budget(1 << 20));
    w.add_explicit_documents(vec![doc("keep")]).unwrap();
    hold(&w, "x");
    w.update_fields_documents(id("x"), &[]).unwrap();
    w.commit().unwrap();
    assert_eq!(live_count(dir), 1, "`x` was deleted");
}

/// A binary doc-values update counts against the tier's budget.
#[test]
fn a_held_binary_update_counts_its_bytes() {
    let tmp = TempDir::new("held-binary");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = ConcurrentIndexWriter::new(single(dir), 1).unwrap();
    w.enable_hot_tier(HotTierConfig::with_budget(1 << 20));
    let blob = |n: usize| DocValuesUpdate::Binary {
        term: id("x"),
        field: "blob".to_string(),
        value: Some(vec![7; n]),
    };
    for n in [1, 1, 4 << 20] {
        w.soft_update_explicit_documents(id("x"), vec![doc("x")], &[soft(id("x")), blob(n)])
            .unwrap();
    }
    let st = w.hot_tier_stats().unwrap();
    assert_eq!((st.held_rows, st.refused_full), (0, 1), "{st:?}");
}

/// Six committed segments and the merges the policy registered for them,
/// which run only when a test runs them.
fn with_registered_merges(
    dir: &'static FaultyDirectory,
    listener: Option<Arc<dyn crate::index_writer::MergeListener>>,
) -> Arc<ConcurrentIndexWriter<'static>> {
    let mut iw = single(dir);
    iw.set_merge_listener(listener);
    let w = ConcurrentIndexWriter::with_merge_scheduler(
        iw,
        1,
        Arc::new(crate::merge_scheduler::NoMergeScheduler),
    )
    .unwrap();
    for i in 0..6 {
        w.add_explicit_documents(vec![doc(&format!("d{i}"))])
            .unwrap();
        w.commit().unwrap();
    }
    w
}

/// A merge listener that panics fails its merge and nothing else.
#[test]
fn a_panicking_merge_listener_releases_the_merge() {
    struct Panics;
    impl crate::index_writer::MergeListener for Panics {
        fn before_merge(&self, _: &crate::index_writer::MergeEvent) {
            panic!("listener");
        }
        fn after_merge(
            &self,
            _: &crate::index_writer::MergeEvent,
            _: crate::index_writer::MergeTimes,
            _: Option<&crate::index_writer::Error>,
        ) {
        }
    }
    let tmp = TempDir::new("panicking-listener");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = with_registered_merges(dir, Some(Arc::new(Panics)));
    let merge = w.next_merge().expect("a registered merge");
    let ran = catch_unwind(AssertUnwindSafe(|| w.merge(&merge, None)));
    assert!(ran.is_err(), "the listener's panic reaches the scheduler");
    within_deadline("a rollback after a listener's panic", move || w.rollback());
}

/// A registered merge whose source lost its last document before the merge
/// began is given up, not run into a missing segment.
#[test]
fn a_merge_whose_source_left_the_index_is_given_up() {
    let tmp = TempDir::new("merge-source-gone");
    let dir = FaultyDirectory::leaked(&tmp);
    let w = with_registered_merges(dir, None);
    let merge = w.next_merge().expect("a registered merge");
    let mut infos = crate::segment_infos::read_latest(dir).unwrap();
    infos
        .segments
        .retain(|s| s.segment_name == merge.segments[0]);
    assert!(w.try_delete_document(&infos, 0).unwrap().is_some());
    assert!(matches!(
        w.merge(&merge, None),
        Err(crate::index_writer::Error::MergeAborted)
    ));
    let w2 = Arc::clone(&w);
    within_deadline("a rollback after the merge was given up", move || {
        w2.commit().unwrap();
        w2.rollback();
    });
    assert_eq!(live_count(dir), 5);
}
