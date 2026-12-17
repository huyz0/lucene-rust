//! The block join of `nested` and `reverse_nested`: the segment's parent and child lists, the
//! lookups over them, and the hand-over of buffered children to the sub-aggregations.

use super::*;

pub(super) struct NestedLeaf {
    /// The parent bitset's documents, ascending (deleted ones too, as the
    /// bitset holds them).
    pub(super) parents: Vec<i32>,
    /// The child filter's documents, ascending, and the iterator over them:
    /// `docID()` is `children[pos]`, -1 before the first `advance`.
    pub(super) children: Vec<i32>,
    pub(super) pos: Option<usize>,
    /// The document whose buckets are buffered, and those buckets.
    pub(super) current: i32,
    pub(super) buffer: Vec<u32>,
    /// The children `flush_nested` has counted but not yet handed to the sub-aggregations, with
    /// their buckets, ascending: handed over a window at a time ([`drain_nested`]).
    pub(super) pending_docs: Vec<i32>,
    pub(super) pending_ords: Vec<u32>,
    /// Where the last two parent lookups landed: documents arrive ascending, so the next one
    /// is found by galloping from there instead of a binary search over every parent.
    pub(super) hint_prev: std::cell::Cell<usize>,
    pub(super) hint_next: std::cell::Cell<usize>,
    /// `reverse_nested`'s `bucketOrdToLastCollectedParentDoc`.
    last: FastMap<u32, i32>,
    dense_last: Vec<Option<i32>>,
}

/// `v.partition_point(pred)` for an ascending `v`, searching forward from `hint` (the answer
/// of an earlier, smaller target) and doubling its steps: a nearby answer costs a few probes.
#[inline]
pub(super) fn gallop(
    v: &[i32],
    hint: &std::cell::Cell<usize>,
    pred: impl Fn(i32) -> bool + Copy,
) -> usize {
    let start = hint.get().min(v.len());
    let start = if start > 0 && !v.get(start - 1).is_some_and(|&x| pred(x)) {
        0
    } else {
        start
    };
    let rest = v.get(start..).unwrap_or(&[]);
    let mut lo = 0usize;
    let mut bound = 1usize;
    while lo + bound <= rest.len() && rest.get(lo + bound - 1).is_some_and(|&x| pred(x)) {
        lo += bound;
        bound <<= 1;
    }
    let hi = (lo + bound).min(rest.len());
    let at = start
        + lo
        + rest
            .get(lo..hi)
            .unwrap_or(&[])
            .partition_point(|&x| pred(x));
    hint.set(at);
    at
}

impl NestedLeaf {
    /// Most owners are dense bucket ordinals. Keep sparse high ordinals
    /// in the map so a single owner cannot force a large allocation.
    #[inline]
    fn first_visit(&mut self, owner: u32, parent: i32) -> bool {
        if owner < 65536 {
            let last = slot(&mut self.dense_last, owner as usize);
            if last.is_some_and(|d| parent <= d) {
                return false;
            }
            *last = Some(parent);
        } else {
            if self.last.get(&owner).is_some_and(|&d| parent <= d) {
                return false;
            }
            self.last.insert(owner, parent);
        }
        true
    }

    pub(super) fn new_parent(&mut self, doc: i32, owner: u32) -> Option<i32> {
        if self.parents.is_empty() {
            return None;
        }
        let parent = self.next_parent(doc);
        self.first_visit(owner, parent).then_some(parent)
    }

    /// In an ascending window siblings share one parent lookup. Walk
    /// adjacent blocks directly and gallop across gaps between matches.
    pub(super) fn count_parents(&mut self, docs: &[i32], owners: &[u32], counts: &mut Vec<u64>) {
        if self.parents.is_empty() {
            return;
        }
        let mut previous = None;
        let mut parent = 0;
        for (&doc, &owner) in docs.iter().zip(owners) {
            if previous.is_none_or(|d| doc < d) || doc > parent {
                let next = self.hint_next.get().saturating_add(1);
                if previous.is_some_and(|d| doc >= d)
                    && doc > parent
                    && self.parents.get(next).is_some_and(|&p| p >= doc)
                {
                    self.hint_next.set(next);
                    parent = self.parents[next];
                } else {
                    parent = self.next_parent(doc);
                }
            }
            previous = Some(doc);
            if self.first_visit(owner, parent) {
                let count = slot(counts, owner as usize);
                *count = count.saturating_add(1);
            }
        }
    }

    /// `childDocs.docID()`.
    //
    // SENTINEL: `-1` = "not yet advanced", `DocIdSetIterator.docID()`'s own
    // value before the first move; its one reader, `parent_and_child`, only
    // compares it with the previous parent (`<= prev`), where `-1` is at or
    // below every one, so the iterator advances, as in Java.
    pub(super) fn doc_id(&self) -> i32 {
        match self.pos {
            None => -1,
            Some(p) => self.children.get(p).copied().unwrap_or(i32::MAX),
        }
    }

    /// `advance(target)`: the first child at or past `target`.
    pub(super) fn advance(&mut self, target: i32) -> i32 {
        let from = self.pos.unwrap_or(0);
        let rest = self.children.get(from..).unwrap_or(&[]);
        self.pos = Some(from + gallop(rest, &std::cell::Cell::new(0), |d| d < target));
        self.doc_id()
    }

    pub(super) fn next_doc(&mut self) -> i32 {
        self.pos = Some(self.pos.map_or(0, |p| p + 1));
        self.doc_id()
    }

    /// `BitSet.nextSetBit(doc)`: the first parent at or after `doc`.
    pub(super) fn next_parent(&self, doc: i32) -> i32 {
        let i = gallop(&self.parents, &self.hint_next, |d| d < doc);
        self.parents.get(i).copied().unwrap_or(i32::MAX)
    }

    /// `NestedAggregator.getParentAndChildId`: the block-level parent of
    /// `doc`, and the iterator's next child under it.
    pub(super) fn parent_and_child(&mut self, doc: i32) -> (i32, i32) {
        // `i` parents are at or before `doc`: `prevSetBit(doc)` is the last of them, and
        // `nextSetBit` of anything past it the first after them -- one search, from where
        // the last block's was.
        let i = gallop(&self.parents, &self.hint_prev, |d| d <= doc);
        let at = |k: Option<usize>| k.and_then(|k| self.parents.get(k)).copied().unwrap_or(-1);
        let last = at(i.checked_sub(1));
        let (prev, current) = if last == -1 {
            (-1, self.parents.get(i).copied().unwrap_or(i32::MAX))
        } else if last == doc {
            (at(i.checked_sub(2)), doc)
        } else {
            (last, self.parents.get(i).copied().unwrap_or(i32::MAX))
        };
        let mut child = self.doc_id();
        if child <= prev {
            child = self.advance(prev + 1);
        }
        (current, child)
    }
}

/// `processBufferedChildBuckets`: the buffered document's children, each
/// handed every buffered bucket in turn.
pub(super) fn flush_nested(
    node: &AggNode,
    docs: &mut Vec<u64>,
    subs: &mut [State],
    leaf: &mut Leaf<'_>,
) -> Result<()> {
    let Some(n) = leaf.nested.as_deref_mut() else {
        return Ok(());
    };
    if n.buffer.is_empty() {
        return Ok(());
    }
    let (parent, mut child) = n.parent_and_child(n.current);
    if let (&[b], Some(from)) = (&n.buffer[..], n.pos) {
        // One bucket: the block's children are a run of the child list, taken whole.
        let rest = n.children.get(from..).unwrap_or(&[]);
        let run = &rest[..gallop(rest, &std::cell::Cell::new(0), |d| d < parent)];
        if !run.is_empty() {
            *slot(docs, b as usize) += run.len() as u64;
            n.pending_docs.extend_from_slice(run);
            n.pending_ords.resize(n.pending_docs.len(), b);
            n.pos = Some(from + run.len());
        }
    } else {
        while child < parent {
            for &b in &n.buffer {
                *slot(docs, b as usize) += 1;
                n.pending_docs.push(child);
                n.pending_ords.push(b);
            }
            child = n.next_doc();
        }
    }
    n.buffer.clear();
    if n.pending_docs.len() >= NESTED_PENDING {
        drain_nested(node, subs, leaf)?;
    }
    Ok(())
}

/// Children buffered before the sub-aggregations collect them.
pub(super) const NESTED_PENDING: usize = 4096;

/// Hands the buffered children to the sub-aggregations: a window of them at a time, each
/// column read ahead for the window, as the segment's own windows are, instead of one
/// dispatch (and one cursor seek) per child and bucket. Each sub-aggregation still sees its
/// children in ascending order.
pub(super) fn drain_nested(node: &AggNode, subs: &mut [State], leaf: &mut Leaf<'_>) -> Result<()> {
    let Some(n) = leaf.nested.as_deref_mut() else {
        return Ok(());
    };
    if n.pending_docs.is_empty() {
        return Ok(());
    }
    let (docs, ords) = (
        std::mem::take(&mut n.pending_docs),
        std::mem::take(&mut n.pending_ords),
    );
    let mut i = 0;
    while let Some(&first) = docs.get(i) {
        let base = first - first.rem_euclid(WINDOW);
        let end = base.saturating_add(WINDOW);
        let j = i + docs[i..].partition_point(|&d| d < end);
        let chunk = &docs[i..j];
        let last = chunk.last().copied().unwrap_or(first);
        // ARITH: `base <= first <= last < base + WINDOW`.
        #[allow(clippy::arithmetic_side_effects)]
        let len = (last - base + 1) as usize;
        for (sub, l) in node.subs().iter().zip(leaf.subs.iter_mut()) {
            if no_windows() {
                l.drop_prefetch();
            } else if l.prefetch_script(base, len, chunk)? {
            } else if chunk.len().saturating_mul(8) >= len {
                l.prefetch(base, len)?;
            } else if chunk.len() >= SPARSE_WINDOW && !matches!(sub, AggNode::Metric { .. }) {
                l.prefetch_docs(base, len, chunk)?;
            } else {
                l.drop_prefetch();
            }
        }
        for ((sub, st), l) in node
            .subs()
            .iter()
            .zip(subs.iter_mut())
            .zip(leaf.subs.iter_mut())
        {
            if no_windows() {
                for (&d, &o) in chunk.iter().zip(&ords[i..j]) {
                    collect(sub, st, l, d, o)?;
                }
            } else {
                collect_window(sub, st, l, chunk, &ords[i..j])?;
            }
        }
        i = j;
    }
    for l in leaf.subs.iter_mut() {
        l.drop_prefetch();
    }
    if let Some(n) = leaf.nested.as_deref_mut() {
        (n.pending_docs, n.pending_ords) = (docs, ords);
        n.pending_docs.clear();
        n.pending_ords.clear();
    }
    Ok(())
}

/// A `nested` or `reverse_nested`'s bitsets over the segment.
pub(super) fn nested_leaf(
    node: &AggNode,
    seg: &OpenSegment<'_>,
) -> Result<Option<Box<NestedLeaf>>> {
    let (parents, children) = match node {
        AggNode::Nested {
            parents, children, ..
        } => (parents, Some(children)),
        AggNode::ReverseNested { parents, .. } => (parents, None),
        _ => return Ok(None),
    };
    Ok(Some(Box::new(NestedLeaf {
        parents: lucene_search::top_field::nested_docs(seg, parents)?,
        children: match children {
            Some(c) => lucene_search::top_field::nested_docs(seg, c)?,
            None => Vec::new(),
        },
        pos: None,
        current: -1,
        buffer: Vec::new(),
        hint_prev: std::cell::Cell::new(0),
        hint_next: std::cell::Cell::new(0),
        pending_docs: Vec::new(),
        pending_ords: Vec::new(),
        last: FastMap::default(),
        dense_last: Vec::new(),
    })))
}

/// A run of consecutive matched parents with a common owner can hand
/// over all its children in one pass. Leave the last parent buffered:
/// the next window may add another owner for it.
pub(super) fn parent_window(
    node: &AggNode,
    counts: &mut Vec<u64>,
    subs: &mut [State],
    leaf: &mut Leaf<'_>,
    docs: &[i32],
    owners: &[u32],
) -> Result<()> {
    let Some(n) = leaf.nested.as_deref() else {
        return Ok(());
    };
    if n.parents.is_empty() || n.children.is_empty() || docs.is_empty() {
        return Ok(());
    }
    let first = docs[0];
    let owner = owners[0];
    let start = n.parents.partition_point(|&p| p < first);
    let prefix = &docs[..docs.len().saturating_sub(1)];
    if prefix.is_empty()
        || n.current >= first
        || !owners.iter().all(|&o| o == owner)
        || !n.parents[start..].starts_with(docs)
    {
        for (&doc, &ord) in docs.iter().zip(owners) {
            buffer_parent(node, counts, subs, leaf, doc, ord)?;
        }
        return Ok(());
    }
    flush_nested(node, counts, subs, leaf)?;
    if let Some(n) = leaf.nested.as_deref_mut() {
        n.append_blocks(start, prefix, owner, counts);
        n.current = docs[docs.len() - 1];
        n.buffer.push(owner);
        if n.pending_docs.len() >= NESTED_PENDING {
            drain_nested(node, subs, leaf)?;
        }
    }
    Ok(())
}

impl NestedLeaf {
    fn append_blocks(&mut self, start: usize, parents: &[i32], owner: u32, counts: &mut Vec<u64>) {
        let mut at = self.pos.unwrap_or(0);
        if let Some(prev) = start.checked_sub(1).and_then(|i| self.parents.get(i)) {
            at = at.max(self.children.partition_point(|c| c <= prev));
        }
        let old = self.pending_docs.len();
        for &parent in parents {
            let from = at;
            while self.children.get(at).is_some_and(|&d| d < parent) {
                at = at.saturating_add(1)
            }
            self.pending_docs
                .extend_from_slice(&self.children[from..at]);
            if self.children.get(at) == Some(&parent) {
                at = at.saturating_add(1)
            }
        }
        self.pos = Some(at);
        let count = slot(counts, owner as usize);
        *count = count.saturating_add(self.pending_docs.len().saturating_sub(old) as u64);
        self.pending_ords.resize(self.pending_docs.len(), owner);
    }
}

pub(super) fn buffer_parent(
    node: &AggNode,
    docs: &mut Vec<u64>,
    subs: &mut [State],
    leaf: &mut Leaf<'_>,
    doc: i32,
    owning: u32,
) -> Result<()> {
    let Some(n) = leaf.nested.as_deref_mut() else {
        return Ok(());
    };
    // `parentDocs == null || childDocs == null`: nothing to join.
    if n.parents.is_empty() || n.children.is_empty() {
        return Ok(());
    }
    if n.current != doc {
        flush_nested(node, docs, subs, leaf)?;
        if let Some(n) = leaf.nested.as_deref_mut() {
            n.current = doc;
            n.buffer.push(owning);
        }
    } else {
        n.buffer.push(owning);
    }
    Ok(())
}

#[test]
fn reverse_windows_agree_with_individual_hits() {
    let make = || NestedLeaf {
        parents: vec![2, 5, 9, 11, 15, 19, 21],
        children: Vec::new(),
        pos: None,
        current: -1,
        buffer: Vec::new(),
        hint_prev: Default::default(),
        hint_next: Default::default(),
        pending_docs: Vec::new(),
        pending_ords: Vec::new(),
        last: Default::default(),
        dense_last: Vec::new(),
    };
    let mut empty = make();
    empty.parents.clear();
    let mut untouched = vec![3];
    empty.count_parents(&[0], &[0], &mut untouched);
    assert_eq!(untouched, [3]);
    assert_eq!(empty.new_parent(0, 0), None);
    let mut sparse = make();
    assert_eq!(sparse.new_parent(0, u32::MAX), Some(2));
    assert_eq!(sparse.new_parent(1, u32::MAX), None);
    assert_eq!(sparse.new_parent(3, u32::MAX), Some(5));
    assert!(sparse.dense_last.is_empty());

    let mut lookup = make();
    lookup.children = vec![0, 1, 3, 4];
    assert_eq!(lookup.parent_and_child(1), (2, 0));
    assert_eq!(lookup.parent_and_child(3), (5, 3));
    assert_eq!(lookup.parent_and_child(5), (5, 3));
    assert_eq!(lookup.parent_and_child(22), (i32::MAX, i32::MAX));
    let mut block = make();
    block.children = vec![0, 1, 3, 4, 5, 7, 8, 10, 14, 18];
    let mut totals = Vec::new();
    block.append_blocks(1, &[5, 9, 11], 2, &mut totals);
    assert_eq!(block.pending_docs, [3, 4, 7, 8, 10]);
    assert_eq!(block.pending_ords, [2; 5]);
    assert_eq!(totals[2], 5);
    assert_eq!(block.doc_id(), 14);
    let mut scalar = make();
    let mut window = make();
    let mut counts = Vec::new();
    let mut expected = Vec::new();
    for docs in [
        &[0, 1, 3, 4, 4][..],
        &[4, 6, 6, 7, 8, 10, 20],
        &[0, 1, 6, 20],
    ] {
        let owners = [0, 0, 1, 65536, 65536, 1, 0];
        for (&doc, &owner) in docs.iter().zip(&owners) {
            if scalar.new_parent(doc, owner).is_some() {
                *slot(&mut expected, owner as usize) += 1u64;
            }
        }
        window.count_parents(docs, &owners, &mut counts);
        assert_eq!(counts, expected);
    }
}
