//! What an operation refuses or fails with.

use crate::Ts;

/// A `Result` of this crate's [`enum@Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// See the variants. After any error but [`Error::Poisoned`] the index is as
/// it was before the call.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A commit at or below a timestamp a snapshot was already opened at:
    /// applying it would change what that snapshot returned.
    #[error("commit at {ts}, but a snapshot was already opened at {snapshot}")]
    LateCommit { ts: Ts, snapshot: Ts },
    /// A snapshot below the horizon a seal dropped old versions at.
    #[error("snapshot at {ts} is older than the horizon {horizon}")]
    SnapshotTooOld { ts: Ts, horizon: Ts },
    /// `0` or `u64::MAX` as a timestamp.
    #[error("{0} is not a valid timestamp")]
    InvalidTimestamp(Ts),
    /// A key more than once in one batch.
    #[error("a key appears twice in one batch")]
    DuplicateKey,
    /// A commit to a key between two later ones: the caller broke the
    /// per-key order.
    #[error("commit at {ts} to a key whose version ended at {end}")]
    OutOfOrder { ts: Ts, end: Ts },
    /// A document that does not fit the schema.
    #[error("invalid document: {0}")]
    InvalidDocument(String),
    /// A schema this crate cannot index.
    #[error("invalid schema: {0}")]
    InvalidSchema(String),
    /// A query the buffer cannot answer (see
    /// [`crate::Snapshot::search`]).
    #[error("query is not supported over buffered documents")]
    UnsupportedQuery,
    /// A field without doc values, asked for its column.
    #[error("field {0} has no doc values")]
    NoColumn(String),
    /// A document number a snapshot sees no document at.
    #[error("no visible document is numbered {0}")]
    NoDocument(i32),
    /// The buffer or a segment is out of document ids: seal first.
    #[error("the buffer is full")]
    Full,
    /// A sealed directory that does not hold what `seal` wrote.
    #[error("sealed segment: {0}")]
    Corrupt(String),
    /// Directories a merge cannot take: not this index's segments, or not
    /// next to each other, oldest first.
    #[error("cannot merge: {0}")]
    NotMergeable(&'static str),
    /// A segment that does not hold what is to make way for it: written from
    /// another log, or already replaced.
    #[error("cannot attach: {0}")]
    NotAttachable(&'static str),
    /// A snapshot of an index whose first segments are still to come
    /// ([`crate::VersionedIndex::complete`]).
    #[error("the index is still being built")]
    Building,
    /// A thread panicked while it changed the index: reopen it.
    #[error("the index was left half-changed by a panic")]
    Poisoned,
    #[error(transparent)]
    Search(#[from] lucene_search::Error),
    #[error(transparent)]
    Reader(#[from] lucene_search::directory_reader::Error),
    #[error(transparent)]
    Writer(#[from] lucene_index::index_writer::Error),
    #[error(transparent)]
    Vectors(#[from] lucene_codecs::vectors::Error),
}
