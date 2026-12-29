//! A segment's hits as a points walk finds them, in tree order.

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{check_walk, collect_bits, idx, set_doc, write_doc_bitset, write_doc_range};
use crate::collector::ScoringCollector;
use crate::document::collect_live;
use crate::multi_segment::OpenSegment;
use crate::Result;

/// `DocIdSetBuilder`: the documents listed while they are few, a bit each
/// once they are more. Java's limit is `maxDoc >>> 7`; sorting the list costs
/// more than reading that many documents' bits already past `maxDoc >>> 10`.
pub(crate) struct DocHits {
    max_doc: i32,
    list: Vec<i32>,
    /// Empty while the documents are listed.
    bits: FixedBitSet,
    /// The first document handed over outside the segment (see [`set_doc`]).
    bad: Option<i32>,
}

impl DocHits {
    pub(crate) fn new(max_doc: i32) -> Self {
        DocHits {
            max_doc,
            list: Vec::new(),
            bits: FixedBitSet::new(0),
            bad: None,
        }
    }

    /// Makes room for `more` documents; whether they are to be listed.
    fn grow(&mut self, more: usize) -> bool {
        if !self.bits.is_empty() {
            return false;
        }
        if self.list.len().saturating_add(more) <= idx(self.max_doc) >> 10 {
            return true;
        }
        self.bits = FixedBitSet::new(idx(self.max_doc));
        for &d in &self.list {
            set_doc(&mut self.bits, d, &mut self.bad);
        }
        self.list = Vec::new();
        false
    }

    #[inline]
    pub(crate) fn add(&mut self, doc: i32) {
        match usize::try_from(doc) {
            Ok(d) if d < self.bits.len() => self.bits.set(d),
            _ => self.add_listed(doc),
        }
    }

    /// [`Self::add`] without bits, or of a document past them.
    #[cold]
    fn add_listed(&mut self, doc: i32) {
        if !(0..self.max_doc).contains(&doc) {
            self.bad.get_or_insert(doc);
        } else if self.grow(1) {
            self.list.push(doc);
        } else {
            set_doc(&mut self.bits, doc, &mut self.bad);
        }
    }

    pub(crate) fn add_many(&mut self, docs: &[i32]) {
        self.grow(docs.len());
        for &d in docs {
            self.add(d);
        }
    }

    /// `start..start + count`.
    pub(crate) fn add_range(&mut self, start: i32, count: usize) {
        if self.grow(count) {
            let end = i32::try_from(count).map_or(i32::MAX, |n| start.saturating_add(n));
            for d in start..end {
                self.add(d);
            }
        } else {
            write_doc_range(&mut self.bits, start, count, true, &mut self.bad);
        }
    }

    /// `base + i` for each bit `i` of `words`, or `false` when they do not
    /// line up (see [`write_doc_bitset`]).
    pub(crate) fn add_words(&mut self, words: &[u64], base: i32) -> bool {
        self.grow(usize::MAX);
        write_doc_bitset(&mut self.bits, words, base, true, &mut self.bad)
    }

    /// Whether `doc` is known to be a hit already: one of the bits, or the
    /// last one listed.
    #[inline]
    pub(crate) fn seen(&self, doc: i32) -> bool {
        super::get_doc(&self.bits, doc) || self.list.last() == Some(&doc)
    }

    /// Keeps what `other` holds too; both sorted ([`Self::finish`]).
    pub(crate) fn retain(&mut self, mut other: DocHits) {
        if !self.bits.is_empty() && other.bits.is_empty() {
            std::mem::swap(self, &mut other);
        }
        if !self.bits.is_empty() {
            self.bits.and(&other.bits);
        } else if !other.bits.is_empty() {
            self.list.retain(|&d| super::get_doc(&other.bits, d));
        } else {
            self.list.retain(|d| other.list.binary_search(d).is_ok());
        }
    }

    /// Known to hold no hit.
    pub(crate) fn is_empty(&self) -> bool {
        self.bits.is_empty() && self.list.is_empty()
    }

    /// The walk over `field` is done: sorts the list, and reports a document
    /// outside the segment.
    pub(crate) fn finish(mut self, field: &str) -> Result<Self> {
        check_walk(self.bad, field, self.max_doc)?;
        self.list.sort_unstable();
        self.list.dedup();
        Ok(self)
    }

    /// Every live hit, ascending, at `score`; after [`Self::finish`].
    pub(crate) fn collect_into(
        &self,
        leaf: &OpenSegment<'_>,
        score: f32,
        collector: &mut dyn ScoringCollector,
    ) {
        collect_bits(leaf, &self.bits, score, collector);
        for &doc in &self.list {
            collect_live(leaf, doc, score, collector);
        }
    }
}

impl ScoringCollector for DocHits {
    fn collect(&mut self, doc_id: i32, _score: f32) {
        self.add(doc_id);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::arithmetic_side_effects)]
    use super::*;

    fn docs(h: &DocHits) -> Vec<i32> {
        let bits = (0..h.max_doc).filter(|&d| super::super::get_doc(&h.bits, d));
        bits.chain(h.list.iter().copied()).collect()
    }

    /// Documents in any order, one at a time, as a range and as words: the
    /// same set whether it is still listed or already bits.
    #[test]
    fn hits_are_the_same_listed_or_as_bits() {
        let mut h = DocHits::new(102_400);
        h.add_many(&[900, 3, 900, 70]);
        assert!(h.seen(70) && !h.seen(3));
        h.add_range(64, 3);
        assert!(h.bits.is_empty());
        let small = h.finish("f").unwrap();
        assert_eq!(docs(&small), [3, 64, 65, 66, 70, 900]);

        let mut h = DocHits::new(102_400);
        h.add_many(&[900, 3]);
        h.add_range(1_000, 200);
        assert!(!h.bits.is_empty() && h.seen(3) && h.seen(1_199) && !h.seen(1_200));
        assert!(h.add_words(&[0b101], 128));
        assert!(!h.add_words(&[1], 7));
        h.add_range(12_000, 1);
        let want: Vec<i32> = [3, 128, 130, 900]
            .into_iter()
            .chain(1_000..1_200)
            .chain([12_000])
            .collect();
        let large = h.finish("f").unwrap();
        assert_eq!(docs(&large), want);

        // One document past the limit becomes bits as well.
        let mut h = DocHits::new(102_400);
        for d in (0..101).rev() {
            h.add(d);
        }
        assert!(!h.bits.is_empty());
        assert_eq!(docs(&h.finish("f").unwrap()), Vec::from_iter(0..101));
    }

    #[test]
    fn hits_common_to_two_sets() {
        let of = |d: &[i32]| {
            let mut h = DocHits::new(102_400);
            h.add_many(d);
            h.finish("f").unwrap()
        };
        let many: Vec<i32> = (0..400).map(|i| i * 3).collect();
        let more: Vec<i32> = (0..400).map(|i| i * 2).collect();
        for (a, b) in [
            (vec![6, 7, 9], vec![9, 12, 6]),
            (vec![6, 7, 9], many.clone()),
            (many.clone(), vec![6, 7, 9]),
            (many.clone(), more),
            (vec![1], vec![2]),
        ] {
            let want: Vec<i32> = (0..102_400)
                .filter(|d| a.contains(d) && b.contains(d))
                .collect();
            let mut got = of(&a);
            got.retain(of(&b));
            assert_eq!(docs(&got), want);
        }
        assert!(DocHits::new(5).is_empty());
    }

    #[test]
    fn a_document_outside_the_segment_is_reported() {
        for (listed, bad) in [(true, 102_400), (true, -1), (false, 102_400), (false, -1)] {
            let mut h = DocHits::new(102_400);
            if !listed {
                h.add_range(0, 300);
            }
            h.add(bad);
            assert!(h.finish("f").is_err(), "{listed} {bad}");
        }
        let mut h = DocHits::new(102_400);
        h.add_range(102_399, 3);
        assert!(h.finish("f").is_err());
        let mut h = DocHits::new(102_400);
        h.add_range(102_000, 900);
        assert!(h.finish("f").is_err());
    }
}
