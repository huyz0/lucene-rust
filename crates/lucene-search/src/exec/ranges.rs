//! Doc-values, index-sort and point ranges as scorer-tree leaves:
//! `SortedNumericDocValuesRangeQuery` (behind `NumericDocValuesRangeQuery`),
//! `IndexSortSortedNumericDocValuesRangeQuery`, `PointRangeQuery` over any
//! number of dimensions and any width, `PointInSetQuery`, and
//! `DocValuesRewriteMethod`. Every one is a `ConstantScoreWeight`: its
//! documents score the boost.

use lucene_codecs::adaptive_zones::ZONE_SHIFT;
use lucene_codecs::doc_values::{
    self, NumericReader, PresentDocs, SortedNumericEntry, SortedNumericReader,
};
use lucene_codecs::points::{IntersectVisitor, Relation};
use lucene_util::fixed_bit_set::FixedBitSet;

use super::build::{self, LeafContext};
use super::leaf::{ConstantScorer, DocList};
use super::{BoxScorer, Mode, Scorer, NO_MORE_DOCS};
use crate::directory_reader::SegmentReader;
use crate::extended_query::*;
use crate::query::{Clause, FieldExistsQuery};
use crate::Result;

/// A document's numeric doc values, read in ascending document order:
/// `DocValues.getSortedNumeric`, a NUMERIC column being its singleton.
enum Column<'a> {
    Numeric(NumericReader<'a>),
    Sorted(SortedNumericReader<'a>),
}

/// The random-access twin of [`Column`], for a binary search.
enum Values<'a> {
    Numeric(&'a [u8], &'a doc_values::NumericEntry),
    Sorted(&'a [u8], &'a SortedNumericEntry),
}

impl<'a> Values<'a> {
    fn open(reader: &'a SegmentReader, field: &str) -> Option<Self> {
        let fi = reader.field_infos().field_by_name(field)?;
        let (meta, data) = reader.doc_values_for_field(fi.number)?;
        if let Some(e) = meta.numeric_entry(fi.number) {
            return Some(Values::Numeric(data, e));
        }
        meta.sorted_numeric_entry(fi.number)
            .map(|e| Values::Sorted(data, e))
    }

    /// The column's iterator.
    fn present_docs(&self, max_doc: i32) -> Result<PresentDocs<'a>> {
        Ok(match *self {
            Values::Numeric(data, e) => e.present_docs(data, max_doc)?,
            Values::Sorted(data, e) => e.present_docs(data, max_doc)?,
        })
    }

    /// `DocValues.unwrapSingleton` succeeds: at most one value a document.
    fn is_single(&self) -> bool {
        match self {
            Values::Numeric(..) => true,
            Values::Sorted(_, e) => e.addresses.is_none(),
        }
    }

    /// The single value of `doc`, for a singleton column.
    fn value(&self, doc: i32) -> Result<Option<i64>> {
        Ok(match self {
            Values::Numeric(data, e) => doc_values::numeric_value(data, e, doc)?,
            Values::Sorted(data, e) => doc_values::sorted_numeric_values(data, e, doc)?
                .first()
                .copied(),
        })
    }

    fn column(&self) -> Column<'a> {
        match *self {
            Values::Numeric(data, e) => Column::Numeric(NumericReader::new(data, e)),
            Values::Sorted(data, e) => Column::Sorted(SortedNumericReader::new(data, e)),
        }
    }
}

impl Column<'_> {
    /// [`Self::values`] of the document of rank `rank` in the column.
    fn values_at(&mut self, rank: i64, out: &mut Vec<i64>) -> Result<()> {
        out.clear();
        match self {
            Column::Numeric(r) if r.entry().is_dense() => {
                out.extend(r.value(i32::try_from(rank).unwrap_or(-1))?);
            }
            Column::Numeric(r) => out.push(r.value_at_index(rank)?),
            Column::Sorted(r) => r.values_at_rank(rank, out)?,
        }
        Ok(())
    }

    fn values(&mut self, doc: i32, out: &mut Vec<i64>) -> Result<()> {
        out.clear();
        match self {
            Column::Numeric(r) => out.extend(r.value(doc)?),
            Column::Sorted(r) => r.values(doc, out)?,
        }
        Ok(())
    }
}

/// `SortedNumericDocValuesRangeQuery`'s per-document check, applied to the
/// candidates of a counted window: what the doc-values side of an
/// `IndexOrDocValuesQuery` does at its lead's documents, without a scorer
/// per document.
pub(crate) struct DocValuesRangeCheck<'a> {
    column: Column<'a>,
    single: bool,
    buf: Vec<i64>,
    lower: i64,
    upper: i64,
}

impl<'a> DocValuesRangeCheck<'a> {
    pub(crate) fn open(reader: &'a SegmentReader, q: &NumericDocValuesRangeQuery) -> Option<Self> {
        let values = Values::open(reader, &q.field)?;
        Some(Self {
            single: values.is_single(),
            column: values.column(),
            buf: Vec::new(),
            lower: q.lower,
            upper: q.upper,
        })
    }

    /// Clears the bits of `words` (document `base + i` at bit `i`) whose
    /// document has no value in the range.
    pub(crate) fn retain(&mut self, base: i32, words: &mut [u64]) -> Result<()> {
        let (lower, upper) = (self.lower, self.upper);
        for (w, word) in words.iter_mut().enumerate() {
            let mut bits = *word;
            while bits != 0 {
                let b = bits.trailing_zeros();
                bits &= bits - 1;
                let doc = base + (w as i32) * 64 + b as i32;
                let keep = if self.single {
                    match &mut self.column {
                        Column::Numeric(r) => {
                            r.value(doc)?.is_some_and(|v| v >= lower && v <= upper)
                        }
                        Column::Sorted(r) => {
                            r.values(doc, &mut self.buf)?;
                            self.buf.first().is_some_and(|&v| v >= lower && v <= upper)
                        }
                    }
                } else {
                    self.column.values(doc, &mut self.buf)?;
                    self.buf
                        .iter()
                        .find(|&&v| v >= lower)
                        .is_some_and(|&v| v <= upper)
                };
                if !keep {
                    *word &= !(1u64 << b);
                }
            }
        }
        Ok(())
    }
}

/// A two-phase leaf over a column: the approximation is the documents with a
/// value, `matches` asks `accept` about the rank of the one it stands on.
/// `DocValuesRangeIterator`'s shape for a
/// field without a skip index.
struct TwoPhaseDocs<'a, F> {
    doc: i32,
    docs: PresentDocs<'a>,
    accept: F,
    match_cost: f32,
}

impl<F: FnMut(i64) -> Result<bool>> Scorer for TwoPhaseDocs<'_, F> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        let target = self.doc.saturating_add(1);
        self.advance(target)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.doc = self.docs.advance(target)?;
        #[cfg(test)]
        super::sparse_tests::VISITED.with(|v| v.set(v.get().saturating_add(1)));
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        self.docs.cost()
    }
    fn two_phase(&self) -> bool {
        true
    }
    fn matches(&mut self) -> Result<bool> {
        (self.accept)(self.docs.rank())
    }
    fn match_cost(&self) -> f32 {
        self.match_cost
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }
}

/// `SkipBlockRangeIterator.Match`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockMatch {
    /// Every document of the block has a value, and every value is in range.
    Yes,
    /// Every value of the block is in range; a document matches if it has
    /// one.
    YesIfPresent,
    /// The document's value must be checked.
    Maybe,
}

/// `SkipBlockRangeIterator` as the approximation of
/// `DocValuesRangeIterator`'s bulk range iterators: it visits only the
/// skip-index blocks whose value range meets `[min, max]`, and classifies
/// each so `matches` reads a value only where it must.
struct SkipBlockRange<'a, F> {
    skipper: lucene_codecs::doc_values::DocValuesSkipper<'a>,
    min: i64,
    max: i64,
    doc: i32,
    matched: BlockMatch,
    /// `check(doc, presence_only)`: whether `doc` has a value (presence) or
    /// a value in range.
    check: F,
}

impl<'a, F: FnMut(i32, bool) -> Result<bool>> SkipBlockRange<'a, F> {
    fn new(
        skipper: lucene_codecs::doc_values::DocValuesSkipper<'a>,
        min: i64,
        max: i64,
        check: F,
    ) -> Self {
        Self {
            skipper,
            min,
            max,
            doc: -1,
            matched: BlockMatch::Maybe,
            check,
        }
    }

    /// `classifyBlock()`.
    fn classify(&self) -> BlockMatch {
        let s = &self.skipper;
        if s.min_value(0) >= self.min && s.max_value(0) <= self.max {
            if i64::from(s.max_doc_id(0)) - i64::from(s.min_doc_id(0))
                == i64::from(s.doc_count(0)) - 1
            {
                return BlockMatch::Yes;
            }
            return BlockMatch::YesIfPresent;
        }
        BlockMatch::Maybe
    }
}

impl<F: FnMut(i32, bool) -> Result<bool>> Scorer for SkipBlockRange<'_, F> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        let target = self.doc.saturating_add(1);
        self.advance(target)
    }
    /// `SkipBlockRangeIterator.advance`.
    fn advance(&mut self, target: i32) -> Result<i32> {
        if target <= self.skipper.max_doc_id(0) {
            if self.doc > -1 {
                self.doc = target;
                return Ok(target);
            }
        } else {
            self.skipper.advance(target);
        }
        self.skipper.advance_range(self.min, self.max);
        let next = target.max(self.skipper.min_doc_id(0));
        self.matched = if next == NO_MORE_DOCS {
            BlockMatch::Maybe
        } else {
            self.classify()
        };
        self.doc = next;
        Ok(next)
    }
    fn cost(&self) -> i64 {
        i64::from(NO_MORE_DOCS)
    }
    fn two_phase(&self) -> bool {
        true
    }
    /// `BulkBlockRangeIterator.matches`.
    fn matches(&mut self) -> Result<bool> {
        match self.matched {
            BlockMatch::Yes => Ok(true),
            BlockMatch::YesIfPresent => (self.check)(self.doc, true),
            BlockMatch::Maybe => (self.check)(self.doc, false),
        }
    }
    fn match_cost(&self) -> f32 {
        2.0
    }
    /// `DocValuesBlockRangeIterator.docIDRunEnd()` (Lucene 10.6,
    /// branch_10_6, #16307): only a `YES` block proves a run of matches --
    /// `SkipBlockRangeIterator.docIDRunEnd()`, the block extended to every
    /// coarser enclosing `YES` interval; any other block reports none.
    fn two_phase_run_end(&self) -> i32 {
        if self.matched != BlockMatch::Yes {
            return self.doc;
        }
        let s = &self.skipper;
        let mut max_doc = s.max_doc_id(0);
        let mut level = 1;
        while level < s.num_levels()
            && s.min_value(level) >= self.min
            && s.max_value(level) <= self.max
            && i64::from(s.max_doc_id(level)) - i64::from(s.min_doc_id(level))
                == i64::from(s.doc_count(level)) - 1
        {
            max_doc = s.max_doc_id(level);
            level = level.saturating_add(1);
        }
        max_doc.saturating_add(1)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }
}

/// The approximation of a range over a dense single-valued `Adaptive90`
/// field written with per-1024-document statistics
/// ([`lucene_codecs::adaptive_zones`]) and no skip index: it visits only the
/// windows whose `[min, max]` meets the range, and a window inside the range
/// matches whole without reading a value.
struct ZoneRange<'a> {
    stats: NumericReader<'a>,
    values: NumericReader<'a>,
    /// The values of the window starting at `window_start`, once read.
    window: Vec<i64>,
    window_start: i32,
    min: i64,
    max: i64,
    max_doc: i32,
    doc: i32,
    matched: BlockMatch,
}

impl ZoneRange<'_> {
    /// How window `window` meets the range: `None` when it cannot match.
    fn classify(&self, window: i32) -> Result<Option<BlockMatch>> {
        let start = window << ZONE_SHIFT;
        let Some((s, _)) = self.stats.window_stats(start)? else {
            return Ok(Some(BlockMatch::Maybe));
        };
        Ok(if s.max < self.min || s.min > self.max {
            None
        } else if s.min >= self.min && s.max <= self.max {
            Some(BlockMatch::Yes)
        } else {
            Some(BlockMatch::Maybe)
        })
    }
}

impl Scorer for ZoneRange<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        let target = self.doc.saturating_add(1);
        self.advance(target)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.doc == NO_MORE_DOCS {
            return Ok(NO_MORE_DOCS);
        }
        if self.doc > -1
            && target < self.max_doc
            && target < ((self.doc >> ZONE_SHIFT).saturating_add(1) << ZONE_SHIFT)
        {
            self.doc = target.max(self.doc);
            return Ok(self.doc);
        }
        let mut window = target.max(0) >> ZONE_SHIFT;
        while target < self.max_doc && (window << ZONE_SHIFT) < self.max_doc {
            if let Some(m) = self.classify(window)? {
                self.matched = m;
                self.doc = target.max(window << ZONE_SHIFT);
                return Ok(self.doc);
            }
            window += 1;
        }
        self.doc = NO_MORE_DOCS;
        Ok(NO_MORE_DOCS)
    }
    fn cost(&self) -> i64 {
        i64::from(NO_MORE_DOCS)
    }
    fn two_phase(&self) -> bool {
        true
    }
    fn matches(&mut self) -> Result<bool> {
        match self.matched {
            BlockMatch::Yes | BlockMatch::YesIfPresent => Ok(true),
            BlockMatch::Maybe => {
                let start = (self.doc >> ZONE_SHIFT) << ZONE_SHIFT;
                if self.window_start != start {
                    let end = start.saturating_add(1 << ZONE_SHIFT).min(self.max_doc);
                    let window = &mut self.window;
                    window.clear();
                    self.values
                        .for_each_value(start, end, |_, v| window.push(v))?;
                    self.window_start = start;
                }
                let at = usize::try_from(self.doc.saturating_sub(start)).unwrap_or(0);
                Ok(self
                    .window
                    .get(at)
                    .is_some_and(|&v| v >= self.min && v <= self.max))
            }
        }
    }
    fn match_cost(&self) -> f32 {
        2.0
    }
    fn two_phase_run_end(&self) -> i32 {
        if self.matched != BlockMatch::Yes || self.doc == NO_MORE_DOCS {
            return self.doc;
        }
        let mut window = (self.doc >> ZONE_SHIFT).saturating_add(1);
        while (window << ZONE_SHIFT) < self.max_doc {
            if !matches!(self.classify(window), Ok(Some(BlockMatch::Yes))) {
                break;
            }
            window += 1;
        }
        (window << ZONE_SHIFT).min(self.max_doc)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }
}

/// The documents `q` matches in a segment, as a bit set, read straight from
/// a dense single-valued field: a window of an `Adaptive90` field whose
/// statistics put every value in range sets its bits in one run, one whose
/// values all miss is skipped, and the rest are decoded a window at a time.
/// `None` where the scorer tree must answer: a field that is not dense and
/// single-valued, or one a skip index serves better than a full decode
/// (skip index, no statistics).
// ARITH: window starts and document ids below `max_doc`, an `i32`.
#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn dense_range_bits(
    reader: &SegmentReader,
    q: &NumericDocValuesRangeQuery,
) -> Result<Option<FixedBitSet>> {
    if q.lower > q.upper || (q.lower == i64::MIN && q.upper == i64::MAX) {
        return Ok(None);
    }
    let Some(values) = Values::open(reader, &q.field) else {
        return Ok(None);
    };
    let (data, entry) = match &values {
        Values::Numeric(data, e) => (*data, *e),
        Values::Sorted(data, e) if e.addresses.is_none() => (*data, &e.numeric),
        Values::Sorted(..) => return Ok(None),
    };
    if !entry.is_dense() || entry.num_values != i64::from(reader.max_doc) {
        return Ok(None);
    }
    let stats = NumericReader::new(data, entry);
    let zoned = stats.has_window_stats();
    let has_skip = match reader.field_infos().field_by_name(&q.field) {
        Some(fi) => reader.doc_values_skip_index(fi.number)?.is_some(),
        None => false,
    };
    if has_skip && !zoned {
        return Ok(None);
    }
    let max_doc = reader.max_doc;
    let (lo, hi) = (q.lower, q.upper);
    let mut bits = FixedBitSet::new(usize::try_from(max_doc).unwrap_or(0));
    let mut decode = NumericReader::new(data, entry);
    let mut start = 0i32;
    while start < max_doc {
        let end = start.saturating_add(1 << ZONE_SHIFT).min(max_doc);
        let class = if zoned {
            stats.window_stats(start)?.map(|(s, _)| s)
        } else {
            None
        };
        match class {
            Some(s) if s.max < lo || s.min > hi => {}
            Some(s) if s.min >= lo && s.max <= hi => {
                bits.set_range(start as usize, end as usize);
            }
            _ => decode.for_each_value(start, end, |doc, v| {
                // FBS: `for_each_value` yields documents in `[start, end)`,
                // below `max_doc`, the set's length.
                if v >= lo && v <= hi {
                    bits.set(doc as usize);
                }
            })?,
        }
        start = end;
    }
    Ok(Some(bits))
}

fn reader<'a>(ctx: &LeafContext<'a>, what: &str) -> Result<&'a SegmentReader> {
    ctx.reader
        .ok_or_else(|| crate::Error::MissingSegmentReader(what.to_string()))
}

fn constant<'a>(inner: BoxScorer<'a>, boost: f32, mode: Mode) -> Option<BoxScorer<'a>> {
    Some(Box::new(ConstantScorer::new(
        inner,
        boost,
        mode == Mode::TopScores,
    )))
}

/// `SortedNumericDocValuesRangeQuery`: a document matches when one of its
/// values is in `[lower, upper]` -- its values ascend, so the first not
/// below `lower` decides.
pub(crate) fn numeric_range<'a>(
    ctx: &LeafContext<'a>,
    q: &NumericDocValuesRangeQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    // `rewrite`: the whole range is `FieldExistsQuery`, an empty one nothing.
    if q.lower == i64::MIN && q.upper == i64::MAX {
        let exists = Clause::Exists(FieldExistsQuery::new(q.field.clone()));
        return build::build(ctx, &exists, boost, mode, false);
    }
    if q.lower > q.upper {
        return Ok(None);
    }
    let reader = reader(ctx, &q.field)?;
    let Some(values) = Values::open(reader, &q.field) else {
        return Ok(None);
    };
    let (lower, upper) = (q.lower, q.upper);
    let skip_index = match reader.field_infos().field_by_name(&q.field) {
        Some(fi) => reader.doc_values_skip_index(fi.number)?,
        None => None,
    };
    if let Some(index) = skip_index {
        // `docCountIgnoringDeletes`: the skipper's global bounds answer a
        // range that misses every value, or holds every document.
        let skipper = lucene_codecs::doc_values::DocValuesSkipper::new(index);
        if skipper.global_min_value() > upper || skipper.global_max_value() < lower {
            return Ok(None);
        }
        if skipper.global_doc_count() == reader.max_doc
            && skipper.global_min_value() >= lower
            && skipper.global_max_value() <= upper
        {
            let all: BoxScorer<'a> = Box::new(super::leaf::AllDocs::new(reader.max_doc));
            return Ok(constant(all, boost, mode));
        }
        // `DocValuesRangeIterator.forRange` with a skipper.
        let dense = match &values {
            Values::Numeric(data, e) => Some((*data, *e)),
            Values::Sorted(data, e) if e.addresses.is_none() => Some((*data, &e.numeric)),
            Values::Sorted(..) => None,
        }
        .filter(|&(_, e)| e.is_dense() && e.num_values == i64::from(reader.max_doc));
        if let Some((data, entry)) = dense {
            // Every document has one value: a block that may match is read a
            // window at a time, not one document per call.
            let mut values = NumericReader::new(data, entry);
            let mut window: Vec<i64> = Vec::with_capacity(1 << ZONE_SHIFT);
            let mut window_start = -1i32;
            // Documents asked about in the window `probe_start`: a window is
            // decoded once a quarter of it has been, so a filter that asks
            // about a few documents of each keeps its one read per document.
            let mut probe_start = -1i32;
            let mut probes = 0u32;
            let max_doc = reader.max_doc;
            let check = move |doc: i32, presence: bool| -> Result<bool> {
                if presence {
                    return Ok(true);
                }
                let start = (doc >> ZONE_SHIFT) << ZONE_SHIFT;
                if window_start != start {
                    if probe_start != start {
                        probe_start = start;
                        probes = 0;
                    }
                    probes = probes.saturating_add(1);
                    if probes < (1 << ZONE_SHIFT) / 4 {
                        return Ok(values.value(doc)?.is_some_and(|v| v >= lower && v <= upper));
                    }
                    let end = start.saturating_add(1 << ZONE_SHIFT).min(max_doc);
                    window.clear();
                    values.for_each_value(start, end, |_, v| window.push(v))?;
                    window_start = start;
                }
                let at = usize::try_from(doc.saturating_sub(start)).unwrap_or(0);
                Ok(window.get(at).is_some_and(|&v| v >= lower && v <= upper))
            };
            return Ok(constant(
                Box::new(SkipBlockRange::new(skipper, lower, upper, check)),
                boost,
                mode,
            ));
        }
        let mut column = values.column();
        let mut buf = Vec::new();
        let check = move |doc: i32, presence: bool| -> Result<bool> {
            column.values(doc, &mut buf)?;
            if presence {
                return Ok(!buf.is_empty());
            }
            Ok(buf
                .iter()
                .find(|&&v| v >= lower)
                .is_some_and(|&v| v <= upper))
        };
        return Ok(constant(
            Box::new(SkipBlockRange::new(skipper, lower, upper, check)),
            boost,
            mode,
        ));
    }
    let zoned = match &values {
        Values::Numeric(data, e) => Some((*data, *e)),
        Values::Sorted(data, e) if e.addresses.is_none() => Some((*data, &e.numeric)),
        Values::Sorted(..) => None,
    }
    .filter(|&(data, e)| NumericReader::new(data, e).has_window_stats());
    let mut column = values.column();
    let mut buf = Vec::new();
    let accept = move |rank: i64| -> Result<bool> {
        column.values_at(rank, &mut buf)?;
        Ok(buf
            .iter()
            .find(|&&v| v >= lower)
            .is_some_and(|&v| v <= upper))
    };
    if let Some((data, entry)) = zoned {
        return Ok(constant(
            Box::new(ZoneRange {
                stats: NumericReader::new(data, entry),
                values: NumericReader::new(data, entry),
                window: Vec::with_capacity(1 << ZONE_SHIFT),
                window_start: -1,
                min: lower,
                max: upper,
                max_doc: reader.max_doc,
                doc: -1,
                matched: BlockMatch::Maybe,
            }),
            boost,
            mode,
        ));
    }
    Ok(constant(
        Box::new(TwoPhaseDocs {
            doc: -1,
            docs: values.present_docs(reader.max_doc)?,
            accept,
            match_cost: 2.0,
        }),
        boost,
        mode,
    ))
}

/// `IndexSortSortedNumericDocValuesRangeQuery`: on a segment sorted first by
/// the field (an `INT` or `LONG` key over a single-valued column), the
/// matches are one contiguous run found by two binary searches with the
/// sort's comparator; anywhere else, `fallback` -- including a segment with
/// document blocks (`getDocIdSetIteratorOrNull`'s `hasBlocks` check, Lucene
/// 10.6, branch_10_6, #16893 fixing #16886), where only the blocks follow
/// the sort.
pub(crate) fn index_sort_range<'a>(
    ctx: &LeafContext<'a>,
    q: &IndexSortSortedNumericDocValuesRangeQuery,
    boost: f32,
    mode: Mode,
    top_level: bool,
) -> Result<Option<BoxScorer<'a>>> {
    if q.lower == i64::MIN && q.upper == i64::MAX {
        let exists = Clause::Exists(FieldExistsQuery::new(q.field.clone()));
        return build::build(ctx, &exists, boost, mode, false);
    }
    if q.lower > q.upper {
        return Ok(None);
    }
    let fallback = || build::build(ctx, &q.fallback, boost, mode, top_level);
    let Some(reader) = ctx.reader else {
        return fallback();
    };
    if reader.has_blocks() {
        // With blocks only the parent documents are sorted, so the doc values
        // do not follow the doc-ID order and the binary search does not apply.
        return fallback();
    }
    let Some(sort) = reader.index_sort().and_then(|s| s.first()) else {
        return fallback();
    };
    if sort.field != q.field {
        return fallback();
    }
    use lucene_index::segment_info::{IndexSortKind, NumericSortKey};
    let (int, missing) = match &sort.kind {
        IndexSortKind::Numeric(NumericSortKey::Long(m))
        | IndexSortKind::SortedNumeric {
            key: NumericSortKey::Long(m),
            ..
        } => (false, m.unwrap_or(0)),
        IndexSortKind::Numeric(NumericSortKey::Int(m))
        | IndexSortKind::SortedNumeric {
            key: NumericSortKey::Int(m),
            ..
        } => (true, i64::from(m.unwrap_or(0))),
        _ => return fallback(),
    };
    let Some(values) = Values::open(reader, &q.field) else {
        return fallback();
    };
    if !values.is_single() {
        return fallback();
    }
    let reverse = sort.reverse;
    let direction: i32 = if reverse { -1 } else { 1 };
    // `loadComparator(...).compare(doc)`: `direction * compareTop(doc)`,
    // `compareTop` being `Long.compare(topValue, value)` (an `int` compare of
    // `(int) topValue` for an `INT` key), the missing value standing in for a
    // document without one.
    let compare = |top: i64, doc: i32| -> Result<i32> {
        let v = values.value(doc)?.unwrap_or(missing);
        let ord = if int {
            (top as i32).cmp(&(v as i32))
        } else {
            top.cmp(&v)
        };
        Ok(direction * ord as i32)
    };
    let (lower, upper) = if reverse {
        (q.upper, q.lower)
    } else {
        (q.lower, q.upper)
    };
    let max_doc = reader.max_doc;
    let (mut low, mut high) = (0i32, max_doc - 1);
    while low <= high {
        let mid = ((low + high) as u32 >> 1) as i32;
        if compare(lower, mid)? <= 0 {
            high = mid - 1;
        } else {
            low = mid + 1;
        }
    }
    let first = high + 1;
    let (mut low, mut high) = (first, max_doc - 1);
    while low <= high {
        let mid = ((low + high) as u32 >> 1) as i32;
        if compare(upper, mid)? < 0 {
            high = mid - 1;
        } else {
            low = mid + 1;
        }
    }
    let last = high + 1;
    if first == last {
        return Ok(None);
    }
    // `denseRange` when a document without a value cannot sort inside the
    // run; `sparseRange` (the documents with a value) otherwise.
    let dense = missing < q.lower || missing > q.upper;
    if dense {
        return Ok(constant(
            Box::new(DocRange {
                doc: -1,
                min: first,
                max: last,
            }),
            boost,
            mode,
        ));
    }
    let mut docs = Vec::new();
    for doc in first..last {
        if values.value(doc)?.is_some() {
            docs.push(doc);
        }
    }
    if docs.is_empty() {
        return Ok(None);
    }
    Ok(constant(
        Box::new(DocList::new(docs, Vec::new())),
        boost,
        mode,
    ))
}

/// Every document in `min..max` (`min < max`) as a constant-scored leaf.
pub(crate) fn doc_range<'a>(min: i32, max: i32, boost: f32, mode: Mode) -> Option<BoxScorer<'a>> {
    constant(Box::new(DocRange { doc: -1, min, max }), boost, mode)
}

/// The documents of `bits` in `min..max` (`min < max`) as a constant-scored
/// leaf: a segment of document blocks' parents in a run of whole blocks.
pub(crate) fn bits_range<'a>(
    bits: &'a FixedBitSet,
    min: i32,
    max: i32,
    boost: f32,
    mode: Mode,
) -> Option<BoxScorer<'a>> {
    let cost = bits.cardinality_range(min as usize, max as usize) as i64;
    if cost == 0 {
        return None;
    }
    constant(
        Box::new(BitsRange {
            bits,
            doc: -1,
            min,
            max,
            cost,
        }),
        boost,
        mode,
    )
}

/// [`bits_range`]'s iterator.
struct BitsRange<'a> {
    bits: &'a FixedBitSet,
    doc: i32,
    min: i32,
    max: i32,
    cost: i64,
}

impl Scorer for BitsRange<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc.saturating_add(1))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        let from = target.max(self.min);
        self.doc = if from >= self.max {
            NO_MORE_DOCS
        } else {
            self.bits
                .next_set_bit_in_range(from as usize, self.max as usize)
                .map_or(NO_MORE_DOCS, |d| d as i32)
        };
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        self.cost
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }
    fn contains(&self, doc: i32) -> Option<bool> {
        Some((self.min..self.max).contains(&doc) && self.bits.get_doc(doc))
    }
}

/// `DocIdSetIterator.range(min, max)`: every document in `min..max`
/// (`min < max`).
struct DocRange {
    doc: i32,
    min: i32,
    max: i32,
}

impl Scorer for DocRange {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc.saturating_add(1))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.doc = if target >= self.max {
            NO_MORE_DOCS
        } else {
            target.max(self.min)
        };
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        i64::from(self.max) - i64::from(self.min)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(0.0)
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(0.0)
    }
    fn contains(&self, doc: i32) -> Option<bool> {
        Some((self.min..self.max).contains(&doc))
    }
    /// The range's own end: every document to `max` matches.
    fn doc_id_run_end(&self) -> i32 {
        self.max
    }
}

/// The documents `docs` (unsorted, possibly repeated) as a constant-scored
/// leaf: a bit set when dense, a list otherwise (`DocIdSetBuilder`).
///
/// No matching document still gives a scorer: Lucene's supplier exists once
/// the segment's points overlap the query's bounds ([`disjoint`]), and a
/// boolean counts its clauses by supplier (`BooleanWeight.scorerSupplier`
/// turns `minimumNumberShouldMatch` optional clauses into required ones).
fn doc_set<'a>(docs: Vec<i32>, max_doc: i32, boost: f32, mode: Mode) -> Option<BoxScorer<'a>> {
    constant(RangeDocs::Docs(docs).into_scorer(max_doc), boost, mode)
}

/// A point range's matches over one segment, before deletions.
pub(crate) enum RangeDocs {
    /// Unsorted, possibly repeated doc ids (a sparse result).
    Docs(Vec<i32>),
    /// The matching documents as a set of `maxDoc` bits, and how many.
    Bits(FixedBitSet, i64),
    /// A set kept for another walk of the same range ([`reusing_ranges`]).
    Shared(std::sync::Arc<super::cache::CachedSet>),
}

impl RangeDocs {
    /// Whether nothing matched.
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            RangeDocs::Docs(d) => d.is_empty(),
            RangeDocs::Bits(_, n) => *n == 0,
            RangeDocs::Shared(set) => match &**set {
                super::cache::CachedSet::Bits { cardinality, .. } => *cardinality == 0,
                super::cache::CachedSet::Docs(d) => d.is_empty(),
            },
        }
    }

    /// The matches as a scorer's iterator: the set as it is, or the doc ids
    /// as `DocIdSetBuilder` keeps them (a bit set past `maxDoc / 128`, a
    /// sorted list below).
    pub(crate) fn into_scorer<'a>(self, max_doc: i32) -> BoxScorer<'a> {
        let bits_scorer = |bits, cardinality| -> BoxScorer<'a> {
            Box::new(super::cache::CachedScorer::new(std::sync::Arc::new(
                super::cache::CachedSet::Bits { bits, cardinality },
            )))
        };
        match self {
            RangeDocs::Bits(bits, n) => bits_scorer(bits, n),
            RangeDocs::Shared(set) => Box::new(super::cache::CachedScorer::new(set)),
            RangeDocs::Docs(mut docs) => {
                let len = usize::try_from(max_doc).unwrap_or(0);
                if docs.len() > len / 128 {
                    let mut bits =
                        crate::bit_set_pool::take(len).unwrap_or_else(|| FixedBitSet::new(len));
                    let mut cardinality = 0i64;
                    for &d in &docs {
                        if let Ok(i) = usize::try_from(d) {
                            // FBS: a BKD walk only returns doc ids below
                            // `maxDoc`; `i < len` holds by construction.
                            if i < len && !bits.get_and_set(i) {
                                cardinality += 1;
                            }
                        }
                    }
                    bits_scorer(bits, cardinality)
                } else {
                    lucene_util::doc_id_sort::sort_dedup_doc_ids(&mut docs);
                    Box::new(DocList::new(docs, Vec::new()))
                }
            }
        }
    }
}

/// `PointRangeQuery`'s scorer supplier's walk: the documents of segment
/// field `number` (`info`) with a point inside `[lower, upper]`.
///
/// - A dense single-valued field (`docCount == maxDoc == size`) whose
///   estimated match count passes half the segment starts from every
///   document and clears the ones whose point is outside the box
///   (`getInverseIntersectVisitor`), walking the cells outside the box
///   rather than the larger set inside it.
/// - An estimate past `maxDoc / 128` (`DocIdSetBuilder`'s bit-set threshold)
///   sets the matches straight into a bit set, counting them as it goes.
/// - Anything smaller collects doc ids.
pub(crate) fn range_docs(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    info: &lucene_codecs::points::PointsField,
    max_doc: i32,
    lower: &[u8],
    upper: &[u8],
) -> Result<RangeDocs> {
    let key = RangeKey {
        points: std::ptr::from_ref(points).addr(),
        number,
        max_doc,
        lower: lower.to_vec(),
        upper: upper.to_vec(),
    };
    let reuse = RANGE_REUSE.with_borrow_mut(|kept| {
        let kept = kept.as_mut()?;
        let at = kept.iter().position(|(k, _)| *k == key);
        Some(at.map(|i| kept.swap_remove(i).1))
    });
    if let Some(Some(docs)) = reuse {
        return Ok(docs);
    }
    #[cfg(test)]
    RANGE_WALKS.with(|n| n.set(n.get() + 1));
    let docs = if let Some(words) = dense_range_words(points, number, info, max_doc, lower, upper)?
    {
        bits_with_cardinality(words, max_doc as usize)
    } else {
        RangeDocs::Docs(points.reader.range_query(number, lower, upper)?)
    };
    if reuse.is_none() {
        return Ok(docs);
    }
    // Shared, not copied: the count may never come back for it.
    let (docs, kept) = match docs {
        RangeDocs::Bits(bits, cardinality) => {
            let set = std::sync::Arc::new(super::cache::CachedSet::Bits { bits, cardinality });
            (RangeDocs::Shared(set.clone()), RangeDocs::Shared(set))
        }
        RangeDocs::Docs(list) => (RangeDocs::Docs(list.clone()), RangeDocs::Docs(list)),
        shared @ RangeDocs::Shared(_) => return Ok(shared),
    };
    RANGE_REUSE.with_borrow_mut(|k| {
        if let Some(k) = k.as_mut() {
            k.push((key, kept));
        }
    });
    Ok(docs)
}

/// A walked range, told apart by segment points, field and bounds.
#[derive(PartialEq, Eq)]
struct RangeKey {
    points: usize,
    number: i32,
    max_doc: i32,
    lower: Vec<u8>,
    upper: Vec<u8>,
}

std::thread_local! {
    /// The ranges walked under [`reusing_ranges`], each kept for one more use.
    static RANGE_REUSE: std::cell::RefCell<Option<Vec<(RangeKey, RangeDocs)>>> =
        const { std::cell::RefCell::new(None) };
}

/// Whether `query` holds a point range anywhere.
pub(crate) fn has_points_range(query: &crate::query::BooleanQuery) -> bool {
    fn holds(c: &crate::query::Clause) -> bool {
        match c {
            crate::query::Clause::PointsRange(_) => true,
            crate::query::Clause::Boolean(b) => has_points_range(b),
            crate::query::Clause::Boost(b) => holds(&b.inner),
            crate::query::Clause::ConstantScore(c) => holds(&c.inner),
            _ => false,
        }
    }
    query
        .must
        .iter()
        .chain(&query.filter)
        .chain(&query.should)
        .chain(&query.must_not)
        .any(holds)
}

/// Runs `f` with every point range it walks on this thread kept for one
/// later walk of the same segment, field and bounds: a search whose exact
/// total is counted apart from the ranking walks each range once, as
/// Lucene's single pass does, instead of once per pass.
pub(crate) fn reusing_ranges<T>(f: impl FnOnce() -> T) -> T {
    struct Scope(bool);
    impl Drop for Scope {
        fn drop(&mut self) {
            if self.0 {
                RANGE_REUSE.with_borrow_mut(|kept| *kept = None);
            }
        }
    }
    let _scope = Scope(RANGE_REUSE.with_borrow_mut(|kept| {
        let outer = kept.is_none();
        if outer {
            *kept = Some(Vec::new());
        }
        outer
    }));
    f()
}

/// A small range supplies candidate IDs. The other clause must explicitly
/// promise equivalent index and numeric doc-values membership. A plain point
/// query need not agree with doc values, even on a field with the same name.
pub(crate) fn probe_range(
    seg: &crate::multi_segment::OpenSegment<'_>,
    number: i32,
    lower: &[u8],
    upper: &[u8],
    mut other: &Clause,
    exclude: bool,
) -> Result<Option<u64>> {
    let (Some(points), Some(reader), Some(max)) = (seg.points, seg.reader, seg.max_doc) else {
        return Ok(None);
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(None);
    };
    // BKD order need not be doc order. One point per indexed document
    // eliminates the need for a sort or a segment-sized deduplication mask.
    if info.point_count != i64::from(info.doc_count) {
        return Ok(None);
    }
    let query = loop {
        match other {
            Clause::Boost(b) => other = &b.inner,
            Clause::ConstantScore(c) => other = &c.inner,
            Clause::Extended(e) => {
                let ExtendedQuery::IndexOrDocValues(q) = &**e else {
                    return Ok(None);
                };
                let Clause::Extended(dv) = &*q.dv_query else {
                    return Ok(None);
                };
                let ExtendedQuery::NumericDocValuesRange(range) = &**dv else {
                    return Ok(None);
                };
                break range;
            }
            _ => return Ok(None),
        }
    };
    let (data, entry) = match Values::open(reader, &query.field) {
        Some(Values::Numeric(data, e)) => (data, e),
        Some(Values::Sorted(data, e)) if e.addresses.is_none() => (data, &e.numeric),
        _ => return Ok(None),
    };
    if !entry.is_dense() || entry.num_values != i64::from(max) {
        return Ok(None);
    }
    let mut values = NumericReader::new(data, entry);
    struct Candidates {
        matcher: lucene_codecs::points::RangeMatcher,
        docs: smallvec::SmallVec<[i32; 128]>,
    }
    impl IntersectVisitor for Candidates {
        fn compare(&mut self, lo: &[u8], hi: &[u8]) -> Relation {
            self.matcher.compare(lo, hi)
        }
        fn visit(&mut self, doc: i32) {
            self.docs.push(doc);
        }
        fn visit_many(&mut self, docs: &[i32]) {
            self.docs.extend_from_slice(docs);
        }
        fn visit_with_value(&mut self, doc: i32, value: &[u8]) {
            if self.matcher.matches(value) {
                self.visit(doc);
            }
        }
        fn visit_run(&mut self, docs: &[i32], value: &[u8]) {
            if self.matcher.matches(value) {
                self.visit_many(docs);
            }
        }
        fn visit_doc_byte_suffixes(
            &mut self,
            docs: &[i32],
            prefix: &[u8],
            suffixes: &[u8],
        ) -> bool {
            let Some((lo, hi)) = self.matcher.byte_suffix_bounds(prefix) else {
                return false;
            };
            if lo <= hi {
                lucene_util::simd::byte_range::visit(docs, suffixes, lo, hi, false, |doc| {
                    self.visit(doc)
                });
            }
            true
        }
    }
    let mut candidates = Candidates {
        matcher: points.reader.range_matcher(number, lower, upper)?,
        docs: smallvec::SmallVec::new(),
    };
    with_point_scratch(info, |scratch| {
        points.reader.intersect_in(number, &mut candidates, scratch)
    })?;
    let mut total = 0u64;
    for chunk in candidates.docs.chunks(1024) {
        lucene_util::memory::checkpoint()?;
        for &doc in chunk {
            if doc < 0 || doc >= max || seg.live_docs.is_some_and(|live| !live.get_doc(doc)) {
                continue;
            }
            let hit = values
                .value(doc)?
                .is_some_and(|v| query.lower <= v && v <= query.upper);
            total += u64::from(hit != exclude);
        }
    }
    Ok(Some(total))
}

/// Only materialize a dense range. A sparse count can fall back without
/// walking the matching leaves twice. Intersections need no cardinality yet.
pub(crate) fn dense_range_words(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    info: &lucene_codecs::points::PointsField,
    max_doc: i32,
    lower: &[u8],
    upper: &[u8],
) -> Result<Option<Vec<u64>>> {
    let len = usize::try_from(max_doc).unwrap_or(0);
    if len == 0 {
        return Ok(None);
    }
    let estimate = points
        .reader
        .estimate_range_point_count(number, lower, upper)?;
    if estimate <= i64::from(max_doc >> 7) {
        return Ok(None);
    }
    materialize_range(points, number, info, max_doc, lower, upper, estimate, None).map(Some)
}

// A fixed depth keeps the cache independent of query bounds and cardinality.
// Sixteen masks cost two bytes per document. Only dense, repeated fields
// reach this path, under the segment and process decoded-column budgets.
const BLOCKS: usize = 16;

fn build_blocks(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    len: usize,
) -> Result<super::cache::SortColumn> {
    let mut nodes = vec![points.reader.point_tree(number)?];
    while nodes.len() < BLOCKS {
        let mut children = Vec::with_capacity(BLOCKS);
        for node in &nodes {
            let Some((left, right)) = points.reader.point_tree_children(node)? else {
                // An incomplete level cannot serve any of the block lookups.
                return Ok(super::cache::SortColumn::PointBlocks(Vec::new()));
            };
            children.extend([left, right]);
        }
        nodes = children;
    }
    struct Fill<'a>(&'a mut [u64]);
    impl IntersectVisitor for Fill<'_> {
        fn compare(&mut self, _: &[u8], _: &[u8]) -> Relation {
            Relation::CellInsideQuery
        }
        fn accepts_unordered_ids(&self) -> bool {
            true
        }
        #[inline]
        fn visit(&mut self, id: i32) {
            let i = id as u32 as usize;
            if let Some(word) = self.0.get_mut(i >> 6) {
                *word |= 1u64 << (i & 63);
            }
        }
        fn visit_many(&mut self, ids: &[i32]) {
            lucene_util::fixed_bit_set::update_bits::<false>(self.0, ids);
        }
        fn visit_with_value(&mut self, id: i32, _: &[u8]) {
            self.visit(id);
        }
    }
    let n = lucene_util::fixed_bit_set::bits2words(len);
    let mut blocks = vec![0u64; n * BLOCKS];
    for (node, block) in nodes.iter().zip(blocks.chunks_exact_mut(n)) {
        lucene_util::memory::checkpoint()?;
        points.reader.visit_doc_ids(node, &mut Fill(block))?;
    }
    Ok(super::cache::SortColumn::PointBlocks(blocks))
}

/// Whether [`materialize_range`] reads field `number`'s BKD block masks
/// from the segment's cache: the range then costs little whatever it
/// matches.
pub(crate) fn range_blocks_cached(
    cache: Option<&crate::SegmentQueryCache>,
    number: i32,
    max_doc: i32,
) -> bool {
    cache.is_some_and(|c| c.has_sort_column(&blocks_key(number, max_doc)))
}

fn blocks_key(number: i32, max_doc: i32) -> String {
    format!("bkd-blocks:{number}:{max_doc}")
}

/// Use the estimate already gathered during Boolean planning. Repeating
/// the BKD estimate here would walk the same boundary cells twice.
#[allow(clippy::too_many_arguments)]
pub(crate) fn materialize_range(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    info: &lucene_codecs::points::PointsField,
    max_doc: i32,
    lower: &[u8],
    upper: &[u8],
    estimate: i64,
    cache: Option<&crate::SegmentQueryCache>,
) -> Result<Vec<u64>> {
    let len = usize::try_from(max_doc).unwrap_or(0);
    let single_valued = info.doc_count == max_doc && i64::from(info.doc_count) == info.point_count;
    let inverse = single_valued && estimate > i64::from(max_doc / 2);
    let work = if inverse {
        i64::from(max_doc).saturating_sub(estimate)
    } else {
        estimate
    };
    let blocks = match cache {
        Some(c)
            if single_valued
                && info.num_leaves >= BLOCKS as i32
                && work >= i64::from(max_doc >> 4) =>
        {
            let bytes = lucene_util::fixed_bit_set::bits2words(len) * BLOCKS * 8;
            c.sized_sort_column(&blocks_key(number, max_doc), max_doc, bytes, &mut || {
                build_blocks(points, number, len)
            })?
        }
        _ => None,
    };
    if !inverse {
        return forward_with_blocks(points, number, info, len, lower, upper, blocks);
    }
    let matcher = points.reader.range_matcher(number, lower, upper)?;
    let words = crate::bit_set_pool::take(len)
        .map(FixedBitSet::into_words)
        .unwrap_or_else(|| vec![0u64; lucene_util::fixed_bit_set::bits2words(len)]);

    let mut v = BitsRangeVisitor::<true> {
        blocks,
        matcher,
        words,
        len,
    };
    v.words.fill(u64::MAX);
    if let Some(last) = v.words.last_mut() {
        *last &= tail_mask(len);
    }
    with_point_scratch(info, |scratch| {
        points.reader.intersect_in(number, &mut v, scratch)
    })?;
    Ok(v.finish())
}

// Take the buffers out of TLS while walking. Nested searches get their own
// scratch. Retain only ordinary one-dimensional leaves between requests.
fn with_point_scratch<T>(
    info: &lucene_codecs::points::PointsField,
    walk: impl FnOnce(&mut lucene_codecs::points::PointsScratch) -> T,
) -> T {
    use lucene_codecs::points::PointsScratch;
    thread_local! {
        static SCRATCH: std::cell::Cell<PointsScratch> = std::cell::Cell::default();
    }
    if info.num_dims != 1 || info.bytes_per_dim > 8 || info.max_points_in_leaf_node > 1024 {
        return walk(&mut PointsScratch::default());
    }
    SCRATCH.with(|slot| {
        let mut scratch = slot.take();
        let result = walk(&mut scratch);
        slot.set(scratch);
        result
    })
}

pub(crate) fn forward_range_words(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    info: &lucene_codecs::points::PointsField,
    len: usize,
    lower: &[u8],
    upper: &[u8],
) -> Result<Vec<u64>> {
    forward_with_blocks(points, number, info, len, lower, upper, None)
}

fn forward_with_blocks(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    info: &lucene_codecs::points::PointsField,
    len: usize,
    lower: &[u8],
    upper: &[u8],
    blocks: Option<std::sync::Arc<super::cache::SortColumn>>,
) -> Result<Vec<u64>> {
    let matcher = points.reader.range_matcher(number, lower, upper)?;
    let words = crate::bit_set_pool::take(len)
        .map(FixedBitSet::into_words)
        .unwrap_or_else(|| vec![0u64; lucene_util::fixed_bit_set::bits2words(len)]);

    let mut v = BitsRangeVisitor::<false> {
        blocks,
        matcher,
        words,
        len,
    };
    with_point_scratch(info, |scratch| {
        points.reader.intersect_in(number, &mut v, scratch)
    })?;
    Ok(v.finish())
}

/// The largest segment the wide-range path sets a temporary bit per document for (1 MiB).
const MASKED_BITS_MAX_DOCS: usize = 1 << 23;

/// Count visible documents, including those in cells wholly inside the
/// range. A cell's point count alone says nothing about its visibility.
pub(crate) fn masked_long_count(
    points: &crate::points_query::PointsInput<'_>,
    live: &FixedBitSet,
    field: &str,
    lower: &[u8; 8],
    upper: &[u8; 8],
) -> Result<Option<u64>> {
    let Some(number) = points.field_number(field) else {
        return Ok(Some(0));
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(Some(0));
    };
    if info.num_dims != 1 || info.bytes_per_dim != 8 {
        return Ok(None);
    }
    if disjoint(info, lower, upper, 1, 8) {
        return Ok(Some(0));
    }
    if info.point_count != i64::from(info.doc_count) {
        // Deduplicate repeated values, bounding the temporary set to 32 KiB.
        if live.len() > 262144 {
            return Ok(None);
        }
        let words = forward_range_words(points, number, info, live.len(), lower, upper)?;
        let bits = FixedBitSet::from_words(words, live.len());
        let count = FixedBitSet::intersection_count(live, &bits);
        crate::bit_set_pool::give(bits);
        return Ok(Some(count as u64));
    }
    struct Visible<'a> {
        live: &'a FixedBitSet,
        matcher: lucene_codecs::points::RangeMatcher,
        n: u64,
    }
    impl IntersectVisitor for Visible<'_> {
        fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
            self.matcher.compare(min, max)
        }
        fn visit(&mut self, doc: i32) {
            self.n = self.n.saturating_add(u64::from(self.live.get_doc(doc)));
        }
        // An inside leaf of consecutive ids (values indexed in doc order,
        // such as a timestamp) is one popcount over the live words.
        fn visit_range(&mut self, start: i32, count: usize) -> bool {
            let Ok(from) = usize::try_from(start) else {
                return false;
            };
            let to = from.saturating_add(count);
            if to > self.live.len() {
                return false;
            }
            let visible = self.live.cardinality_range(from, to);
            self.n = self.n.saturating_add(visible as u64);
            true
        }
        // An inside leaf stored as a bit set: AND it with the live words.
        fn visit_bitset(&mut self, words: &[u64], base: i32, _count: usize) -> bool {
            let Ok(base) = usize::try_from(base) else {
                return false;
            };
            // Every id must be a document of this segment; otherwise let the
            // walk hand them over one by one.
            let span = words.len().saturating_mul(64);
            if base.saturating_add(span) > self.live.len().saturating_add(63) {
                return false;
            }
            let live = self.live.words();
            let shift = base & 63;
            let first = base >> 6;
            let mut visible = 0u64;
            for (i, &w) in words.iter().enumerate() {
                if w == 0 {
                    continue;
                }
                let at = first.saturating_add(i);
                // Live bits base+64i .. base+64i+63, which straddle two words
                // unless the base is word aligned.
                let lo = live.get(at).copied().unwrap_or(0);
                let mask = if shift == 0 {
                    lo
                } else {
                    let hi = live.get(at.saturating_add(1)).copied().unwrap_or(0);
                    (lo >> shift) | (hi << (64 - shift))
                };
                visible = visible.saturating_add(u64::from((w & mask).count_ones()));
            }
            self.n = self.n.saturating_add(visible);
            true
        }
        fn visit_doc_byte_suffixes(
            &mut self,
            docs: &[i32],
            prefix: &[u8],
            suffixes: &[u8],
        ) -> bool {
            let Some((lo, hi)) = self.matcher.byte_suffix_bounds(prefix) else {
                return false;
            };
            if lo <= hi {
                lucene_util::simd::byte_range::visit(docs, suffixes, lo, hi, false, |doc| {
                    self.visit(doc)
                });
            }
            true
        }
        fn visit_run(&mut self, docs: &[i32], value: &[u8]) {
            if self.matcher.matches(value) {
                self.visit_many(docs);
            }
        }
        fn visit_with_value(&mut self, doc: i32, value: &[u8]) {
            if self.matcher.matches(value) {
                self.visit(doc);
            }
        }
    }
    // Wide ranges: setting bits and one AND-popcount against the live words
    // costs less per document than a live lookup per visited id.
    if live.len() <= MASKED_BITS_MAX_DOCS {
        let estimate = points
            .reader
            .estimate_range_point_count(number, lower, upper)?;
        if estimate.saturating_mul(8) > i64::try_from(live.len()).unwrap_or(i64::MAX) {
            let max_doc = i32::try_from(live.len()).unwrap_or(i32::MAX);
            // Clears the non-matching documents instead when most match.
            let Some(words) = dense_range_words(points, number, info, max_doc, lower, upper)?
            else {
                return Ok(None);
            };
            let bits = FixedBitSet::from_words(words, live.len());
            let count = FixedBitSet::intersection_count(live, &bits);
            crate::bit_set_pool::give(bits);
            return Ok(Some(count as u64));
        }
    }
    let matcher = points.reader.range_matcher(number, lower, upper)?;
    if usize::try_from(info.doc_count).ok() == Some(live.len())
        && matcher.compare(&info.min_packed_value, &info.max_packed_value)
            == Relation::CellInsideQuery
    {
        return Ok(Some(live.cardinality() as u64));
    }
    let mut v = Visible {
        live,
        matcher,
        n: 0,
    };
    with_point_scratch(info, |scratch| {
        points.reader.intersect_in(number, &mut v, scratch)
    })?;
    Ok(Some(v.n))
}

/// `PointRangeQuery`'s `Weight.count` on a segment without deletions, the
/// caller's check: no match when the segment has no points for the field or
/// its points miss the box, the field's `docCount` when they all fall
/// inside it, and for a one-dimension single-valued field (`docCount ==
/// size`) the points inside counted off the tree (`pointCount`: inside
/// cells by their size, only the crossing leaves read). `None` -- iterate --
/// for anything else, including a field of another shape than the box's,
/// which the scorer reports.
pub(crate) fn point_range_count(
    points: &crate::points_query::PointsInput<'_>,
    field: &str,
    lower: &[u8],
    upper: &[u8],
    num_dims: usize,
    bytes_per_dim: usize,
) -> Result<Option<u64>> {
    let Some(number) = points.field_number(field) else {
        return Ok(Some(0));
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(Some(0));
    };
    if usize::try_from(info.num_index_dims).ok() != Some(num_dims)
        || usize::try_from(info.bytes_per_dim).ok() != Some(bytes_per_dim)
        || lower.len() != num_dims * bytes_per_dim
        || upper.len() != num_dims * bytes_per_dim
    {
        return Ok(None);
    }
    if disjoint(info, lower, upper, num_dims, bytes_per_dim) {
        return Ok(Some(0));
    }
    let matcher = points.reader.range_matcher(number, lower, upper)?;
    if matcher.compare(&info.min_packed_value, &info.max_packed_value) == Relation::CellInsideQuery
    {
        return Ok(Some(u64::try_from(info.doc_count).unwrap_or(0)));
    }
    // A point that stores more than it indexes is iterated: `count_points`
    // walks fields of one stored dimension.
    if info.num_dims != 1 || i64::from(info.doc_count) != info.point_count {
        return Ok(None);
    }
    struct Count {
        matcher: lucene_codecs::points::RangeMatcher,
        n: u64,
    }
    impl IntersectVisitor for Count {
        fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
            self.matcher.compare(min_packed, max_packed)
        }
        fn visit(&mut self, _doc_id: i32) {
            self.n += 1;
        }
        fn visit_many(&mut self, doc_ids: &[i32]) {
            self.n += doc_ids.len() as u64;
        }
        fn visit_byte_suffixes(&mut self, prefix: &[u8], suffixes: &[u8]) -> bool {
            let Some(n) = self.matcher.count_byte_suffixes(prefix, suffixes) else {
                return false;
            };
            self.n = self.n.saturating_add(n as u64);
            true
        }
        fn visit_run(&mut self, docs: &[i32], value: &[u8]) {
            if self.matcher.matches(value) {
                self.n = self.n.saturating_add(docs.len() as u64);
            }
        }
        fn visit_with_value(&mut self, _doc_id: i32, packed_value: &[u8]) {
            if self.matcher.matches(packed_value) {
                self.n += 1;
            }
        }
    }
    let mut v = Count { matcher, n: 0 };
    let inside = with_point_scratch(info, |scratch| {
        points.reader.count_points_in(number, &mut v, scratch)
    })?;
    Ok(Some(v.n.saturating_add(u64::try_from(inside).unwrap_or(0))))
}

/// The bits of the last word of a `len`-bit set that are inside it.
fn tail_mask(len: usize) -> u64 {
    match len & 63 {
        0 => u64::MAX,
        r => (1u64 << r) - 1,
    }
}

#[cfg(test)]
thread_local! {
    /// How many times [`range_docs`] walked a field's tree on this thread,
    /// for tests.
    pub(crate) static RANGE_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The set a range walk filled and how many documents it holds, counted
/// once over its words rather than bit by bit as the walk sets them.
fn bits_with_cardinality(words: Vec<u64>, len: usize) -> RangeDocs {
    let bits = FixedBitSet::from_words(words, len);
    let n = i64::try_from(bits.cardinality()).unwrap_or(i64::MAX);
    RangeDocs::Bits(bits, n)
}

/// A point range's visitor over a set's words. `INVERSE == false` sets every
/// matching document; `INVERSE == true` starts from a full set, walks the
/// cells outside the box and clears every document with a point outside
/// it. Doc ids at or past `len` are ignored.
struct BitsRangeVisitor<const INVERSE: bool> {
    blocks: Option<std::sync::Arc<super::cache::SortColumn>>,
    matcher: lucene_codecs::points::RangeMatcher,
    words: Vec<u64>,
    len: usize,
}

#[cfg(test)]
crate::work_budget::counter!(POINT_COMPARISONS);

impl<const INVERSE: bool> BitsRangeVisitor<INVERSE> {
    // Whole-leaf writes bounds-check the word once. Mask padding once
    // at the end in case a corrupt ID landed in the last partial word.
    fn finish(mut self) -> Vec<u64> {
        if !INVERSE {
            if let Some(last) = self.words.last_mut() {
                *last &= tail_mask(self.len);
            }
        }
        self.words
    }

    /// Applies `mask` to word `w`: sets its bits, or clears them.
    #[inline(always)]
    fn apply(&mut self, w: usize, mask: u64) {
        if let Some(word) = self.words.get_mut(w) {
            if INVERSE {
                *word &= !mask;
            } else {
                *word |= mask;
            }
        }
    }

    #[inline(always)]
    fn doc(&mut self, doc_id: i32) {
        let i = doc_id as u32 as usize;
        if i < self.len {
            self.apply(i >> 6, 1u64 << (i & 63));
        }
    }
}

impl<const INVERSE: bool> IntersectVisitor for BitsRangeVisitor<INVERSE> {
    fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        let r = self.matcher.compare(min_packed, max_packed);
        if INVERSE {
            match r {
                Relation::CellInsideQuery => Relation::CellOutsideQuery,
                Relation::CellOutsideQuery => Relation::CellInsideQuery,
                Relation::CellCrossesQuery => Relation::CellCrossesQuery,
            }
        } else {
            r
        }
    }

    fn visit_inside_node(&mut self, node_id: i32) -> bool {
        let Some(super::cache::SortColumn::PointBlocks(blocks)) = self.blocks.as_deref() else {
            return false;
        };
        let node = node_id as usize;
        if blocks.is_empty() || !(1..2 * BLOCKS).contains(&node) {
            return false;
        }
        // At depth d, each node covers BLOCKS / 2^d consecutive blocks.
        let first = node.next_power_of_two();
        let level = if node == first { first } else { first >> 1 };
        let width = BLOCKS / level;
        let start = (node - level) * width;
        let n = self.words.len();
        for block in blocks[start * n..(start + width) * n].chunks_exact(n) {
            for (word, mask) in self.words.iter_mut().zip(block) {
                if INVERSE {
                    *word &= !mask;
                } else {
                    *word |= mask;
                }
            }
        }
        true
    }

    fn accepts_unordered_ids(&self) -> bool {
        true
    }

    #[inline]
    fn visit(&mut self, doc_id: i32) {
        let i = doc_id as u32 as usize;
        self.apply(i >> 6, 1u64 << (i & 63));
    }

    fn visit_many(&mut self, doc_ids: &[i32]) {
        lucene_util::fixed_bit_set::update_bits::<INVERSE>(&mut self.words, doc_ids);
    }

    fn visit_range(&mut self, start: i32, count: usize) -> bool {
        let from = usize::try_from(start).unwrap_or(usize::MAX).min(self.len);
        let to = from.saturating_add(count).min(self.len);
        if from >= to {
            return true;
        }
        let (fw, tw) = (from >> 6, (to - 1) >> 6);
        let head = u64::MAX << (from & 63);
        let tail = u64::MAX >> (63 - ((to - 1) & 63));
        if fw == tw {
            self.apply(fw, head & tail);
            return true;
        }
        self.apply(fw, head);
        for w in fw + 1..tw {
            self.apply(w, u64::MAX);
        }
        self.apply(tw, tail);
        true
    }

    fn visit_bitset(&mut self, words: &[u64], base: i32, _count: usize) -> bool {
        let base = base as u32 as usize;
        if base & 63 != 0 {
            for (i, &word) in words.iter().enumerate() {
                let mut w = word;
                while w != 0 {
                    let d = base + i * 64 + w.trailing_zeros() as usize;
                    if d < self.len {
                        self.apply(d >> 6, 1u64 << (d & 63));
                    }
                    w &= w - 1;
                }
            }
            return true;
        }
        let last = (self.len - 1) >> 6;
        let tail = tail_mask(self.len);
        for (i, &word) in words.iter().enumerate() {
            let w = (base >> 6) + i;
            if w > last {
                break;
            }
            self.apply(w, if w == last { word & tail } else { word });
        }
        true
    }

    fn visit_doc_byte_suffixes(&mut self, docs: &[i32], prefix: &[u8], suffixes: &[u8]) -> bool {
        let Some((lo, hi)) = self.matcher.byte_suffix_bounds(prefix) else {
            return false;
        };
        if lo <= hi || INVERSE {
            lucene_util::simd::byte_range::visit(docs, suffixes, lo, hi, INVERSE, |doc| {
                self.doc(doc)
            });
        }
        true
    }

    // PointRangeQuery tests a shared packed value once per run.
    fn visit_run(&mut self, docs: &[i32], value: &[u8]) {
        #[cfg(test)]
        POINT_COMPARISONS.add(1);
        if self.matcher.matches(value) != INVERSE {
            self.visit_many(docs);
        }
    }

    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        #[cfg(test)]
        POINT_COMPARISONS.add(1);
        if self.matcher.matches(packed_value) != INVERSE {
            self.doc(doc_id);
        }
    }
}

/// The field's points and the segment's `maxDoc`, after
/// `PointRangeQuery`/`PointInSetQuery`'s configuration checks.
pub(super) fn points_field<'a>(
    ctx: &LeafContext<'a>,
    field: &str,
    num_dims: usize,
    bytes_per_dim: usize,
    range: bool,
) -> Result<Option<(&'a crate::points_query::PointsInput<'a>, i32, i32)>> {
    let Some(points) = ctx.points else {
        return Err(crate::Error::MissingPointsInput(field.to_string()));
    };
    let max_doc = match ctx.max_doc.or(ctx.reader.map(|r| r.max_doc)) {
        Some(m) => m,
        None => return Err(crate::Error::MissingPointsInput(field.to_string())),
    };
    let Some(number) = points.field_number(field) else {
        return Ok(None);
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(None);
    };
    // The query's shape is the indexed dimensions'; a field may store more
    // behind them. `PointRangeQuery.checkValidPointValues` checks the dimension count, then
    // the bytes per dimension, each with its own message; the set queries
    // check both at once
    if range {
        if usize::try_from(info.num_index_dims).ok() != Some(num_dims) {
            return Err(crate::Error::IllegalArgument(format!(
                "field=\"{field}\" was indexed with numIndexDimensions={} but this query has numDims={num_dims}",
                info.num_index_dims
            )));
        }
        if usize::try_from(info.bytes_per_dim).ok() != Some(bytes_per_dim) {
            return Err(crate::Error::IllegalArgument(format!(
                "field=\"{field}\" was indexed with bytesPerDim={} but this query has bytesPerDim={bytes_per_dim}",
                info.bytes_per_dim
            )));
        }
    } else if usize::try_from(info.num_index_dims).ok() != Some(num_dims)
        || usize::try_from(info.bytes_per_dim).ok() != Some(bytes_per_dim)
    {
        return Err(crate::Error::InvalidQuery(format!(
            "field=\"{field}\" was indexed with numDims={} bytesPerDim={} but this query has numDims={num_dims} bytesPerDim={bytes_per_dim}",
            info.num_index_dims, info.bytes_per_dim
        )));
    }
    Ok(Some((points, number, max_doc)))
}

/// `PointRangeQuery`'s and `PointInSetQuery`'s null supplier: a segment
/// without documents for the field, or whose `[min, max]` packed values miss
/// `[lower, upper]` in some dimension.
fn disjoint(
    info: &lucene_codecs::points::PointsField,
    lower: &[u8],
    upper: &[u8],
    num_dims: usize,
    bpd: usize,
) -> bool {
    info.doc_count == 0
        || (0..num_dims).any(|d| {
            let r = d * bpd..(d + 1) * bpd;
            match (
                lower.get(r.clone()),
                upper.get(r.clone()),
                info.min_packed_value.get(r.clone()),
                info.max_packed_value.get(r),
            ) {
                (Some(lo), Some(hi), Some(min), Some(max)) => lo > max || hi < min,
                _ => false,
            }
        })
}

/// [`disjoint`] for a `PointInSetQuery`, whose bounds are its first and last
/// packed points (none for an empty set, which only a segment without
/// documents for the field leaves without a supplier).
pub(crate) fn point_set_disjoint(
    points: &crate::points_query::PointsInput<'_>,
    number: i32,
    q: &PointInSetQuery,
) -> bool {
    let Some(info) = points.reader.field(number) else {
        return true;
    };
    match (q.points.first(), q.points.last()) {
        (Some(lo), Some(hi)) => disjoint(info, lo, hi, q.num_dims, q.bytes_per_dim),
        _ => info.doc_count == 0,
    }
}

/// `PointRangeQuery`: every document with a point inside the box.
pub(crate) fn point_range<'a>(
    ctx: &LeafContext<'a>,
    q: &PointRangeQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    let Some((points, number, max_doc)) =
        points_field(ctx, &q.field, q.num_dims, q.bytes_per_dim, true)?
    else {
        return Ok(None);
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(None);
    };
    if disjoint(info, &q.lower, &q.upper, q.num_dims, q.bytes_per_dim) {
        return Ok(None);
    }
    let docs = range_docs(points, number, info, max_doc, &q.lower, &q.upper)?;
    Ok(constant(docs.into_scorer(max_doc), boost, mode))
}

/// `PointRangeQuery`'s `ScorerSupplier.cost()` without building its scorer:
/// `maxDoc` when every document has a value inside the box (`allDocsMatch`),
/// else `PointValues.estimateDocCount` of its visitor. `Absent` when the
/// segment has no points for the field.
pub(crate) fn point_range_cost(
    ctx: &LeafContext<'_>,
    q: &PointRangeQuery,
) -> Result<super::extended::Supplier> {
    use super::extended::Supplier;
    let Some((points, number, max_doc)) =
        points_field(ctx, &q.field, q.num_dims, q.bytes_per_dim, true)?
    else {
        return Ok(Supplier::Absent);
    };
    let Some(info) = points.reader.field(number) else {
        return Ok(Supplier::Absent);
    };
    if disjoint(info, &q.lower, &q.upper, q.num_dims, q.bytes_per_dim) {
        return Ok(Supplier::Absent);
    }
    if info.doc_count == max_doc {
        let bpd = q.bytes_per_dim;
        let all = (0..q.num_dims).all(|d| {
            let r = d * bpd..(d + 1) * bpd;
            match (
                q.lower.get(r.clone()),
                q.upper.get(r.clone()),
                info.min_packed_value.get(r.clone()),
                info.max_packed_value.get(r),
            ) {
                (Some(lo), Some(hi), Some(min), Some(max)) => lo <= min && hi >= max,
                _ => false,
            }
        });
        if all {
            return Ok(Supplier::Present(Some(i64::from(max_doc))));
        }
    }
    let points_estimate = points
        .reader
        .estimate_range_point_count(number, &q.lower, &q.upper)?;
    Ok(Supplier::Present(Some(
        crate::points_query::estimate_doc_count(points_estimate, info.point_count, info.doc_count),
    )))
}

/// `PointInSetQuery`: every document with a point equal to one of the set.
pub(crate) fn point_in_set<'a>(
    ctx: &LeafContext<'a>,
    q: &PointInSetQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    let Some((points, number, max_doc)) =
        points_field(ctx, &q.field, q.num_dims, q.bytes_per_dim, false)?
    else {
        return Ok(None);
    };
    if point_set_disjoint(points, number, q) {
        return Ok(None);
    }
    let docs = if q.num_dims == 1 {
        // `PointInSetQuery.MergePointVisitor`: one walk of the tree, the
        // sorted query points merged with the cells' ascending values.
        let info = points.reader.field(number);
        let set = points_within(
            &q.points,
            info.map(|i| (&i.min_packed_value[..], &i.max_packed_value[..])),
        );
        let mut visitor = MergePointVisitor {
            points: set,
            keys: fixed_width_keys(set, q.bytes_per_dim),
            width: q.bytes_per_dim,
            next: 0,
            docs: DocIdBuilder::new(max_doc),
        };
        points.reader.intersect(number, &mut visitor)?;
        return Ok(constant(
            visitor.docs.build().into_scorer(max_doc),
            boost,
            mode,
        ));
    } else {
        // `SinglePointVisitor`: a walk per point.
        let mut docs = Vec::new();
        for p in &q.points {
            docs.extend(points.reader.range_query(number, p, p)?);
        }
        docs
    };
    Ok(doc_set(docs, max_doc, boost, mode))
}

/// `PointInSetQuery.MergePointVisitor` (one dimension): the query's sorted
/// points, advanced as the tree hands over cells and values in ascending
/// order.
struct MergePointVisitor<'q> {
    points: &'q [Vec<u8>],
    /// The points as unsigned big-endian integers when they are 4 or 8 bytes
    /// wide (`ArrayUtil.getUnsignedComparator`'s specialisation, which
    /// orders exactly as the byte-wise compare): one integer compare per
    /// value instead of a `memcmp` call.
    keys: Option<Vec<u64>>,
    /// `bytesPerDim`, the width [`Self::keys`] read a packed value at.
    width: usize,
    /// `nextQueryPoint`: `points.len()` once exhausted.
    next: usize,
    docs: DocIdBuilder,
}

/// `DocIdSetBuilder` over a BKD walk: doc ids in a list until they would
/// pass `maxDoc / 128`, then bits set straight into a set of `maxDoc` bits,
/// so a set matching much of the segment is never gathered as ids first.
/// Like Java's, it upgrades on [`IntersectVisitor::grow`] as well as when
/// the list itself passes the threshold.
pub(crate) struct DocIdBuilder {
    /// `maxDoc`.
    len: usize,
    /// `maxDoc >>> 7`, `DocIdSetBuilder.threshold`.
    threshold: usize,
    /// The ids while the builder is a list.
    list: Vec<i32>,
    /// The set's words once upgraded; empty before.
    words: Vec<u64>,
}

impl DocIdBuilder {
    pub(crate) fn new(max_doc: i32) -> Self {
        let len = usize::try_from(max_doc).unwrap_or(0);
        Self {
            len,
            threshold: len >> 7,
            list: Vec::new(),
            words: Vec::new(),
        }
    }

    fn is_bits(&self) -> bool {
        !self.words.is_empty()
    }

    /// `DocIdSetBuilder.grow(numDocs)`: switches to bits once the list and
    /// `more` would pass the threshold.
    fn grow(&mut self, more: usize) {
        if self.is_bits() || self.len == 0 {
            return;
        }
        if self.list.len().saturating_add(more) > self.threshold {
            self.words = vec![0u64; lucene_util::fixed_bit_set::bits2words(self.len)];
            lucene_util::fixed_bit_set::update_bits::<false>(&mut self.words, &self.list);
            self.list = Vec::new();
        } else {
            self.list.reserve(more);
        }
    }

    #[inline]
    fn add(&mut self, doc: i32) {
        if self.is_bits() {
            let i = doc as u32 as usize;
            if let Some(w) = self.words.get_mut(i >> 6) {
                *w |= 1u64 << (i & 63);
            }
        } else {
            self.list.push(doc);
            if self.list.len() > self.threshold {
                self.grow(0);
            }
        }
    }

    fn add_many(&mut self, docs: &[i32]) {
        self.grow(docs.len());
        if self.is_bits() {
            lucene_util::fixed_bit_set::update_bits::<false>(&mut self.words, docs);
        } else {
            self.list.extend_from_slice(docs);
        }
    }

    /// The ids `start..start + count`; `false` while the builder is a list,
    /// so the caller hands them over as ids.
    fn add_range(&mut self, start: i32, count: usize) -> bool {
        self.grow(count);
        if !self.is_bits() {
            return false;
        }
        let from = usize::try_from(start).unwrap_or(usize::MAX).min(self.len);
        let to = from.saturating_add(count).min(self.len);
        if from < to {
            let (fw, tw) = (from >> 6, (to - 1) >> 6);
            let head = u64::MAX << (from & 63);
            let tail = u64::MAX >> (63 - ((to - 1) & 63));
            if fw == tw {
                self.words[fw] |= head & tail;
            } else {
                self.words[fw] |= head;
                self.words[fw + 1..tw].fill(u64::MAX);
                self.words[tw] |= tail;
            }
        }
        true
    }

    /// A leaf's ids as set bits of `words` from `base`
    /// (`DocBaseBitSetIterator`), or'ed in as words when `base` is
    /// word-aligned (`FixedBitSet.orRange`); `false` while the builder is a
    /// list.
    fn add_bitset(&mut self, words: &[u64], base: i32, count: usize) -> bool {
        self.grow(count);
        if !self.is_bits() {
            return false;
        }
        let base = base as u32 as usize;
        if base & 63 == 0 {
            let at = base >> 6;
            for (dst, &w) in self.words.iter_mut().skip(at).zip(words) {
                *dst |= w;
            }
        } else {
            for (i, &word) in words.iter().enumerate() {
                let mut w = word;
                while w != 0 {
                    let d = base + i * 64 + w.trailing_zeros() as usize;
                    if let Some(dst) = self.words.get_mut(d >> 6) {
                        *dst |= 1u64 << (d & 63);
                    }
                    w &= w - 1;
                }
            }
        }
        true
    }

    /// The matches: a sorted list (`RangeDocs::Docs`, sorted by
    /// [`RangeDocs::into_scorer`]) or the set and its cardinality.
    pub(crate) fn build(mut self) -> RangeDocs {
        if !self.is_bits() {
            return RangeDocs::Docs(self.list);
        }
        if let Some(last) = self.words.last_mut() {
            *last &= tail_mask(self.len);
        }
        bits_with_cardinality(self.words, self.len)
    }

    /// The ids gathered while still a list (tests).
    #[cfg(test)]
    fn list(&self) -> &[i32] {
        &self.list
    }
}

/// `packed`'s first `width` (4 or 8) bytes as an unsigned big-endian
/// integer; `None` for any other width or a shorter slice.
#[inline]
fn fixed_width_key(packed: &[u8], width: usize) -> Option<u64> {
    match width {
        8 => Some(u64::from_be_bytes(packed.get(..8)?.try_into().ok()?)),
        4 => Some(u64::from(u32::from_be_bytes(
            packed.get(..4)?.try_into().ok()?,
        ))),
        _ => None,
    }
}

/// The points of an ascending set a segment's values may equal: those from
/// its smallest value to its largest.
fn points_within<'q>(points: &'q [Vec<u8>], span: Option<(&[u8], &[u8])>) -> &'q [Vec<u8>] {
    let Some((min, max)) = span else {
        return points;
    };
    let from = points.partition_point(|p| p.as_slice() < min);
    let to = points.partition_point(|p| p.as_slice() <= max);
    points.get(from..to).unwrap_or_default()
}

/// Every point of a set as [`fixed_width_key`], or `None` unless all of them
/// convert.
fn fixed_width_keys(points: &[Vec<u8>], width: usize) -> Option<Vec<u64>> {
    points.iter().map(|p| fixed_width_key(p, width)).collect()
}

impl MergePointVisitor<'_> {
    /// `matches(packedValue)`.
    fn matches(&mut self, packed: &[u8]) -> bool {
        if let (Some(keys), Some(v)) = (&self.keys, fixed_width_key(packed, self.width)) {
            while let Some(&k) = keys.get(self.next) {
                match k.cmp(&v) {
                    std::cmp::Ordering::Equal => return true,
                    std::cmp::Ordering::Less => self.next = self.next.saturating_add(1),
                    std::cmp::Ordering::Greater => break,
                }
            }
            return false;
        }
        // The value's indexed dimension; what it stores behind that is not
        // compared.
        let packed = packed.get(..self.width).unwrap_or(packed);
        while let Some(p) = self.points.get(self.next) {
            match p.as_slice().cmp(packed) {
                std::cmp::Ordering::Equal => return true,
                std::cmp::Ordering::Less => self.next = self.next.saturating_add(1),
                std::cmp::Ordering::Greater => break,
            }
        }
        false
    }

    /// `compare` over the integer keys: the same walk as the byte-wise one.
    fn compare_keys(keys: &[u64], next: &mut usize, min: u64, max: u64) -> Relation {
        while let Some(&k) = keys.get(*next) {
            if k < min {
                // The query point is before the cell: try the next one.
                *next = next.saturating_add(1);
                continue;
            }
            if k > max {
                return Relation::CellOutsideQuery;
            }
            if k == min && k == max {
                // A cell of one value, the query point's.
                return Relation::CellInsideQuery;
            }
            return Relation::CellCrossesQuery;
        }
        Relation::CellOutsideQuery
    }
}

impl IntersectVisitor for MergePointVisitor<'_> {
    fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        if let (Some(keys), Some(min), Some(max)) = (
            &self.keys,
            fixed_width_key(min_packed, self.width),
            fixed_width_key(max_packed, self.width),
        ) {
            return Self::compare_keys(keys, &mut self.next, min, max);
        }
        while let Some(p) = self.points.get(self.next) {
            let p = p.as_slice();
            let cmp_min = p.cmp(min_packed);
            if cmp_min == std::cmp::Ordering::Less {
                // The query point is before the cell: try the next one.
                self.next = self.next.saturating_add(1);
                continue;
            }
            let cmp_max = p.cmp(max_packed);
            if cmp_max == std::cmp::Ordering::Greater {
                return Relation::CellOutsideQuery;
            }
            if cmp_min == std::cmp::Ordering::Equal && cmp_max == std::cmp::Ordering::Equal {
                // A cell of one value, the query point's.
                return Relation::CellInsideQuery;
            }
            return Relation::CellCrossesQuery;
        }
        Relation::CellOutsideQuery
    }

    fn visit(&mut self, doc_id: i32) {
        self.docs.add(doc_id);
    }

    fn visit_many(&mut self, doc_ids: &[i32]) {
        self.docs.add_many(doc_ids);
    }

    fn visit_range(&mut self, start: i32, count: usize) -> bool {
        self.docs.add_range(start, count)
    }

    fn visit_bitset(&mut self, words: &[u64], base: i32, count: usize) -> bool {
        self.docs.add_bitset(words, base, count)
    }

    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        if self.matches(packed_value) {
            self.docs.add(doc_id);
        }
    }

    fn visit_run(&mut self, doc_ids: &[i32], packed_value: &[u8]) {
        if self.matches(packed_value) {
            self.docs.add_many(doc_ids);
        }
    }

    /// A run of values `prefix` followed by one byte each: the query points
    /// inside the run's 256 values become a byte mask, tested per document,
    /// instead of a merge step and key decode per point.
    fn visit_doc_byte_suffixes(&mut self, docs: &[i32], prefix: &[u8], suffixes: &[u8]) -> bool {
        let Some(keys) = &self.keys else {
            return false;
        };
        if prefix.len().checked_add(1) != Some(self.width) || docs.len() != suffixes.len() {
            return false;
        }
        let Some(base) = prefix
            .iter()
            .try_fold(0u64, |acc, &b| {
                acc.checked_mul(256).map(|v| v | u64::from(b))
            })
            .and_then(|p| p.checked_mul(256))
        else {
            return false;
        };
        let top = base | 255;
        // Keys below the run precede every later value too.
        while keys.get(self.next).is_some_and(|&k| k < base) {
            self.next = self.next.saturating_add(1);
        }
        let mut mask = [0u64; 4];
        let mut any = false;
        for &k in keys.get(self.next..).unwrap_or_default() {
            if k > top {
                break;
            }
            // `base <= k <= base | 255`: the low byte.
            let low = (k & 255) as usize;
            mask[low >> 6] |= 1 << (low & 63);
            any = true;
        }
        if any {
            for (&doc, &b) in docs.iter().zip(suffixes) {
                let b = usize::from(b);
                if mask[b >> 6] >> (b & 63) & 1 != 0 {
                    self.docs.add(doc);
                }
            }
        }
        true
    }

    fn grow(&mut self, count: usize) {
        self.docs.grow(count);
    }
}

/// A [`DocumentClause`]: the query's `ConstantScoreWeight` over this
/// segment -- its matches, before deletions, collected into a set (as the geo
/// queries' own scorers collect theirs into a `FixedBitSet` or
/// `DocIdSetBuilder`) and iterated at the boost.
pub(crate) fn document<'a>(
    ctx: &LeafContext<'a>,
    q: &DocumentClause,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    let Some(reader) = ctx.reader else {
        return Err(crate::Error::MissingSegmentReader(q.key.clone()));
    };
    let leaf = crate::multi_segment::OpenSegment {
        fields: ctx.fields,
        doc_in: ctx.doc_in,
        pos_in: ctx.pos_in,
        pay_in: ctx.pay_in,
        // The tree applies deletions; the set is the segment core's. A
        // query that searches for its best live documents sees them.
        live_docs: if q.query.needs_live_docs() {
            ctx.live_docs
        } else {
            None
        },
        doc_base: 0,
        max_doc: Some(reader.max_doc),
        cache: None,
        points: ctx.points,
        reader: Some(reader),
        index_sort_prefix: false,
        termless: None,
        similarity: None,
    };
    if let Some(fallback) = &q.fallback {
        if !q.query.scores_leaf(&leaf)? {
            return build::build(ctx, fallback, boost, mode, false);
        }
    }
    let filter = match &q.filter {
        None => None,
        Some(filter) => match build::build(ctx, filter, 1.0, Mode::NoScores, false)? {
            // `Weight.scorer` returned null: the query searches unfiltered,
            // or, for a KNN query, finds nothing.
            None if q.query.empty_filter_matches_nothing() => return Ok(None),
            None => None,
            Some(mut scorer) => {
                let len = usize::try_from(reader.max_doc).unwrap_or(0);
                let mut bits = FixedBitSet::new(len);
                let mut doc = super::exact_advance(scorer.as_mut(), 0)?;
                while doc != NO_MORE_DOCS {
                    if ctx.live_docs.is_none_or(|live| live.get_doc(doc)) {
                        if let Some(d) = usize::try_from(doc).ok().filter(|&d| d < bits.len()) {
                            bits.set(d);
                        }
                    }
                    doc = super::exact_advance(scorer.as_mut(), doc.saturating_add(1))?;
                }
                Some(bits)
            }
        },
    };
    if !q.query.constant_score() {
        if filter.is_none() {
            if let Some(scorer) = q.query.leaf_scorer(&leaf, boost, mode == Mode::TopScores)? {
                return Ok(scorer.0);
            }
        }
        let mut hits = ScoredCollector::default();
        q.query
            .score_leaf_filtered(&leaf, boost, filter.as_ref(), &mut hits)?;
        if hits.docs.is_empty() {
            return Ok(None);
        }
        // `boost` bounds a distance feature; other queries' scores can exceed it.
        let max = hits.scores.iter().copied().fold(boost, f32::max);
        return Ok(Some(Box::new(ScoredDocs {
            docs: hits.docs,
            scores: hits.scores,
            at: 0,
            doc: -1,
            max,
            min: 0.0,
            prune: mode == Mode::TopScores,
        })));
    }
    let len = usize::try_from(reader.max_doc).unwrap_or(0);
    let mut hits = SetCollector {
        bits: crate::bit_set_pool::take(len).unwrap_or_else(|| FixedBitSet::new(len)),
        cardinality: 0,
        score: boost,
    };
    q.query
        .score_leaf_filtered(&leaf, boost, filter.as_ref(), &mut hits)?;
    let SetCollector {
        bits,
        cardinality,
        score,
    } = hits;
    if cardinality == 0 {
        crate::bit_set_pool::give(bits);
        return Ok(None);
    }
    let inner: BoxScorer<'a> = Box::new(super::cache::CachedScorer::new(std::sync::Arc::new(
        super::cache::CachedSet::Bits { bits, cardinality },
    )));
    Ok(constant(inner, score, mode))
}

/// Collects a scoring document query's matches with their scores.
#[derive(Default)]
struct ScoredCollector {
    docs: Vec<i32>,
    scores: Vec<f32>,
}

impl crate::collector::ScoringCollector for ScoredCollector {
    fn collect(&mut self, doc_id: i32, score: f32) {
        // Ascending, each document once.
        if self.docs.last().is_none_or(|&last| doc_id > last) {
            self.docs.push(doc_id);
            self.scores.push(score);
        }
    }
}

/// The matches and scores, every score at most `max`, of a document query
/// that has no [`crate::document::DocumentQuery::leaf_scorer`] or searches
/// under a filter: all of them scored up front, so a threshold just skips
/// those below it.
struct ScoredDocs {
    docs: Vec<i32>,
    scores: Vec<f32>,
    /// The index of the current document in `docs`.
    at: usize,
    doc: i32,
    max: f32,
    /// The minimum competitive score, honoured in `TOP_SCORES` only.
    min: f32,
    prune: bool,
}

impl ScoredDocs {
    /// Positions on the first document from index `at` that can compete.
    fn settle(&mut self, mut at: usize) -> i32 {
        while at < self.docs.len() && self.scores[at] < self.min {
            at += 1;
        }
        self.at = at;
        self.doc = self.docs.get(at).copied().unwrap_or(NO_MORE_DOCS);
        self.doc
    }
}

impl Scorer for ScoredDocs {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        let from = if self.doc < 0 {
            0
        } else {
            self.at.saturating_add(1)
        };
        Ok(self.settle(from))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        let from =
            self.at + self.docs[self.at.min(self.docs.len())..].partition_point(|&d| d < target);
        Ok(self.settle(from))
    }
    fn cost(&self) -> i64 {
        i64::try_from(self.docs.len()).unwrap_or(i64::MAX)
    }
    fn score(&mut self) -> Result<f32> {
        Ok(self.scores.get(self.at).copied().unwrap_or(0.0))
    }
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(self.max)
    }
    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if self.prune {
            self.min = min;
        }
        Ok(())
    }
}

/// Collects a constant-score document query's matches into a set.
struct SetCollector {
    bits: FixedBitSet,
    cardinality: i64,
    /// What every match scores: the boost it was given, times any of its own.
    score: f32,
}

impl crate::collector::ScoringCollector for SetCollector {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.score = score;
        if let Ok(i) = usize::try_from(doc_id) {
            // FBS: a document query collects its own segment's documents,
            // below `maxDoc`, the set's length; the check keeps a corrupt
            // one from panicking.
            if i < self.bits.len() && !self.bits.get(i) {
                self.bits.set(i);
                self.cardinality += 1;
            }
        }
    }
}

/// `DocValuesRewriteMethod`: the multi-term query's terms looked up in the
/// field's `SORTED_SET` (or `SORTED`) doc-values dictionary, and every
/// document holding one of those ordinals.
pub(crate) fn doc_values_rewrite<'a>(
    ctx: &LeafContext<'a>,
    q: &MultiTermQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    use lucene_codecs::doc_values::SortedSetKind;
    let field = q.field();
    let reader = reader(ctx, field)?;
    let Some(fi) = reader.field_infos().field_by_name(field) else {
        return Ok(None);
    };
    // `DocValues.getSortedSet`.
    use lucene_codecs::field_infos::DocValuesType;
    if !matches!(
        fi.doc_values_type,
        DocValuesType::Sorted | DocValuesType::SortedSet
    ) {
        return Err(crate::Error::IllegalState(format!(
            "unexpected docvalues type {} for field '{field}' (expected one of [SORTED, \
             SORTED_SET])",
            lucene_index::document::doc_values_type_name(fi.doc_values_type)
        )));
    }
    let Some((meta, data)) = reader.doc_values_for_field(fi.number) else {
        return Ok(None);
    };
    enum Ords<'e> {
        Single(&'e doc_values::SortedEntry),
        Multi(&'e SortedNumericEntry),
    }
    let (ords, terms) = if let Some(e) = meta.sorted_set_entry(fi.number) {
        match &e.kind {
            SortedSetKind::Single(s) => (Ords::Single(s), &s.terms),
            SortedSetKind::Multi { ords, terms } => (Ords::Multi(ords), terms),
        }
    } else if let Some(s) = meta.sorted_entry(fi.number) {
        (Ords::Single(s), &s.terms)
    } else {
        return Ok(None);
    };
    let store = |e| crate::Error::from(lucene_codecs::blocktree::Error::Store(e));
    // `query.getTermsEnum(values.termsEnum())`: the dictionary from the
    // first term the source can match (`seekCeil`), until it can match no
    // later one -- not every ordinal of the field.
    let (from, within, mut accepts) = term_matcher(&q.source)?;
    let mut dict = lucene_codecs::terms_dict::TermsDict::open(data, terms).map_err(store)?;
    let size = dict.size();
    // `TermsDict::seek_ceil`, spelled out: the doc-values dictionary's own,
    // already fallible -- not the block tree's retired infallible one.
    let mut ord = match &from {
        Some(lo) => {
            match lucene_codecs::terms_dict::TermsDict::seek_ceil(&mut dict, lo).map_err(store)? {
                lucene_codecs::terms_dict::SeekStatus::End => size,
                _ => dict.ord(),
            }
        }
        None => 0,
    };
    // `buildOrdinalSet` (Lucene 10.6, branch_10_6, #16297): the accepted
    // ordinals collected in order, then held as their `[min, max]` range when
    // contiguous, else as a bit set spanning only that range, or as a hash
    // set where a few ordinals lie so far apart that the bits outgrow both it
    // and the processor's caches. The same ordinals either way, so the same
    // matches.
    let mut collected: Vec<i64> = Vec::new();
    while ord < size {
        let term = dict.raw_term_at(ord).map_err(store)?;
        if !within(term) {
            break;
        }
        if accepts(term)? {
            collected.push(ord);
        }
        ord = ord.saturating_add(1);
    }
    // Release any lazy automaton states before allocating the ordinal set.
    drop(accepts);
    let (Some(&min_ord), Some(&max_ord)) = (collected.first(), collected.last()) else {
        return Ok(None);
    };
    let span = usize::try_from(max_ord.saturating_sub(min_ord))
        .unwrap_or(0)
        .saturating_add(1);
    // `contiguous`: one ordinal per slot of the span (ascending, distinct).
    let sparse = span > SPARSE_ORD_SPAN && span / 512 > collected.len();
    let ord_hash = sparse.then(|| crate::document::DocValuesLongHashSet::new(&collected));
    let ord_set = if sparse || collected.len() == span {
        None
    } else {
        let mut bits = FixedBitSet::new(span);
        for &o in &collected {
            // FBS: `min_ord <= o <= max_ord`, so `o - min_ord < span`.
            bits.set(usize::try_from(o.saturating_sub(min_ord)).unwrap_or(0));
        }
        Some(bits)
    };
    let mut buf = Vec::new();
    let values = match ords {
        Ords::Single(s) => Values::Numeric(data, &s.ords),
        Ords::Multi(m) => Values::Sorted(data, m),
    };
    let mut column = values.column();
    let accept = move |rank: i64| -> Result<bool> {
        column.values_at(rank, &mut buf)?;
        Ok(buf.iter().any(|&o| {
            (min_ord..=max_ord).contains(&o)
                && ord_hash.as_ref().is_none_or(|h| h.contains(o))
                && ord_set.as_ref().is_none_or(|b| {
                    // FBS: `o` is in `[min_ord, max_ord]`, the set's span.
                    b.get(usize::try_from(o.saturating_sub(min_ord)).unwrap_or(0))
                })
        }))
    };
    Ok(constant(
        Box::new(TwoPhaseDocs {
            doc: -1,
            docs: values.present_docs(reader.max_doc)?,
            accept,
            match_cost: 1.0,
        }),
        boost,
        mode,
    ))
}

/// The ordinals a bit set spans at most for terms far apart: 1 MiB of bits.
const SPARSE_ORD_SPAN: usize = if cfg!(test) { 1 << 10 } else { 1 << 23 };

/// A predicate over a term's bytes.
type TermPredicate = Box<dyn Fn(&[u8]) -> bool>;

/// The first possible term, the stopping condition and the acceptance
/// test for a doc-values rewrite. Derive all three from the same pattern.
type TermScan = (
    Option<Vec<u8>>,
    TermPredicate,
    lucene_codecs::regexp::TermMatcher,
);

fn term_matcher(source: &MultiTermSource) -> Result<TermScan> {
    let prefix = |p: Vec<u8>, accepts: lucene_codecs::regexp::TermMatcher| -> TermScan {
        if p.is_empty() {
            (None, Box::new(|_| true), accepts)
        } else {
            (
                Some(p.clone()),
                Box::new(move |t| t.starts_with(&p)),
                accepts,
            )
        }
    };
    Ok(match source {
        MultiTermSource::Prefix(p) => prefix(p.prefix.clone(), Box::new(|_| Ok(true))),
        MultiTermSource::Wildcard(w) => {
            let pattern = lucene_codecs::wildcard::WildcardPattern::new(&w.pattern);
            prefix(
                pattern.literal_prefix(),
                Box::new(move |t| Ok(pattern.matches(t))),
            )
        }
        MultiTermSource::Regexp(r) => {
            let pattern = r.compile()?;
            prefix(pattern.literal_prefix(), pattern.term_matcher())
        }
        MultiTermSource::TermRange(r) => {
            let upper = r.upper.clone();
            let include_upper = r.include_upper;
            let r = r.clone();
            (
                r.lower.clone(),
                Box::new(move |t| match &upper {
                    None => true,
                    Some(hi) if include_upper => t <= hi.as_slice(),
                    Some(hi) => t < hi.as_slice(),
                }),
                Box::new(move |t| Ok(r.accepts(t))),
            )
        }
        MultiTermSource::Automaton(a) => {
            use lucene_util::automaton::{AutomatonType, CompiledAutomaton};
            let compiled = CompiledAutomaton::with_options(&a.automaton, false, true, a.binary)
                .map_err(|e| crate::Error::InvalidQuery(format!("automaton: {e:?}")))?;
            (
                None,
                Box::new(|_| true),
                Box::new(move |t| {
                    Ok(match compiled.automaton_type {
                        AutomatonType::NONE => false,
                        AutomatonType::ALL => true,
                        AutomatonType::SINGLE => compiled.term.as_deref() == Some(t),
                        AutomatonType::NORMAL => compiled.byte_runnable().is_some_and(|r| r.run(t)),
                    })
                }),
            )
        }
        MultiTermSource::TermSet(q) => {
            let last = q.terms.last().cloned();
            let q = q.clone();
            (
                q.terms.first().cloned(),
                Box::new(move |t| last.as_deref().is_some_and(|l| t <= l)),
                Box::new(move |t| Ok(q.contains(t))),
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A segment prepares only the points its values may equal.
    #[test]
    fn a_segment_takes_the_part_of_a_set_its_values_span() {
        let key = |v: u64| v.to_be_bytes().to_vec();
        let points: Vec<Vec<u8>> = (0..1000).map(key).collect();
        let within =
            |min: u64, max: u64| points_within(&points, Some((&key(min)[..], &key(max)[..])));
        assert_eq!(within(0, 0), &points[..1]);
        assert_eq!(within(7, 9), &points[7..10]);
        assert_eq!(within(990, 5000), &points[990..]);
        assert!(within(2000, 5000).is_empty());
        assert_eq!(points_within(&points, None).len(), 1000);
    }

    /// A leaf run of one-byte suffixes tests each document against a mask
    /// of the set's values inside the run: the documents a point-by-point
    /// merge keeps, and the set position moved past the keys below the run.
    #[test]
    fn the_merge_visitor_masks_a_run_of_byte_suffixes() {
        let key = |v: u64| v.to_be_bytes().to_vec();
        let points: Vec<Vec<u8>> = [0x0100, 0x0203, 0x0207, 0x02ff, 0x0300]
            .into_iter()
            .map(key)
            .collect();
        let visitor = |points| MergePointVisitor {
            points,
            keys: fixed_width_keys(points, 8),
            width: 8,
            next: 0,
            docs: DocIdBuilder::new(i32::MAX),
        };
        let prefix = &key(0x0200)[..7];
        let suffixes = [0x00u8, 0x03, 0x03, 0x05, 0x07, 0xfe, 0xff];
        let docs: Vec<i32> = (10..17).collect();
        let mut masked = visitor(&points);
        assert!(masked.visit_doc_byte_suffixes(&docs, prefix, &suffixes));
        assert_eq!(masked.next, 1, "past 0x0100, on the run's first key");
        let mut merged = visitor(&points);
        for (&doc, &b) in docs.iter().zip(&suffixes) {
            let mut value = prefix.to_vec();
            value.push(b);
            merged.visit_with_value(doc, &value);
        }
        assert_eq!(masked.docs.list(), [11, 12, 14, 16]);
        assert_eq!(masked.docs.list(), merged.docs.list());
        // Values past the run still merge from where the mask left off.
        masked.visit_with_value(20, &key(0x0300));
        assert_eq!(masked.docs.list().last(), Some(&20));
        // A prefix that is not one byte short of the width, or byte-wise
        // points, take the point-by-point path.
        assert!(!visitor(&points).visit_doc_byte_suffixes(&docs, &prefix[1..], &suffixes));
        let bytes = vec![vec![1u8, 2]];
        let mut wide = MergePointVisitor {
            points: &bytes,
            keys: None,
            width: 2,
            next: 0,
            docs: DocIdBuilder::new(i32::MAX),
        };
        assert!(!wide.visit_doc_byte_suffixes(&[1], &[1], &[2]));
        // A run of one value is tested once.
        let mut run = visitor(&points);
        run.visit_run(&[1, 2, 3], &key(0x0207));
        run.visit_run(&[4], &key(0x0208));
        assert_eq!(run.docs.list(), [1, 2, 3]);
    }

    #[test]
    fn the_merge_visitor_walks_the_set_with_the_tree() {
        let points = vec![vec![2u8], vec![4], vec![9]];
        let mut v = MergePointVisitor {
            points: &points,
            keys: fixed_width_keys(&points, 1),
            width: 1,
            next: 0,
            docs: DocIdBuilder::new(i32::MAX),
        };
        assert!(v.keys.is_none(), "one-byte points compare as bytes");
        // Below every point, a single-valued cell of one point, a cell that
        // spans one: outside, inside, crossing.
        assert_eq!(v.compare(&[0], &[1]), Relation::CellOutsideQuery);
        assert_eq!(v.compare(&[2], &[2]), Relation::CellInsideQuery);
        v.grow(2);
        v.visit_many(&[5, 6]);
        v.visit(7);
        assert_eq!(v.compare(&[3], &[5]), Relation::CellCrossesQuery);
        assert_eq!(v.next, 1, "2 is behind the cell");
        v.visit_with_value(8, &[3]);
        v.visit_with_value(9, &[4]);
        v.visit_with_value(10, &[5]);
        assert_eq!(v.compare(&[10], &[11]), Relation::CellOutsideQuery);
        v.visit_with_value(11, &[12]);
        assert_eq!(v.docs.list(), vec![5, 6, 7, 9]);
    }

    /// The integer keys of 4- and 8-byte points walk the set exactly as the
    /// byte compare does, values with the high bit set included.
    #[test]
    fn fixed_width_keys_walk_the_set_as_the_bytes_do() {
        for width in [4usize, 8] {
            let enc = |v: u64| -> Vec<u8> { v.to_be_bytes()[8 - width..].to_vec() };
            let points: Vec<Vec<u8>> = [2u64, 4, 9, 0x80, 0xff00]
                .iter()
                .map(|&v| v << (8 * width - 16))
                .map(enc)
                .collect();
            let cells: Vec<(Vec<u8>, Vec<u8>)> = [
                (0u64, 1u64),
                (2, 2),
                (3, 5),
                (4, 9),
                (10, 0x7f),
                (0x80, 0xff00),
                (0xff01, 0xffff),
            ]
            .iter()
            .map(|&(a, b)| (enc(a << (8 * width - 16)), enc(b << (8 * width - 16))))
            .collect();
            let values: Vec<Vec<u8>> = [1u64, 2, 3, 4, 9, 0x80, 0xff00, 0xffff]
                .iter()
                .map(|&v| enc(v << (8 * width - 16)))
                .collect();
            let run = |keys: Option<Vec<u64>>| {
                let mut v = MergePointVisitor {
                    points: &points,
                    keys,
                    width,
                    next: 0,
                    docs: DocIdBuilder::new(i32::MAX),
                };
                let rel: Vec<Relation> = cells.iter().map(|(a, b)| v.compare(a, b)).collect();
                v.next = 0;
                for (doc, value) in values.iter().enumerate() {
                    v.visit_with_value(doc as i32, value);
                }
                (rel, v.docs.list().to_vec())
            };
            let keys = fixed_width_keys(&points, width);
            assert!(keys.is_some(), "{width}");
            assert_eq!(run(keys), run(None), "{width}");
        }
    }

    /// The builder's matches as sorted, distinct ids.
    fn ids(b: DocIdBuilder) -> Vec<i32> {
        match b.build() {
            RangeDocs::Docs(mut d) => {
                d.sort_unstable();
                d.dedup();
                d
            }
            RangeDocs::Bits(bits, n) => {
                let d: Vec<i32> = (0..bits.len())
                    .filter(|&i| bits.get(i))
                    .map(|i| i as i32)
                    .collect();
                assert_eq!(d.len() as i64, n);
                d
            }
            RangeDocs::Shared(_) => unreachable!(),
        }
    }

    #[test]
    fn doc_id_builder_upgrades_past_max_doc_over_128_and_keeps_every_id() {
        // 1000 docs: threshold 7. Below it the ids stay a list.
        let mut b = DocIdBuilder::new(1000);
        assert!(!b.add_range(3, 4));
        b.add_many(&[3, 4, 5, 6]);
        assert!(!b.is_bits());
        assert_eq!(ids(b), vec![3, 4, 5, 6]);
        // A grow past the threshold moves the list into bits first.
        let mut b = DocIdBuilder::new(1000);
        b.add(999);
        b.add(1);
        assert!(b.add_range(60, 70));
        assert!(b.is_bits());
        b.add(500);
        // Aligned and unaligned leaf sets.
        assert!(b.add_bitset(&[0b1011, 1 << 63], 192, 4));
        assert!(b.add_bitset(&[0b101], 301, 2));
        let mut want: Vec<i32> = vec![1, 999, 500, 192, 193, 195, 319, 301, 303];
        want.extend(60..130);
        want.sort_unstable();
        assert_eq!(ids(b), want);
        // Adding one id at a time also upgrades, at the threshold.
        let mut b = DocIdBuilder::new(1000);
        for d in (0..16).rev() {
            b.add(d * 3);
        }
        assert!(b.is_bits());
        assert_eq!(ids(b), (0..16).map(|d| d * 3).collect::<Vec<_>>());
        // A range ending on the last bit of the segment.
        let mut b = DocIdBuilder::new(130);
        assert!(b.add_range(0, 130));
        assert_eq!(ids(b), (0..130).collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod range_runs {
    use super::*;
    use crate::directory_reader::DirectoryReader;
    use lucene_codecs::doc_values::Lucene90DocValuesFormat;
    use lucene_index::document::{Document, LongPoint, NumericDocValuesField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

    #[test]
    fn confirmed_runs_stop_before_a_partial_block() -> Result<()> {
        let dir = ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            writer.set_default_doc_values_format(Lucene90DocValuesFormat::rust_adaptive());
            for id in 0..5300 {
                let mut doc = Document::new();
                doc.add(NumericDocValuesField::indexed_field("skip", id));
                doc.add(NumericDocValuesField::new("zone", id));
                writer.add_fields_document(&doc).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir)?;
        let opened = reader.open_segments()?;
        let ctx = crate::function::leaf_context(&opened.as_open_segments()[0], None, None, None);
        for field in ["zone", "skip"] {
            let q = NumericDocValuesRangeQuery::new(field, 0, 4200);
            let mut s = numeric_range(&ctx, &q, 1., Mode::NoScores)?.unwrap();
            assert!(s.two_phase());
            assert_eq!(s.advance(13)?, 13);
            assert!(s.matches()?);
            assert_eq!(s.two_phase_run_end(), 4096, "{field}");
            assert_eq!(s.advance(4200)?, 4200);
            assert!(s.matches()?);
            assert_eq!(s.two_phase_run_end(), 4200);
            assert_eq!(s.next_doc()?, 4201);
            assert!(!s.matches()?);
            assert_eq!(s.advance(5300)?, NO_MORE_DOCS);
            assert_eq!(s.two_phase_run_end(), NO_MORE_DOCS);
        }
        let q = NumericDocValuesRangeQuery::new("zone", 4096, 5300);
        let mut tail = numeric_range(&ctx, &q, 1., Mode::NoScores)?.unwrap();
        assert_eq!(tail.next_doc()?, 4096);
        assert_eq!(tail.two_phase_run_end(), 5300);
        Ok(())
    }

    #[test]
    fn masked_multi_value_points_count_each_live_document_once() -> Result<()> {
        let dir = ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for values in [[1, 2], [2, 3], [4, 5], [1, 8], [9, 9]] {
                let mut d = Document::new();
                for v in values {
                    d.add(LongPoint::new("p", &[v]).unwrap());
                }
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir)?;
        let mut opened = reader.open_segments()?;
        opened.open_points()?;
        let points = opened.as_open_segments()[0].points.unwrap();
        let encode = |value| {
            let mut bytes = [0; 8];
            lucene_util::numeric_utils::long_to_sortable_bytes(value, &mut bytes, 0);
            bytes
        };
        let mut live = FixedBitSet::new(5);
        live.set_range(0, 5);
        live.clear(1);
        let count =
            |field, lo, hi| masked_long_count(points, &live, field, &encode(lo), &encode(hi));
        assert_eq!(count("p", 1, 3)?, Some(2));
        assert_eq!(count("p", 2, 2)?, Some(1));
        assert_eq!(count("p", 1, 9)?, Some(4));
        assert_eq!(count("p", 10, 15)?, Some(0));
        assert_eq!(count("absent", 1, 3)?, Some(0));
        // Without the live mask an enclosing box can count documents
        // directly. A partial box cannot count points as distinct documents.
        let unmasked =
            |name, lo, hi| point_range_count(points, name, &encode(lo), &encode(hi), 1, 8);
        assert_eq!(unmasked("p", 1, 9)?, Some(5));
        assert_eq!(unmasked("p", 1, 3)?, None);
        assert_eq!(unmasked("absent", 1, 3)?, Some(0));
        assert_eq!(point_range_count(points, "p", &[1], &[3], 1, 1)?, None);
        let ctx = crate::function::leaf_context(&opened.as_open_segments()[0], None, None, None);
        for (dims, width, expected) in [(2, 8, "numIndexDimensions=1"), (1, 4, "bytesPerDim=8")] {
            assert!(matches!(points_field(&ctx,"p",dims,width,true),
              Err(crate::Error::IllegalArgument(reason)) if reason.contains(expected)));
        }
        let number = points.field_number("p").unwrap();
        let matcher = || {
            points
                .reader
                .range_matcher(number, &encode(1), &encode(3))
                .unwrap()
        };
        verify_word_boundaries::<false>(matcher());
        verify_word_boundaries::<true>(matcher());
        Ok(())
    }

    // A cell wholly inside (outside in inverse mode) may report ranges or
    // bit sets. Both representations must clip at the segment's last bit.
    fn verify_word_boundaries<const INVERSE: bool>(matcher: lucene_codecs::points::RangeMatcher) {
        let mut visitor = BitsRangeVisitor::<INVERSE> {
            blocks: None,
            matcher,
            words: if INVERSE {
                vec![u64::MAX, u64::MAX, 7]
            } else {
                vec![0; 3]
            },
            len: 131,
        };
        POINT_COMPARISONS.check(2..=2, || {
            visitor.visit_run(&[10, 11, 12], &crate::points_query::pack_i64(2));
            visitor.visit_run(&[13, 14, 15], &crate::points_query::pack_i64(4));
        });
        assert!(visitor.visit_range(1, 2));
        assert!(visitor.visit_range(60, 69));
        assert!(visitor.visit_range(131, 1));
        assert!(visitor.visit_bitset(&[0b101, 1], 5, 3));
        assert!(visitor.visit_bitset(&[0b1100, 1], 128, 3));
        assert!(visitor.accepts_unordered_ids());
        visitor.visit_many(&[-1, 1, 130, 131, 190, 192, i32::MAX]);
        let bits = FixedBitSet::from_words(visitor.finish(), 131);
        for doc in 0..131 {
            let selected = matches!(doc, 1 | 2 | 5 | 7 | 60..=128 | 130)
                || if INVERSE {
                    (13..=15).contains(&doc)
                } else {
                    (10..=12).contains(&doc)
                };
            assert_eq!(bits.get(doc), selected != INVERSE, "doc {doc}");
        }
        assert_eq!(bits.words()[2] & !7, 0);
    }

    #[test]
    fn point_blocks_agree_with_direct_walks_on_an_unbalanced_tree() -> Result<()> {
        use crate::points_query::{pack_i64, PointsInput};
        use lucene_codecs::{field_infos::FieldInfos, points};
        let len = 131_101i32;
        let field = points::WritePointsField {
            field_number: 0,
            num_dims: 1,
            num_index_dims: 1,
            bytes_per_dim: 8,
            points: (0..len)
                .map(|id| (id, pack_i64((i64::from(id) * 7919 % 131101) / 7).to_vec()))
                .collect(),
        };
        let id = [8; 16];
        let (m, i, d) = points::write(&[field], 512, &id, "").unwrap();
        let fields = FieldInfos::new(Vec::new()).unwrap();
        let input = PointsInput {
            reader: points::open(&m, &i, &d, &id, "").unwrap(),
            field_infos: &fields,
        };
        let meta = input.reader.field(0).unwrap();
        let cache = crate::SegmentQueryCache::default();
        for (lo, hi) in [
            (0, 9000),
            (0, 9000),
            (500, 17000),
            (4000, 11000),
            (6000, 20000),
            (0, 1200),
            (121, 17200),
        ] {
            let (lo, hi) = (pack_i64(lo), pack_i64(hi));
            let estimate = input.reader.estimate_range_point_count(0, &lo, &hi)?;
            let walk = |cache| materialize_range(&input, 0, meta, len, &lo, &hi, estimate, cache);
            assert_eq!(walk(Some(&cache))?, walk(None)?);
        }
        let col = cache
            .sort_column(&format!("bkd-blocks:0:{len}"), len, &mut || {
                panic!("not cached")
            })?
            .unwrap();
        assert!(
            matches!(&*col,crate::exec::cache::SortColumn::PointBlocks(words) if words.len()==BLOCKS*lucene_util::fixed_bit_set::bits2words(len as usize))
        );
        Ok(())
    }

    #[test]
    fn scored_document_ranges_prune_only_strictly_lower_competitors() -> Result<()> {
        for prune in [false, true] {
            let mut hits = ScoredDocs {
                docs: vec![2, 5, 6, 9, 11],
                scores: vec![2., 1., 3., 2., 5.],
                doc: -1,
                at: 0,
                max: 5.,
                min: 0.,
                prune,
            };
            assert_eq!(hits.cost(), 5);
            assert_eq!(hits.next_doc()?, 2);
            hits.set_min_competitive_score(3.)?;
            assert_eq!(hits.advance(4)?, if prune { 6 } else { 5 });
            assert_eq!(hits.score()?, if prune { 3. } else { 1. });
            assert_eq!(hits.max_score(NO_MORE_DOCS)?, 5.);
            hits.set_min_competitive_score(5.)?;
            assert_eq!(hits.next_doc()?, if prune { 11 } else { 6 });
            assert_eq!(hits.advance(12)?, NO_MORE_DOCS);
        }
        Ok(())
    }

    #[test]
    fn range_iterators_agree_on_the_same_half_open_interval() -> Result<()> {
        let mut bits = FixedBitSet::new(70);
        bits.set_range(0, 70);
        assert!(bits_range(&FixedBitSet::new(70), 62, 66, 1., Mode::Complete).is_none());
        let mut dense = DocRange {
            doc: -1,
            min: 62,
            max: 66,
        };
        let mut sparse = BitsRange {
            bits: &bits,
            doc: -1,
            min: 62,
            max: 66,
            cost: 4,
        };
        let mut checked = TwoPhaseDocs {
            doc: -1,
            docs: PresentDocs::all(70),
            accept: |d| Ok((62..66).contains(&d)),
            match_cost: 1.,
        };
        for s in [&mut dense as &mut dyn Scorer, &mut sparse, &mut checked] {
            assert_eq!(s.max_score(NO_MORE_DOCS)?, 0.);
            for doc in 62..66 {
                assert_eq!(crate::exec::exact_next(s)?, doc);
                assert_eq!(s.score()?, 0.);
            }
            assert_eq!(crate::exec::exact_next(s)?, NO_MORE_DOCS);
        }
        for doc in 60..70 {
            assert_eq!(sparse.contains(doc), dense.contains(doc));
        }
        Ok(())
    }

    #[test]
    fn skip_runs_expand_only_through_fully_matching_enclosing_intervals() -> Result<()> {
        let dir = ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            writer.set_default_doc_values_format(Lucene90DocValuesFormat::new(16).unwrap());
            for id in 0..256 {
                let mut doc = Document::new();
                doc.add(NumericDocValuesField::indexed_field("n", id));
                if id != 5 {
                    doc.add(NumericDocValuesField::new("sparse", id));
                }
                writer.add_fields_document(&doc).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir)?;
        let seg = &reader.segment_readers()[0];
        let number = seg.field_infos().field_by_name("n").unwrap().number;
        let index = seg.doc_values_skip_index(number)?.unwrap();
        for (upper, end) in [(127, 128), (126, 16)] {
            let skipper = lucene_codecs::doc_values::DocValuesSkipper::new(index);
            let mut s = SkipBlockRange::new(skipper, 0, upper, |_, _| {
                panic!("a whole interval needs no reads")
            });
            assert_eq!(s.next_doc()?, 0);
            assert!(s.matches()?);
            assert_eq!(s.two_phase_run_end(), end);
            assert_eq!(s.score()?, 0.);
            assert_eq!(s.max_score(end)?, 0.);
        }
        for (field, lo, hi) in [
            ("n", 2, 1),
            ("missing", 0, 5),
            ("sparse", 0, 5),
            ("n", 0, 5),
        ] {
            assert!(
                dense_range_bits(seg, &NumericDocValuesRangeQuery::new(field, lo, hi))?.is_none()
            );
        }
        Ok(())
    }
}
