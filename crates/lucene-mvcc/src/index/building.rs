//! An index over rows that were there before it: it takes commits while its
//! first segments are still being written from them.

use std::sync::{Arc, PoisonError};

use lucene_store::directory::Directory;

use super::{open_all, version_open_at, Parts, VersionedIndex};
use crate::sealed::Sealed;
use crate::{Error, Result, Ts};

/// Changes placed at a time, and those left for when commits wait.
const AT_ONCE: usize = 4096;
const FEW: usize = 256;

/// What an index keeps until the rows it is built from are attached.
#[derive(Debug, Default)]
pub(super) struct Building {
    /// Changes to keys that had no version here, a key's first one first: it
    /// ends the version among those rows.
    unplaced: Vec<(Vec<u8>, Ts)>,
    /// The bytes of their keys.
    key_bytes: usize,
}

impl Building {
    /// With the changes the segments it was opened from kept.
    pub(super) fn with(mut unplaced: Vec<(Vec<u8>, Ts)>) -> Self {
        // Those still to come are later, or are here already.
        unplaced.sort_by_key(|(_, end)| *end);
        let key_bytes = unplaced.iter().map(|(key, _)| key.capacity());
        let key_bytes = key_bytes.fold(0, usize::saturating_add);
        Building {
            unplaced,
            key_bytes,
        }
    }

    /// The commit at `ts` changed `keys`, which have no version here.
    pub(super) fn add(&mut self, keys: &[Vec<u8>], ts: Ts) {
        self.unplaced.extend(keys.iter().map(|key| {
            let key = key.clone();
            self.key_bytes = self.key_bytes.saturating_add(key.capacity());
            (key, ts)
        }));
    }

    fn bytes(&self) -> usize {
        let slots = self.unplaced.capacity();
        slots
            .saturating_mul(size_of::<(Vec<u8>, Ts)>())
            .saturating_add(self.key_bytes)
    }
}

impl VersionedIndex {
    pub(super) fn building(&self) -> std::sync::MutexGuard<'_, Option<Building>> {
        // Every change to it is one push or one replacement.
        self.building.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether it waits for [`Self::complete`].
    pub fn is_building(&self) -> bool {
        self.building().is_some()
    }

    /// The heap that the changes kept for [`Self::complete`] take, beside
    /// [`Self::buffered_bytes`]: they stay when a seal writes them, so a
    /// caller gives up a build that takes too much. 0 once it is complete.
    pub fn building_bytes(&self) -> usize {
        self.building().as_ref().map_or(0, Building::bytes)
    }

    /// Attaches what an index opened with [`super::OpenOptions::building`]
    /// waits for: segments of the rows a reader at
    /// [`super::OpenOptions::built_from`] saw, each with the timestamp it began at. From now on snapshots are given,
    /// from that timestamp on.
    ///
    /// Another `VersionedIndex` writes the segments: apply each row to it
    /// at the timestamp it began at, in any order, and seal it as often as
    /// memory needs. Several can do so at a time, each for some of the rows. In what
    /// [`Self::open`] is given, these directories come before the others.
    ///
    /// Commits go on meanwhile, and what they changed among those rows is
    /// placed now. Each node of one log does this with the same directories,
    /// at any time.
    ///
    /// Until then the index keeps in memory each key changed since that had no
    /// version here, new ones included, also once they are sealed
    /// ([`Self::building_bytes`]).
    ///
    /// Returns whether they were new: attaching those the index has changes
    /// nothing.
    ///
    /// # Errors
    /// [`Error::NotAttachable`] for an index not being built, a complete
    /// one that merged them away included, or segments with a later version, and [`Error::Corrupt`] for a directory `seal`
    /// did not write. The index is as it was then.
    pub fn complete(&self, dirs: &[&dyn Directory]) -> Result<bool> {
        let _sealing = self.sealing.lock().unwrap_or_else(PoisonError::into_inner);
        let _merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        let older = open_all(&self.schema, dirs, self.range.as_ref())?;
        if !self.is_building() {
            let parts = self.parts();
            return if older.sealed.iter().all(|s| parts.segment(&s.id).is_some()) {
                Ok(false)
            } else {
                Err(Error::NotAttachable("the index is not being built"))
            };
        }
        if older
            .sealed
            .iter()
            .any(|s| s.versions.newest() > self.built_from)
        {
            return Err(Error::NotAttachable("later than the rows were read"));
        }
        // Until few are left without holding up commits, then those.
        let mut placed = 0usize;
        while self.place(&older.sealed, &mut placed)? > FEW {}
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        while self.place(&older.sealed, &mut placed)? > 0 {}
        let parts = self.parts();
        self.install(Parts {
            sealed: older.sealed.iter().chain(&parts.sealed).cloned().collect(),
            horizon: parts.horizon.max(older.horizon).max(self.built_from),
            ..(*parts).clone()
        });
        *self.building() = None;
        Ok(true)
    }

    /// Ends the versions in `older` that the next changes after the first
    /// `placed` ended. How many it looked at.
    fn place(&self, older: &[Arc<Sealed>], placed: &mut usize) -> Result<usize> {
        let changes = {
            let building = self.building();
            let left = building.as_ref().and_then(|b| b.unplaced.get(*placed..));
            let left = left.unwrap_or_default().iter();
            left.take(AT_ONCE).cloned().collect::<Vec<_>>()
        };
        *placed = placed.saturating_add(changes.len());
        for (key, end) in &changes {
            if let Some((sealed, doc)) = version_open_at(older.iter(), key, *end)? {
                sealed.versions.end(doc, *end);
            }
        }
        Ok(changes.len())
    }
}
