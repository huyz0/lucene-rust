#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use lucene_util::test_support::TempDir;

fn commits(n: i64) -> Vec<IndexCommit> {
    (1..=n)
        .map(|g| {
            IndexCommit::new(
                g,
                format!("segments_{g}"),
                vec![format!("segments_{g}")],
                1,
                vec![("k".into(), g.to_string())],
            )
        })
        .collect()
}

fn deleted(c: &[IndexCommit]) -> Vec<i64> {
    c.iter()
        .filter(|c| c.is_deleted())
        .map(|c| c.generation())
        .collect()
}

#[test]
fn stateless_policies() {
    let mut c = commits(3);
    KeepOnlyLastCommitDeletionPolicy.on_init(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![1, 2]);
    let mut c = commits(3);
    NoDeletionPolicy.on_init(&mut c).unwrap();
    NoDeletionPolicy.on_commit(&mut c).unwrap();
    assert!(deleted(&c).is_empty());
    assert!(KeepLastNCommitsDeletionPolicy::new(0).is_err());
    let p = KeepLastNCommitsDeletionPolicy::new(2).unwrap();
    let mut c = commits(5);
    p.on_init(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![1, 2, 3]);
    let mut c = commits(1);
    p.on_commit(&mut c).unwrap();
    assert!(deleted(&c).is_empty());
    let c = &commits(1)[0];
    assert_eq!(c.segments_file_name(), "segments_1");
    assert_eq!(c.file_names(), ["segments_1"]);
    assert_eq!(c.segment_count(), 1);
    assert_eq!(c.user_data()[0].1, "1");
}

#[test]
fn snapshots_pin_commits_until_released() {
    let p = SnapshotDeletionPolicy::new(Box::new(KeepOnlyLastCommitDeletionPolicy));
    assert!(matches!(p.snapshot(), Err(Error::IllegalState(_))));
    assert!(matches!(p.release_gen(1), Err(Error::IllegalState(_))));
    let mut empty: Vec<IndexCommit> = Vec::new();
    p.on_init(&mut empty).unwrap();
    assert!(matches!(p.snapshot(), Err(Error::IllegalState(_))));
    let mut c = commits(1);
    p.on_commit(&mut c).unwrap();
    let s1 = p.snapshot().unwrap();
    let s1b = p.snapshot().unwrap();
    assert_eq!(s1, s1b);
    assert_eq!(p.snapshot_count(), 2);
    let mut c = commits(2);
    p.on_commit(&mut c).unwrap();
    // gen 1 is snapshotted: the primary's delete is ignored.
    assert!(deleted(&c).is_empty());
    p.release(&s1).unwrap();
    let mut c = commits(2);
    p.on_commit(&mut c).unwrap();
    assert!(deleted(&c).is_empty());
    assert_eq!(p.snapshots().len(), 1);
    assert_eq!(p.index_commit(1).unwrap().generation(), 1);
    p.release(&s1b).unwrap();
    assert!(p.index_commit(1).is_none());
    let mut c = commits(2);
    p.on_commit(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![1]);
    assert!(matches!(p.release_gen(1), Err(Error::IllegalArgument(_))));
}

#[test]
fn on_init_rebinds_known_snapshots() {
    let p = SnapshotDeletionPolicy::new(Box::new(KeepOnlyLastCommitDeletionPolicy));
    p.lock().ref_counts.insert(1, 1);
    let mut c = commits(3);
    p.on_init(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![2]);
    assert_eq!(p.index_commit(1).unwrap().generation(), 1);
}

#[test]
fn persistent_snapshots_survive_reopen() {
    let tmp = TempDir::new("persistent-snapshots");
    let dir: Arc<dyn Directory> = Arc::new(lucene_store::FsDirectory::open(tmp.path()));
    let p = PersistentSnapshotDeletionPolicy::new(
        Box::new(KeepOnlyLastCommitDeletionPolicy),
        Arc::clone(&dir),
        OpenMode::CreateOrAppend,
    )
    .unwrap();
    assert!(p.last_save_file().is_none());
    assert!(matches!(
        PersistentSnapshotDeletionPolicy::new(
            Box::new(NoDeletionPolicy),
            Arc::clone(&dir),
            OpenMode::Append
        ),
        Err(Error::IllegalState(_))
    ));
    let mut c = commits(3);
    p.on_init(&mut c).unwrap();
    let s = p.snapshot().unwrap();
    assert_eq!(s.generation(), 3);
    p.snapshot().unwrap();
    assert_eq!(p.last_save_file().as_deref(), Some("snapshots_1"));
    assert_eq!(dir.list_all().unwrap(), vec!["snapshots_1".to_string()]);

    // A second policy over the same directory sees the stored counts.
    let q = PersistentSnapshotDeletionPolicy::new(
        Box::new(KeepOnlyLastCommitDeletionPolicy),
        Arc::clone(&dir),
        OpenMode::Append,
    )
    .unwrap();
    assert_eq!(q.snapshot_count(), 2);
    let mut c = commits(4);
    q.on_init(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![1, 2]);
    q.release_gen(3).unwrap();
    q.release(&s).unwrap();
    assert!(q.release_gen(3).is_err());
    assert_eq!(q.snapshot_count(), 0);
    let mut c = commits(4);
    q.on_commit(&mut c).unwrap();
    assert_eq!(deleted(&c), vec![1, 2, 3]);

    // CREATE wipes them.
    let r = PersistentSnapshotDeletionPolicy::new(
        Box::new(NoDeletionPolicy),
        Arc::clone(&dir),
        OpenMode::Create,
    )
    .unwrap();
    assert!(r.last_save_file().is_none());
    assert!(dir.list_all().unwrap().is_empty());
}

#[test]
fn corrupt_snapshots_file_is_an_error() {
    let tmp = TempDir::new("persistent-snapshots-corrupt");
    let dir: Arc<dyn Directory> = Arc::new(lucene_store::FsDirectory::open(tmp.path()));
    let mut out = dir.create_output("snapshots_0").unwrap();
    out.write_bytes(b"garbage");
    out.close().unwrap();
    // The newest file failed to read: its counts are empty, and it is
    // still the one loaded (Java records the error only when no file
    // loaded at all).
    let p = PersistentSnapshotDeletionPolicy::new(
        Box::new(NoDeletionPolicy),
        Arc::clone(&dir),
        OpenMode::CreateOrAppend,
    )
    .unwrap();
    assert_eq!(p.last_save_file().as_deref(), Some("snapshots_0"));
    let out = dir.create_output("snapshots_x").unwrap();
    out.close().unwrap();
    assert!(PersistentSnapshotDeletionPolicy::new(
        Box::new(NoDeletionPolicy),
        dir,
        OpenMode::CreateOrAppend,
    )
    .is_err());
}

#[test]
fn failed_snapshot_writes_restore_the_previous_pin_count() {
    use lucene_store::crashing_directory::CrashingDirectory;
    for releasing in [false, true] {
        let tmp = TempDir::new("failed-snapshot");
        let dir = Arc::new(CrashingDirectory::new(tmp.path(), 7));
        let policy = PersistentSnapshotDeletionPolicy::new(
            Box::new(NoDeletionPolicy),
            dir.clone(),
            OpenMode::CreateOrAppend,
        )
        .unwrap();
        policy.on_init(&mut commits(1)).unwrap();
        let snapshot = releasing.then(|| policy.snapshot().unwrap());
        let prior = policy.last_save_file();
        dir.crash_after(1);
        if let Some(commit) = snapshot {
            assert!(policy.release(&commit).is_err());
            assert_eq!(policy.snapshot_count(), 1);
        } else {
            assert!(policy.snapshot().is_err());
            assert_eq!(policy.snapshot_count(), 0);
        }
        assert!(dir.crashed());
        assert_eq!(policy.last_save_file(), prior);
    }
}

/// A primary that reverses the list it is handed and drops the oldest commit.
#[derive(Debug)]
struct Reversing;
impl IndexDeletionPolicy for Reversing {
    fn on_init(&self, _: &mut [IndexCommit]) -> Result<()> {
        Ok(())
    }
    fn on_commit(&self, commits: &mut [IndexCommit]) -> Result<()> {
        commits.reverse();
        commits.last_mut().unwrap().delete();
        Ok(())
    }
}

#[test]
fn a_primary_may_reorder_its_list() {
    let p = SnapshotDeletionPolicy::new(Box::new(Reversing));
    p.on_init(&mut commits(2)).unwrap();
    let mut c = commits(3);
    p.on_commit(&mut c).unwrap();
    assert_eq!(deleted(&c), [1]);
}

/// Java's monitor is reentrant: a primary may read its owner's snapshots.
#[test]
fn a_primary_may_ask_its_owner_for_the_snapshots() {
    #[derive(Debug, Default)]
    struct Asking(std::sync::OnceLock<std::sync::Weak<SnapshotDeletionPolicy>>);
    impl IndexDeletionPolicy for Arc<Asking> {
        fn on_init(&self, commits: &mut [IndexCommit]) -> Result<()> {
            self.on_commit(commits)
        }
        fn on_commit(&self, commits: &mut [IndexCommit]) -> Result<()> {
            let owner = self.0.get().unwrap().upgrade().unwrap();
            if owner.snapshot_count() == 0 {
                KeepOnlyLastCommitDeletionPolicy.on_commit(commits)?;
            }
            Ok(())
        }
    }
    let asking = Arc::new(Asking::default());
    let p = Arc::new(SnapshotDeletionPolicy::new(Box::new(Arc::clone(&asking))));
    asking.0.set(Arc::downgrade(&p)).unwrap();
    let mut c = commits(2);
    p.on_init(&mut c).unwrap();
    assert_eq!(deleted(&c), [1]);
    p.snapshot().unwrap();
    let mut c = commits(3);
    p.on_commit(&mut c).unwrap();
    assert!(deleted(&c).is_empty());
}

/// A policy that runs while a release is being written still sees the pin:
/// the write may fail, and then the commit is still snapshotted.
#[test]
fn a_commit_stays_pinned_until_its_release_is_written() {
    use crate::hook_directory::{HookDirectory, Op};
    let tmp = TempDir::new("release-pins");
    let shared: Arc<std::sync::OnceLock<Arc<PersistentSnapshotDeletionPolicy>>> = Arc::default();
    let during = Arc::new(Mutex::new(None));
    let (policy, seen) = (Arc::clone(&shared), Arc::clone(&during));
    let dir = HookDirectory::new(
        lucene_store::FsDirectory::open(tmp.path()),
        move |op, name| {
            if (op, name) != (Op::Create, "snapshots_1") {
                return Ok(());
            }
            let mut c = commits(2);
            policy.get().unwrap().on_commit(&mut c).unwrap();
            *seen.lock().unwrap() = Some(deleted(&c));
            Err(std::io::Error::other("disk full"))
        },
    );
    let p = Arc::new(
        PersistentSnapshotDeletionPolicy::new(
            Box::new(KeepOnlyLastCommitDeletionPolicy),
            Arc::new(dir),
            OpenMode::CreateOrAppend,
        )
        .unwrap(),
    );
    shared.set(Arc::clone(&p)).unwrap();
    p.on_init(&mut commits(1)).unwrap();
    let s = p.snapshot().unwrap();
    assert!(p.release_gen(s.generation()).is_err());
    assert_eq!(during.lock().unwrap().take(), Some(vec![]));
    assert_eq!(p.snapshot_count(), 1);
    assert_eq!(p.index_commit(1).as_ref(), Some(&s));
    assert_eq!(p.snapshots().len(), 1);
}

/// A stored snapshots file that cannot be opened fails the policy, leaving
/// every stored file for the next attempt.
#[test]
fn an_unreadable_snapshots_file_keeps_the_stored_pins() {
    use crate::hook_directory::{HookDirectory, Op};
    use std::sync::atomic::{AtomicBool, Ordering};
    let tmp = TempDir::new("snapshots-open");
    let write = |name: &str, gen: i64| {
        let mut bytes = Vec::new();
        codec_util::write_header(&mut bytes, "snapshots", 0);
        bytes.write_vint(1);
        bytes.write_vlong(gen);
        bytes.write_vint(1);
        std::fs::write(tmp.path().join(name), bytes).unwrap();
    };
    write("snapshots_3", 7);
    write("snapshots_4", 8);
    let busy = Arc::new(AtomicBool::new(true));
    let refuse = Arc::clone(&busy);
    let dir: Arc<dyn Directory> = Arc::new(HookDirectory::new(
        lucene_store::FsDirectory::open(tmp.path()),
        move |op, name| {
            if (op, name) == (Op::Open, "snapshots_4") && refuse.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("too many open files"));
            }
            Ok(())
        },
    ));
    let open = || {
        PersistentSnapshotDeletionPolicy::new(
            Box::new(NoDeletionPolicy),
            Arc::clone(&dir),
            OpenMode::Append,
        )
    };
    assert!(open().is_err());
    assert_eq!(dir.list_all().unwrap(), ["snapshots_3", "snapshots_4"]);
    busy.store(false, Ordering::SeqCst);
    let p = open().unwrap();
    p.on_init(&mut commits(8)).unwrap();
    assert_eq!(p.snapshots()[0].generation(), 8);
}
