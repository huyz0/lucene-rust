//! Merging sealed segments: fewer to search, and without the versions no
//! snapshot can see any more.

use std::sync::{Arc, PoisonError};

use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_infos;
use lucene_store::directory::Directory;

use super::{check_horizon, VersionedIndex};
use crate::sealed::ends::Ends;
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
    /// Ends of versions in segments older than the merged ones.
    pub ends: usize,
}

/// A segment being merged.
struct Source {
    sealed: Arc<Sealed>,
    /// Its documents the merge keeps, ascending.
    kept: Vec<u32>,
    /// How many ends were set when they were chosen.
    ends_set: usize,
}

impl Source {
    /// Chooses the versions of `sealed` that have not ended at `horizon`,
    /// and adds the ends of the others to `ends`, `before` documents coming
    /// before them.
    fn choose(sealed: &Arc<Sealed>, horizon: Ts, before: u32, ends: &mut Ends) -> Result<Self> {
        let mut source = Source {
            sealed: Arc::clone(sealed),
            kept: Vec::new(),
            // Before any end is read: one set in between is seen twice, not
            // missed.
            ends_set: sealed.versions.ends_set(),
        };
        let mut new = before;
        for doc in 0u32.. {
            let Some((begin, end)) = sealed.versions.of(doc) else {
                break;
            };
            // The end of an older segment's version is not one itself.
            if begin == Ts::MAX || end.is_some_and(|e| e <= horizon) {
                continue;
            }
            ends.of_docs.extend(end.map(|e| (new, e)));
            source.kept.push(doc);
            new = new.checked_add(1).ok_or(Error::Full)?;
        }
        Ok(source)
    }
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
            versions: s.versions.begun(),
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
        check_horizon(horizon)?;
        let _merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        let parts = self.parts();
        let first = position(&parts.sealed, sources)?;
        let last = first.saturating_add(sources.len());
        let horizon = horizon.max(parts.horizon);
        let older = parts.sealed.get(..first).unwrap_or_default();
        let merged = parts.sealed.get(first..last).unwrap_or_default();

        let mut ends = Ends::default();
        let mut chosen: Vec<Source> = Vec::with_capacity(merged.len());
        let mut versions = 0u32;
        for sealed in merged {
            let source = Source::choose(sealed, horizon, versions, &mut ends)?;
            let kept = u32::try_from(source.kept.len()).map_err(|_| Error::Full)?;
            versions = versions.checked_add(kept).ok_or(Error::Full)?;
            chosen.push(source);
        }
        if !older.is_empty() {
            for (sealed, dir) in merged.iter().zip(sources) {
                for (key, end) in sealed.ended_elsewhere(*dir)? {
                    if ends_one_of(older, &key, end)? {
                        ends.elsewhere.push((key, end));
                    }
                }
            }
        }

        // Those with something to keep.
        let (read, with): (Vec<&dyn Directory>, Vec<&Source>) = sources
            .iter()
            .zip(&chosen)
            .filter(|(_, s)| !s.kept.is_empty())
            .map(|(dir, s)| (*dir, s))
            .unzip();
        let keep = |source: usize, doc: u32| {
            with.get(source)
                .is_some_and(|s| s.kept.binary_search(&doc).is_ok())
        };
        sealed::merge(&self.schema, &read, &keep, &ends, dir, horizon, configure)?;
        let opened = sealed::open(&self.schema, dir)?.sealed;
        check_order(&opened, &chosen)?;
        let stats = MergeStats {
            versions: opened.versions.len(),
            dropped: merged
                .iter()
                .map(|s| s.versions.begun())
                .fold(0, usize::saturating_add)
                .saturating_sub(opened.versions.len()),
            ends: ends.elsewhere.len(),
        };

        let _writer = self.writer.lock().map_err(|_| Error::Poisoned)?;
        let mut parts = (*self.parts()).clone();
        // The ends set while the segment was being written. A buffer has
        // them too, or a segment sealed since: `dir` need not.
        let mut before = 0usize;
        for source in &chosen {
            for (end, old) in source.sealed.versions.ends_since(source.ends_set) {
                if let Ok(at) = source.kept.binary_search(&old) {
                    let new = u32::try_from(before.saturating_add(at)).unwrap_or(u32::MAX);
                    opened.versions.end(new, end);
                }
            }
            before = before.saturating_add(source.kept.len());
        }
        // Seals only added segments after these.
        parts.sealed.splice(first..last, [opened]);
        parts.horizon = parts.horizon.max(horizon);
        self.install(parts);
        Ok(stats)
    }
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

/// Whether a version of `key` in `older` ended at `end`. When none did, it
/// was merged away, or is among the segments being merged.
fn ends_one_of(older: &[Arc<Sealed>], key: &[u8], end: Ts) -> Result<bool> {
    for sealed in older.iter().rev() {
        for doc in sealed.find(key)? {
            if sealed.versions.of(doc).is_some_and(|v| v.1 == Some(end)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The merged segment holds the chosen documents in their order: what the
/// ends in and after it are placed by.
fn check_order(opened: &Sealed, chosen: &[Source]) -> Result<()> {
    let begin = |s: &Sealed, doc| s.versions.of(doc).map(|v| v.0);
    let mut new = 0u32;
    for source in chosen {
        for &old in &source.kept {
            if begin(opened, new) != begin(&source.sealed, old) {
                return Err(sealed::corrupt("merged out of order"));
            }
            new = new.saturating_add(1);
        }
    }
    if begin(opened, new).is_some() {
        return Err(sealed::corrupt("merged more than was chosen"));
    }
    Ok(())
}
