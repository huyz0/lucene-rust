//! The index: applying commits, opening snapshots, sealing.

mod attach;
mod building;
mod merge;
mod open;

use std::sync::{Arc, Mutex, PoisonError, RwLock};

use lucene_index::index_writer::IndexWriter;
use lucene_store::directory::Directory;

use crate::buffer::{Batch, Buffer, Ended};
use crate::document::{check_batch, Change, Schema};
use crate::gate::Gate;
use crate::sealed::keys::{KeyRange, Keys};
use crate::sealed::record::{Elsewhere, Id, Origin, Record, Source as Taken};
use crate::sealed::{self, Sealed};
use crate::snapshot::{Part, Snapshot, Source};
use crate::versions::Versions;
use crate::{Error, Result, Ts};

use building::Building;
pub use merge::{MergeStats, SegmentStats};
pub use open::OpenOptions;
use open::{open_all, version_open_at};

/// The parts of the index, oldest first. Replaced whole, so whoever holds
/// one keeps a consistent set.
#[derive(Clone)]
struct Parts {
    /// One for each directory, those without a segment included. A seal only
    /// adds to them; a merge, one at a time, replaces some.
    sealed: Vec<Arc<Sealed>>,
    /// Buffers no longer written to, oldest first, until a segment takes
    /// their place.
    frozen: Vec<Frozen>,
    active: Arc<Buffer>,
    /// Opened from segments, and the log not yet applied up to where they
    /// reach.
    replaying: bool,
    /// The caller ends the windows ([`VersionedIndex::freeze`]).
    windows: bool,
    /// Versions that ended at or below this may be gone.
    horizon: Ts,
}

#[derive(Clone)]
struct Frozen {
    buffer: Arc<Buffer>,
    /// Of the log, where its last commit is.
    position: Option<u64>,
}

impl Parts {
    /// The buffers, oldest first.
    fn buffers(&self) -> impl DoubleEndedIterator<Item = &Arc<Buffer>> {
        let frozen = self.frozen.iter().map(|f| &f.buffer);
        frozen.chain([&self.active])
    }

    /// The segment `id` names.
    fn segment(&self, id: &Id) -> Option<&Arc<Sealed>> {
        self.sealed.iter().find(|s| s.id == *id)
    }

    /// The log position the sealed segments reach.
    fn position(&self) -> Option<u64> {
        self.sealed.iter().filter_map(|s| s.position).max()
    }
}

/// A key's newest version, and the part it is in.
struct Newest<'a> {
    versions: &'a Versions,
    doc: u32,
    /// The segment, for one in a segment.
    segment: Option<Id>,
    active: bool,
    /// Whether it began at the commit's timestamp or later.
    applied: bool,
    end: Option<Ts>,
}

/// What [`VersionedIndex::seal`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SealStats {
    /// The position given to [`VersionedIndex::freeze`] for what was written.
    pub position: Option<u64>,
    /// Versions in the new segment.
    pub versions: usize,
    /// Versions left out: no snapshot at the horizon or later sees them.
    pub dropped: usize,
    /// Ends of older segments' versions in the new segment, and of rows from before
    /// an index that is being built.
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
    range: Option<KeyRange>,
    built_from: Ts,
    /// Taken last, under `writer` for a change.
    building: Mutex<Option<Building>>,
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
    /// seal, or from [`Self::position`], to complete it.
    ///
    /// It reads what the segments' files say of all their versions, not the
    /// versions one by one.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for a directory `seal` did not write, or wrote
    /// with another schema.
    pub fn open(schema: Schema, dirs: &[&dyn Directory]) -> Result<Self> {
        Self::open_with(schema, dirs, OpenOptions::default())
    }

    /// [`Self::open`], with `options`.
    ///
    /// # Errors
    /// As [`Self::open`].
    pub fn open_with(
        schema: Schema,
        dirs: &[&dyn Directory],
        options: OpenOptions,
    ) -> Result<Self> {
        let schema = Arc::new(schema);
        let opened = open_all(&schema, dirs, options.range.as_ref())?;
        let building = options.building.then(|| Building::with(opened.unplaced));
        let mut parts = Parts {
            sealed: opened.sealed,
            frozen: Vec::new(),
            active: Arc::new(Buffer::new(Arc::clone(&schema))?),
            replaying: true,
            windows: false,
            // Of the rows it was built from only those versions are there.
            horizon: opened.horizon.max(options.built_from),
        };
        parts.windows = parts.position().is_some();
        Ok(VersionedIndex {
            schema,
            parts: RwLock::new(Arc::new(parts)),
            writer: Mutex::new(()),
            sealing: Mutex::new(()),
            merging: Mutex::new(()),
            gate: Gate::default(),
            range: options.range,
            built_from: options.built_from,
            building: Mutex::new(building),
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
    /// A large commit can come in several calls at the same `ts`, each with
    /// other keys. Snapshots below `ts` answer as before meanwhile. The
    /// caller opens none at `ts` or later, and seals nothing, before the last
    /// call: such a snapshot would lack the rest, which is then refused.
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
        if ts <= self.built_from {
            return Ok(());
        }
        let building = self.is_building();
        let mut commit = self.gate.commit(ts)?;
        let parts = self.parts();
        let mut ends = Vec::new();
        let mut batch = Batch::default();
        let mut skipped = true;
        let mut unplaced = Vec::new();
        let ours = |c: &Change| self.range.as_ref().is_none_or(|r| r.contains(&c.key));
        for change in changes.into_iter().filter(ours) {
            let newest = newest(&parts, &change.key, ts)?;
            match newest {
                // Applied before, or superseded by a commit applied before.
                Some(n) if n.applied => continue,
                Some(Newest { end: Some(end), .. }) if end > ts => {
                    return Err(Error::OutOfOrder { ts, end });
                }
                Some(Newest { end: Some(_), .. }) => {}
                None if building => unplaced.push(change.key.clone()),
                None => {}
                Some(n) => ends.push((change.key.clone(), n)),
            }
            skipped = false;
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
        if let Some(building) = self.building().as_mut() {
            building.add(&unplaced, ts);
        }
        write(&parts, ts, ends, unplaced, batch).map_err(|_| Error::Poisoned)?;
        if !skipped {
            parts.active.touch();
        }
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
    /// [`Error::SnapshotTooOld`] below a seal's horizon, [`Error::Building`]
    /// before [`Self::complete`], or what reading a
    /// segment's timestamps fails with, for a snapshot older than its newest
    /// version.
    pub fn snapshot(&self, ts: Ts) -> Result<Snapshot> {
        if ts == Ts::MAX {
            return Err(Error::InvalidTimestamp(ts));
        }
        if self.is_building() {
            return Err(Error::Building);
        }
        self.gate.snapshot(ts)?;
        let parts = self.parts();
        if ts < parts.horizon {
            return Err(Error::SnapshotTooOld {
                ts,
                horizon: parts.horizon,
            });
        }
        let mut seen = Vec::new();
        for s in parts.sealed.iter().filter(|s| s.versions.len() > 0) {
            seen.push(Part {
                mask: s.visible_at(ts)?,
                source: Source::Sealed(Arc::clone(s)),
            });
        }
        seen.extend(parts.buffers().map(|b| Part {
            mask: b.versions.visible_at(ts),
            source: Source::Buffer(Arc::clone(b)),
        }));
        Ok(Snapshot::new(
            ts,
            Arc::clone(&self.schema),
            self.range.clone(),
            seen,
        ))
    }

    /// Adds buffered vectors to their graphs. Commits do not, so they stay
    /// cheap, and searches score the vectors left out exactly; call this
    /// from a background thread after commits with vectors.
    ///
    /// # Errors
    /// What a graph insertion fails with; searches stay correct.
    pub fn maintain(&self) -> Result<()> {
        for buffer in self.parts().buffers() {
            buffer.maintain()?;
        }
        Ok(())
    }

    /// How many versions wait in memory for a seal.
    pub fn buffered(&self) -> usize {
        let parts = self.parts();
        let versions = parts.buffers().map(|b| b.versions.len());
        versions.fold(0, usize::saturating_add)
    }

    /// About the heap those versions take, with their keys, vectors and
    /// graphs, and the ends they gave to sealed versions, but not what
    /// searches keep: for deciding when to seal.
    pub fn buffered_bytes(&self) -> usize {
        let parts = self.parts();
        let bytes = parts.buffers().map(|b| b.bytes());
        bytes.fold(0, usize::saturating_add)
    }

    /// The part of [`Self::buffered_bytes`] that is ends of sealed versions. A
    /// seal copies those up to three times on its way to the files, unlike the
    /// versions, which it reads where they are.
    pub fn buffered_ends_bytes(&self) -> usize {
        let parts = self.parts();
        let bytes = parts.buffers().map(|b| b.ends_bytes());
        bytes.fold(0, usize::saturating_add)
    }

    /// The highest position [`Self::freeze`] was given for what the segments
    /// hold: a restarted index is complete once the log after it is applied.
    /// `None` when no segment has one.
    pub fn position(&self) -> Option<u64> {
        self.parts().position()
    }

    /// Ends a window of the log at `position`: the commits applied since the
    /// last one are what one [`Self::seal`] writes, whenever it runs, and
    /// later ones go to another buffer. It writes nothing, and returns at
    /// once.
    ///
    /// Call it from where the log is applied, after everything up to
    /// `position` and nothing beyond. Nodes that end their windows at the
    /// same positions of one log hold the same versions in each, so a
    /// segment one of them wrote can take the window's place in the others
    /// ([`Self::attach`]).
    ///
    /// From the first call on, or once opened from segments that have
    /// positions, [`Self::seal`] writes whole windows only.
    ///
    /// Returns whether there is a window to seal: not when nothing was
    /// applied that was not here before, nor for a position the segments
    /// already reach, as when the log is replayed from before it. After
    /// [`Self::open`], the first call at just the position they reach drops
    /// what was applied until then: they hold it.
    ///
    /// # Errors
    /// [`Error::Poisoned`], or a vector field the graph refuses.
    pub fn freeze(&self, position: u64) -> Result<bool> {
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        let mut parts = (*self.parts()).clone();
        let frozen = parts.frozen.iter().rev().find_map(|f| f.position);
        match frozen.or_else(|| parts.position()) {
            Some(last) if last > position => return Ok(false),
            // The segments hold all of it. A replay that began earlier may
            // have applied versions they left out, which no snapshot sees.
            Some(last) if last == position => {
                if parts.replaying {
                    parts.active = Arc::new(Buffer::new(Arc::clone(&self.schema))?);
                    parts.replaying = false;
                    self.install(parts);
                }
                return Ok(false);
            }
            _ if !parts.active.touched() => {
                parts.windows = true;
                self.install(parts);
                return Ok(false);
            }
            _ => {}
        }
        parts.windows = true;
        self.install(freeze(parts, Some(position), &self.schema)?);
        Ok(true)
    }

    /// Writes the buffered versions, or the oldest window
    /// [`Self::freeze`] ended, to `dir`, an empty directory, as one
    /// segment, and searches that instead. Commits and snapshots go on
    /// meanwhile. Versions that ended at or below `horizon` are left out,
    /// and snapshots below it refused from now on; ones already open are not
    /// affected.
    ///
    /// Without windows, every commit whose [`Self::apply`] returned before
    /// this call is in the segments once it succeeds (after a failed call,
    /// see below).
    /// `None`, with nothing written and the horizon as it was, when there
    /// was nothing to seal, or no window that ended. When no version survives, `dir` still records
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
        // A window goes first, or a buffer an earlier seal failed on, then the
        // active one: the segments' order is the commits' order for each key.
        let window = {
            let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
            let parts = self.parts();
            match parts.frozen.first() {
                Some(window) => window.clone(),
                None if parts.windows || parts.active.is_empty() => return Ok(None),
                None => {
                    let parts = freeze((*parts).clone(), None, &self.schema)?;
                    let window = parts.frozen.first().cloned();
                    self.install(parts);
                    window.ok_or(Error::Poisoned)?
                }
            }
        };
        let versions = &window.buffer.versions;
        let docs = u32::try_from(versions.len()).map_err(|_| Error::Full)?;
        let mut moved = [Moved::new(
            versions,
            Taken {
                origin: Origin::Buffer(window.buffer.digest()),
                docs,
                dropped: versions.dead(horizon),
            },
        )];
        let mut stats = SealStats {
            position: window.position,
            versions: 0,
            dropped: 0,
            ends: 0,
        };
        let [Moved { source, .. }] = &moved;
        let without = source.dropped.clone();
        let record = || {
            let newest = (0..docs).filter_map(|doc| versions.of(doc));
            let (elsewhere, unplaced) =
                self.located(&self.parts().sealed, window.buffer.ended_elsewhere())?;
            let source = moved[0].source.clone();
            let record = Record {
                horizon,
                newest: newest.map(|(begin, _)| begin).max().unwrap_or(0),
                position: window.position,
                elsewhere,
                unplaced,
                range: self.range.clone(),
                keys: Keys::default(),
                ends: ends_of(&mut moved),
                sources: vec![source],
                known: Vec::new(),
            };
            stats.versions = usize::try_from(record.versions()?).map_err(|_| Error::Full)?;
            stats.dropped = versions.len().saturating_sub(stats.versions);
            stats.ends = record.elsewhere.len().saturating_add(record.unplaced.len());
            Ok(record)
        };
        sealed::write(
            &self.schema,
            &window.buffer,
            &without,
            dir,
            configure,
            record,
        )?;
        let opened = sealed::open(&self.schema, dir, self.range.as_ref())?.sealed;
        self.replace_window(&window.buffer, &mut moved, opened, horizon)?;
        Ok(Some(stats))
    }

    /// Searches `opened` instead of `buffer`, the oldest window.
    fn replace_window(
        &self,
        buffer: &Buffer,
        moved: &mut [Moved<'_>],
        opened: Arc<Sealed>,
        horizon: Ts,
    ) -> Result<()> {
        // Most without holding up commits, then those set meanwhile. The
        // later buffers have them too, for their seals.
        carry(moved, &opened.versions);
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        carry(moved, &opened.versions);
        let mut parts = (*self.parts()).clone();
        parts.sealed.push(opened);
        // Whoever replaces the oldest window holds `sealing`.
        parts.frozen.drain(..1);
        parts.horizon = parts.horizon.max(horizon);
        self.install(parts);
        buffer.retire();
        Ok(())
    }

    /// Searches `opened` instead of the `count` segments from `first` on,
    /// and holds what `hold` gives from then on.
    fn replace_segments<G>(
        &self,
        first: usize,
        moved: &mut [Moved<'_>],
        opened: Arc<Sealed>,
        horizon: Ts,
        hold: impl FnOnce() -> G,
    ) -> Result<G> {
        // The ends set while the segment was being written. A buffer has
        // them too, or a segment sealed since: its files need not.
        carry(moved, &opened.versions);
        let held = hold();
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        carry(moved, &opened.versions);
        let mut parts = (*self.parts()).clone();
        // Seals only added segments after these, and whoever replaces some
        // holds `merging`.
        let last = first.saturating_add(moved.len());
        parts.sealed.splice(first..last, [opened]);
        parts.horizon = parts.horizon.max(horizon);
        self.install(parts);
        Ok(held)
    }
}

impl VersionedIndex {
    /// Where in `older` the versions are that `ended` says ended. The rest
    /// have none to end: it was merged away since, or is among the rows an
    /// index being built waits for, which is why those are returned too then.
    #[allow(clippy::type_complexity)] // the two lists of a `Record`
    fn located(
        &self,
        older: &[Arc<Sealed>],
        ended: Vec<Ended>,
    ) -> Result<(Vec<Elsewhere>, Vec<(Vec<u8>, Ts)>)> {
        let building = self.is_building();
        let mut out = Vec::with_capacity(ended.len());
        let mut unplaced = Vec::new();
        for Ended { key, end, at } in ended {
            let at = match at {
                Some(at) if older.iter().any(|s| s.id == at.0) => Some(at),
                _ => find_ended(older, &key, end)?,
            };
            match at {
                Some(at) => out.push(Elsewhere { key, end, at }),
                None if building => unplaced.push((key, end)),
                None => {}
            }
        }
        Ok((out, unplaced))
    }
}

/// `parts` with an empty active buffer, the one it had frozen.
fn freeze(mut parts: Parts, position: Option<u64>, schema: &Arc<Schema>) -> Result<Parts> {
    let active = Arc::new(Buffer::new(Arc::clone(schema))?);
    parts.replaying = false;
    parts.frozen.push(Frozen {
        buffer: std::mem::replace(&mut parts.active, active),
        position,
    });
    Ok(parts)
}

/// A part whose documents another takes over, and the ends of them it was
/// told of.
struct Moved<'a> {
    versions: &'a Versions,
    source: Taken,
    /// How many of the ends set on `versions` were carried.
    carried: usize,
}

impl<'a> Moved<'a> {
    fn new(versions: &'a Versions, source: Taken) -> Self {
        Moved {
            versions,
            source,
            carried: 0,
        }
    }
}

/// The ends set so far on the documents taken over, by their places in the
/// new part, ascending.
fn ends_of(moved: &mut [Moved<'_>]) -> Vec<(u32, Ts)> {
    let mut before = 0u32;
    let mut ends = Vec::new();
    for m in moved {
        // Counted before they are read: one set in between is carried twice,
        // not missed.
        m.carried = m.versions.ends_set();
        for (doc, end) in m.versions.ended() {
            let place = m.source.place(doc);
            ends.extend(place.map(|p| (before.saturating_add(p), end)));
        }
        before = before.saturating_add(m.source.kept());
    }
    ends
}

/// Sets on `to`, which took the documents of `moved` over, the ends set on
/// them since the last time.
fn carry(moved: &mut [Moved<'_>], to: &Versions) {
    let mut before = 0u32;
    for m in moved {
        let since = m.versions.ends_since(m.carried);
        m.carried = m.carried.saturating_add(since.len());
        for (end, doc) in since {
            if let Some(place) = m.source.place(doc) {
                to.end(before.saturating_add(place), end);
            }
        }
        before = before.saturating_add(m.source.kept());
    }
}

/// The version of `key` that ended at `end`.
fn find_ended(older: &[Arc<Sealed>], key: &[u8], end: Ts) -> Result<Option<(Id, u32)>> {
    for sealed in older.iter().rev() {
        for doc in sealed.find(key)? {
            if sealed.versions.end_of(doc) == Some(end) {
                return Ok(Some((sealed.id, doc)));
            }
        }
    }
    Ok(None)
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
fn newest<'a>(parts: &'a Parts, key: &[u8], ts: Ts) -> Result<Option<Newest<'a>>> {
    for buffer in parts.buffers().rev() {
        let found = buffer.find(key, |_| true);
        if let Some((doc, (begin, end))) = found.and_then(|d| Some((d, buffer.versions.of(d)?))) {
            return Ok(Some(Newest {
                versions: &buffer.versions,
                doc,
                segment: None,
                active: Arc::ptr_eq(buffer, &parts.active),
                applied: begin >= ts,
                end,
            }));
        }
    }
    for sealed in parts.sealed.iter().rev() {
        if let Some(&doc) = sealed.find(key)?.last() {
            return Ok(Some(Newest {
                versions: &sealed.versions,
                doc,
                segment: Some(sealed.id),
                active: false,
                applied: sealed.versions.may_begin_from(ts) && sealed.begin(doc)? >= ts,
                end: sealed.versions.end_of(doc),
            }));
        }
    }
    Ok(None)
}

/// Applies one commit: what it ends, those of keys not known here yet
/// included, and its documents.
fn write(
    parts: &Parts,
    ts: Ts,
    ends: Vec<(Vec<u8>, Newest<'_>)>,
    unplaced: Vec<Vec<u8>>,
    batch: Batch,
) -> Result<()> {
    for key in unplaced {
        let (end, at) = (ts, None);
        parts.active.push_ended_elsewhere(Ended { key, end, at })?;
    }
    for (key, newest) in ends {
        newest.versions.end(newest.doc, ts);
        if !newest.active {
            parts.active.push_ended_elsewhere(Ended {
                key,
                end: ts,
                at: newest.segment.map(|id| (id, newest.doc)),
            })?;
        }
    }
    parts.active.push(ts, batch)
}
