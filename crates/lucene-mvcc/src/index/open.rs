//! Opening segments together, each version with the end another holds.

use std::sync::Arc;

use lucene_store::directory::Directory;

use crate::document::Schema;
use crate::sealed::keys::KeyRange;
use crate::sealed::record::{Id, Origin, Record};
use crate::sealed::{self, Sealed};
use crate::{Result, Ts};

/// How [`super::VersionedIndex::open_with`] opens an index.
#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    /// The keys that are this index's: versions of others are not seen in
    /// the segments, and commits to them change nothing. For one of the
    /// indexes that took over the segments of a larger one, and its log. A
    /// merge leaves the others out for good.
    pub range: Option<KeyRange>,
    /// For an index built from rows that were there before it, the timestamp
    /// they were read at: commits by then change nothing, as the rows have
    /// them, and snapshots before it are refused. Always given for such an
    /// index, once complete too. `0` for one that began empty.
    pub built_from: Ts,
    /// Whether the segments of those rows are still to come. The index takes
    /// commits, and gives no snapshot until
    /// [`super::VersionedIndex::complete`] attaches them.
    pub building: bool,
}

/// Segments opened together.
#[derive(Default)]
pub(super) struct OpenedAll {
    pub(super) sealed: Vec<Arc<Sealed>>,
    pub(super) horizon: Ts,
    /// Ends of versions in none of them: see [`Record::unplaced`], and those
    /// a node wrote that had the rows an index is built from.
    pub(super) unplaced: Vec<(Vec<u8>, Ts)>,
}

/// Opens the segments in `dirs`, oldest first, each version with the end any
/// of them holds.
pub(super) fn open_all(
    schema: &Schema,
    dirs: &[&dyn Directory],
    range: Option<&KeyRange>,
) -> Result<OpenedAll> {
    let mut all = OpenedAll::default();
    let mut records: Vec<Record> = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let sealed::Opened { sealed, mut record } = sealed::open(schema, *dir, range)?;
        let known = std::mem::take(&mut record.elsewhere);
        let mut ends: Vec<_> = known
            .into_iter()
            .map(|e| (e.key, e.end, Some(e.at)))
            .collect();
        let unplaced = std::mem::take(&mut record.unplaced).into_iter();
        ends.extend(unplaced.map(|(key, end)| (key, end, None)));
        // A version ends with the first change to its key.
        ends.sort_by_key(|(_, end, _)| *end);
        for (key, end, at) in ends {
            if !end_elsewhere(&all.sealed, &records, &sealed.id, &key, end, at)? {
                all.unplaced.push((key, end));
            }
        }
        record.ends = Vec::new();
        all.horizon = all.horizon.max(record.horizon);
        all.sealed.push(sealed);
        records.push(record);
    }
    Ok(all)
}

/// Sets an end the segment `by` holds on the version of `key` it is of, in
/// one of the `older` segments, whose records are `records`. `at` is where
/// it was then, if it was in a segment. Whether there was one.
fn end_elsewhere(
    older: &[Arc<Sealed>],
    records: &[Record],
    by: &Id,
    key: &[u8],
    end: Ts,
    at: Option<(Id, u32)>,
) -> Result<bool> {
    if let Some((sealed, doc)) =
        at.and_then(|(id, doc)| Some((older.iter().find(|s| s.id == id)?, doc)))
    {
        sealed.versions.end(doc, end);
        return Ok(true);
    }
    // It was merged since; or `by` was written after a merge, and these are
    // that one's sources. A merge that saw `by` wrote its ends down. In the
    // others the version is the one of the key that was open then.
    let from = at.map(|(id, _)| Origin::Segment(id));
    let mut unsure = Vec::new();
    for (sealed, record) in older.iter().zip(records).rev() {
        if record.known.contains(by) {
            if record.sources.iter().any(|s| Some(s.origin) == from) {
                break;
            }
            continue;
        }
        unsure.push(sealed);
    }
    let found = version_open_at(unsure.into_iter().rev(), key, end)?;
    if let Some((sealed, doc)) = found {
        sealed.versions.end(doc, end);
    }
    Ok(found.is_some())
}

/// The version of `key` that a commit at `end` ends, in the newest of
/// `segments`, oldest first, with one.
pub(super) fn version_open_at<'a>(
    segments: impl DoubleEndedIterator<Item = &'a Arc<Sealed>>,
    key: &[u8],
    end: Ts,
) -> Result<Option<(&'a Arc<Sealed>, u32)>> {
    for sealed in segments.rev() {
        for doc in sealed.find(key)?.into_iter().rev() {
            if sealed.versions.end_of(doc).is_none() && sealed.begins()?.of(doc)? < end {
                return Ok(Some((sealed, doc)));
            }
        }
    }
    Ok(None)
}
