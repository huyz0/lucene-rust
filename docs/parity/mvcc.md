# lucene-mvcc -- search as of a commit timestamp

[Index](../parity.md). Rust-only.

| Java | Rust | Status |
|---|---|---|
| -- | `lucene-mvcc/src/index.rs`, `lucene-mvcc/src/index/merge.rs`, `lucene-mvcc/src/snapshot.rs`, `lucene-mvcc/src/versions.rs`, `lucene-mvcc/src/gate.rs`, `lucene-mvcc/src/buffer.rs`, `lucene-mvcc/src/chunks.rs`, `lucene-mvcc/src/sealed.rs`, `lucene-mvcc/src/sealed/ends.rs`, `lucene-mvcc/src/document.rs` | **rust-only** Atomic commits, snapshots, own writes, seal, merge, reopen, replay. Gap: points, spans, term expansion. Tests: `model.rs`. Bench: `benches/mvcc.rs`. |
