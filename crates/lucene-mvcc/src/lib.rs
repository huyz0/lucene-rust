//! A multi-version full-text and vector index for a transactional caller.
//!
//! `lucene-index` gives near-real-time search: a refresh makes every change
//! so far visible, to every reader. A database needs more: a search *as of a
//! commit timestamp*, that sees every commit up to it, none after it, and no
//! half of one, however many writers run meanwhile. This crate adds that on
//! top of the existing crates, so an engine that
//! wants refresh semantics (`lucene-engine`, OpenSearch) is unaffected.
//!
//! # Model
//!
//! Each indexed document is one *version* of a caller's key, visible to a
//! snapshot at `ts` when `begin <= ts < end`. [`VersionedIndex::apply`]
//! takes one committed transaction's changes, all at one timestamp: an
//! upsert ends the key's current version and begins a new one, a delete only
//! ends it. The new documents are in memory and searchable when `apply`
//! returns; there is no refresh.
//!
//! [`VersionedIndex::seal`] writes the buffered versions as one immutable
//! Lucene segment in a directory of the caller's choice, and
//! [`VersionedIndex::merge`] several such segments as one, without the
//! versions no snapshot can see any more. [`VersionedIndex::segments`] says
//! how many each holds; when to merge which is the caller's choice.
//!
//! Rows that were there before the index are added while commits go on: see
//! [`OpenOptions::building`]. After a split, each half opens the segments
//! for its own keys ([`OpenOptions::range`]). A serializable reader asks
//! [`Snapshot::changed_until`] whether anything it matched changed since.
//!
//! [`Snapshot::search_sorted`] gives the first documents by columns and score.
//! To aggregate, [`Snapshot::columns`] gives the doc values of the documents a
//! snapshot sees as segments, buffered ones too, to be read as any segment's.
//!
//! # What the caller guarantees
//!
//! - Only committed changes are applied, so a rollback never touches the
//!   index. A transaction reads its own writes through
//!   [`Snapshot::with_own_writes`].
//! - Two commits to one key are applied in timestamp order (row locks give
//!   that). Commits to different keys may arrive in any order.
//! - The caller's log is the durable record. Before it calls `seal` it notes
//!   a position below which every logged commit's `apply` has *returned* (a
//!   commit logged but still on its way to `apply` misses the seal). After a
//!   restart it opens the sealed directories ([`VersionedIndex::open`]) and
//!   applies the log again from that position: changes the segments already
//!   hold are skipped.
//!
//! # Several nodes over one log
//!
//! Nodes that apply the same log can share the segments, so only one of them
//! seals and merges. Each ends a window of the log at the same positions
//! ([`VersionedIndex::freeze`]), while commits go on; one of them writes the
//! oldest window ([`VersionedIndex::seal`]), and the others search that
//! segment in place of their own buffer once they [`VersionedIndex::attach`]
//! it, as they do a merged one. When another node takes over it goes on from
//! the windows it holds. One that joins opens the segments and applies the
//! log from [`VersionedIndex::position`]. Which node writes, and which
//! segments make up the index, is the caller's to decide and to record.
//!
//! # What this crate guarantees
//!
//! - **Atomic:** a batch is checked whole before any of it is applied, and a
//!   snapshot sees all of a commit or none.
//! - **Repeatable:** the documents a [`Snapshot`] sees do not change while
//!   it lives, whatever commits, seals or merges run meanwhile, nor do a text
//!   search's scores and order. A commit at or below a timestamp already read is refused
//!   ([`Error::LateCommit`]) rather than changing an answer already given.
//! - **Fresh:** a snapshot opened after `apply(ts)` returned, at `ts` or
//!   later, sees that commit.
//!
//! BM25 statistics count exactly the visible documents of the buffer. A
//! sealed segment's are the segment's own, versions no longer visible
//! included, as Lucene counts deleted documents until a merge.
//!
//! Vector search never returns a document the snapshot does not see, or a
//! wrong score, but which neighbours it finds is approximate: as the vector
//! format of a sealed segment makes it, and for a buffer once its vectors are
//! in a graph ([`VersionedIndex::maintain`]). The same snapshot can then find
//! slightly different neighbours when asked again.
//!
//! # Status
//!
//! No engine uses this crate yet, and its API may still change.
//!
//! The buffer is [`lucene_index::concurrent_writer::VersionBuffer`], the
//! storage near-real-time search reads: about 240 bytes of heap for a version
//! of 50 tokens. What a search encodes of it is kept and shared by later
//! searches for the same terms, whatever timestamp they read at, so only the
//! first search for a term pays for the whole buffer.
#![forbid(unsafe_code)]

mod buffer;
mod chunks;
mod document;
mod error;
mod gate;
mod index;
mod sealed;
mod snapshot;
mod versions;

pub use document::{Change, Document, Schema};
pub use error::{Error, Result};
pub use index::{MergeStats, OpenOptions, SealStats, SegmentStats, VersionedIndex};
pub use sealed::keys::KeyRange;
pub use snapshot::{ColumnSegment, Counts, Hit, Snapshot, SortKey};

/// A commit timestamp. `0` and `u64::MAX` are not valid ones.
pub type Ts = u64;
