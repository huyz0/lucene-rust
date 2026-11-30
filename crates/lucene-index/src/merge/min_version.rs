//! The merged segment's `minVersion`, moved out of `merge` unchanged.

use super::*;

/// Merges `sources` (already-opened, in source order) into one brand-new
/// segment named `merged_segment_name` inside `dir`, exactly as
/// [`crate::segment_writer::flush_stored_only_segment`] writes a freshly
/// flushed one -- deleted docs (per each source's `live_docs`) are dropped,
/// surviving docs are renumbered contiguously by concatenating sources in
/// order, and field numbers are reconciled by name (see
/// [`reconcile_field_numbers`]).
///
/// A source with `live_docs` fully cleared (every doc deleted) naturally
/// contributes zero docs to the merge -- this port merges it anyway rather
/// than requiring the caller to have already dropped it (real Lucene's
/// `IndexWriter` drops a 100%-deleted segment before a merge is even
/// scheduled, purely as a merge-policy optimization; skipping that
/// optimization here costs nothing but a no-op source pass).
///
/// This is [`merge_segments`] with no index sort and default
/// [`MergeOptions`]; the merged `.si` therefore records no index sort, which
/// is honest for what concatenation produces. To *preserve* an index sort,
/// use [`merge_sorted_stored_only_segments`] (or [`merge_segments`] directly).
/// `SegmentMerger`'s constructor: the merged segment's `minVersion` is the
/// **smallest** `minVersion` among its readers, or `null` if any reader has
/// none.
///
/// ```text
/// Version minVersion = Version.LATEST;
/// for (CodecReader reader : readers) {
///   Version leafMinVersion = reader.getMetaData().minVersion();
///   if (leafMinVersion == null) { minVersion = null; break; }
///   if (minVersion.onOrAfter(leafMinVersion)) { minVersion = leafMinVersion; }
/// }
/// ```
///
/// `latest` stands for Java's `Version.LATEST` seed -- the version this
/// writer is, which is also what an empty source list yields (Java would
/// keep the seed too).
///
/// Writing the writer's own version unconditionally is right only while every
/// source was written by this writer at this version: once a merge takes in a
/// segment another Lucene wrote, the merged `.si` would claim a `minVersion`
/// newer than the oldest bytes it carries, which is the one fact upgrade
/// tooling and `IndexFormatTooOldException` are decided from.
pub(super) fn merged_min_version(
    sources: &[MergeSource],
    latest: LuceneVersion,
) -> Option<LuceneVersion> {
    fold_min_version(latest, sources.iter().map(|s| s.min_version))
}

/// [`merged_min_version`]'s loop over anything that yields one reader's
/// `minVersion` -- the fold itself, separated from where the versions come
/// from so a test can drive it directly instead of restating it.
pub(super) fn fold_min_version(
    latest: LuceneVersion,
    mins: impl IntoIterator<Item = Option<LuceneVersion>>,
) -> Option<LuceneVersion> {
    let mut min = latest;
    for leaf in mins {
        // `if (leafMinVersion == null) { minVersion = null; break; }`
        let leaf = leaf?;
        // `if (minVersion.onOrAfter(leafMinVersion)) { minVersion = leafMinVersion; }`
        if version_key(min) >= version_key(leaf) {
            min = leaf;
        }
    }
    Some(min)
}

/// A [`LuceneVersion`] as one comparable triple, so `onOrAfter` is a tuple
/// compare rather than three nested branches. `LuceneVersion` derives only
/// `PartialEq`/`Eq` (ordering a *version* is not meaningful outside this
/// major-minor-bugfix rule, so it is spelled out where it is used rather
/// than derived onto the type).
///
/// Exactly Java's comparison: `Version.onOrAfter` compares
/// `encodedValue = major << 18 | minor << 10 | bugfix << 2 | prerelease`,
/// whose fields do not overlap, so it *is* lexicographic on the triple. The
/// `prerelease` component has no bearing here -- `Lucene99SegmentInfoFormat`
/// writes only the three ints, so anything read back off a `.si` has
/// `prerelease == 0`.
fn version_key(v: LuceneVersion) -> (i32, i32, i32) {
    (v.major, v.minor, v.bugfix)
}
