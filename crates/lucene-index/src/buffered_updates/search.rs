//! Late binding for queries whose scorers live above lucene-index.

use crate::index_writer::Result;
use crate::segment_infos::SegmentCommitInfo;
use lucene_store::directory::Directory;
use std::any::Any;
use std::sync::Mutex;
use std::{cmp::Ordering, fmt, hash::Hash, sync::Arc};

type Resolver =
    dyn Fn(&dyn Directory, &SegmentCommitInfo, &SegmentScratch) -> Result<Vec<i32>> + Send + Sync;

/// What the search predicates of one apply share for one segment: the
/// reader the first of them opens, which the rest search too.
/// `FrozenBufferedUpdates.applyQueryDeletes` searches every query of a
/// packet against the segment's one pooled reader (`segState.reader`).
#[derive(Default)]
pub struct SegmentScratch(Mutex<Option<Box<dyn Any + Send>>>);

impl SegmentScratch {
    /// Runs `search` over the segment's shared `T`, opening it with `open`
    /// on first use. A `T` of another type, which no predicate of this
    /// crate's callers leaves, is replaced.
    pub fn with<T: Any + Send, R>(
        &self,
        open: impl FnOnce() -> Result<T>,
        search: impl FnOnce(&T) -> Result<R>,
    ) -> Result<R> {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !slot.as_ref().is_some_and(|v| v.is::<T>()) {
            *slot = Some(Box::new(open()?));
        }
        let opened = slot
            .as_ref()
            .and_then(|v| v.downcast_ref::<T>())
            .expect("just stored");
        search(opened)
    }
}

/// Clones share a packet key. Independently submitted scorers never coalesce,
/// even if they happen to print the same query text.
#[derive(Clone)]
pub struct SegmentPredicate(Arc<Resolver>);

impl SegmentPredicate {
    /// The resolver must return live, ascending segment-local document IDs.
    pub fn new(
        resolve: impl Fn(&dyn Directory, &SegmentCommitInfo) -> Result<Vec<i32>> + Send + Sync + 'static,
    ) -> Self {
        Self::with_scratch(move |dir, sci, _| resolve(dir, sci))
    }

    /// [`Self::new`] for a resolver that keeps what it opens for a segment
    /// in that segment's [`SegmentScratch`], for the apply's other
    /// predicates to reuse.
    pub fn with_scratch(
        resolve: impl Fn(&dyn Directory, &SegmentCommitInfo, &SegmentScratch) -> Result<Vec<i32>>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self(Arc::new(resolve))
    }

    pub(crate) fn resolve(
        &self,
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        scratch: &SegmentScratch,
    ) -> Result<Vec<i32>> {
        (self.0)(dir, sci, scratch)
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
