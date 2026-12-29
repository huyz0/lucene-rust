//! `LongDistanceFeatureQuery` (`LongField.newDistanceFeatureQuery`): every
//! document with a value for a `long` field, scored by how close the value is
//! to an origin -- `weight * pivot / (pivot + |value - origin|)` -- with the
//! field's points used to skip the documents that can no longer compete once
//! the collector has a threshold.
//!
//! Ported from `LongDistanceFeatureQuery.DistanceScorer` as
//! `DefaultBulkScorer` drives it: the scorer iterates the documents with
//! doc values; whenever the collector's minimum competitive score rises, it
//! computes the largest distance that can still reach it and, when the
//! points say few enough documents lie within it, replaces its iterator by
//! those documents (after the current one).

use lucene_codecs::doc_values::{NumericReader, PresentDocs, SortedNumericReader};
use lucene_codecs::field_infos::DocValuesType;
use lucene_codecs::points::{IntersectVisitor, PointsReader, Relation};
use lucene_index::document::sortable_bytes_to_long;

use super::{field_info, reader, DocumentQuery, LeafScorer};
use crate::collector::ScoringCollector;
use crate::exec::{Scorer, NO_MORE_DOCS};
use crate::multi_segment::OpenSegment;
use crate::{Error, Result};

const MIN_SKIP_INTERVAL: i32 = 32;
const MAX_SKIP_INTERVAL: i32 = 8192;

/// `LongDistanceFeatureQuery`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LongDistanceFeatureQuery {
    pub field: String,
    pub origin: i64,
    pub pivot_distance: i64,
}

impl LongDistanceFeatureQuery {
    /// `LongDistanceFeatureQuery(field, origin, pivotDistance)`: the pivot
    /// must be positive.
    pub fn new(field: impl Into<String>, origin: i64, pivot_distance: i64) -> Result<Self> {
        if pivot_distance <= 0 {
            return Err(Error::DocumentQuery(format!(
                "pivotDistance must be > 0, got {pivot_distance}"
            )));
        }
        Ok(LongDistanceFeatureQuery {
            field: field.into(),
            origin,
            pivot_distance,
        })
    }

    /// `DistanceScorer.score(distance)`.
    fn score(&self, boost: f32, distance: i64) -> f32 {
        let pivot = self.pivot_distance as f64;
        (f64::from(boost) * (pivot / (pivot + distance as f64))) as f32
    }

    /// The distance of `value` from the origin, `Long.MAX_VALUE` when it
    /// overflows.
    fn distance(&self, value: i64) -> i64 {
        let d = value.max(self.origin).wrapping_sub(value.min(self.origin));
        if d < 0 {
            i64::MAX
        } else {
            d
        }
    }

    /// `selectValue`: of a document's ascending values, the one closest to
    /// the origin (the lower on a tie).
    fn select_value(&self, values: &[i64]) -> Option<i64> {
        let first = *values.first()?;
        if values.len() == 1 || first >= self.origin {
            return Some(first);
        }
        let mut previous = first;
        for &next in &values[1..] {
            if next >= self.origin {
                let below = (self.origin.wrapping_sub(previous)) as u64;
                let above = (next.wrapping_sub(self.origin)) as u64;
                return Some(if below < above { previous } else { next });
            }
            previous = next;
        }
        Some(previous)
    }

    /// `computeMaxDistance(minScore, previousMaxDistance)`: the largest
    /// distance still scoring at least `min_score`.
    fn compute_max_distance(&self, boost: f32, min_score: f32, previous: i64) -> i64 {
        if self.score(boost, previous) >= min_score {
            return previous;
        }
        let (mut min, mut max) = (0i64, previous);
        while max.wrapping_sub(min) > 1 {
            let mid = ((min as u64).wrapping_add(max as u64) >> 1) as i64;
            if self.score(boost, mid) >= min_score {
                min = mid;
            } else {
                max = mid;
            }
        }
        min
    }
}

/// The field's values, singleton or multi-valued (with a document's values).
enum Values<'a> {
    Numeric(NumericReader<'a>),
    Sorted(SortedNumericReader<'a>, Vec<i64>),
}

/// What a distance feature query brings to its [`DistanceScorer`].
pub(crate) trait Near {
    /// The score of `doc`'s value closest to the origin, `None` without one.
    fn score(&mut self, doc: i32) -> Result<Option<f32>>;
    /// Whether the scorer asks the points at its `rises`-th minimum
    /// competitive score.
    fn asks(&self, rises: i32) -> bool;
    /// Takes in the largest distance that still scores `min_score`; `false`
    /// when it did not change.
    fn narrow(&mut self, min_score: f32) -> bool;
    /// The documents after `doc` within that distance, ascending, and the
    /// cost of their set; `None` when there are `threshold` or more.
    fn documents(&self, doc: i32, threshold: i64) -> Result<Option<(Vec<i32>, i64)>>;
    /// Hears whether the `rises`-th ask found few enough documents.
    fn asked(&mut self, _rises: i32, _found: bool) {}
}

/// `DistanceScorer`: the documents with a value, or, once a minimum
/// competitive score leaves few that can reach it, those.
pub(crate) struct DistanceScorer<'a, N> {
    near: N,
    boost: f32,
    /// The documents with a value.
    all: PresentDocs<'a>,
    /// The documents left once the points narrowed them, and where the next
    /// one is.
    listed: Option<(Vec<i32>, usize)>,
    doc: i32,
    /// `it.cost()`.
    cost: i64,
    /// `leadCost`: how many documents the search looks at, `None` when that
    /// has to be judged by the ones it asked for so far.
    lead_cost: Option<i64>,
    max_doc: i32,
    /// Whether documents below the minimum competitive score may be left out
    /// (`ScoreMode.TOP_SCORES`).
    prune: bool,
    /// How many documents were asked for.
    visited: i64,
    /// How often the minimum competitive score rose.
    rises: i32,
}

impl<'a, N: Near> DistanceScorer<'a, N> {
    pub(crate) fn new(
        near: N,
        boost: f32,
        all: PresentDocs<'a>,
        max_doc: i32,
        prune: bool,
    ) -> Self {
        Self {
            near,
            boost,
            cost: all.cost(),
            all,
            listed: None,
            doc: -1,
            lead_cost: None,
            max_doc,
            prune,
            visited: 0,
            rises: 0,
        }
    }

    /// The query on its own over a leaf, as `DefaultBulkScorer` runs it.
    pub(crate) fn score_live(
        mut self,
        leaf: &OpenSegment<'_>,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.lead_cost = Some(self.cost);
        // The leaf collector's `minCompetitiveScore`: the last one pushed.
        let mut last_min = 0.0;
        loop {
            // `TopScoreDocCollector.updateMinCompetitiveScore`, which runs when
            // a leaf starts (`setScorer`) and after a collected document raises
            // the queue's bar: `Math.nextUp` of the worst kept score (a tie
            // loses to the earlier document), pushed only when it is above the
            // leaf's last push, so a NaN never is.
            let min_score = crate::bulk_scorer::min_competitive_score(collector);
            if min_score > last_min {
                last_min = min_score;
                self.set_min_competitive_score(min_score)?;
            }
            let doc = loop {
                let doc = self.next_doc()?;
                if doc == NO_MORE_DOCS {
                    return Ok(());
                }
                if leaf.live_docs.is_none_or(|bits| bits.get_doc(doc)) {
                    break doc;
                }
            };
            collector.collect(doc, self.score()?);
        }
    }

    /// The smaller of the lead cost and this scorer's own.
    fn least_cost(&self) -> i64 {
        let lead = self.lead_cost.unwrap_or_else(|| {
            let seen = i64::from(self.doc.max(0)).saturating_add(1);
            self.visited
                .saturating_mul(i64::from(self.max_doc))
                .checked_div(seen)
                .unwrap_or(0)
        });
        lead.min(self.cost)
    }
}

impl<N: Near> Scorer for DistanceScorer<'_, N> {
    fn doc_id(&self) -> i32 {
        self.doc
    }

    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc.saturating_add(1))
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        self.visited = self.visited.saturating_add(1);
        self.doc = match &mut self.listed {
            None => self.all.advance(target)?,
            Some((docs, at)) => {
                if docs.get(*at).is_some_and(|&d| d < target) {
                    let rest = docs.get(*at..).unwrap_or_default();
                    *at = at.saturating_add(rest.partition_point(|&d| d < target));
                }
                let doc = docs.get(*at).copied().unwrap_or(NO_MORE_DOCS);
                *at = at.saturating_add(1);
                doc
            }
        };
        Ok(self.doc)
    }

    fn cost(&self) -> i64 {
        self.cost
    }

    /// A document the points found without a doc value scores 0.
    fn score(&mut self) -> Result<f32> {
        Ok(self.near.score(self.doc)?.unwrap_or(0.0))
    }

    /// `boost * pivot / (pivot + distance)`: at most `boost`.
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(self.boost)
    }

    fn set_min_competitive_score(&mut self, min_score: f32) -> Result<()> {
        if !self.prune {
            return Ok(());
        }
        if min_score > self.boost {
            // `it = DocIdSetIterator.empty()`.
            self.listed = Some((Vec::new(), 0));
            self.cost = 0;
            return Ok(());
        }
        self.rises = self.rises.saturating_add(1);
        if !self.near.asks(self.rises) || !self.near.narrow(min_score) {
            return Ok(());
        }
        let threshold = self.least_cost() >> 3;
        let found = self.near.documents(self.doc, threshold)?;
        self.near.asked(self.rises, found.is_some());
        if let Some((docs, cost)) = found {
            self.listed = Some((docs, 0));
            self.cost = cost;
        }
        Ok(())
    }
}

/// [`Near::documents`] over the points of `field`: what `visitor`, whose
/// documents and set `parts` gives, collects.
pub(crate) fn documents_in<V: IntersectVisitor>(
    points: &PointsReader<'_>,
    field: i32,
    mut visitor: V,
    threshold: i64,
    parts: impl FnOnce(V) -> (Vec<i32>, BuilderCost),
) -> Result<Option<(Vec<i32>, i64)>> {
    if points.estimate_point_count_bounded(field, &mut visitor, threshold)? >= threshold {
        return Ok(None);
    }
    points.intersect(field, &mut visitor)?;
    let (mut docs, builder) = parts(visitor);
    docs.sort_unstable();
    docs.dedup();
    let cost = builder.cost(docs.len());
    Ok(Some((docs, cost)))
}

/// The `IntersectVisitor` of `setMinCompetitiveScore`: documents after `doc`
/// with a point in `[min, max]`.
struct NearVisitor {
    doc: i32,
    min: i64,
    max: i64,
    docs: Vec<i32>,
    builder: BuilderCost,
}

impl NearVisitor {
    fn add(&mut self, doc_id: i32) {
        self.docs.push(doc_id);
        self.builder.add();
    }
}

impl IntersectVisitor for NearVisitor {
    fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        let lo = sortable_bytes_to_long(min_packed);
        let hi = sortable_bytes_to_long(max_packed);
        if lo > self.max || hi < self.min {
            Relation::CellOutsideQuery
        } else if lo < self.min || hi > self.max {
            Relation::CellCrossesQuery
        } else {
            Relation::CellInsideQuery
        }
    }

    fn visit(&mut self, doc_id: i32) {
        if doc_id > self.doc {
            self.add(doc_id);
        }
    }

    fn grow(&mut self, count: usize) {
        self.builder.grow(i64::try_from(count).unwrap_or(i64::MAX));
    }

    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        if doc_id <= self.doc {
            return;
        }
        let v = sortable_bytes_to_long(packed_value);
        if v >= self.min && v <= self.max {
            self.add(doc_id);
        }
    }
}

/// `DocIdSetBuilder(maxDoc)`'s bookkeeping, as far as the cost of the set
/// it builds: a buffer-backed set costs its distinct documents, a set that
/// outgrew `maxDoc >>> 7` (counted in announced `grow`s, not documents) and
/// became a bitset costs every `grow` announced since -- which then decides
/// the next narrowing's threshold, so it is reproduced exactly.
#[derive(Debug, Clone)]
pub(crate) struct BuilderCost {
    threshold: i64,
    total_allocated: i64,
    /// `(array.length, length)` per buffer.
    buffers: Vec<(i64, i64)>,
    bitset: bool,
    counter: i64,
}

impl BuilderCost {
    pub(crate) fn new(max_doc: i32) -> Self {
        BuilderCost {
            threshold: i64::from((max_doc as u32) >> 7),
            total_allocated: 0,
            buffers: Vec::new(),
            bitset: false,
            counter: -1,
        }
    }

    /// `grow(numDocs)`.
    pub(crate) fn grow(&mut self, num_docs: i64) {
        if self.bitset {
            self.counter = self.counter.saturating_add(num_docs);
        } else if self.total_allocated.saturating_add(num_docs) <= self.threshold {
            self.ensure_buffer_capacity(num_docs);
        } else {
            // `upgradeToBitSet`: the buffered documents, then this grow.
            self.counter = self.buffers.iter().map(|b| b.1).sum::<i64>();
            self.buffers.clear();
            self.bitset = true;
            self.counter = self.counter.saturating_add(num_docs);
        }
    }

    fn ensure_buffer_capacity(&mut self, num_docs: i64) {
        let Some(&(cap, len)) = self.buffers.last() else {
            let c = self.additional_capacity(num_docs);
            self.add_buffer(c);
            return;
        };
        if cap.saturating_sub(len) >= num_docs {
            return;
        }
        let c = self.additional_capacity(num_docs);
        if len < cap.saturating_sub(cap >> 3) {
            // `growBuffer`.
            if let Some(last) = self.buffers.last_mut() {
                last.0 = last.0.saturating_add(c);
            }
            self.total_allocated = self.total_allocated.saturating_add(c);
        } else {
            self.add_buffer(c);
        }
    }

    fn additional_capacity(&self, num_docs: i64) -> i64 {
        let c = self.total_allocated.max(num_docs.saturating_add(1)).max(32);
        c.min(self.threshold.saturating_sub(self.total_allocated))
    }

    fn add_buffer(&mut self, len: i64) {
        self.buffers.push((len, 0));
        self.total_allocated = self.total_allocated.saturating_add(len);
    }

    /// `BulkAdder.add(doc)`.
    pub(crate) fn add(&mut self) {
        if !self.bitset {
            if let Some(last) = self.buffers.last_mut() {
                last.1 = last.1.saturating_add(1);
            }
        }
    }

    /// `build().iterator().cost()`, given the distinct documents added.
    pub(crate) fn cost(&self, distinct: usize) -> i64 {
        if self.bitset {
            self.counter
        } else {
            i64::try_from(distinct).unwrap_or(i64::MAX)
        }
    }
}

/// [`LongDistanceFeatureQuery`]'s part of its scorer.
struct LongNear<'a> {
    query: LongDistanceFeatureQuery,
    boost: f32,
    values: Values<'a>,
    points: PointsReader<'a>,
    field: i32,
    max_doc: i32,
    max_distance: i64,
    skip: SkipInterval,
}

/// How often the points are asked once the minimum competitive score rose
/// 256 times.
struct SkipInterval {
    current: i32,
    /// Asks in a row that found too many documents.
    failed: i32,
}

impl SkipInterval {
    /// `updateSkipInterval(success)`.
    fn update(&mut self, success: bool) {
        if success {
            self.current = (self.current / 2).max(MIN_SKIP_INTERVAL);
            self.failed = 0;
        } else if self.failed >= 3 {
            self.current = self.current.saturating_mul(2).min(MAX_SKIP_INTERVAL);
            self.failed = 0;
        } else {
            self.failed = self.failed.saturating_add(1);
        }
    }
}

impl Near for LongNear<'_> {
    fn score(&mut self, doc: i32) -> Result<Option<f32>> {
        let value = match &mut self.values {
            Values::Numeric(r) => r.value(doc)?,
            Values::Sorted(r, row) => {
                r.values(doc, row)?;
                self.query.select_value(row)
            }
        };
        let q = &self.query;
        Ok(value.map(|v| q.score(self.boost, q.distance(v))))
    }

    fn asks(&self, rises: i32) -> bool {
        let mask = self.skip.current.saturating_sub(1);
        rises <= 256 || (rises & mask) == mask
    }

    fn narrow(&mut self, min_score: f32) -> bool {
        let previous = self.max_distance;
        self.max_distance = self
            .query
            .compute_max_distance(self.boost, min_score, previous);
        self.max_distance != previous
    }

    fn documents(&self, doc: i32, threshold: i64) -> Result<Option<(Vec<i32>, i64)>> {
        let origin = self.query.origin;
        let mut min = origin.wrapping_sub(self.max_distance);
        if min > origin {
            min = i64::MIN;
        }
        let mut max = origin.wrapping_add(self.max_distance);
        if max < origin {
            max = i64::MAX;
        }
        let visitor = NearVisitor {
            doc,
            min,
            max,
            docs: Vec::new(),
            builder: BuilderCost::new(self.max_doc),
        };
        documents_in(&self.points, self.field, visitor, threshold, |v| {
            (v.docs, v.builder)
        })
    }

    fn asked(&mut self, rises: i32, found: bool) {
        if rises > 256 {
            self.skip.update(found);
        }
    }
}

impl LongDistanceFeatureQuery {
    /// `Weight.scorer`: `None` when no document of the leaf has a value.
    fn scorer<'a>(
        &self,
        leaf: &OpenSegment<'a>,
        boost: f32,
        top_scores: bool,
    ) -> Result<Option<DistanceScorer<'a, LongNear<'a>>>> {
        let Some(info) = field_info(leaf, &self.field)? else {
            return Ok(None);
        };
        if info.point_dimension_count == 0 {
            return Ok(None);
        }
        let r = reader(leaf)?;
        let (values, all) = match info.doc_values_type {
            DocValuesType::None => return Ok(None),
            DocValuesType::Numeric | DocValuesType::SortedNumeric => {
                let Some((meta, data)) = r.doc_values_for_field(info.number) else {
                    return Ok(None);
                };
                if let Some(e) = meta.numeric_entry(info.number) {
                    (
                        Values::Numeric(NumericReader::new(data, e)),
                        e.present_docs(data, r.max_doc)?,
                    )
                } else if let Some(e) = meta.sorted_numeric_entry(info.number) {
                    (
                        Values::Sorted(SortedNumericReader::new(data, e), Vec::new()),
                        e.present_docs(data, r.max_doc)?,
                    )
                } else {
                    return Ok(None);
                }
            }
            other => {
                return Err(Error::DocumentQuery(format!(
                    "unexpected docvalues type {} for field '{}' (expected one of \
                     [SORTED_NUMERIC, NUMERIC]). Re-index with correct docvalues type.",
                    lucene_index::document::doc_values_type_name(other),
                    self.field
                )))
            }
        };
        let near = LongNear {
            query: self.clone(),
            boost,
            values,
            points: r.points_reader()?,
            field: info.number,
            max_doc: r.max_doc,
            max_distance: i64::MAX,
            skip: SkipInterval {
                current: MIN_SKIP_INTERVAL,
                failed: 0,
            },
        };
        Ok(Some(DistanceScorer::new(
            near, boost, all, r.max_doc, top_scores,
        )))
    }
}

impl DocumentQuery for LongDistanceFeatureQuery {
    crate::document::equals_by_value!();

    fn reads_no_terms(&self) -> bool {
        true
    }

    /// `boost * pivot / (pivot + distance)`: at most `boost`.
    fn constant_score(&self) -> bool {
        false
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        match self.scorer(leaf, boost, true)? {
            Some(scorer) => scorer.score_live(leaf, collector),
            None => Ok(()),
        }
    }

    fn leaf_scorer<'a>(
        &self,
        leaf: &OpenSegment<'a>,
        boost: f32,
        top_scores: bool,
    ) -> Result<Option<LeafScorer<'a>>> {
        Ok(Some(LeafScorer::of(self.scorer(leaf, boost, top_scores)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_distances_and_scores() {
        let q = LongDistanceFeatureQuery::new("f", 10, 5).unwrap();
        assert!(LongDistanceFeatureQuery::new("f", 10, 0).is_err());
        assert_eq!(q.select_value(&[]), None);
        assert_eq!(q.select_value(&[3]), Some(3));
        assert_eq!(q.select_value(&[12, 20]), Some(12));
        assert_eq!(
            q.select_value(&[7, 13]),
            Some(13),
            "a tie goes to the upper"
        );
        assert_eq!(q.select_value(&[8, 13]), Some(8));
        assert_eq!(q.select_value(&[7, 12]), Some(12));
        assert_eq!(q.select_value(&[1, 2, 3]), Some(3));
        assert_eq!(q.distance(3), 7);
        assert_eq!(q.distance(i64::MIN), i64::MAX, "overflow saturates");
        assert_eq!(q.score(2.0, 0), 2.0);
        assert_eq!(q.score(1.0, 5), 0.5);
        let d = q.compute_max_distance(1.0, 0.5, i64::MAX);
        assert!(q.score(1.0, d) >= 0.5 && q.score(1.0, d + 1) < 0.5);
        assert_eq!(q.compute_max_distance(1.0, 0.1, 3), 3);
        let mut skip = SkipInterval {
            current: 64,
            failed: 0,
        };
        skip.update(true);
        assert_eq!(skip.current, 32);
        for _ in 0..4 {
            skip.update(false);
        }
        assert_eq!(skip.current, 64);
        let mut v = NearVisitor {
            doc: 5,
            min: 0,
            max: 10,
            docs: Vec::new(),
            builder: BuilderCost::new(1000),
        };
        let b = |x: i64| lucene_index::document::long_to_sortable_bytes(x);
        assert_eq!(v.compare(&b(11), &b(20)), Relation::CellOutsideQuery);
        assert_eq!(v.compare(&b(-1), &b(5)), Relation::CellCrossesQuery);
        assert_eq!(v.compare(&b(1), &b(5)), Relation::CellInsideQuery);
        v.visit(4);
        v.visit(6);
        v.visit_with_value(7, &b(3));
        v.visit_with_value(8, &b(30));
        v.visit_with_value(2, &b(3));
        assert_eq!(v.docs, vec![6, 7]);
        // `grow` reaches the builder: past `maxDoc >>> 7` it is a bitset
        // whose cost is the announced count.
        v.grow(100);
        assert!(v.builder.bitset);
        assert_eq!(v.builder.cost(2), 100);
    }

    #[test]
    fn builder_cost_follows_doc_id_set_builder() {
        // 1000 docs: threshold 7. A small grow buffers (cost = distinct docs).
        let mut b = BuilderCost::new(1000);
        b.grow(2);
        b.add();
        b.add();
        assert!(!b.bitset);
        assert_eq!(b.total_allocated, 7, "max(32, 3) capped at the threshold");
        assert_eq!(b.cost(2), 2);
        b.grow(0);
        assert!(!b.bitset, "fits the buffer");
        // Past the threshold: a bitset counting the buffered documents and
        // every grow announced from then on.
        b.grow(3);
        assert!(b.bitset);
        assert_eq!(b.counter, 2 + 3);
        b.grow(512);
        b.add();
        assert_eq!(b.cost(1), 517);
        // A full buffer gets a second one; a roomy one grows.
        let mut c = BuilderCost::new(100_000);
        c.grow(10);
        for _ in 0..32 {
            c.add();
        }
        c.grow(5);
        assert_eq!(c.buffers.len(), 2, "{:?}", c.buffers);
        let mut g = BuilderCost::new(100_000);
        g.grow(40);
        g.add();
        g.grow(100);
        assert_eq!(g.buffers.len(), 1);
        assert!(g.buffers[0].0 >= 141);
        assert_eq!(g.cost(1), 1);
    }
}
