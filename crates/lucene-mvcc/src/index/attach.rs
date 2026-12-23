//! Taking over a segment another node wrote, in place of the versions it was
//! written from.

use std::sync::{Arc, PoisonError};

use lucene_store::directory::Directory;

use super::{Moved, Parts, VersionedIndex};
use crate::sealed::keys::KeyRange;
use crate::sealed::record::{Id, Origin, Record, Source};
use crate::sealed::{self, Sealed};
use crate::{Error, Result};

impl VersionedIndex {
    /// Searches the segment in `dir`, which another node's [`Self::seal`] or
    /// [`Self::merge`] wrote, instead of what this index holds of the same
    /// versions: the oldest window [`Self::freeze`] ended, or the segments
    /// merged. Commits and snapshots go on meanwhile; snapshots below the
    /// segment's horizon are refused from now on.
    ///
    /// Both nodes apply one log and end their windows at the same positions
    /// of it, and this one attaches the other's segments in the order they
    /// came about. That the versions are of the same keys and commits is
    /// checked; what is in them is not. A node that
    /// joins late opens the segments instead ([`Self::open`]), then applies
    /// the log from [`Self::position`].
    ///
    /// Returns whether the segment was new: attaching one the index has
    /// changes nothing.
    ///
    /// # Errors
    /// [`Error::NotAttachable`] when this index does not hold what the
    /// segment was made of, one merged away since included, or has keys a
    /// merge in an index of fewer left out, [`Error::Corrupt`] for a directory `seal` did not
    /// write. The index is as it was then.
    pub fn attach(&self, dir: &dyn Directory) -> Result<bool> {
        let (id, record) = sealed::read(&self.schema, dir)?;
        match record.sources.first().map(|s| s.origin) {
            Some(Origin::Buffer(_)) => self.attach_sealed(dir, id, &record),
            Some(Origin::Segment(_)) => self.attach_merged(dir, id, &record),
            None => Err(sealed::corrupt("a segment made of nothing")),
        }
    }

    /// Reads a segment from `dir` from now on, which holds what the directory
    /// has that it is read from: for a caller that wrote a segment to memory and has
    /// it elsewhere since. Commits, snapshots and seals go on meanwhile; snapshots
    /// from before read the old directory as long as they live. No end that a
    /// commit gives a version meanwhile is lost: both have the same.
    ///
    /// It waits for a merge under way: not to be called with a lock that the
    /// `hold` of [`Self::merge_holding`] takes.
    ///
    /// Returns whether the index has the segment; a merge may have replaced it.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for a directory `seal` did not write. The index is
    /// as it was then.
    pub fn reopen(&self, dir: &dyn Directory) -> Result<bool> {
        let _merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        let (id, _) = sealed::read(&self.schema, dir)?;
        if self.parts().segment(&id).is_none() {
            return Ok(false);
        }
        let opened = sealed::open(&self.schema, dir, self.range.as_ref())?.sealed;
        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        let parts = self.parts();
        let sealed = parts.sealed.iter().map(|old| {
            if old.id == id {
                Arc::new(opened.with_versions_of(old))
            } else {
                Arc::clone(old)
            }
        });
        self.install(Parts {
            sealed: sealed.collect(),
            ..(*parts).clone()
        });
        Ok(true)
    }

    fn attach_sealed(&self, dir: &dyn Directory, id: Id, record: &Record) -> Result<bool> {
        let _sealing = self.sealing.lock().unwrap_or_else(PoisonError::into_inner);
        let parts = self.parts();
        if parts.segment(&id).is_some() {
            return Ok(false);
        }
        let window = parts
            .frozen
            .first()
            .filter(|w| w.position == record.position)
            .ok_or(Error::NotAttachable(
                "its window is not the oldest one here",
            ))?;
        let [source] = record.sources.as_slice() else {
            return Err(sealed::corrupt("sealed from several buffers"));
        };
        let docs = window.buffer.versions.len();
        if source.origin != Origin::Buffer(window.buffer.digest())
            || u32::try_from(docs) != Ok(source.docs)
        {
            return Err(Error::NotAttachable("its window held other versions"));
        }
        let mut moved = [Moved::new(&window.buffer.versions, source.clone())];
        let opened = sealed::open(&self.schema, dir, self.range.as_ref())?.sealed;
        self.replace_window(&window.buffer, &mut moved, opened, record.horizon)?;
        Ok(true)
    }

    fn attach_merged(&self, dir: &dyn Directory, id: Id, record: &Record) -> Result<bool> {
        let _merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        let parts = self.parts();
        if parts.segment(&id).is_some() {
            return Ok(false);
        }
        let holds = |sealed: &Sealed, source: &Source| {
            source.origin == Origin::Segment(sealed.id)
                && u32::try_from(sealed.versions.len()) == Ok(source.docs)
        };
        let first = parts
            .sealed
            .windows(record.sources.len())
            .position(|run| run.iter().zip(&record.sources).all(|(s, of)| holds(s, of)))
            .ok_or(Error::NotAttachable("what it merged is not here"))?;
        let narrower = |r: &KeyRange| !r.covers(self.range.as_ref());
        if record.range.as_ref().is_some_and(narrower) {
            return Err(Error::NotAttachable("merged for fewer keys"));
        }
        let merged = parts.sealed.iter().skip(first).zip(&record.sources);
        let mut moved: Vec<Moved<'_>> = merged
            .map(|(sealed, source)| Moved::new(&sealed.versions, source.clone()))
            .collect();
        let opened = sealed::open(&self.schema, dir, self.range.as_ref())?.sealed;
        self.replace_segments(first, &mut moved, opened, record.horizon, || ())?;
        Ok(true)
    }
}
