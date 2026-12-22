# lucene-mvcc -- search as of a timestamp

[Index](../parity.md). Rust-only.

| Java | Rust | Status |
|---|---|---|
| -- | `lucene-mvcc/src/index.rs`, `lucene-mvcc/src/index/merge.rs`, `lucene-mvcc/src/index/attach.rs`, `lucene-mvcc/src/snapshot.rs`, `lucene-mvcc/src/versions.rs`, `lucene-mvcc/src/gate.rs`, `lucene-mvcc/src/buffer.rs`, `lucene-mvcc/src/chunks.rs`, `lucene-mvcc/src/sealed.rs`, `lucene-mvcc/src/sealed/record.rs`, `lucene-mvcc/src/document.rs` | **rust-only** Commits, snapshots, seal, merge, attach, replay. Gap: points, spans, patterns. Tests: `model.rs`. Bench: `benches/mvcc.rs`. |
