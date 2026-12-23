//! Merging sealed segments: fewer to search, and without the versions no
//! snapshot can see any more.

use std::sync::{Arc, PoisonError};

use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_infos;
use lucene_store::directory::Directory;

use super::{check_horizon, ends_of, Moved, VersionedIndex};
use crate::buffer::Ended;
use crate::sealed::keys::Keys;
use crate::sealed::record::{Origin, Record, Source};
use crate::sealed::{self, Sealed};
use crate::{Error, Result, Ts};

/// What a sealed directory holds, for choosing what to merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentStats {
    /// Versions, dead ones included.
    pub versions: usize,
    /// Those a merge under the horizon asked for leaves out.
    pub dead: usize,
}

/// What [`VersionedIndex::merge`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeStats {
    /// Versions in the new segment.
    pub versions: usize,
    /// Versions left out: no snapshot at the horizon or later sees them.
    pub dropped: usize,
    /// Ends of versions in segments older than the merged ones, and of rows from
    /// before an index that is being built.
    pub ends: usize,
    /// The horizon it was merged under: the one asked for, or a higher one that
    /// this index had.
    pub horizon: Ts,
}

impl VersionedIndex {
    /// What each sealed directory holds, oldest first: the order
    /// [`Self::open`] takes them in. `horizon` is the one a merge would be
    /// given. It goes through every end of the segments, which holds commits
    /// to them up meanwhile: for a look now and then, not one a commit.
    pub fn segments(&self, horizon: Ts) -> Vec<SegmentStats> {
        let parts = self.parts();
        let horizon = horizon.max(parts.horizon);
        let of = |s: &Arc<Sealed>| SegmentStats {
            versions: s.versions.len(),
            dead: s.versions.dead_at(horizon),
        };
        parts.sealed.iter().map(of).collect()
    }

    /// Merges the segments in `sources`, directories of this index next to
    /// each other in its order and oldest first, into one in `dir`, an empty
    /// directory, and searches that instead. Commits, snapshots and seals go
    /// on meanwhile. Versions that ended at or below `horizon` are left out,
    /// and snapshots below it refused from now on; ones already open are not
    /// affected.
    ///
    /// Once this succeeds `dir` takes the place of `sources` in what
    /// [`Self::open`] is given, and the position the log is applied from
    /// stays the one of the last seal. The caller deletes the sources, when
    /// no snapshot opened before reads them any more.
    ///
    /// The sources' files are copied to `dir` first and merged there: until
    /// this returns it holds both.
    ///
    /// # Errors
    /// [`Error::NotMergeable`] for other directories,
    /// [`Error::InvalidTimestamp`] for a horizon of `u64::MAX`, or what reading them or
    /// writing `dir` fails with. The index is as it was then, and `dir` is of
    /// no use.
    pub fn merge(
        &self,
        sources: &[&dyn Directory],
        dir: &dyn Directory,
        horizon: Ts,
    ) -> Result<MergeStats> {
        self.merge_with(sources, dir, horizon, |_| Ok(()))
    }

    /// [`Self::merge`], with `configure` setting up the segment's writer as
    /// in [`Self::seal_with`].
    ///
    /// # Errors
    /// As [`Self::merge`], and `configure`'s own.
    pub fn merge_with(
        &self,
        sources: &[&dyn Directory],
        dir: &dyn Directory,
        horizon: Ts,
        configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
    ) -> Result<MergeStats> {
        let merged = self.merge_holding(sources, dir, horizon, configure, || ());
        merged.map(|(stats, ())| stats)
    }

    /// [`Self::merge_with`], for a caller that keeps a list of the segments
    /// beside the index. `hold` is called when all is written, right before the
    /// merged segment takes the place of the others, and what it returns is
    /// held until the caller drops it: the guard of the list's lock, so that
    /// nobody finds the index and the list to differ. A seal whose record looks
    /// for the segments after that finds the new one.
    ///
    /// `hold` may wait for calls of this index under way, but not for another
    /// merge, nor an attachment of one or [`Self::complete`]: they wait for
    /// this.
    ///
    /// # Errors
    /// As [`Self::merge_with`].
    pub fn merge_holding<G>(
        &self,
        sources: &[&dyn Directory],
        dir: &dyn Directory,
        horizon: Ts,
        configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
        hold: impl FnOnce() -> G,
    ) -> Result<(MergeStats, G)> {
        check_horizon(horizon)?;
        let _merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        let parts = self.parts();
        let first = position(&parts.sealed, sources)?;
        let last = first.saturating_add(sources.len());
        let horizon = horizon.max(parts.horizon);
        let older = parts.sealed.get(..first).unwrap_or_default();
        let merged = parts.sealed.get(first..last).unwrap_or_default();

        let mut moved = Vec::with_capacity(merged.len());
        for sealed in merged {
            let source = Source {
                origin: Origin::Segment(sealed.id),
                docs: u32::try_from(sealed.versions.len()).map_err(|_| Error::Full)?,
                dropped: sealed.versions.dead(horizon),
            };
            moved.push(Moved::new(&sealed.versions, source));
        }
        // The ends the sources hold of versions in still older segments.
        let mut elsewhere = Vec::new();
        for dir in sources {
            let record = sealed::read(&self.schema, *dir)?.1;
            for (key, end) in record.unplaced {
                let at = None;
                elsewhere.push(Ended { key, end, at });
            }
            for e in record.elsewhere {
                if !merged.iter().any(|s| s.id == e.at.0) {
                    elsewhere.push(Ended {
                        key: e.key,
                        end: e.end,
                        at: Some(e.at),
                    });
                }
            }
        }

        // Those with something to keep.
        let (read, with): (Vec<&dyn Directory>, Vec<Source>) = sources
            .iter()
            .zip(&moved)
            .filter(|(_, m)| m.source.kept() > 0)
            .map(|(dir, m)| (*dir, m.source.clone()))
            .unzip();
        let keep = |source: usize, doc: u32| {
            let source = with.get(source);
            source.is_some_and(|s| s.place(doc).is_some())
        };
        let mut stats = MergeStats {
            versions: 0,
            dropped: 0,
            ends: 0,
            horizon,
        };
        let record = || {
            // The segments first: whatever ends they hold are among those
            // read after.
            let now = self.parts();
            let newer = now.sealed.get(last..).unwrap_or_default();
            let (elsewhere, unplaced) = self.located(older, elsewhere)?;
            let record = Record {
                horizon,
                newest: merged
                    .iter()
                    .map(|s| s.versions.newest())
                    .max()
                    .unwrap_or(0),
                position: merged.iter().filter_map(|s| s.position).max(),
                known: newer.iter().map(|s| s.id).collect(),
                ends: ends_of(&mut moved),
                elsewhere,
                unplaced,
                range: self.range.clone(),
                keys: keys(merged, &moved)?,
                sources: moved.iter().map(|m| m.source.clone()).collect(),
            };
            stats.versions = usize::try_from(record.versions()?).map_err(|_| Error::Full)?;
            let dropped = record.sources.iter().map(|s| s.dropped.len());
            stats.dropped = dropped.fold(0, usize::saturating_add);
            stats.ends = record.elsewhere.len() + record.unplaced.len();
            Ok(record)
        };
        sealed::merge(&self.schema, &read, &keep, dir, configure, record)?;
        let opened = sealed::open(&self.schema, dir, self.range.as_ref())?.sealed;
        check_order(&opened, merged, &moved)?;
        let held = self.replace_segments(first, &mut moved, opened, horizon, hold)?;
        Ok((stats, held))
    }
}

/// The keys of the documents taken over.
fn keys(merged: &[Arc<Sealed>], moved: &[Moved<'_>]) -> Result<Keys> {
    let kept = moved.iter().map(|m| m.source.kept());
    let kept = kept.fold(0u32, u32::saturating_add);
    let mut keys = Keys::new(usize::try_from(kept).unwrap_or(usize::MAX));
    let from = merged.iter().zip(moved);
    for (sealed, moved) in from.filter(|(_, m)| m.source.kept() > 0) {
        for (doc, key) in (0..moved.source.docs).zip(sealed.keys()?) {
            if moved.source.place(doc).is_some() {
                keys.add(&key?);
            }
        }
    }
    Ok(keys)
}

/// Where in `sealed` the segments of `sources` start.
fn position(sealed: &[Arc<Sealed>], sources: &[&dyn Directory]) -> Result<usize> {
    let mut ids = Vec::with_capacity(sources.len());
    for dir in sources {
        let infos = segment_infos::read_latest(*dir).map_err(sealed::corrupt)?;
        ids.push(infos.id);
    }
    let first = ids.first().ok_or(Error::NotMergeable("no directory"))?;
    let at = sealed
        .iter()
        .position(|s| s.id == *first)
        .ok_or(Error::NotMergeable("not a directory of this index"))?;
    let found = sealed.iter().skip(at).map(|s| &s.id).take(ids.len());
    if !found.eq(&ids) {
        return Err(Error::NotMergeable("directories not next to each other"));
    }
    Ok(at)
}

/// The merged segment holds the chosen documents in their order: what the
/// ends in and after it are placed by.
fn check_order(opened: &Sealed, merged: &[Arc<Sealed>], moved: &[Moved<'_>]) -> Result<()> {
    let mut new = 0u32;
    if moved.iter().all(|m| m.source.kept() == 0) {
        return Ok(());
    }
    let mut merged_begins = opened.begins()?;
    let kept = merged
        .iter()
        .zip(moved)
        .filter(|(_, m)| m.source.kept() > 0);
    for (sealed, moved) in kept {
        let mut begins = sealed.begins()?;
        let docs = (0..moved.source.docs).filter(|doc| moved.source.place(*doc).is_some());
        for old in docs {
            if merged_begins.of(new)? != begins.of(old)? {
                return Err(sealed::corrupt("merged out of order"));
            }
            new = new.saturating_add(1);
        }
    }
    Ok(())
}
