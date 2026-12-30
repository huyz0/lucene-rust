//! Walking a column by the documents that have a value.

use super::{
    adaptive_run, decode_value_cached, decode_varying_cached, direct_monotonic, low_bits_mask,
    read_varying_block, region, AdaptiveBlock, BinaryEntry, Error, MultiValueAddresses,
    NumericEntry, NumericReader, Result, SortedNumericEntry, SortedNumericReader, VaryingBlock,
};
use crate::indexed_disi::{DisiCursor, NO_MORE_DOCS};

/// `DocIdSetIterator` over the documents of a segment that have a value in a
/// column, forwards only: every document of a dense one.
#[derive(Debug, Clone)]
pub struct PresentDocs<'a> {
    /// `None` when the documents are `0..end`.
    sparse: Option<DisiCursor<'a>>,
    end: i32,
    cost: i64,
    /// Where the iterator looks next.
    next: i32,
}

impl Iterator for PresentDocs<'_> {
    type Item = Result<i32>;

    fn next(&mut self) -> Option<Self::Item> {
        let found = self.advance(self.next);
        (!matches!(found, Ok(NO_MORE_DOCS))).then_some(found)
    }
}

impl<'a> PresentDocs<'a> {
    /// The documents of `entry`'s column, `count` of them, in `data` (its
    /// `.dvd`).
    fn new(data: &'a [u8], entry: &'a NumericEntry, count: i64, max_doc: i32) -> Result<Self> {
        if entry.is_dense() {
            return Ok(Self::all(max_doc));
        }
        if entry.is_empty_field() {
            return Ok(Self::all(0));
        }
        let region = entry.docs_region(data)?;
        let (rank, jumps) = (entry.dense_rank_power, entry.jump_table_entry_count);
        Ok(Self::sparse(
            DisiCursor::new(region, rank, jumps),
            max_doc,
            count,
        ))
    }

    /// The documents `0..end`.
    pub fn all(end: i32) -> Self {
        Self {
            sparse: None,
            end,
            cost: i64::from(end),
            next: 0,
        }
    }

    fn sparse(docs: DisiCursor<'a>, max_doc: i32, cost: i64) -> Self {
        Self {
            sparse: Some(docs),
            end: max_doc,
            cost,
            next: 0,
        }
    }

    /// How many documents there are.
    pub fn cost(&self) -> i64 {
        self.cost
    }

    /// The first one at or after `target`, which must be past the last one
    /// returned; [`NO_MORE_DOCS`] when there is none.
    #[inline]
    pub fn advance(&mut self, target: i32) -> Result<i32> {
        let doc = match &mut self.sparse {
            // An exhausted iterator stays exhausted.
            Some(docs) => docs.advance(target.max(docs.doc_id()))?,
            None => target,
        };
        let doc = if doc < self.end { doc } else { NO_MORE_DOCS };
        self.next = doc.saturating_add(1);
        Ok(doc)
    }

    /// The position of the document last returned among all of them: what the
    /// readers' `value_at_index` and `values_at_rank` take.
    #[inline]
    pub fn rank(&self) -> i64 {
        match &self.sparse {
            Some(docs) => docs.ordinal(),
            None => i64::from(self.next).saturating_sub(1),
        }
    }
}

impl NumericEntry {
    /// The documents with a value (a column of one value a document).
    pub fn present_docs<'a>(&'a self, data: &'a [u8], max_doc: i32) -> Result<PresentDocs<'a>> {
        PresentDocs::new(data, self, self.num_values, max_doc)
    }
}

impl SortedNumericEntry {
    /// The documents with a value.
    pub fn present_docs<'a>(&'a self, data: &'a [u8], max_doc: i32) -> Result<PresentDocs<'a>> {
        let count = i64::from(self.num_docs_with_field);
        PresentDocs::new(data, &self.numeric, count, max_doc)
    }
}

impl BinaryEntry {
    /// The documents with a value.
    pub fn present_docs<'a>(&'a self, data: &'a [u8], max_doc: i32) -> Result<PresentDocs<'a>> {
        if self.is_dense() {
            return Ok(PresentDocs::all(max_doc));
        }
        if self.is_empty_field() {
            return Ok(PresentDocs::all(0));
        }
        let region = self.docs_region(data)?;
        let docs = DisiCursor::new(region, self.dense_rank_power, self.jump_table_entry_count);
        let count = i64::from(self.num_docs_with_field);
        Ok(PresentDocs::sparse(docs, max_doc, count))
    }
}

impl<'a> NumericReader<'a> {
    /// [`NumericEntry::present_docs`] of this reader's column.
    pub fn present_docs(&self, max_doc: i32) -> Result<PresentDocs<'a>> {
        self.entry.present_docs(self.data, max_doc)
    }
}

impl<'a> SortedNumericReader<'a> {
    /// [`SortedNumericEntry::present_docs`] of this reader's column.
    pub fn present_docs(&self, max_doc: i32) -> Result<PresentDocs<'a>> {
        self.entry.present_docs(self.data, max_doc)
    }
}

impl NumericReader<'_> {
    /// Calls `f(doc, value)` for every document in `start..end` that has a
    /// value, in ascending order -- [`Self::value`] over a range, which is how
    /// every sequential consumer (a range filter, a sort, a facet count) reads
    /// a column.
    ///
    /// On a dense single-width field (the shape `FastDense` resolves) values
    /// are decoded a chunk at a time by [`PackedLongs::decode_range`] -- one
    /// range check per chunk and a branch-free loop -- instead of one checked,
    /// `Result`-returning call per document. That is this port's answer to
    /// what Lucene gets from the JIT specializing and inlining
    /// `DirectReader`'s per-width `get`; per document, the chunked loop costs a
    /// fraction of either. Everything else goes through [`Self::value`].
    ///
    /// [`PackedLongs::decode_range`]: lucene_util::packed_longs::PackedLongs::decode_range
    pub fn for_each_value(
        &mut self,
        start: i32,
        end: i32,
        mut f: impl FnMut(i32, i64),
    ) -> Result<()> {
        if self.docs.is_some() {
            return self.for_each_present(start.max(0), end, f);
        }
        const CHUNK: usize = 256;
        let mut buf = [0i64; CHUNK];
        let mut doc = start.max(0);
        while doc < end {
            // ARITH: `doc < end`, so the difference is positive and fits.
            #[allow(clippy::arithmetic_side_effects)]
            let want = ((end - doc) as usize).min(CHUNK);
            let n = match (&self.fast, &self.entry.adaptive) {
                (Some(fast), _) => fast.fill(doc, &mut buf[..want]),
                (None, Some(adaptive)) if self.entry.is_dense() => {
                    let have =
                        usize::try_from(self.entry.num_values.saturating_sub(i64::from(doc)))
                            .unwrap_or(0)
                            .min(want);
                    adaptive_run(
                        self.data,
                        self.entry,
                        adaptive,
                        i64::from(doc),
                        &mut buf[..have],
                        &mut self.adaptive_block,
                    )?;
                    have
                }
                (None, None) if self.entry.is_dense() && self.entry.block_shift.is_some() => {
                    let have =
                        usize::try_from(self.entry.num_values.saturating_sub(i64::from(doc)))
                            .unwrap_or(0)
                            .min(want);
                    let shift = self.entry.block_shift.unwrap_or_default();
                    self.decode_varying_run(shift, i64::from(doc), &mut buf[..have])?;
                    have
                }
                _ => 0,
            };
            if n == 0 {
                if let Some(v) = self.value(doc)? {
                    f(doc, v);
                }
                // ARITH: `doc < end <= i32::MAX`.
                #[allow(clippy::arithmetic_side_effects)]
                {
                    doc += 1;
                }
                continue;
            }
            // ARITH: `i < n <= end - doc`, so `doc + i < end`, and `doc + n <=
            // end`.
            #[allow(clippy::arithmetic_side_effects)]
            {
                for (i, &v) in buf[..n].iter().enumerate() {
                    f(doc + i as i32, v);
                }
                doc += n as i32;
            }
        }
        Ok(())
    }

    /// [`Self::for_each_value`] of a sparse field: from one document with a
    /// value to the next.
    fn for_each_present(
        &mut self,
        start: i32,
        end: i32,
        mut f: impl FnMut(i32, i64),
    ) -> Result<()> {
        let mut target = start;
        while target < end {
            let Some(docs) = self.docs.as_mut() else {
                break;
            };
            let (from, next) = self.ahead;
            // A window ends on the document after it: the next window starts
            // there and not from the region's beginning.
            let known = from <= target && target <= next && docs.doc_id() == next;
            let doc = if known {
                next
            } else {
                if target < docs.doc_id() {
                    docs.reset();
                }
                docs.advance(target)?
            };
            self.ahead = (target, doc);
            if doc >= end {
                break;
            }
            let ordinal = docs.ordinal();
            let value = self.value_at_index(ordinal)?;
            f(doc, value);
            target = doc.saturating_add(1);
        }
        Ok(())
    }
}

impl SortedNumericReader<'_> {
    /// `doc`'s position among the documents that have a value, `None`
    /// without one.
    #[inline(always)]
    pub(super) fn rank_of(&mut self, doc: i32) -> Result<Option<i64>> {
        let numeric = &self.entry.numeric;
        if numeric.is_empty_field() {
            return Ok(None);
        }
        if numeric.is_dense() {
            if doc < 0 || doc >= self.entry.num_docs_with_field {
                return Err(Error::DocOutOfRange(doc, numeric.num_values));
            }
            return Ok(Some(i64::from(doc)));
        }
        let Some(cursor) = self.docs.as_mut().filter(|_| doc >= 0) else {
            // The region is not inside the file, which reading it reports,
            // or the document is negative.
            numeric.docs_region(self.data)?;
            return Err(Error::DocOutOfRange(doc, numeric.num_values));
        };
        if doc < cursor.doc_id() {
            cursor.reset();
        }
        Ok(cursor.advance_exact(doc)?.map(|r| r as i64))
    }

    /// Where the values of the document of rank `rank` lie among all of the
    /// field's.
    #[inline(always)]
    pub(super) fn range_at(
        &mut self,
        rank: i64,
        addrs: &MultiValueAddresses,
    ) -> Result<(i64, i64)> {
        let (start, end) = match &self.addresses {
            // ARITH: `rank` is a doc id or an `IndexedDISI` ordinal,
            // both `i32`-bounded, so `rank + 1` cannot overflow.
            #[allow(clippy::arithmetic_side_effects)]
            Some(reader) => {
                // The previous document's end is this one's start
                // when the ranks run on (a forward scan).
                let start = match self.next_address {
                    Some((r, address)) if r == rank => address,
                    _ => reader.get(rank)?,
                };
                let end = reader.get(rank + 1)?;
                self.next_address = Some((rank + 1, end));
                (start, end)
            }
            None => {
                let addr_region = region(self.data, addrs.offset, addrs.length)?;
                let start = direct_monotonic::get(addr_region, &addrs.meta, rank)?;
                // ARITH: as above.
                #[allow(clippy::arithmetic_side_effects)]
                let end = direct_monotonic::get(addr_region, &addrs.meta, rank + 1)?;
                (start, end)
            }
        };
        // Same bound as `sorted_numeric_values`: the range must lie in
        // the flat value array, or a constant-encoded field would
        // "decode" an address-chosen number of values.
        let num_values = self.entry.numeric.num_values;
        if start < 0 || end < start || end > num_values {
            return Err(Error::CorruptAddressRange {
                field_number: self.entry.field_number,
                start,
                end,
                num_values,
            });
        }
        Ok((start, end))
    }

    /// Whether one of `doc`'s values lies in `lower..=upper`:
    /// `SortedNumericDocValuesRangeQuery`'s per-document match, which reads
    /// the ascending values only up to the first at or above `lower`.
    ///
    /// # Errors
    /// What [`Self::values`] reports.
    #[inline]
    pub fn any_in_range(&mut self, doc: i32, lower: i64, upper: i64) -> Result<bool> {
        match self.rank_of(doc)? {
            Some(rank) => self.any_in_range_at_rank(rank, lower, upper),
            None => Ok(false),
        }
    }

    /// [`Self::any_in_range`] for the document of rank `rank` among those
    /// with a value, as [`Self::values_at_rank`] takes it.
    ///
    /// # Errors
    /// What [`Self::values_at_rank`] reports.
    #[inline]
    pub fn any_in_range_at_rank(&mut self, rank: i64, lower: i64, upper: i64) -> Result<bool> {
        if rank < 0 || rank >= i64::from(self.entry.num_docs_with_field) {
            return Err(Error::DocOutOfRange(
                i32::try_from(rank).unwrap_or(i32::MAX),
                self.entry.numeric.num_values,
            ));
        }
        let entry = self.entry;
        let (start, end) = match &entry.addresses {
            // ARITH: a rank is `i32`-bounded.
            #[allow(clippy::arithmetic_side_effects)]
            None => (rank, rank + 1),
            Some(addrs) => self.range_at(rank, addrs)?,
        };
        for at in start..end {
            let fast = i32::try_from(at)
                .ok()
                .and_then(|i| self.fast.as_ref()?.get(i));
            let value = match fast {
                Some(v) => v,
                None => decode_value_cached_fast(
                    self.data,
                    &entry.numeric,
                    at,
                    &mut self.block,
                    &mut self.adaptive_block,
                )?,
            };
            if value >= lower {
                return Ok(value <= upper);
            }
        }
        Ok(false)
    }

    /// One of `doc`'s `n` ascending values, the `pick(n)`-th, without
    /// decoding the others; `None` without a value.
    ///
    /// # Errors
    /// What [`Self::values`] reports.
    #[inline]
    pub fn picked_value(&mut self, doc: i32, pick: impl FnOnce(i64) -> i64) -> Result<Option<i64>> {
        let Some(rank) = self.rank_of(doc)? else {
            return Ok(None);
        };
        let at = match &self.entry.addresses {
            None => rank,
            Some(addrs) => {
                let (start, end) = self.range_at(rank, addrs)?;
                let n = end.saturating_sub(start);
                if n == 0 {
                    return Ok(None);
                }
                start.saturating_add(pick(n).clamp(0, n.saturating_sub(1)))
            }
        };
        let fast = i32::try_from(at)
            .ok()
            .and_then(|i| self.fast.as_ref()?.get(i));
        Ok(Some(match fast {
            Some(v) => v,
            None => decode_value_cached(
                self.data,
                &self.entry.numeric,
                at,
                &mut self.block,
                &mut self.adaptive_block,
            )?,
        }))
    }
}

/// [`decode_value_cached`] with the packed read dispatched on the block's
/// width ([`crate::direct_reader::get_fast`]) before the generic formula.
#[inline(always)]
fn decode_value_cached_fast(
    data: &[u8],
    entry: &NumericEntry,
    ordinal: i64,
    cache: &mut Option<VaryingBlock>,
    adaptive_cache: &mut Option<Box<AdaptiveBlock>>,
) -> Result<i64> {
    let (Some(shift), None) = (entry.block_shift, &entry.adaptive) else {
        return decode_value_cached(data, entry, ordinal, cache, adaptive_cache);
    };
    let index = ordinal >> shift;
    let block = match *cache {
        Some(b) if b.index == index => b,
        _ => {
            let b = read_varying_block(data, entry, index)?;
            *cache = Some(b);
            b
        }
    };
    if block.bits_per_value == 0 {
        return Ok(block.delta);
    }
    let values = data.get(block.values_start..block.values_end);
    let raw = values.and_then(|v| {
        crate::direct_reader::get_fast(v, block.bits_per_value, ordinal & low_bits_mask(shift))
    });
    match raw {
        Some(raw) => Ok(entry.gcd.wrapping_mul(raw).wrapping_add(block.delta)),
        None => decode_varying_cached(data, entry, shift, ordinal, cache),
    }
}
