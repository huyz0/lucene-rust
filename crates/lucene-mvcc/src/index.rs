//! The index: applying commits, opening snapshots, sealing.

mod merge;

use std::sync::{Arc, Mutex, PoisonError, RwLock};

use lucene_index::index_writer::IndexWriter;
use lucene_store::directory::Directory;

use crate::buffer::{Batch, Buffer};
use crate::document::{check_batch, Change, Schema};
use crate::gate::Gate;
use crate::sealed::{self, Sealed};
use crate::snapshot::{Part, Snapshot, Source};
use crate::{Error, Result, Ts};

pub use merge::{MergeStats, SegmentStats};

/// The parts of the index, oldest first. Replaced whole, so whoever holds
/// one keeps a consistent set.
#[derive(Clone)]
struct Parts {
    /// One for each directory, those without a segment included. A seal only
    /// adds to them; a merge, one at a time, replaces some.
    sealed: Vec<Arc<Sealed>>,
    /// A buffer being sealed: searched, no longer written to.
    frozen: Option<Arc<Buffer>>,
    active: Arc<Buffer>,
    /// Versions that ended at or below this may be gone.
    horizon: Ts,
}

/// Where a key's newest version is.
struct Newest {
    part: Place,
    doc: u32,
    begin: Ts,
    end: Option<Ts>,
}

enum Place {
    Active,
    Frozen,
    Sealed(usize),
}

/// The version a change ends, by its key.
type Ends = (Vec<u8>, Place, u32);

/// What [`VersionedIndex::seal`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SealStats {
    /// Versions in the new segment.
    pub versions: usize,
    /// Versions left out: no snapshot at the horizon or later sees them.
    pub dropped: usize,
    /// Ends of older segments' versions in the new segment.
    pub ends: usize,
}

/// See the [crate documentation](crate).
pub struct VersionedIndex {
    schema: Arc<Schema>,
    parts: RwLock<Arc<Parts>>,
    /// Held by whoever changes the index: a commit, or a seal swapping
    /// parts.
    writer: Mutex<()>,
    /// Held for a whole seal: one at a time.
    sealing: Mutex<()>,
    /// Held for a whole merge: one at a time, beside a seal.
    merging: Mutex<()>,
    gate: Gate,
}

impl VersionedIndex {
    /// An empty index.
    ///
    /// # Errors
    /// Vector parameters the graph refuses.
    pub fn new(schema: Schema) -> Result<Self> {
        Self::open(schema, &[])
    }

    /// The index of the segments [`Self::seal`] wrote, in the order it wrote
    /// them, a [`Self::merge`]'s in the place of those it merged. Apply the log again from the position noted before the last
    /// seal to complete it.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for a directory `seal` did not write, or wrote
    /// with another schema.
    pub fn open(schema: Schema, dirs: &[&dyn Directory]) -> Result<Self> {
        let schema = Arc::new(schema);
        let mut parts = Parts {
            sealed: Vec::with_capacity(dirs.len()),
            frozen: None,
            active: Arc::new(Buffer::new(Arc::clone(&schema))?),
            horizon: 0,
        };
        let mut ended = Vec::new();
        for dir in dirs {
            let opened = sealed::open(&schema, *dir)?;
            // An end is of a version in a segment before the one saying so.
            let before = parts.sealed.len();
            ended.extend(opened.ended_elsewhere.into_iter().map(|e| (before, e)));
            parts.sealed.push(opened.sealed);
            parts.horizon = parts.horizon.max(opened.horizon);
        }
        for (before, (key, ts)) in ended {
            for sealed in parts.sealed.iter().take(before).rev() {
                // The version it ends is the one that was open then; a
                // version already ended keeps its end.
                let mut open = None;
                for doc in sealed.find(&key)? {
                    if let Some((begin, None)) = sealed.versions.of(doc) {
                        if begin < ts {
                            open = Some(doc);
                        }
                    }
                }
                if let Some(doc) = open {
                    sealed.versions.end(doc, ts);
                    break;
                }
            }
        }
        Ok(VersionedIndex {
            schema,
            parts: RwLock::new(Arc::new(parts)),
            writer: Mutex::new(()),
            sealing: Mutex::new(()),
            merging: Mutex::new(()),
            gate: Gate::default(),
        })
    }

    /// The fields.
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// The lock only ever covers replacing or cloning the `Arc`.
    fn parts(&self) -> Arc<Parts> {
        Arc::clone(&self.parts.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn install(&self, parts: Parts) {
        *self.parts.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(parts);
    }

    /// Applies one committed transaction: every change visible from `ts` on,
    /// searchable when this returns.
    ///
    /// Applying a commit again changes nothing, nor does one older than what
    /// a key already has, so a log can be replayed over what was sealed.
    ///
    /// # Errors
    /// [`Error::LateCommit`] when a snapshot was opened at `ts` or later,
    /// [`Error::InvalidDocument`] and [`Error::DuplicateKey`] for the batch,
    /// [`Error::OutOfOrder`] when a key's commits came out of order. Nothing
    /// is applied then.
    pub fn apply(&self, ts: Ts, changes: Vec<Change>) -> Result<()> {
        if ts == 0 || ts == Ts::MAX {
            return Err(Error::InvalidTimestamp(ts));
        }
        check_batch(&self.schema, &changes)?;
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        let mut commit = self.gate.commit(ts)?;
        let parts = self.parts();
        let mut ends = Vec::new();
        let mut batch = Batch::default();
        for change in changes {
            let newest = newest(&parts, &change.key)?;
            match newest {
                // Applied before, or superseded by a commit applied before.
                Some(n) if n.begin >= ts => continue,
                Some(Newest { end: Some(end), .. }) if end > ts => {
                    return Err(Error::OutOfOrder { ts, end });
                }
                Some(Newest { end: Some(_), .. }) | None => {}
                Some(n) => ends.push((change.key.clone(), n.part, n.doc)),
            }
            if let Some(doc) = change.doc {
                batch.push(change.key, doc);
            }
        }
        if !parts.active.has_room(&batch) {
            return Err(Error::Full);
        }
        commit.mutate();
        // Checked above; a failure all the same leaves half a commit, which
        // the unfinished `commit` poisons the index for.
        write(&parts, ts, ends, batch).map_err(|_| Error::Poisoned)?;
        commit.finish();
        Ok(())
    }

    /// The index as of `ts`: every commit at or below it, none above. Waits
    /// for one being applied at or below `ts`; refuses later ones there.
    ///
    /// The caller picks a `ts` below which every commit has reached
    /// [`Self::apply`], as for any read of its data.
    ///
    /// # Errors
    /// [`Error::SnapshotTooOld`] below a seal's horizon.
    pub fn snapshot(&self, ts: Ts) -> Result<Snapshot> {
        if ts == Ts::MAX {
            return Err(Error::InvalidTimestamp(ts));
        }
        self.gate.snapshot(ts)?;
        let parts = self.parts();
        if ts < parts.horizon {
            return Err(Error::SnapshotTooOld {
                ts,
                horizon: parts.horizon,
            });
        }
        let searched = parts.sealed.iter().filter(|s| s.versions.len() > 0);
        let sealed = searched.map(|s| Part {
            mask: s.versions.visible_at(ts),
            source: Source::Sealed(Arc::clone(s)),
        });
        let buffers = parts.frozen.iter().chain([&parts.active]).map(|b| Part {
            mask: b.versions.visible_at(ts),
            source: Source::Buffer(Arc::clone(b)),
        });
        Ok(Snapshot::new(
            ts,
            Arc::clone(&self.schema),
            sealed.chain(buffers).collect(),
        ))
    }

    /// Adds buffered vectors to their graphs. Commits do not, so they stay
    /// cheap, and searches score the vectors left out exactly; call this
    /// from a background thread after commits with vectors.
    ///
    /// # Errors
    /// What a graph insertion fails with; searches stay correct.
    pub fn maintain(&self) -> Result<()> {
        let parts = self.parts();
        for buffer in parts.frozen.iter().chain([&parts.active]) {
            buffer.maintain()?;
        }
        Ok(())
    }

    /// How many versions wait in memory for a seal.
    pub fn buffered(&self) -> usize {
        let parts = self.parts();
        parts
            .frozen
            .iter()
            .chain([&parts.active])
            .map(|b| b.versions.len())
            .fold(0, usize::saturating_add)
    }

    /// Writes the buffered versions to `dir`, an empty directory, as one
    /// segment, and searches that instead. Commits and snapshots go on
    /// meanwhile. Versions that ended at or below `horizon` are left out,
    /// and snapshots below it refused from now on; ones already open are not
    /// affected.
    ///
    /// Every commit whose [`Self::apply`] returned before this call is in
    /// the segments once it succeeds (after a failed call, see below).
    /// `None`, with nothing written and the horizon as it was, when there
    /// was nothing to seal. When no version survives, `dir` still records
    /// the horizon: keep it with the others.
    ///
    /// # Errors
    /// [`Error::InvalidTimestamp`] for a horizon of `u64::MAX`, or what
    /// writing or reading `dir` fails with. The versions stay
    /// searchable in memory, and the next call, with another empty
    /// directory, writes them and nothing newer: the log position that goes
    /// with it is the one noted before the call that failed.
    pub fn seal(&self, dir: &dyn Directory, horizon: Ts) -> Result<Option<SealStats>> {
        self.seal_with(dir, horizon, |_| Ok(()))
    }

    /// [`Self::seal`], with `configure` setting up the segment's writer: a
    /// vector field's format, for one.
    ///
    /// # Errors
    /// As [`Self::seal`], and `configure`'s own.
    pub fn seal_with(
        &self,
        dir: &dyn Directory,
        horizon: Ts,
        configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
    ) -> Result<Option<SealStats>> {
        check_horizon(horizon)?;
        let _sealing = self.sealing.lock().unwrap_or_else(PoisonError::into_inner);
        // A buffer an earlier seal failed on goes first, then the active
        // one: the segments' order is the commits' order for each key.
        let frozen = {
            let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
            let parts = self.parts();
            match &parts.frozen {
                Some(frozen) => Arc::clone(frozen),
                None if parts.active.is_empty() => return Ok(None),
                None => {
                    let frozen = Arc::clone(&parts.active);
                    self.install(Parts {
                        frozen: Some(Arc::clone(&frozen)),
                        active: Arc::new(Buffer::new(Arc::clone(&self.schema))?),
                        ..(*parts).clone()
                    });
                    frozen
                }
            }
        };
        let ends_set = frozen.versions.ends_set();
        let written = sealed::write(&self.schema, &frozen, dir, horizon, configure)?;
        let stats = SealStats {
            versions: written.docs.len(),
            dropped: frozen.versions.len().saturating_sub(written.docs.len()),
            ends: written.ends,
        };
        let opened = sealed::open(&self.schema, dir)?.sealed;
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        let mut parts = (*self.parts()).clone();
        // The ends set while the segment was being written. The active buffer
        // has them too, for the next seal.
        for (end, old) in frozen.versions.ends_since(ends_set) {
            if let Ok(new) = written.docs.binary_search(&old) {
                opened
                    .versions
                    .end(u32::try_from(new).unwrap_or(u32::MAX), end);
            }
        }
        parts.sealed.push(opened);
        parts.frozen = None;
        parts.horizon = parts.horizon.max(horizon);
        self.install(parts);
        frozen.retire();
        Ok(Some(stats))
    }
}

/// Under `u64::MAX` no snapshot could be opened ever again.
fn check_horizon(horizon: Ts) -> Result<()> {
    if horizon == Ts::MAX {
        return Err(Error::InvalidTimestamp(horizon));
    }
    Ok(())
}

/// `key`'s newest version: in the newest part that has one, as a key's
/// commits arrive in order.
fn newest(parts: &Parts, key: &[u8]) -> Result<Option<Newest>> {
    let found = |part, doc, versions: &crate::versions::Versions| {
        versions.of(doc).map(|(begin, end)| Newest {
            part,
            doc,
            begin,
            end,
        })
    };
    if let Some(doc) = parts.active.find(key, |_| true) {
        return Ok(found(Place::Active, doc, &parts.active.versions));
    }
    if let Some(frozen) = &parts.frozen {
        if let Some(doc) = frozen.find(key, |_| true) {
            return Ok(found(Place::Frozen, doc, &frozen.versions));
        }
    }
    for (i, sealed) in parts.sealed.iter().enumerate().rev() {
        if let Some(&doc) = sealed.find(key)?.last() {
            return Ok(found(Place::Sealed(i), doc, &sealed.versions));
        }
    }
    Ok(None)
}

/// Applies one commit: what it ends, and its documents.
fn write(parts: &Parts, ts: Ts, ends: Vec<Ends>, batch: Batch) -> Result<()> {
    for (key, place, doc) in ends {
        let versions = match place {
            Place::Active => Some(&parts.active.versions),
            Place::Frozen => parts.frozen.as_ref().map(|b| &b.versions),
            Place::Sealed(i) => parts.sealed.get(i).map(|s| &s.versions),
        };
        if let Some(versions) = versions {
            versions.end(doc, ts);
        }
        if !matches!(place, Place::Active) {
            parts.active.push_ended_elsewhere(key, ts)?;
        }
    }
    parts.active.push(ts, batch)
}
