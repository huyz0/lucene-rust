//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "replicator_nrt.rs"]
mod replicator_nrt;
#[path = "replicator_nrt_edges.rs"]
mod replicator_nrt_edges;
#[path = "replicator_nrt_fixtures.rs"]
mod replicator_nrt_fixtures;
#[path = "replicator_nrt_merge.rs"]
mod replicator_nrt_merge;
#[path = "replicator_nrt_merge_edges.rs"]
mod replicator_nrt_merge_edges;
#[path = "replicator_nrt_primary.rs"]
mod replicator_nrt_primary;
#[path = "replicator_nrt_transfer.rs"]
mod replicator_nrt_transfer;
