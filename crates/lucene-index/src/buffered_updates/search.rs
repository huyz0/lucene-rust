//! Late binding for queries whose scorers live above lucene-index.

use crate::index_writer::Result;
use crate::segment_infos::SegmentCommitInfo;
use lucene_store::directory::Directory;
use std::{cmp::Ordering, fmt, hash::Hash, sync::Arc};

type Resolver = dyn Fn(&dyn Directory, &SegmentCommitInfo) -> Result<Vec<i32>> + Send + Sync;

/// Clones share a packet key. Independently submitted scorers never coalesce,
/// even if they happen to print the same query text.
#[derive(Clone)]
pub struct SegmentPredicate(Arc<Resolver>);

impl SegmentPredicate {
    /// The resolver must return live, ascending segment-local document IDs.
    pub fn new(
        resolve: impl Fn(&dyn Directory, &SegmentCommitInfo) -> Result<Vec<i32>> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(resolve))
    }

    pub(crate) fn resolve(&self, dir: &dyn Directory, sci: &SegmentCommitInfo) -> Result<Vec<i32>> {
        (self.0)(dir, sci)
    }

    pub(super) fn ram_bytes(&self) -> usize {
        std::mem::size_of_val(self.0.as_ref())
    }

    fn key(&self) -> *const () {
        Arc::as_ptr(&self.0).cast()
    }
}

impl fmt::Debug for SegmentPredicate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SegmentPredicate")
    }
}

impl PartialEq for SegmentPredicate {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}
impl Eq for SegmentPredicate {}
impl Hash for SegmentPredicate {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}
impl PartialOrd for SegmentPredicate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for SegmentPredicate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}
