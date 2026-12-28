//! `replicator.nrt` end to end over the in-process transport: a primary
//! publishes NRT points of a real `IndexWriter`, replicas copy and open them,
//! keep exactly the files the points need, commit, and restart.
//!
//! The wire format of a point is Lucene's own (`FileMetaData` from the
//! files' headers and footers, `segments_N` bytes from `SegmentInfos.write`);
//! `replicator_nrt_fixtures.rs` checks those against Lucene's.

use crate::common;

use std::collections::BTreeSet;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use lucene_codecs::field_infos::{DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_index::buffered_updates::Term;
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_replicator::nrt::local::{LocalPrimaryHooks, LocalReplicaHooks};
use lucene_replicator::nrt::{PrimaryNode, ReplicaNode, PRIMARY_GEN_KEY, VERSION_KEY};
use lucene_store::{directory::Input, Directory, FsDirectory, FsIndexOutput, Lock, Result};
use lucene_util::test_support::TempDir;

fn doc(id: &str) -> Document {
    Document {
        fields: vec![
            StoredField {
                field_number: 0,
                value: FieldValue::String(id.to_string()),
            },
            StoredField {
                field_number: 1,
                value: FieldValue::Long(7 * i64::from(id.as_bytes()[0] - b'a')),
            },
        ],
    }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn sorted_files(dir: &dyn Directory) -> BTreeSet<String> {
    dir.list_all()
        .unwrap()
        .into_iter()
        .filter(|f| f != "write.lock")
        .collect()
}

struct Group {
    _primary_dir: TempDir,
    _replica_dirs: Vec<TempDir>,
}

fn primary_writer(primary_dir: &FsDirectory) -> Mutex<IndexWriter<'_>> {
    let fields = vec![
        FieldInfo {
            index_options: IndexOptions::Docs,
            omit_norms: true,
            ..FieldInfo::new("id", 0)
        },
        FieldInfo {
            doc_values_type: DocValuesType::Numeric,
            ..FieldInfo::new("n", 1)
        },
    ];
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut w = IndexWriter::open(primary_dir, fields, "Lucene104", version).unwrap();
    w.set_postings_field(Some("id")).unwrap();
    w.set_doc_values_field(Some("n")).unwrap();
    Mutex::new(w)
}

#[test]
fn replicas_follow_the_primary_point_by_point() {
    let primary_tmp = TempDir::new("replicator-primary");
    let primary_dir = FsDirectory::open(primary_tmp.path());
    let writer = primary_writer(&primary_dir);

    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&log);
    let printer: lucene_replicator::nrt::Printer =
        Arc::new(move |s: &str| sink.lock().unwrap().push(s.to_string()));

    let group_hooks = LocalPrimaryHooks::new(1);
    let primary = PrimaryNode::new(
        &writer,
        Arc::new(FsDirectory::open(primary_tmp.path())),
        0,
        1,
        -1,
        Some(Arc::clone(&printer)),
        group_hooks.clone(),
    )
    .unwrap();
    assert_eq!(primary.core().name(), "P0");
    assert_eq!(primary.last_commit_version().unwrap(), 0);

    let replica_tmps: Vec<TempDir> = (0..2)
        .map(|i| TempDir::new(&format!("replicator-replica-{i}")))
        .collect();
    let control = Arc::new(Mutex::new(None));
    let mut replicas = Vec::new();
    let mut transports = Vec::new();
    for (i, tmp) in replica_tmps.iter().enumerate() {
        let transport = LocalReplicaHooks::new(primary.source(), None);
        let replica = ReplicaNode::new(
            i as i32 + 1,
            Arc::new(CommitDirectory(
                FsDirectory::open(tmp.path()),
                control.clone(),
            )),
            Some(Arc::clone(&printer)),
            transport.clone(),
        )
        .unwrap();
        replica.start(1).unwrap();
        group_hooks.add_replica(&replica);
        assert_eq!(replica.state(), "idle");
        replicas.push(replica);
        transports.push(transport);
    }

    // Point 1: three documents.
    {
        let mut w = writer.lock().unwrap();
        for id in ["a", "b", "c"] {
            w.add_document(doc(id)).unwrap();
        }
    }
    assert!(primary.flush_and_refresh().unwrap());
    let v1 = primary.copy_state_version();
    assert!(!primary.flush_and_refresh().unwrap(), "nothing changed");
    group_hooks.push_nrt_point(v1).unwrap();
    for r in &replicas {
        wait_for("point 1", || {
            !r.is_copying() && r.current_searching_version().unwrap() == v1
        });
        let reader = r.acquire().unwrap();
        assert_eq!(reader.num_docs(), 3);
        assert_eq!(reader.doc_freq("id", b"b").unwrap(), 1);
    }

    // No failed commit can retain a pin, replace the previous commit or
    // leave a pending file that prevents the next attempt.
    let replica = &replicas[0];
    replica.commit().unwrap();
    let counts = || {
        sorted_files(&**replica.core().dir())
            .into_iter()
            .map(|f| (f.clone(), replica.ref_count(&f)))
            .collect::<Vec<_>>()
    };
    let before = counts();
    for fault in [Fault::Sync, Fault::Pending, Fault::Rename, Fault::Metadata] {
        *control.lock().unwrap() = Some(fault);
        let err = replica.commit().unwrap_err();
        assert!(err.to_string().contains("injected"), "{err}");
        assert_eq!(counts(), before);
    }

    *control.lock().unwrap() = Some(Fault::Published);
    assert!(replica.commit().is_err());
    let visible = lucene_index::segment_infos::read_latest(&**replica.core().dir()).unwrap();
    assert_eq!(visible.version, v1);
    replica.commit().unwrap();
    let retry = lucene_index::segment_infos::read_latest(&**replica.core().dir()).unwrap();
    assert!(retry.generation > visible.generation);
    assert_eq!(counts().len(), before.len());
    for (file, refs) in &before {
        if !file.starts_with("segments_") {
            assert_eq!(replica.ref_count(file), *refs);
        }
    }

    // Stop commit A after it has pinned its files. The live reader must
    // be able to advance to B before A writes its commit metadata.
    let (tx, entered) = std::sync::mpsc::channel();
    let (resume, rx) = std::sync::mpsc::channel();
    *control.lock().unwrap() = Some(Fault::Pause(tx, rx));
    let committing = Arc::clone(replica);
    let worker = std::thread::spawn(move || committing.commit());
    entered.recv_timeout(Duration::from_secs(30)).unwrap();

    let first_reader = replicas[0].acquire().unwrap();
    // Point 2: a delete and an add; the replica keeps point 1's segment and
    // takes the new files only.
    {
        let mut w = writer.lock().unwrap();
        w.add_document(doc("d")).unwrap();
        w.delete_documents_by_term(&[Term::new("id", "a")]).unwrap();
    }
    assert!(primary.flush_and_refresh().unwrap());
    let v2 = primary.copy_state_version();
    assert!(v2 > v1);
    group_hooks.push_nrt_point(v2).unwrap();
    for r in &replicas {
        wait_for("point 2", || {
            !r.is_copying() && r.current_searching_version().unwrap() == v2
        });
        let reader = r.acquire().unwrap();
        assert_eq!(reader.num_docs(), 3, "d added, a deleted");
        // docFreq counts deleted documents until a merge drops them.
        assert_eq!(reader.doc_freq("id", b"a").unwrap(), 1);
        assert_eq!(reader.doc_freq("id", b"d").unwrap(), 1);
    }

    resume.send(()).unwrap();
    worker.join().unwrap().unwrap();
    let saved = lucene_index::segment_infos::read_latest(&**replica.core().dir()).unwrap();
    let data: std::collections::HashMap<_, _> = saved.user_data.into_iter().collect();
    assert_eq!(saved.version, v1);
    assert_eq!(data[VERSION_KEY], v1.to_string());
    let disk =
        lucene_search::directory_reader::DirectoryReader::open(&**replica.core().dir()).unwrap();
    assert_eq!(disk.doc_freq("id", b"d").unwrap(), 0);
    drop(disk);

    // The same point again is skipped; an older one too.
    for r in &replicas {
        assert!(r.new_nrt_point(1, v2).unwrap().is_none());
        assert!(r.new_nrt_point(1, v1).unwrap().is_none());
        assert_eq!(r.state(), "idle");
    }

    // Merely hearing from another primary cannot relabel the last opened point.
    assert!(replicas[1].new_nrt_point(2, v2).unwrap().is_none());
    replicas[1].commit().unwrap();
    let saved = lucene_index::segment_infos::read_latest(&**replicas[1].core().dir()).unwrap();
    assert!(saved
        .user_data
        .iter()
        .any(|(k, v)| k == PRIMARY_GEN_KEY && v == "1"));

    // A commit on the replica writes a segments_N with the primary's
    // generation and the point's version; only files of the point and of the
    // commit remain.
    let replica = &replicas[0];
    replica.commit().unwrap();
    let on_disk = lucene_index::segment_infos::read_latest(&**replica.core().dir()).unwrap();
    let data: std::collections::HashMap<_, _> = on_disk.user_data.iter().cloned().collect();
    assert_eq!(data[PRIMARY_GEN_KEY], "1");
    assert_eq!(data[VERSION_KEY], v2.to_string());
    let named: BTreeSet<String> =
        lucene_index::index_file_deleter::files_of_infos(&**replica.core().dir(), &on_disk, true)
            .unwrap()
            .into_iter()
            .collect();
    let on_dir = sorted_files(&**replica.core().dir());
    assert_eq!(
        on_dir, named,
        "the replica holds exactly its commit's files"
    );

    assert_eq!(first_reader.num_docs(), 3);
    assert_eq!(first_reader.doc_freq("id", b"d").unwrap(), 0);
    drop(first_reader);

    // Restart: the replica reopens its commit, same primary.
    replica.close().unwrap();
    assert!(replica.is_closed());
    transports[0].close();
    common::verify_replica(replica_tmps[0].path(), "rust", v2, 1);
    let transport = LocalReplicaHooks::new(primary.source(), None);
    let reopened = ReplicaNode::new(
        9,
        Arc::new(FsDirectory::open(replica_tmps[0].path())),
        Some(Arc::clone(&printer)),
        transport.clone(),
    )
    .unwrap();
    reopened.start(1).unwrap();
    assert_eq!(reopened.current_searching_version().unwrap(), v2);
    assert_eq!(reopened.acquire().unwrap().num_docs(), 3);

    // Restart against a new primary generation: the stale commit is replaced
    // by a sync from the primary.
    reopened.close().unwrap();
    transport.close();
    let transport = LocalReplicaHooks::new(primary.source(), None);
    let synced = ReplicaNode::new(
        10,
        Arc::new(FsDirectory::open(replica_tmps[0].path())),
        Some(Arc::clone(&printer)),
        transport.clone(),
    )
    .unwrap();
    synced.start(2).unwrap();
    assert_eq!(synced.current_searching_version().unwrap(), v2);
    assert_eq!(synced.acquire().unwrap().num_docs(), 3);
    let committed = lucene_index::segment_infos::read_latest(&**synced.core().dir()).unwrap();
    let data: std::collections::HashMap<_, _> = committed.user_data.iter().cloned().collect();
    assert_eq!(
        data[PRIMARY_GEN_KEY], "1",
        "the replica's own commit at start, stamped with the copied point's primaryGen"
    );
    synced.close().unwrap();
    transport.close();

    for r in &replicas[1..] {
        r.close().unwrap();
    }
    for t in &transports[1..] {
        t.close();
    }
    primary.set_remote_close_timeout_ms(5000).unwrap();
    primary.commit().unwrap();
    assert_eq!(primary.last_commit_version().unwrap(), v2);
    primary.close().unwrap();
    assert!(primary.is_closed());

    let lines = log.lock().unwrap();
    assert!(lines
        .iter()
        .any(|l| l.contains("top: set copyState primaryGen=1")));
    assert!(lines.iter().any(|l| l.contains("top: newNRTPoint")));
    assert!(lines
        .iter()
        .any(|l| l.contains("top: commit wrote segments file")));
    let _ = Group {
        _primary_dir: primary_tmp,
        _replica_dirs: replica_tmps,
    };
}

#[test]
fn reopen_failure_preserves_the_searchable_commit() {
    failed_publication(PublicationFailure::Reopen);
}

#[test]
fn second_rename_failure_cleans_the_remaining_copy() {
    failed_publication(PublicationFailure::SecondRename);
}

enum PublicationFailure {
    Reopen,
    SecondRename,
}

fn failed_publication(fault: PublicationFailure) {
    let primary_tmp = TempDir::new("nrt-publish-primary");
    let replica_tmp = TempDir::new("nrt-publish-replica");
    let primary_dir = FsDirectory::open(primary_tmp.path());
    let writer = primary_writer(&primary_dir);
    let primary = PrimaryNode::new(
        &writer,
        Arc::new(FsDirectory::open(primary_tmp.path())),
        0,
        1,
        -1,
        None,
        LocalPrimaryHooks::new(1),
    )
    .unwrap();
    let control = Arc::new(Mutex::new(None));
    let transport = LocalReplicaHooks::new(primary.source(), None);
    let (written, published) = mpsc::channel();
    let replica = ReplicaNode::new(
        1,
        Arc::new(CommitDirectory(
            FsDirectory::open(replica_tmp.path()),
            control.clone(),
        )),
        Some(Arc::new(move |line: &str| {
            if line.contains("top: commit wrote segments file") {
                let _ = written.send(());
            }
        })),
        transport.clone(),
    )
    .unwrap();
    replica.start(1).unwrap();
    let publish = |id| {
        writer.lock().unwrap().add_document(doc(id)).unwrap();
        assert!(primary.flush_and_refresh().unwrap());
        primary.copy_state_version()
    };
    let copy = |version| {
        let job = replica.new_nrt_point(1, version).unwrap().unwrap();
        wait_for("NRT publication", || !replica.is_copying());
        assert_eq!(replica.state(), "idle");
        job
    };
    let dir = &**replica.core().dir();
    let check = |version: i64, expected_b: i64| {
        let live = replica.acquire().unwrap();
        assert_eq!(live.segment_infos.version, version);
        assert_eq!(live.doc_freq("id", b"a").unwrap(), 1);
        assert_eq!(live.doc_freq("id", b"b").unwrap(), expected_b);
        replica.commit().unwrap();
        let disk = lucene_search::directory_reader::DirectoryReader::open(dir).unwrap();
        assert_eq!(disk.segment_infos.version, version);
        assert!(disk
            .segment_infos
            .user_data
            .iter()
            .any(|(k, v)| k == VERSION_KEY && v == &version.to_string()));
        assert_eq!(disk.doc_freq("id", b"a").unwrap(), 1);
        assert_eq!(disk.doc_freq("id", b"b").unwrap(), expected_b);
    };

    let a = publish("a");
    assert!(!copy(a).failed());
    check(a, 0);

    let b = publish("b");
    assert!(b > a);
    let worker = match fault {
        PublicationFailure::SecondRename => {
            *control.lock().unwrap() = Some(Fault::CopyRename(2));
            None
        }
        PublicationFailure::Reopen => {
            // Drain the first commit notification. Pause the next commit of
            // A after it pins its infos. Reopening B then resumes A and waits
            // for A to publish segments_N before failing the reader refresh.
            published.recv_timeout(Duration::from_secs(30)).unwrap();
            let (paused, entered) = mpsc::channel();
            let (resume, start) = mpsc::channel();
            *control.lock().unwrap() = Some(Fault::Pause(paused, start));
            let committing = replica.clone();
            let worker = std::thread::spawn(move || committing.commit());
            entered.recv_timeout(Duration::from_secs(30)).unwrap();
            *control.lock().unwrap() = Some(Fault::Reopen(resume, published));
            Some(worker)
        }
    };
    let job = copy(b);
    if let Some(worker) = worker {
        worker.join().unwrap().unwrap();
    }
    assert!(control.lock().unwrap().is_none(), "fault never fired");
    assert!(job.failed());
    let state = job.core().state();
    assert_eq!(
        state.cancel_reason.as_deref(),
        Some("failed to publish NRT point")
    );
    assert!(state.exc.as_deref().unwrap().contains("injected"));
    drop(state);
    assert!(sorted_files(dir).iter().all(|f| !f.ends_with(".tmp")));
    let latest = || {
        lucene_index::segment_infos::read_latest(dir)
            .unwrap()
            .generation
    };
    let before = latest();
    check(a, 0);
    let retry = latest();
    assert!(
        retry > before,
        "rollback must not reuse a published generation"
    );

    assert!(!copy(b).failed());
    check(b, 1);
    let saved = lucene_index::segment_infos::read_latest(dir).unwrap();
    assert!(saved.generation > retry);
    let named = lucene_index::index_file_deleter::files_of_infos(dir, &saved, true).unwrap();
    assert_eq!(sorted_files(dir), named.into_iter().collect());
    replica.close().unwrap();
    transport.close();
    primary.close().unwrap();
}

enum Fault {
    Reopen(mpsc::Sender<()>, mpsc::Receiver<()>),
    CopyRename(usize),
    Sync,
    Pending,
    Rename,
    Metadata,
    Published,
    Pause(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>),
}

struct CommitDirectory(FsDirectory, Arc<Mutex<Option<Fault>>>);

impl CommitDirectory {
    fn inject(&self, matches: impl FnOnce(&mut Fault) -> bool) -> Result<()> {
        let mut fault = self.1.lock().unwrap();
        if fault.as_mut().is_some_and(matches) {
            let active = fault.take().unwrap();
            drop(fault);
            let pause_only = matches!(active, Fault::Pause(..));
            if let Fault::Pause(tx, rx) | Fault::Reopen(tx, rx) = active {
                tx.send(()).unwrap();
                rx.recv_timeout(Duration::from_secs(35)).unwrap();
                if pause_only {
                    return Ok(());
                }
            }
            return Err(std::io::Error::other("injected directory failure").into());
        }
        Ok(())
    }
}

impl Directory for CommitDirectory {
    fn sync(&self, names: &[String]) -> Result<()> {
        if names.iter().any(|n| n.starts_with("pending_segments_")) {
            self.inject(|f| matches!(f, Fault::Pending))?;
        } else {
            self.inject(|f| matches!(f, Fault::Sync | Fault::Pause(..)))?;
        }
        self.0.sync(names)
    }
    fn rename(&self, a: &str, b: &str) -> Result<()> {
        if a.starts_with("pending_segments_") {
            self.inject(|f| matches!(f, Fault::Rename))?;
        } else {
            self.inject(|f| {
                if let Fault::CopyRename(remaining) = f {
                    *remaining -= 1;
                    return *remaining == 0;
                }
                false
            })?;
        }
        self.0.rename(a, b)?;
        // Report failure after the directory entry has become visible.
        self.inject(|f| matches!(f, Fault::Published))
    }
    fn sync_meta_data(&self) -> Result<()> {
        if self
            .list_all()?
            .iter()
            .filter(|n| n.starts_with("segments_"))
            .count()
            > 1
        {
            self.inject(|f| matches!(f, Fault::Metadata))?;
        }
        self.0.sync_meta_data()
    }
    fn create_temp_output(&self, p: &str, s: &str) -> Result<FsIndexOutput> {
        self.0.create_temp_output(p, s)
    }
    fn fs_directory_path(&self) -> Option<&std::path::Path> {
        self.0.fs_directory_path()
    }
    fn file_length(&self, n: &str) -> Result<u64> {
        self.0.file_length(n)
    }
    fn list_all(&self) -> Result<Vec<String>> {
        self.0.list_all()
    }
    fn open(&self, n: &str) -> Result<Input> {
        // Only fail an existing file. Looking for a missing file during
        // copy planning must still report the original "not found".
        let input = self.0.open(n)?;
        if n.ends_with(".fnm") {
            self.inject(|f| matches!(f, Fault::Reopen(..)))?;
        }
        Ok(input)
    }
    fn create_output(&self, n: &str) -> Result<FsIndexOutput> {
        self.0.create_output(n)
    }
    fn delete_file(&self, n: &str) -> Result<()> {
        self.0.delete_file(n)
    }
    fn obtain_lock(&self, n: &str) -> Result<Box<dyn Lock>> {
        self.0.obtain_lock(n)
    }
}
