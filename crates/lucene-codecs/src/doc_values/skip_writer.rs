//! The writer's half of the doc-values skip index
//! (`Lucene90DocValuesConsumer.writeSkipIndex`): each document's values in
//! order, summed up an interval at a time.

use super::*;

impl DenseField<'_> {
    /// What `writeSkipIndex` iterates: hands `visit` every document with a
    /// value, in doc order, with its values ascending -- the numbers
    /// themselves for NUMERIC and SORTED_NUMERIC, the ordinals for SORTED and
    /// SORTED_SET (`doAddSortedField`'s and `addSortedSetField`'s views).
    // ARITH: indices into in-memory slices.
    #[allow(clippy::arithmetic_side_effects)]
    pub(super) fn visit_skip_values(
        &self,
        max_doc: i32,
        visit: &mut impl FnMut(i32, &[i64]),
    ) -> WriteResult<()> {
        /// The ordinal of every term, in the order given.
        fn ords<'a>(terms: impl Iterator<Item = &'a Vec<u8>>) -> std::vec::IntoIter<i64> {
            let terms: Vec<&[u8]> = terms.map(Vec::as_slice).collect();
            sorted_dict_and_ords(&terms).1.into_iter()
        }
        let mut scratch: Vec<i64> = Vec::new();
        // One document's values, sorted first when they are not in order.
        let mut ascending = |doc: i32, values: &[i64], visit: &mut dyn FnMut(i32, &[i64])| {
            if values.is_sorted() {
                return visit(doc, values);
            }
            scratch.clear();
            scratch.extend_from_slice(values);
            scratch.sort_unstable();
            visit(doc, &scratch);
        };
        match self {
            DenseField::Numeric(_, values) => {
                for (doc, v) in values.iter().enumerate() {
                    visit(doc as i32, std::slice::from_ref(v));
                }
            }
            DenseField::SparseNumeric(_, pairs) => {
                for (doc, v) in sort_sparse_pairs(pairs, max_doc)?.iter() {
                    visit(*doc, std::slice::from_ref(v));
                }
            }
            DenseField::NumericColumn(_, docs, values) => {
                for (&doc, v) in docs.iter().zip(*values) {
                    visit(doc, std::slice::from_ref(v));
                }
            }
            DenseField::Sorted(_, values) => {
                for (doc, o) in ords(values.iter()).enumerate() {
                    visit(doc as i32, &[o]);
                }
            }
            DenseField::SparseSorted(_, pairs) => {
                let sorted = sort_sparse_pairs(pairs, max_doc)?;
                for ((doc, _), o) in sorted.iter().zip(ords(sorted.iter().map(|(_, v)| v))) {
                    visit(*doc, &[o]);
                }
            }
            DenseField::SortedOrds(_, c) => {
                for (&doc, o) in c.docs.iter().zip(&c.ords) {
                    visit(doc, std::slice::from_ref(o));
                }
            }
            DenseField::SortedNumeric(_, values) => {
                for (doc, v) in values.iter().enumerate() {
                    ascending(doc as i32, v, visit);
                }
            }
            DenseField::SparseSortedNumeric(_, pairs) => {
                for (doc, v) in sort_sparse_pairs(pairs, max_doc)?.iter() {
                    ascending(*doc, v, visit);
                }
            }
            DenseField::SortedNumericColumn(_, c) => {
                let mut at = 0usize;
                for (&doc, &n) in c.docs.iter().zip(&c.counts) {
                    let n = n as usize;
                    ascending(doc, &c.values[at..at + n], visit);
                    at += n;
                }
            }
            DenseField::SortedSet(_, values) => {
                let mut ords = ords(values.iter().flatten());
                for (doc, terms) in values.iter().enumerate() {
                    let set = ords.by_ref().take(terms.len()).collect();
                    set_ords(set, doc as i32, visit);
                }
            }
            DenseField::SparseSortedSet(_, pairs) => {
                let sorted = sort_sparse_pairs(pairs, max_doc)?;
                let mut ords = ords(sorted.iter().flat_map(|(_, v)| v));
                for (doc, terms) in sorted.iter() {
                    let set = ords.by_ref().take(terms.len()).collect();
                    set_ords(set, *doc, visit);
                }
            }
            DenseField::SortedSetOrds(_, c) => {
                let mut at = 0usize;
                for (&doc, &n) in c.docs.iter().zip(&c.counts) {
                    let n = n as usize;
                    ascending(doc, &c.ords[at..at + n], visit);
                    at += n;
                }
            }
            DenseField::Binary(n, _)
            | DenseField::SparseBinary(n, _)
            | DenseField::BinaryColumn(n, _) => {
                return Err(WriteError::SkipIndexOnBinary(*n));
            }
        }
        /// A set: a term the document names twice counts once.
        fn set_ords(mut ords: Vec<i64>, doc: i32, visit: &mut impl FnMut(i32, &[i64])) {
            ords.sort_unstable();
            ords.dedup();
            visit(doc, &ords);
        }
        Ok(())
    }
}

/// `Lucene90DocValuesConsumer.SkipAccumulator`.
#[derive(Clone, Copy)]
struct SkipAccumulator {
    min_doc_id: i32,
    max_doc_id: i32,
    doc_count: i32,
    min_value: i64,
    max_value: i64,
}

// ARITH: counters over in-memory documents, each below `max_doc`.
#[allow(clippy::arithmetic_side_effects)]
impl SkipAccumulator {
    fn new(doc: i32) -> Self {
        Self {
            min_doc_id: doc,
            max_doc_id: doc,
            doc_count: 0,
            min_value: i64::MAX,
            max_value: i64::MIN,
        }
    }

    /// `isDone`: an interval closes once it holds `skipIndexIntervalSize`
    /// documents, unless the next document keeps it a dense run of one
    /// single value.
    fn is_done(&self, interval: i32, value_count: usize, next_value: i64, next_doc: i32) -> bool {
        if self.doc_count < interval {
            return false;
        }
        value_count > 1
            || self.min_value != self.max_value
            || self.min_value != next_value
            || self.doc_count != next_doc - self.min_doc_id
    }

    fn accumulate(&mut self, value: i64) {
        self.min_value = self.min_value.min(value);
        self.max_value = self.max_value.max(value);
    }

    fn next_doc(&mut self, doc: i32) {
        self.max_doc_id = doc;
        self.doc_count += 1;
    }

    /// `SkipAccumulator.merge(list, index, length)`.
    fn merge(list: &[SkipAccumulator]) -> Self {
        let mut acc = Self::new(list[0].min_doc_id);
        for other in list {
            acc.max_doc_id = other.max_doc_id;
            acc.min_value = acc.min_value.min(other.min_value);
            acc.max_value = acc.max_value.max(other.max_value);
            acc.doc_count += other.doc_count;
        }
        acc
    }
}

/// Port of `Lucene90DocValuesConsumer.writeSkipIndex`: intervals of about
/// `interval` (`skipIndexIntervalSize`) documents with their doc-id and value ranges,
/// grouped into up to `SKIP_INDEX_MAX_LEVEL` levels of `2^LEVEL_SHIFT`.
/// [`Self::add`] takes the documents in order; [`Self::finish`] writes the
/// field's summary.
pub(super) struct SkipIndexWriter<'a> {
    skip_index: &'a mut Vec<u8>,
    interval: i32,
    start: i64,
    max_value: i64,
    min_value: i64,
    doc_count: i32,
    max_value_count: i32,
    max_doc_id: i32,
    /// The finished intervals not written yet.
    done: Vec<SkipAccumulator>,
    current: Option<SkipAccumulator>,
}

// ARITH: counters and offsets over in-memory data; `skip_index` only grows.
#[allow(clippy::arithmetic_side_effects)]
impl<'a> SkipIndexWriter<'a> {
    const MAX_ACCUMULATORS: usize =
        1usize << (SKIP_INDEX_LEVEL_SHIFT * (SKIP_INDEX_MAX_LEVEL as u32 - 1));

    pub(super) fn new(skip_index: &'a mut Vec<u8>, interval: i32) -> Self {
        Self {
            start: skip_index.len() as i64,
            skip_index,
            interval,
            max_value: i64::MIN,
            min_value: i64::MAX,
            doc_count: 0,
            max_value_count: 0,
            max_doc_id: -1,
            done: Vec::new(),
            current: None,
        }
    }

    /// One document's values, ascending; a document without any is skipped.
    pub(super) fn add(&mut self, doc: i32, values: &[i64]) {
        let Some(&first_value) = values.first() else {
            return;
        };
        self.max_value_count = self.max_value_count.max(values.len() as i32);
        if let Some(acc) = self.current {
            if acc.is_done(self.interval, values.len(), first_value, doc) {
                self.close(acc);
                self.current = None;
                if self.done.len() == Self::MAX_ACCUMULATORS {
                    write_skip_levels(self.skip_index, &self.done);
                    self.done.clear();
                }
            }
        }
        let acc = self
            .current
            .get_or_insert_with(|| SkipAccumulator::new(doc));
        acc.next_doc(doc);
        for &v in values {
            acc.accumulate(v);
        }
    }

    fn close(&mut self, acc: SkipAccumulator) {
        self.max_value = self.max_value.max(acc.max_value);
        self.min_value = self.min_value.min(acc.min_value);
        self.doc_count += acc.doc_count;
        self.max_doc_id = acc.max_doc_id;
        self.done.push(acc);
    }

    pub(super) fn finish(mut self, meta: &mut Vec<u8>) {
        if let Some(acc) = self.current.take() {
            self.close(acc);
        }
        if !self.done.is_empty() {
            write_skip_levels(self.skip_index, &self.done);
        }
        meta.write_i64(self.start);
        meta.write_i64(self.skip_index.len() as i64 - self.start);
        meta.write_i64(self.max_value);
        meta.write_i64(self.min_value);
        meta.write_i32(self.doc_count);
        meta.write_i32(self.max_doc_id);
        meta.write_i32(self.max_value_count);
    }
}

/// `writeLevels`: each interval preceded by its level count, then its
/// intervals from the highest level down.
// ARITH: indices into in-memory lists.
#[allow(clippy::arithmetic_side_effects)]
fn write_skip_levels(skip_index: &mut Vec<u8>, accumulators: &[SkipAccumulator]) {
    let level_size = 1usize << SKIP_INDEX_LEVEL_SHIFT;
    let mut levels: Vec<Vec<SkipAccumulator>> = vec![accumulators.to_vec()];
    for i in 0..usize::from(SKIP_INDEX_MAX_LEVEL - 1) {
        let below = &levels[i];
        let built: Vec<SkipAccumulator> = below
            .chunks_exact(level_size)
            .map(SkipAccumulator::merge)
            .collect();
        levels.push(built);
    }
    let total = accumulators.len();
    for index in 0..total {
        let count = skip_levels_for(index, total);
        skip_index.push(count as u8);
        for level in (0..count).rev() {
            let acc = levels[level][index >> (SKIP_INDEX_LEVEL_SHIFT as usize * level)];
            skip_index.write_i32(acc.max_doc_id);
            skip_index.write_i32(acc.min_doc_id);
            skip_index.write_i64(acc.max_value);
            skip_index.write_i64(acc.min_value);
            skip_index.write_i32(acc.doc_count);
        }
    }
}

/// `getLevels`.
// ARITH: `index < size`, both list lengths.
#[allow(clippy::arithmetic_side_effects)]
fn skip_levels_for(index: usize, size: usize) -> usize {
    let shift = SKIP_INDEX_LEVEL_SHIFT as usize;
    if index == 0 || index.trailing_zeros() as usize >= shift {
        let left = size - index;
        for level in (1..usize::from(SKIP_INDEX_MAX_LEVEL)).rev() {
            let intervals = 1usize << (shift * level);
            if left >= intervals && index.is_multiple_of(intervals) {
                return level + 1;
            }
        }
    }
    1
}
