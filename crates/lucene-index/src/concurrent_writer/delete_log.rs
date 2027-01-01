//! The log of deletes the buffers and the published segments read
//! ([`DeleteLog`]), with live search's index of its entries by `_id`.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::buffered_updates::SeqNo;
use crate::index_writer::DeleteNode;

/// Every delete issued, for the buffers to read their slices of and for the
/// published segments -- `DocumentsWriterDeleteQueue`, whose global buffer
/// likewise sits behind its own lock rather than `IndexWriter`'s. Entries
/// every buffer has applied and the control plane has taken are dropped from
/// the front.
///
/// The lock is held only to append an entry or to copy out the pointers a
/// reader has not seen; applying them happens after it is released. Java's
/// queue is a lock-free linked list its slices walk for the same reason:
/// every update appends and every add reads, so anything done under the
/// shared lock is paid by all indexing threads at once.
#[derive(Default)]
pub(super) struct DeleteLog {
    /// The absolute position of `nodes[0]`.
    pub(super) base: usize,
    pub(super) nodes: VecDeque<Arc<DeleteNode>>,
    /// The absolute position up to which the control plane has buffered the
    /// log for the published segments ([`super::ConcurrentIndexWriter::hand_over`]).
    pub(super) handed: usize,
    /// The next operation's sequence number, handed out under this lock so
    /// the numbers follow the log's order (`DocumentsWriterDeleteQueue`'s
    /// `nextSeqNo`, taken inside its `add` and `updateSlice`).
    pub(super) next_seq: SeqNo,
    /// The RAM of the entries the control plane has not taken yet -- what
    /// the published segments' next packet will hold, the delete queue's
    /// `ramBytesUsed()` the flush policy weighs (`getDeleteBytesUsed`).
    pub(super) unhanded_bytes: usize,
    /// With live search on: where the entries are, by the `_id` they name.
    pub(super) by_id: Option<IdPositions>,
}

/// The positions of a [`DeleteLog`]'s entries: those by `_id` terms alone
/// under each ID's hash, every other one apart. An ID lookup reads only the
/// entries under its ID and the others, not every entry the published
/// segments have not taken yet: with refresh off those are every update
/// since the last flush.
#[derive(Default)]
pub(super) struct IdPositions {
    by_id: lucene_util::fx_hash::FxHashMap<u64, Vec<usize>>,
    others: VecDeque<usize>,
}

impl IdPositions {
    fn hash(id: &[u8]) -> u64 {
        use std::hash::BuildHasher;
        lucene_util::fx_hash::FxBuildHasher::default().hash_one(id)
    }

    /// The `_id`s `node` deletes or updates by, or `None` when it reaches
    /// documents by anything else.
    fn ids(node: &DeleteNode) -> Option<Vec<&[u8]>> {
        match node {
            DeleteNode::Terms(terms) => terms
                .iter()
                .map(|t| (t.field == "_id").then_some(&t.bytes[..]))
                .collect(),
            DeleteNode::DocValuesUpdates(updates) => updates
                .iter()
                .map(|u| (u.term().field == "_id").then_some(&u.term().bytes[..]))
                .collect(),
            DeleteNode::Queries(queries) => queries.is_empty().then(Vec::new),
        }
    }

    fn add(&mut self, at: usize, node: &DeleteNode) {
        match Self::ids(node) {
            Some(ids) => {
                for id in ids {
                    let list = self.by_id.entry(Self::hash(id)).or_default();
                    if list.last() != Some(&at) {
                        list.push(at);
                    }
                }
            }
            None => self.others.push_back(at),
        }
    }

    fn remove(&mut self, at: usize, node: &DeleteNode) {
        match Self::ids(node) {
            Some(ids) => {
                for id in ids {
                    let key = Self::hash(id);
                    if let Some(list) = self.by_id.get_mut(&key) {
                        list.retain(|&p| p != at);
                        if list.is_empty() {
                            self.by_id.remove(&key);
                        }
                    }
                }
            }
            None => {
                if self.others.front() == Some(&at) {
                    self.others.pop_front();
                }
            }
        }
    }
}

impl DeleteLog {
    pub(super) fn end(&self) -> usize {
        self.base.saturating_add(self.nodes.len())
    }

    pub(super) fn push(&mut self, node: DeleteNode) {
        let at = self.end();
        if let Some(ix) = &mut self.by_id {
            ix.add(at, &node);
        }
        self.nodes.push_back(Arc::new(node));
    }

    pub(super) fn pop_front(&mut self) {
        if let Some(node) = self.nodes.pop_front() {
            if let Some(ix) = &mut self.by_id {
                ix.remove(self.base, &node);
            }
            self.base = self.base.saturating_add(1);
        }
    }

    /// Drops every entry: the log goes on from `end`.
    pub(super) fn clear_to(&mut self, end: usize) {
        self.nodes.clear();
        self.base = end;
        if let Some(ix) = &mut self.by_id {
            *ix = IdPositions::default();
        }
    }

    /// The entries from absolute position `from` on that can reach a
    /// document whose `_id` is `id`: all of them without live search, else
    /// those that name `id` and those by anything but `_id` terms. An
    /// OpenSearch document has one `_id`, so an entry naming only other IDs
    /// cannot reach it.
    pub(super) fn since_for_id(&self, from: usize, id: &[u8]) -> Vec<Arc<DeleteNode>> {
        let Some(ix) = &self.by_id else {
            return self.since(from);
        };
        let from = from.max(self.base);
        let named = ix
            .by_id
            .get(&IdPositions::hash(id))
            .map_or(&[][..], |l| &l[..]);
        let mut at: Vec<usize> = named
            .iter()
            .chain(&ix.others)
            .copied()
            .filter(|&p| p >= from)
            .collect();
        if at.is_empty() {
            return Vec::new();
        }
        at.sort_unstable();
        at.dedup();
        at.into_iter()
            .filter_map(|p| self.nodes.get(p.checked_sub(self.base)?).cloned())
            .collect()
    }

    /// Starts keeping [`Self::by_id`], over the entries there are.
    pub(super) fn index_by_id(&mut self) {
        let mut ix = IdPositions::default();
        for (i, node) in self.nodes.iter().enumerate() {
            ix.add(self.base.saturating_add(i), node);
        }
        self.by_id = Some(ix);
    }

    pub(super) fn take_seq(&mut self) -> SeqNo {
        let seq = self.next_seq;
        self.next_seq = seq.saturating_add(1);
        seq
    }

    /// The entries from absolute position `from` on.
    pub(super) fn since(&self, from: usize) -> Vec<Arc<DeleteNode>> {
        self.nodes
            .iter()
            .skip(from.max(self.base).saturating_sub(self.base))
            .cloned()
            .collect()
    }
}
