//! The state of a segment one reader sees: what tells a segment reopened with
//! other deletions or doc values from the one a query was built over.

use std::sync::Arc;

use lucene_util::fixed_bit_set::FixedBitSet;

use super::SegmentReader;

/// A segment's live docs and update generations. Deletions are compared by
/// their bits: a generation can name another set after a rollback, and one an
/// indexing writer applies in memory has none yet.
#[derive(Debug, Clone)]
pub(crate) struct LeafSnapshot {
    field_infos_gen: i64,
    doc_values_gen: i64,
    live_docs: Option<Arc<FixedBitSet>>,
}

impl SegmentReader {
    /// The state this reader sees its segment in.
    pub(crate) fn leaf_snapshot(&self) -> LeafSnapshot {
        LeafSnapshot {
            field_infos_gen: self.field_infos_gen,
            doc_values_gen: self.doc_values_gen,
            live_docs: self.live_docs.clone(),
        }
    }

    /// Whether this reader sees its segment as `snapshot` does.
    pub(crate) fn is_snapshot(&self, snapshot: &LeafSnapshot) -> bool {
        self.field_infos_gen == snapshot.field_infos_gen
            && self.doc_values_gen == snapshot.doc_values_gen
            && match (&self.live_docs, &snapshot.live_docs) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
                _ => false,
            }
    }
}
