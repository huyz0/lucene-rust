//! What a reader shows its segments through, kept over a reopen.

use super::{DirectoryReader, Result, SegmentReader};
use std::sync::Arc;

/// The order of a reader's segments (`leafSorter`).
pub(crate) type LeafSorter =
    dyn Fn(&SegmentReader, &SegmentReader) -> std::cmp::Ordering + Send + Sync;

/// What a [`DirectoryReader`] was made from another by, and its reopened
/// readers are again.
#[derive(Clone)]
pub(crate) enum ReaderView {
    /// `SoftDeletesDirectoryReaderWrapper` over this field
    /// (`doWrapDirectoryReader`).
    SoftDeletes(Arc<str>),
    /// `StandardDirectoryReader`'s `leafSorter`.
    Sorted(Arc<LeafSorter>),
}

impl std::fmt::Debug for ReaderView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReaderView::SoftDeletes(field) => write!(f, "SoftDeletes({field})"),
            ReaderView::Sorted(_) => f.write_str("Sorted"),
        }
    }
}

impl DirectoryReader {
    /// The reopened `reader` seen as this one is.
    pub(super) fn rewrap(&self, reader: Self) -> Result<Self> {
        self.views.iter().try_fold(reader, |r, view| match view {
            ReaderView::SoftDeletes(field) => {
                r.soft_deletes_wrapper_after(field, self.segment_readers())
            }
            ReaderView::Sorted(sorter) => Ok(r.sorted_by(Arc::clone(sorter))),
        })
    }
}
