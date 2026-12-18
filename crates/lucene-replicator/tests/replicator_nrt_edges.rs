//! `ReplicaNode`'s start-up against directories it should not trust, and its
//! behaviour once the primary or the replica is closed.

use std::sync::{Arc, Mutex};

use lucene_index::{index_writer::IndexWriter, merge_policy::upgrade::LATEST};
use lucene_replicator::nrt::{
    local::{LocalPrimaryHooks, LocalReplicaHooks},
    PrimaryNode, ReplicaNode,
};
use lucene_search::Error;
use lucene_store::{ByteBuffersDirectory, Directory, FsDirectory};
use lucene_util::test_support::TempDir;

/// The transport retains the primary's shared state after shutdown. A
/// request for its point must surface as a communication error.
fn disconnected() -> Arc<LocalReplicaHooks> {
    let dir = Arc::new(ByteBuffersDirectory::new());
    let writer = Mutex::new(IndexWriter::open(&*dir, Vec::new(), "Lucene104", LATEST).unwrap());
    let primary = PrimaryNode::new(
        &writer,
        dir.clone(),
        0,
        1,
        -1,
        None,
        LocalPrimaryHooks::new(1),
    )
    .unwrap();
    let hooks = LocalReplicaHooks::new(primary.source(), None);
    primary.close().unwrap();
    hooks
}

fn touch(dir: &FsDirectory, name: &str) {
    dir.create_output(name).unwrap().close().unwrap();
}

#[test]
fn a_pending_segments_file_moves_the_generation_up() {
    let tmp = TempDir::new("replicator-edge-pending");
    let dir = Arc::new(FsDirectory::open(tmp.path()));
    touch(&dir, "pending_segments_9");
    let replica = ReplicaNode::new(1, dir.clone(), None, disconnected()).unwrap();
    replica.start(1).unwrap();
    replica.commit().unwrap();
    // 9 + 1, in base 36.
    assert!(dir.list_all().unwrap().contains(&"segments_a".to_string()));
    replica.close().unwrap();
}

#[test]
fn a_pending_segments_file_with_a_bad_name_is_corrupt() {
    let tmp = TempDir::new("replicator-edge-badpending");
    let dir = Arc::new(FsDirectory::open(tmp.path()));
    touch(&dir, "pending_segments_!!");
    let replica = ReplicaNode::new(1, dir, None, disconnected()).unwrap();
    let err = replica.start(1).unwrap_err();
    assert!(err.to_string().contains("pending_segments_!!"), "{err}");
}

#[test]
fn a_replica_that_is_closed_takes_no_more_points() {
    let tmp = TempDir::new("replicator-edge-closed");
    let dir = Arc::new(FsDirectory::open(tmp.path()));
    let replica = ReplicaNode::new(1, dir, None, disconnected()).unwrap();
    replica.start(1).unwrap();
    assert_eq!(replica.state(), "idle");
    assert!(!replica.is_closed());
    replica.close().unwrap();
    assert!(replica.is_closed());
    assert!(matches!(
        replica.new_nrt_point(1, 5),
        Err(Error::AlreadyClosed(_))
    ));
}

#[test]
fn a_replica_that_cannot_reach_the_primary_ignores_the_point() {
    let tmp = TempDir::new("replicator-edge-unreachable");
    let dir = Arc::new(FsDirectory::open(tmp.path()));
    let replica = ReplicaNode::new(1, dir, None, disconnected()).unwrap();
    replica.start(1).unwrap();
    for version in [5, 6] {
        assert!(replica.new_nrt_point(1, version).unwrap().is_none());
        assert_eq!(replica.state(), "idle");
        assert!(!replica.is_copying());
    }
    // The last local point is still committable after both failures.
    replica.commit().unwrap();
    replica.close().unwrap();
}
