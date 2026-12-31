//! The top `n` by one numeric key without visiting every match: "newest N"
//! by a timestamp, the shape log and event searches run all day.
//!
//! Lucene's `NumericComparator` prunes with the field's points or skip index
//! only once the queue is full, and over segments written in time order a
//! descending sort fills it from the oldest documents first: every later
//! document is competitive, nothing is skipped, and the search visits every
//! match. This path finds a bound `t` first, from the index structures alone,
//! such that at least `k` values of the field are at least as good as `t`:
//!
//! * a best-first walk over every segment's BKD cells (`PointTree`), or its
//!   doc-values skip index blocks, popping the cell with the best bound and
//!   taking whole leaves until `k` values are taken; `t` is the worst bound
//!   among the taken leaves;
//!
//! then runs the ordinary sorted search over `query AND key within t`. Every
//! document outside that range sorts strictly behind `t` (it has no value at
//! least as good as `t`, or none at all, and the missing value is required to
//! sort behind `t`), so when the restricted search fills `n` hits whose last
//! is at least as good as `t`, they are exactly the hits the whole search
//! keeps: the same documents in the same order, ties broken by document as
//! everywhere else. Otherwise (a selective query, deletions, several values a
//! document) `k` grows and the search runs again, until the range would cover
//! most of the index, where one pass over the rest of the matches finishes
//! it (see [`rest`]).
//!
//! The total is counted on its own, up to the search's threshold: exact below
//! it, a lower bound (`GreaterThanOrEqualTo`) once it is reached -- what
//! `TopFieldCollector` promises, and what OpenSearch reports (it caps the
//! total at `track_total_hits` either way).

use lucene_codecs::field_infos::DocValuesType;
use lucene_codecs::points::{PointTreeNode, PointsReader};

use super::{
    leaf_context, open_leaf, rewritten_clause, search_segments, FieldDoc, LeafKey, Pruning, Run,
    Selector, SortField, SortType, TopField, TopFieldDocs,
};
use crate::collector::{TotalHits, TotalHitsRelation};
use crate::exec::{self, Mode, NO_MORE_DOCS};
use crate::extended_query::{ExtendedQuery, NumericDocValuesRangeQuery};
use crate::multi_segment::OpenSegment;
use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
use crate::Result;

#[cfg(test)]
pub(super) mod tests;

/// The restricted search is not tried when the first bound would already
/// take more than this fraction of the field's values (`1 / 8`): the
/// ordinary search is as cheap there.
const MAX_SHARE_SHIFT: u32 = 3;

/// See `limit` in [`search`]: the share of the query's estimated matches
/// the slices may cover.
const MATCH_FACTOR: u64 = 1;

/// Past this many segments, the fewest estimated matches per segment the
/// slices pay for.
const MANY_SEGMENTS: u64 = 16;
const MIN_MATCHES_PER_SEGMENT: u64 = 1024;
/// Fewer matches than this in all are read, not bounded.
const FEW_MATCHES: u64 = 256;

/// How much the count grows after a slice without a hit.
const GROWTH_EMPTY: u64 = 8;

/// Whether `run` is a search this path answers: one numeric key (not nested,
/// not custom), no score wanted anywhere, every segment searched whole, and
/// no segment already sorted by the key (whose search stops early anyway).
fn eligible(run: &Run<'_, '_>) -> bool {
    let [key] = run.sort else {
        return false;
    };
    // A `DOUBLE`/`FLOAT` column stores raw bits (`FloatDocValuesField`),
    // which a doc-values range or skip index does not order as the key does.
    matches!(key.ty, SortType::Long | SortType::Int)
        // A sum or an average is no value of the document's own, which the
        // bounds and the range are over.
        && matches!(
            key.selector,
            Selector::Min | Selector::Max | Selector::MiddleMin | Selector::MiddleMax
        )
        && key.nested.is_none()
        && key.rewritten.is_none()
        && !run.track
        && run.min_score.is_none()
        && run.until.is_none()
        && !run.scorer_only
        && run.global.is_none()
        && run.top_n > 0
        && !run.segments.iter().any(|s| s.index_sort_prefix)
}

/// The key's "goodness": larger is better, so a descending and an ascending
/// sort walk the same way. `i128` keeps `-i64::MIN` representable.
fn good(key: &SortField, v: i64) -> i128 {
    if key.reverse {
        i128::from(v)
    } else {
        -i128::from(v)
    }
}

/// One candidate cell of the best-first walk: its best and worst bound (as
/// [`good`] values) and where it comes from.
struct Cell {
    best: i128,
    worst: i128,
    kind: CellKind,
}

enum CellKind {
    /// A BKD node of segment `seg`; its size is read when it is taken.
    Node { seg: usize, node: PointTreeNode },
    /// A segment's whole skip index, expanded into its blocks when popped.
    Skipper { seg: usize },
    /// One skip-index block of `count` documents.
    Block { count: u64 },
}

/// Where each segment's bounds for the key come from.
enum Source<'a> {
    None,
    Points {
        reader: &'a PointsReader<'a>,
        field: i32,
        bytes: usize,
    },
    Skipper(&'a lucene_codecs::doc_values::DocValuesSkipIndex),
}

/// A packed point value as the comparable long the key compares: the
/// sortable bytes decoded, sign bit flipped back (`NumericUtils`).
fn unpack(bytes: &[u8]) -> Option<i64> {
    match bytes.len() {
        8 => Some(i64::from_be_bytes(bytes.try_into().ok()?) ^ i64::MIN),
        4 => Some(i64::from(
            i32::from_be_bytes(bytes.try_into().ok()?) ^ i32::MIN,
        )),
        _ => None,
    }
}

/// Every segment's bound source, and whether the points cover every
/// segment holding the field's doc values (so a point range restricts
/// correctly); `None` when the key's points have a shape the key cannot
/// read.
fn sources<'r>(run: &Run<'r, '_>, key: &SortField) -> Result<(Vec<Source<'r>>, bool)> {
    let want = if key.ty == SortType::Long { 8 } else { 4 };
    let mut points_cover = true;
    let ranges = required_ranges(run.query);
    let mut out = Vec::with_capacity(run.segments.len());
    for (seg, reader) in run.segments.iter().zip(run.readers) {
        // A segment the query matches nothing in holds no hit: its values do
        // not count toward a bound (the range still covers it).
        if crate::slices::estimated_matches(std::slice::from_ref(seg), run.query) == 0
            || ranges.iter().any(|r| misses(seg, r))
        {
            out.push(Source::None);
            continue;
        }
        let Some(info) = reader.field_infos().field_by_name(&key.field) else {
            out.push(Source::None);
            continue;
        };
        let points = seg.points.and_then(|p| {
            let num = p.field_number(&key.field)?;
            let f = p.reader.field(num)?;
            (f.num_dims == 1 && f.bytes_per_dim as usize == want).then_some((p, num))
        });
        if info.doc_values_type != DocValuesType::None && points.is_none() {
            points_cover = false;
        }
        if let Some((p, num)) = points {
            out.push(Source::Points {
                reader: &p.reader,
                field: num,
                bytes: want,
            });
            continue;
        }
        let skip = if info.doc_values_type == DocValuesType::None {
            None
        } else {
            reader.doc_values_skip_index(info.number)?
        };
        out.push(match skip {
            Some(index) => Source::Skipper(index),
            None => Source::None,
        });
    }
    Ok((out, points_cover))
}

/// The cells to start the walk from: each segment's root.
fn roots(key: &SortField, sources: &[Source<'_>]) -> Result<(Vec<Cell>, u64)> {
    let mut cells = Vec::new();
    let mut values = 0u64;
    for (seg, source) in sources.iter().enumerate() {
        match source {
            Source::None => {}
            Source::Points { reader, field, .. } => {
                let node = reader.point_tree(*field)?;
                let (Some(lo), Some(hi)) = (unpack(node.min_packed()), unpack(node.max_packed()))
                else {
                    continue;
                };
                values = values
                    .saturating_add(u64::try_from(reader.point_tree_size(&node)?).unwrap_or(0));
                cells.push(Cell {
                    best: good(key, hi).max(good(key, lo)),
                    worst: good(key, hi).min(good(key, lo)),
                    kind: CellKind::Node { seg, node },
                });
            }
            Source::Skipper(index) => {
                if index.doc_count <= 0 {
                    continue;
                }
                values = values.saturating_add(u64::try_from(index.doc_count).unwrap_or(0));
                let (a, b) = (good(key, index.min_value), good(key, index.max_value));
                cells.push(Cell {
                    best: a.max(b),
                    worst: a.min(b),
                    kind: CellKind::Skipper { seg },
                });
            }
        }
    }
    Ok((cells, values))
}

/// The best-first walk over every segment's cells, resumable: each
/// [`Walk::until`] takes cells until `k` values are taken, from where the
/// last stopped.
struct Walk<'s, 'a> {
    key: &'s SortField,
    sources: &'s [Source<'a>],
    /// The [`good`] values a hit can have (`searchAfter`'s value at best,
    /// and the query's own required ranges on the key): a cell wholly
    /// outside holds no hit, and is dropped.
    window: (i128, i128),
    /// A max-heap of `(best bound, index into cells)`.
    heap: std::collections::BinaryHeap<(i128, usize)>,
    cells: Vec<Option<Cell>>,
    taken: u64,
    worst: i128,
    /// The best value of any taken cell.
    best: i128,
    /// Every point leaf taken, kept only for a query whose share of the
    /// values is known ([`Walk::values_per_hit`]) while every taken cell was
    /// a point leaf: a bound at a rank of their values is tighter than the
    /// taken leaves' worst (a leaf's lowest value can lie far below its
    /// best). `None` otherwise.
    leaves: Option<Vec<TakenLeaf>>,
    /// How many values the bound takes per wanted hit: the query's matches'
    /// share of the values, inverted and doubled.
    values_per_hit: u64,
}

/// The most point values [`Walk`] keeps to bound by the `k`-th best value
/// (16 bytes each, 1 MiB): past it the bound is the taken leaves' worst, as
/// before, and reading every taken leaf would cost about what the slice's
/// own range does.
const LEAF_VALUES_MAX: usize = 1 << 16;

/// A point leaf [`Walk`] took: where it is, its [`good`] bounds and size.
struct TakenLeaf {
    seg: usize,
    node: PointTreeNode,
    best: i128,
    worst: i128,
    size: u64,
}

/// Collects a point leaf's values inside `window` as [`good`] values, and
/// counts every value it visits.
struct LeafValues<'k, 'v> {
    key: &'k SortField,
    bytes: usize,
    window: (i128, i128),
    visited: u64,
    /// Values better than `window`.
    above: u64,
    out: &'v mut Vec<i128>,
}

impl lucene_codecs::points::IntersectVisitor for LeafValues<'_, '_> {
    fn compare(&mut self, _min: &[u8], _max: &[u8]) -> lucene_codecs::points::Relation {
        lucene_codecs::points::Relation::CellCrossesQuery
    }
    fn visit(&mut self, _doc_id: i32) {}
    fn visit_with_value(&mut self, _doc_id: i32, packed: &[u8]) {
        if let Some(v) = packed.get(..self.bytes).and_then(unpack) {
            self.visited = self.visited.saturating_add(1);
            let g = good(self.key, v);
            if g > self.window.1 {
                self.above = self.above.saturating_add(1);
            } else if self.window.0 <= g {
                self.out.push(g);
            }
        }
    }
}

impl<'s, 'a> Walk<'s, 'a> {
    fn new(
        key: &'s SortField,
        sources: &'s [Source<'a>],
        start: Vec<Cell>,
        window: (i128, i128),
        values_per_hit: Option<u64>,
    ) -> Self {
        let mut w = Walk {
            key,
            sources,
            window,
            heap: std::collections::BinaryHeap::new(),
            cells: Vec::new(),
            taken: 0,
            worst: i128::MAX,
            best: i128::MIN,
            leaves: values_per_hit.map(|_| Vec::new()),
            values_per_hit: values_per_hit.unwrap_or(1),
        };
        for c in start {
            w.push(c);
        }
        w
    }

    fn push(&mut self, cell: Cell) {
        if cell.worst > self.window.1 || cell.best < self.window.0 {
            return;
        }
        self.heap.push((cell.best, self.cells.len()));
        self.cells.push(Some(cell));
    }

    /// A cell of `bytes`-wide packed bounds, `None` for one it cannot read.
    fn node_cell(&self, seg: usize, node: PointTreeNode, bytes: usize) -> Option<Cell> {
        let lo = node.min_packed().get(..bytes).and_then(unpack)?;
        let hi = node.max_packed().get(..bytes).and_then(unpack)?;
        let (a, b) = (good(self.key, lo), good(self.key, hi));
        Some(Cell {
            best: a.max(b),
            worst: a.min(b),
            kind: CellKind::Node { seg, node },
        })
    }

    /// The bound `t` (as a [`good`] value) with at least `k` of the field's
    /// values at least as good, over every walked segment; `None` when they
    /// hold fewer than `k` values.
    fn until(&mut self, k: u64) -> Result<Option<i128>> {
        let want = k.saturating_mul(self.values_per_hit);
        // A rank past the cap is never read off the values: stop keeping them.
        if usize::try_from(want).map_or(true, |w| w > LEAF_VALUES_MAX) {
            self.leaves = None;
        }
        // Kept values bound at rank `want`: take leaves until they hold it.
        // Past two values per hit, `k` values hold too few hits for the
        // slice: take leaves until the kept values reach rank `want`.
        let deep = self.values_per_hit > 2;
        while self.taken < k || (deep && self.leaves.is_some() && self.taken < want) {
            let Some((_, i)) = self.heap.pop() else {
                return Ok(None);
            };
            let Some(cell) = self.cells.get_mut(i).and_then(Option::take) else {
                continue;
            };
            match cell.kind {
                CellKind::Node { seg, node } => {
                    let Some(Source::Points { reader, bytes, .. }) = self.sources.get(seg) else {
                        continue;
                    };
                    let (reader, bytes) = (*reader, *bytes);
                    match reader.point_tree_children(&node)? {
                        Some((l, r)) => {
                            for child in [l, r] {
                                if let Some(c) = self.node_cell(seg, child, bytes) {
                                    self.push(c);
                                }
                            }
                        }
                        None => {
                            let size = u64::try_from(reader.point_tree_size(&node)?).unwrap_or(0);
                            self.taken = self.taken.saturating_add(size);
                            self.worst = self.worst.min(cell.worst);
                            self.best = self.best.max(cell.best);
                            if let Some(leaves) = &mut self.leaves {
                                leaves.push(TakenLeaf {
                                    seg,
                                    node,
                                    best: cell.best,
                                    worst: cell.worst,
                                    size,
                                });
                            }
                        }
                    }
                }
                CellKind::Skipper { seg } => {
                    let Some(Source::Skipper(index)) = self.sources.get(seg) else {
                        continue;
                    };
                    for interval in &index.intervals {
                        let Some(l0) = interval.levels.first() else {
                            continue;
                        };
                        if l0.doc_count <= 0 {
                            continue;
                        }
                        let (a, b) = (good(self.key, l0.min_value), good(self.key, l0.max_value));
                        self.push(Cell {
                            best: a.max(b),
                            worst: a.min(b),
                            kind: CellKind::Block {
                                count: u64::try_from(l0.doc_count).unwrap_or(0),
                            },
                        });
                    }
                }
                CellKind::Block { count } => {
                    self.taken = self.taken.saturating_add(count);
                    self.worst = self.worst.min(cell.worst);
                    self.best = self.best.max(cell.best);
                    self.leaves = None;
                }
            }
        }
        Ok(Some(
            self.kth_best(want)?
                // At the very best value the wanted hits are one run of ties,
                // which a range reads in full: the worst's slice is cheaper.
                .filter(|&v| v < self.best)
                .map_or(self.worst, |v| v.max(self.worst)),
        ))
    }

    /// The `k`-th best value of the taken point leaves inside `window`
    /// (`k` of them are at least as good), or a bound at most that good;
    /// `None` when they hold fewer than `k` values or any is unknown.
    ///
    /// The leaves' own bounds settle it first: `lo` has `k` values of the
    /// leaves at least that good below it, `hi` too few above it. Only the
    /// leaves that straddle `[lo, hi]` are read, none when the two meet (a
    /// run of equal values).
    fn kth_best(&mut self, k: u64) -> Result<Option<i128>> {
        let Some(leaves) = self.leaves.as_mut() else {
            return Ok(None);
        };
        let total = leaves
            .iter()
            .map(|l| l.size)
            .fold(0u64, u64::saturating_add);
        let inside = leaves
            .iter()
            .all(|l| self.window.0 <= l.worst && l.best <= self.window.1);
        if k == 0 || total < k || !inside {
            // Values outside the window are no hits: not countable by size.
            return Ok(None);
        }
        let rank = |key: fn(&TakenLeaf) -> i128, leaves: &mut [TakenLeaf]| {
            leaves.sort_unstable_by_key(|l| std::cmp::Reverse(key(l)));
            let mut sum = 0u64;
            leaves
                .iter()
                .find(|l| {
                    sum = sum.saturating_add(l.size);
                    sum >= k
                })
                .map_or(i128::MIN, key)
        };
        let lo = rank(|l| l.worst, leaves);
        let hi = rank(|l| l.best, leaves);
        // Settled, or a run of ties at the very best value (see `until`).
        if lo >= hi || lo >= self.best {
            return Ok(Some(lo));
        }
        let mut above = 0u64;
        let mut values = Vec::new();
        for l in leaves.iter() {
            if l.worst > hi {
                above = above.saturating_add(l.size);
            } else if l.best >= lo {
                let Some(Source::Points { reader, bytes, .. }) = self.sources.get(l.seg) else {
                    return Ok(Some(lo));
                };
                let mut leaf = LeafValues {
                    key: self.key,
                    bytes: *bytes,
                    window: (lo, hi),
                    visited: 0,
                    above: 0,
                    out: &mut values,
                };
                reader.visit_leaf(&l.node, &mut leaf)?;
                let (visited, over) = (leaf.visited, leaf.above);
                if visited != l.size || values.len() > LEAF_VALUES_MAX {
                    return Ok(Some(lo));
                }
                above = above.saturating_add(over);
            }
        }
        // `lo` is a bound whenever the leaves read leave the rank unsettled.
        let Some(at) = k
            .checked_sub(above)
            .and_then(|r| r.checked_sub(1))
            .and_then(|r| usize::try_from(r).ok())
            .filter(|&at| at < values.len())
        else {
            return Ok(Some(lo));
        };
        let (_, v, _) = values.select_nth_unstable_by(at, |a, b| b.cmp(a));
        Ok(Some((*v).max(lo)))
    }
}

/// `query AND key within [t, prev)` (`prev` open when `None`): the key's
/// point range where points cover every segment with its doc values (a
/// `LONG` key, whose points are the 8-byte sortable longs a point range
/// packs), its doc-values range (read through the skip index where there is
/// one) otherwise.
fn restricted(
    query: &BooleanQuery,
    key: &SortField,
    t: i64,
    prev: Option<i64>,
    points: bool,
    single: bool,
) -> BooleanQuery {
    let (lo, hi) = if key.reverse {
        (t, prev.map_or(i64::MAX, |p| p.saturating_sub(1)))
    } else {
        (prev.map_or(i64::MIN, |p| p.saturating_add(1)), t)
    };
    let range = if points && key.ty == SortType::Long {
        // Intersect the competitive slice with an existing required bound.
        // With several points in one document the two clauses can match
        // different values, so only fold them for a proven single-valued key.
        if single {
            let mut narrowed = query.clone();
            for clause in narrowed.must.iter_mut().chain(&mut narrowed.filter) {
                if let Clause::PointsRange(r) = crate::weight_count::unscored_operand(clause) {
                    if r.field == key.field && lo <= r.max && r.min <= hi {
                        *clause = Clause::PointsRange(PointsRangeQuery::new(
                            key.field.clone(),
                            lo.max(r.min),
                            hi.min(r.max),
                        ));
                        return narrowed;
                    }
                }
            }
        }
        Clause::PointsRange(PointsRangeQuery::new(key.field.clone(), lo, hi))
    } else {
        Clause::Extended(Box::new(ExtendedQuery::NumericDocValuesRange(
            NumericDocValuesRangeQuery::new(key.field.clone(), lo, hi),
        )))
    };
    BooleanQuery {
        filter: vec![Clause::Boolean(Box::new(query.clone())), range],
        ..Default::default()
    }
}

/// The search `run` describes, through bounds, or `None` when this path
/// does not apply (the caller runs the ordinary search).
///
/// The search runs in slices of the key's range, best first: slice `i`
/// holds the values in `[t_i, t_{i-1})` (`t_0` open), each `t_i` the bound
/// of a growing count `k_i`. A slice's hits are the best among the
/// documents whose value lies in it, so the slices' hits in order are the
/// whole search's; a document whose sorted value lies outside the slice it
/// matched (several values) is left to the slice that holds it. Past
/// [`MAX_SHARE_SHIFT`] the last slice is the rest of the range, searched
/// unrestricted after the last bound.
pub(super) fn search(run: &Run<'_, '_>) -> Result<Option<TopFieldDocs>> {
    #[cfg(test)]
    if tests::DISABLED.with(std::cell::Cell::get) {
        return Ok(None);
    }
    if !eligible(run) {
        return Ok(None);
    }
    // Every slice and the total walk the query's own point ranges again;
    // Lucene's one pass walks each once. Keep each for the next walk.
    if crate::exec::ranges::has_points_range(run.query) {
        crate::exec::ranges::reusing_ranges(|| slices(run))
    } else {
        slices(run)
    }
}

/// [`search`] past its eligibility checks.
fn slices(run: &Run<'_, '_>) -> Result<Option<TopFieldDocs>> {
    let key = &run.sort[0];
    let (sources, points_cover) = sources(run, key)?;
    let (start, values) = roots(key, &sources)?;
    // Every bound is at most the best root's: a missing value at least as
    // good never sorts behind one.
    let best = start.iter().map(|c| c.best).max();
    if best.is_none_or(|b| good(key, key.missing) >= b) {
        return Ok(None);
    }
    let all: Vec<usize> = (0..run.segments.len().min(run.readers.len())).collect();
    // Slices pay until they would cover the larger of an eighth of the
    // values and the query's matches (measured: past that, a filter whose
    // newest match lies far back costs the ordinary search's time plus the
    // slices').
    let matches = crate::slices::estimated_matches(run.segments, run.query);
    // Each slice searches every segment again: over many segments holding few
    // matches each, that fixed cost is more than the ordinary search visits.
    let segments = u64::try_from(run.segments.len()).unwrap_or(u64::MAX);
    let many = segments > MANY_SEGMENTS && matches / segments < MIN_MATCHES_PER_SEGMENT;
    // A few matches cost less to read than the first bound does to find.
    if many || matches < FEW_MATCHES {
        return Ok(None);
    }
    let limit = (values >> MAX_SHARE_SHIFT).max(matches.saturating_mul(MATCH_FACTOR));
    let n = u64::try_from(run.top_n).unwrap_or(u64::MAX);
    // `searchAfter`: no value better than its own is a hit, so cells wholly
    // better than it hold none.
    let mut window = (i128::MIN, i128::MAX);
    if let Some(&v) = run.after.and_then(|a| a.values.first()) {
        window.1 = good(key, v);
    }
    for r in required_ranges(run.query) {
        if r.field == key.field && key.ty == SortType::Long {
            let (a, b) = (good(key, r.min), good(key, r.max));
            window = (window.0.max(a.min(b)), window.1.min(a.max(b)));
        }
    }
    let missing = good(key, key.missing);
    let single = points_cover
        && key.ty == SortType::Long
        && sources.iter().all(|source| match source {
            Source::Points { reader, field, .. } => reader
                .field(*field)
                .is_some_and(|f| f.point_count == i64::from(f.doc_count)),
            _ => false,
        });
    let mut walk = Walk::new(
        key,
        &sources,
        start,
        window,
        // A doc-values slice reads every document whatever its bound, so a
        // tighter bound only risks another slice: only a points range pays.
        values_per_hit(run.query, matches, values)
            .filter(|_| points_cover && key.ty == SortType::Long),
    );
    let mut hits: Vec<FieldDoc> = Vec::new();
    // The previous slice's bound, as the key's value.
    let mut prev: Option<i64> = None;
    let mut k = n;
    let mut k_prev = 0u64;
    loop {
        let t = if k > limit { None } else { walk.until(k)? };
        // A document without a value sorts as the missing value: it must
        // sort behind `t`, since the range leaves it out.
        let t = t.filter(|&t| missing < t);
        let tv = t.and_then(|t| i64::try_from(if key.reverse { t } else { -t }).ok());
        let after = slice_after(key, run.after, prev);
        let remaining = run.top_n.saturating_sub(hits.len());
        let (Some(t), Some(tv)) = (t, tv) else {
            if prev.is_none() {
                return Ok(None);
            }
            // The rest of the range: one pass after the last bound.
            let r = Run {
                top_n: remaining,
                total_hits_threshold: 0,
                after: after.as_ref(),
                ..*run
            };
            hits.extend(rest(&r)?);
            return Ok(Some(finish(run, hits, n)?));
        };
        let q = restricted(run.query, key, tv, prev, points_cover, single);
        let rewritten = crate::multi_segment::rewrite_points_ranges(&q, run.segments);
        let q = rewritten.unwrap_or(q);
        let r = Run {
            query: &q,
            top_n: remaining,
            total_hits_threshold: 0,
            after: after.as_ref(),
            ..*run
        };
        let slice = search_segments(&r, &all)?.hits;
        #[cfg(test)]
        tests::SLICES.with(|c| c.set(c.get().saturating_add(1)));
        let before = hits.len();
        hits.extend(
            slice
                .into_iter()
                .take_while(|h| h.values.first().is_some_and(|&v| good(key, v) >= t)),
        );
        if hits.len() == run.top_n {
            return Ok(Some(finish(run, hits, n)?));
        }
        let got = u64::try_from(hits.len().saturating_sub(before)).unwrap_or(0);
        let need = u64::try_from(run.top_n.saturating_sub(hits.len())).unwrap_or(u64::MAX);
        let covered = k.saturating_sub(k_prev);
        // Enough more values for the hits still wanted at the rate this
        // slice found them (twice over), at least doubling.
        let next = match covered.saturating_mul(need).checked_div(got) {
            Some(per) => k.saturating_add(per.saturating_mul(2)),
            None => k.saturating_mul(GROWTH_EMPTY),
        };
        k_prev = k;
        k = next.max(k.saturating_mul(2));
        prev = Some(tv);
    }
}

/// For a query of required terms and match-all clauses only, whose
/// [`crate::slices::estimated_matches`] is its smallest term's document
/// count: twice the values per match, so a slice bounded by that many values
/// a wanted hit is expected to hold the hits twice over. `None` for any other
/// query (an optional, prohibited or non-term clause), whose share of the
/// values is unknown: the bound stays the taken leaves' worst.
fn values_per_hit(query: &BooleanQuery, matches: u64, values: u64) -> Option<u64> {
    let plain = query.should.is_empty()
        && query.must_not.is_empty()
        && query
            .must
            .iter()
            .chain(&query.filter)
            .all(|c| matches!(c, Clause::Term(_) | Clause::MatchAllDocs(_)));
    if !plain || matches == 0 {
        return None;
    }
    Some(values.div_ceil(matches).saturating_mul(2))
}

/// The rest of the range once the slices stop: the top `run.top_n` after
/// `run.after`, by the one key.
///
/// The total is counted on its own (see [`finish`]), so nothing here needs
/// the collector's count, and the queue need not be the collector's either:
/// every match below the bound is read and kept in a buffer, which is cut
/// back to the best `top_n` (a selection, not a heap) whenever it fills, the
/// worst kept becoming the bar a later match must clear. The kept hits are
/// those of the ordinary search -- the same order, ties broken by document --
/// at a fraction of its cost where most matches are competitive: segments
/// whose values grow with the document, read against a descending sort.
fn rest(run: &Run<'_, '_>) -> Result<Vec<FieldDoc>> {
    #[cfg(test)]
    tests::RESTS.with(|c| c.set(c.get().saturating_add(1)));
    let key = &run.sort[0];
    let top_n = run.top_n;
    if top_n == 0 {
        return Ok(Vec::new());
    }
    // The order: better key first, then the smaller document.
    let rank = |g: i128, doc: i32| (g, std::cmp::Reverse(doc));
    let after = match run.after {
        None => None,
        Some(a) => match a.values.first() {
            Some(&v) => Some(rank(good(key, v), a.doc)),
            None => return ordinary(run),
        },
    };
    let mut tf = TopField::new(run.sort, top_n, 0, run.after);
    for c in &mut tf.comps {
        c.pruning = Pruning::None;
    }
    let clause = rewritten_clause(run.query);
    let cap = top_n.saturating_mul(4).max(256);
    let mut buf: Vec<(i128, i32, i64)> = Vec::with_capacity(cap.min(1 << 14));
    // The worst hit kept after the last cut, once `top_n` are kept.
    let mut bar: Option<(i128, std::cmp::Reverse<i32>)> = None;
    let cut = |buf: &mut Vec<(i128, i32, i64)>| {
        if buf.len() > top_n {
            buf.select_nth_unstable_by(top_n - 1, |a, b| rank(b.0, b.1).cmp(&rank(a.0, a.1)));
            buf.truncate(top_n);
        }
        if buf.len() == top_n {
            buf.iter().map(|h| rank(h.0, h.1)).min()
        } else {
            None
        }
    };
    for (i, (seg, reader)) in run.segments.iter().zip(run.readers).enumerate() {
        let ctx = leaf_context(run, seg, i);
        let Some(child) = exec::build::child(&ctx, &clause, 1.0, Mode::NoScores, true)? else {
            continue;
        };
        let mut scorer = child.into_scorer(Mode::NoScores);
        let mut leaf = open_leaf(&mut tf, reader, seg, scorer.cost())?;
        let Some(LeafKey::Numeric(column)) = leaf.keys.first_mut() else {
            return ordinary(run);
        };
        let base = seg.doc_base;
        let two_phase = scorer.two_phase();
        let mut doc = scorer.next_doc()?;
        while doc != NO_MORE_DOCS {
            if seg.live_docs.is_none_or(|l| l.get_doc(doc)) && (!two_phase || scorer.matches()?) {
                let v = match column.quick_value(doc) {
                    Some(v) => v,
                    None => column.value(doc)?,
                };
                let g = good(key, v);
                let global = base.saturating_add(doc);
                let r = rank(g, global);
                if after.is_none_or(|a| r < a) && bar.is_none_or(|b| r > b) {
                    buf.push((g, global, v));
                    if buf.len() >= cap {
                        bar = cut(&mut buf);
                    }
                }
            }
            doc = scorer.next_doc()?;
        }
    }
    cut(&mut buf);
    buf.sort_unstable_by_key(|h| std::cmp::Reverse(rank(h.0, h.1)));
    Ok(buf
        .into_iter()
        .map(|(_, doc, v)| FieldDoc {
            doc,
            values: smallvec::smallvec![v],
            terms: Vec::new(),
        })
        .collect())
}

/// [`rest`] by the ordinary search, for what it does not read itself.
fn ordinary(run: &Run<'_, '_>) -> Result<Vec<FieldDoc>> {
    let all: Vec<usize> = (0..run.segments.len().min(run.readers.len())).collect();
    Ok(search_segments(run, &all)?.hits)
}

/// The hits, with the total counted for the original query.
fn finish(run: &Run<'_, '_>, hits: Vec<FieldDoc>, n: u64) -> Result<TopFieldDocs> {
    Ok(TopFieldDocs {
        hits,
        total: count(run.segments, run.query, run.total_hits_threshold, n)?,
        max_score: f32::NAN,
    })
}

/// The `searchAfter` of a slice: the request's own for the first, else the
/// last bound with no document after it at that value (`(prev,
/// Integer.MAX_VALUE)`: only worse values pass), whichever comes later.
fn slice_after(key: &SortField, after: Option<&FieldDoc>, prev: Option<i64>) -> Option<FieldDoc> {
    let bound = prev.map(|p| FieldDoc {
        doc: i32::MAX,
        values: smallvec::smallvec![p],
        terms: Vec::new(),
    });
    match (after, bound) {
        (None, b) => b,
        (Some(a), None) => Some(a.clone()),
        (Some(a), Some(b)) => {
            let av = a.values.first().map_or(i128::MAX, |&v| good(key, v));
            let bv = b.values.first().map_or(i128::MAX, |&v| good(key, v));
            // The later of the two in the sort's order.
            Some(
                if (av, std::cmp::Reverse(a.doc)) < (bv, std::cmp::Reverse(b.doc)) {
                    a.clone()
                } else {
                    b
                },
            )
        }
    }
}

/// The total `TopFieldCollector` reports for `query`: exact while below
/// `threshold` (raised to the queue size, as `TopFieldCollectorManager`
/// does), a lower bound once the count passes it.
fn count(
    segments: &[OpenSegment<'_>],
    query: &BooleanQuery,
    threshold: u64,
    n: u64,
) -> Result<TotalHits> {
    let limit = threshold.max(n).saturating_add(1);
    let mut total = 0u64;
    // Count the original query through the same no-score cache as the
    // ordinary collector. A slice's extra range must never enter this key.
    let mut clause = None;
    for seg in segments {
        if let crate::terminate::LeafCount::Whole(c) = crate::terminate::leaf_count(seg, query)? {
            total = total.saturating_add(c);
            if total >= limit {
                break;
            }
            continue;
        }
        // The competitive slice already found the top hits. When every
        // possible match in this leaf must be counted, use the ordinary
        // exact count path (including its query cache and dense bitsets).
        // Keep the early-stop iterator for low track_total_hits limits.
        if seg
            .max_doc
            .is_some_and(|max| limit.saturating_sub(total) > max as u64)
            && query
                .must
                .iter()
                .chain(&query.filter)
                .chain(&query.should)
                .nth(1)
                .is_some()
            && query.must_not.is_empty()
        {
            total =
                total.saturating_add(crate::count_boolean_query_segment_with(seg, query, None)?);
            continue;
        }
        let ctx = exec::LeafContext {
            fields: seg.fields,
            doc_in: seg.doc_in,
            pos_in: seg.pos_in,
            pay_in: seg.pay_in,
            live_docs: seg.live_docs,
            points: seg.points,
            norms: None,
            global: None,
            max_doc: seg.max_doc,
            cache: seg.cache,
            reader: seg.reader,
            similarity: seg.similarity,
        };
        let original = clause.get_or_insert_with(|| rewritten_clause(query));
        let Some(child) = exec::build::child(&ctx, original, 1.0, Mode::NoScores, true)? else {
            continue;
        };
        let mut scorer = child.into_scorer(Mode::NoScores);
        let mut doc = exec::exact_next(scorer.as_mut())?;
        while doc != NO_MORE_DOCS {
            if seg.live_docs.is_none_or(|l| l.get_doc(doc)) {
                total = total.saturating_add(1);
                if total >= limit {
                    return Ok(TotalHits {
                        value: total,
                        relation: TotalHitsRelation::GreaterThanOrEqualTo,
                    });
                }
            }
            doc = exec::exact_next(scorer.as_mut())?;
        }
    }
    // Past the threshold Lucene's collector reports a lower bound even when
    // it went on counting.
    let relation = if total >= limit {
        TotalHitsRelation::GreaterThanOrEqualTo
    } else {
        TotalHitsRelation::EqualTo
    };
    Ok(TotalHits {
        value: total,
        relation,
    })
}

/// The point ranges every match of `query` must fall in: its required
/// (`must`/`filter`) point ranges, through required nested booleans and
/// constant-score and boost wrappers.
fn required_ranges(query: &BooleanQuery) -> Vec<&PointsRangeQuery> {
    fn clause<'q>(c: &'q Clause, out: &mut Vec<&'q PointsRangeQuery>) {
        match c {
            Clause::PointsRange(r) => out.push(r),
            Clause::Boolean(b) => boolean(b, out),
            Clause::ConstantScore(c) => clause(&c.inner, out),
            Clause::Boost(b) => clause(&b.inner, out),
            // What OpenSearch builds for a range on an indexed field with doc values: both sides
            // match the same documents.
            Clause::Extended(e) => {
                if let ExtendedQuery::IndexOrDocValues(q) = &**e {
                    clause(&q.index_query, out);
                }
            }
            _ => {}
        }
    }
    fn boolean<'q>(b: &'q BooleanQuery, out: &mut Vec<&'q PointsRangeQuery>) {
        for c in b.must.iter().chain(&b.filter) {
            clause(c, out);
        }
        // A lone `should` is required too.
        if let ([], [], [only]) = (&b.must[..], &b.filter[..], &b.should[..]) {
            if b.minimum_should_match <= 1 {
                clause(only, out);
            }
        }
    }
    let mut out = Vec::new();
    boolean(query, &mut out);
    out
}

/// Whether `range` (8-byte, as [`PointsRangeQuery`] packs it) matches
/// nothing in `seg`: the segment's points for the field lie wholly outside,
/// or it has none.
fn misses(seg: &OpenSegment<'_>, range: &PointsRangeQuery) -> bool {
    let Some(points) = seg.points else {
        return false;
    };
    let Some(field) = points
        .field_number(&range.field)
        .and_then(|n| points.reader.field(n))
    else {
        return true;
    };
    if field.num_dims != 1 || field.bytes_per_dim != 8 {
        return false;
    }
    match (
        unpack(&field.min_packed_value),
        unpack(&field.max_packed_value),
    ) {
        (Some(lo), Some(hi)) => range.max < lo || range.min > hi,
        _ => false,
    }
}
