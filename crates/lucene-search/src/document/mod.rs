//! The queries, sort fields and value sources of Lucene's `document`
//! package: what `IntField.newRangeQuery`, `FeatureField.newSaturationQuery`,
//! `IntRange.newIntersectsQuery`, `SortedSetDocValuesField.newSlowRangeQuery`
//! and the rest of the package's factories build, run over the fields
//! `lucene_index::document` writes.
//!
//! # Shape
//!
//! Each Java query class is a struct implementing [`DocumentQuery`], whose
//! [`DocumentQuery::score_leaf`] is that query's `Weight.scorerSupplier(..)
//! .get(..)` driven by `DefaultBulkScorer` over one segment: every live match
//! in ascending doc-id order, with its score, into a [`ScoringCollector`].
//! [`DocumentQuery::rewrite`] is `Query.rewrite(IndexSearcher)`.
//! [`search_top_docs`] is `IndexSearcher.search(query, n)` over a reader's
//! segments.
//!
//! The factories keep Java's class/method names as module/function names:
//! `IntPoint.newRangeQuery(field, lo, hi)` is
//! [`int_point::new_range_query`]`(field, lo, hi)`, and so on. A factory that
//! wraps its query in a `BoostQuery` returns a [`Boosted`] query.
//!
//! # Deliberate differences
//!
//! - `IndexOrDocValuesQuery` picks the points side whenever the segment has
//!   the field's points (Java picks by cost; the hits and constant scores are
//!   the same either way) and the doc-values side otherwise.
//! - `IndexSortSortedNumericDocValuesRangeQuery`, which `IntField` and
//!   `LongField` wrap their range query in, is not applied: it only chooses a
//!   cheaper way to the same hits.
//! - `QueryVisitor`, `hashCode`/`toString` and query caching are not
//!   ported. `equals` is [`DocumentQuery::equals`]: Java's value equality
//!   for the geo point queries (and the queries they build), `Object`'s
//!   identity for the rest.

pub mod dense_bulk;
mod distance_feature;
pub mod doc_values_queries;
mod feature;
pub mod geo;
mod point_queries;
mod range_queries;

use std::any::Any;
use std::fmt;

use lucene_codecs::field_infos::FieldInfo;

use crate::collector::{LeafCollector, ScoreDoc, ScoringCollector, TopDocsCollector, TotalHits};
use crate::directory_reader::{ExistsDocs, SegmentReader};
use crate::multi_segment::OpenSegment;
use crate::{Error, Result};

pub use distance_feature::LongDistanceFeatureQuery;
pub use doc_values_queries::{
    keyword_field, numeric_doc_values_field, sorted_doc_values_field,
    sorted_numeric_doc_values_field, sorted_set_doc_values_field, DocValuesLongHashSet,
    DocValuesTermInSetQuery, RangeBulkScorer, SortedNumericDocValuesRangeQuery,
    SortedNumericDocValuesSetQuery, SortedSetDocValuesRangeQuery, SortedSetSelector,
    SortedSkipperScorerSupplier, TermConstantScoreQuery, TermInSetConstantScoreQuery,
};
pub use feature::{
    feature_field, FeatureDoubleValues, FeatureDoubleValuesSource, FeatureFunction, FeatureQuery,
    FeatureSortField,
};
pub use point_queries::{
    binary_point, double_field, double_point, float_field, float_point, inet_address_point,
    int_field, int_point, long_field, long_point, IndexOrDocValuesQuery, NumericSelector,
    PointInSetQuery, PointRangeQuery,
};
pub use range_queries::{
    double_range, double_range_doc_values_field, float_range, float_range_doc_values_field,
    inet_address_range, int_range, int_range_doc_values_field, long_range,
    long_range_doc_values_field, BinaryRangeDocValues, BinaryRangeFieldRangeQuery, RangeFieldQuery,
};

/// Any query as [`Any`], so [`DocumentQuery::equals`] can check
/// `sameClassAs`.
pub trait AsAnyQuery {
    /// `self` as [`Any`].
    fn as_any_query(&self) -> &dyn Any;
}

impl<T: Any> AsAnyQuery for T {
    fn as_any_query(&self) -> &dyn Any {
        self
    }
}

/// `equals` of a query whose Java class compares its parameters.
macro_rules! equals_by_value {
    () => {
        fn equals(&self, other: &dyn $crate::document::DocumentQuery) -> bool {
            $crate::document::same_class::<Self>(other).is_some_and(|o| self == o)
        }
    };
}
pub(crate) use equals_by_value;

/// `sameClassAs(other)`: `other` as a `T`, if it is one.
pub(crate) fn same_class<T: Any>(other: &dyn DocumentQuery) -> Option<&T> {
    other.as_any_query().downcast_ref::<T>()
}

/// One document-package query: `Query.rewrite` plus the `Weight`'s scorer
/// over a segment. See the module doc.
pub trait DocumentQuery: AsAnyQuery + fmt::Debug + Send + Sync {
    /// Whether the query reads only points and doc values, never terms or
    /// postings: it runs as is on a segment holding no terms
    /// ([`crate::live_segment::whole_request`]).
    fn reads_no_terms(&self) -> bool {
        false
    }

    /// The field `Query.visit` checks `QueryVisitor.acceptField` against
    /// before visiting the query as a leaf; `None` visits it unconditionally.
    fn field(&self) -> Option<&str> {
        None
    }

    /// What `equals` compares beside the key of the clause that holds this
    /// query: a values source, which has no exact text. Nothing by default.
    fn identity(&self, id: &mut crate::identity::Identity) {
        let _ = id;
    }

    /// `Weight.isCacheable(ctx)` on `reader`'s segment.
    fn is_cacheable(&self, reader: Option<&crate::directory_reader::SegmentReader>) -> bool {
        let _ = reader;
        true
    }

    /// `Query.rewrite(IndexSearcher)` over the reader's `leaves`: `None` when
    /// the query rewrites to itself.
    fn rewrite(&self, leaves: &[OpenSegment<'_>]) -> Result<Option<Box<dyn DocumentQuery>>> {
        let _ = leaves;
        Ok(None)
    }

    /// Whether [`Self::rewrite`] may change the query: a query that must be
    /// rewritten against the reader before it scores (a saturation
    /// `FeatureQuery` without a pivot), which the searcher's rewrite
    /// ([`crate::rescorer::rewrite_rescore_clauses`]) then rewrites.
    fn needs_rewrite(&self) -> bool {
        false
    }

    /// Every live match of `leaf`, ascending by (leaf-local) doc id, with its
    /// score -- `boost` is the `boost` `createWeight` receives.
    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()>;

    /// [`Self::score_leaf`] restricted to `filter`'s documents (live ones of
    /// `leaf`), `None` for a clause without a filter. The default keeps the
    /// matches in `filter`; a query that searches differently under a filter
    /// (an approximate one) overrides it.
    fn score_leaf_filtered(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        filter: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        let Some(filter) = filter else {
            return self.score_leaf(leaf, boost, collector);
        };
        let mut kept = FilteredCollector {
            filter,
            inner: collector,
        };
        self.score_leaf(leaf, boost, &mut kept)
    }

    /// `Weight.scorer`, for a query that finds and scores its documents as it
    /// is asked for them; `None` for one whose matches [`Self::score_leaf`]
    /// lists up front. Only with `top_scores` may a minimum competitive score
    /// leave documents out.
    fn leaf_scorer<'a>(
        &self,
        leaf: &OpenSegment<'a>,
        boost: f32,
        top_scores: bool,
    ) -> Result<Option<LeafScorer<'a>>> {
        let _ = (leaf, boost, top_scores);
        Ok(None)
    }

    /// Whether this query scores `leaf` itself; `false` runs its clause's
    /// fallback there instead.
    fn scores_leaf(&self, leaf: &OpenSegment<'_>) -> Result<bool> {
        let _ = leaf;
        Ok(true)
    }

    /// The one term this query matches and the `SimScorer` that scores its
    /// postings at `boost`, when it is such a query (`FeatureQuery`): the
    /// scorer tree then runs it as a term, skipping blocks by their impacts.
    fn sim_term(&self, boost: f32) -> Option<SimTerm<'_>> {
        let _ = boost;
        None
    }

    /// Whether the query must see the segment's deletions itself (a KNN
    /// search, whose `k` best are `k` live documents): the scorer tree then
    /// passes them in [`OpenSegment::live_docs`].
    fn needs_live_docs(&self) -> bool {
        false
    }

    /// Whether a filter that matches nothing in a segment leaves the query
    /// nothing there (`AbstractKnnVectorQuery`: a null filter scorer is an
    /// empty leaf), rather than running it unfiltered.
    fn empty_filter_matches_nothing(&self) -> bool {
        false
    }

    /// Whether every match scores alike (a constant-score weight), so a
    /// scorer tree may keep just the set of matches and one score. `false`
    /// for a query whose scores vary by document.
    fn constant_score(&self) -> bool {
        true
    }

    /// `Query.equals(Object)`: `Object`'s identity unless the query
    /// overrides it with Java's value equality.
    fn equals(&self, other: &dyn DocumentQuery) -> bool {
        std::ptr::addr_eq(self.as_any_query(), other.as_any_query())
    }
}

/// What [`DocumentQuery::leaf_scorer`] answers: the leaf's scorer, or none
/// when nothing in the leaf matches.
pub struct LeafScorer<'a>(pub(crate) Option<crate::exec::BoxScorer<'a>>);

impl<'a> LeafScorer<'a> {
    pub(crate) fn of(scorer: Option<impl crate::exec::Scorer + 'a>) -> Self {
        Self(scorer.map(|s| Box::new(s) as crate::exec::BoxScorer<'a>))
    }
}

/// What [`DocumentQuery::sim_term`] answers: a field's term and its scorer.
pub struct SimTerm<'a> {
    pub field: &'a str,
    pub term: &'a [u8],
    pub scorer: std::sync::Arc<dyn crate::similarities::SimScorer>,
}

/// Passes on the matches in `filter`.
struct FilteredCollector<'a> {
    filter: &'a lucene_util::fixed_bit_set::FixedBitSet,
    inner: &'a mut dyn ScoringCollector,
}

impl ScoringCollector for FilteredCollector<'_> {
    fn collect(&mut self, doc: i32, score: f32) {
        if self.filter.get_doc(doc) {
            self.inner.collect(doc, score);
        }
    }
}

impl PartialEq for dyn DocumentQuery {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

/// `IndexSearcher.rewrite(query)`: rewritten until it stops changing.
pub fn rewrite(
    query: &dyn DocumentQuery,
    leaves: &[OpenSegment<'_>],
) -> Result<Option<Box<dyn DocumentQuery>>> {
    let mut current: Option<Box<dyn DocumentQuery>> = None;
    loop {
        let next = match &current {
            None => query.rewrite(leaves)?,
            Some(q) => q.rewrite(leaves)?,
        };
        match next {
            None => return Ok(current),
            Some(q) => current = Some(q),
        }
    }
}

/// `IndexSearcher.search(query, n)`'s answer.
#[derive(Debug, Clone, PartialEq)]
pub struct TopDocs {
    pub total_hits: TotalHits,
    /// Global doc ids, score descending, doc ascending on ties.
    pub score_docs: Vec<ScoreDoc>,
}

/// `IndexSearcher.search(query, n)` over `leaves` (in `doc_base` order):
/// rewritten, then each segment scored into one `TopScoreDocCollector`
/// (total hits exact up to 1,000, Java's default threshold).
pub fn search_top_docs(
    leaves: &[OpenSegment<'_>],
    query: &dyn DocumentQuery,
    n: usize,
) -> Result<TopDocs> {
    let rewritten = rewrite(query, leaves)?;
    let query: &dyn DocumentQuery = rewritten.as_deref().unwrap_or(query);
    let mut collector = TopDocsCollector::with_total_hits_threshold(n, 1000);
    for leaf in leaves {
        let mut lc = LeafCollector::new(&mut collector, leaf.doc_base);
        query.score_leaf(leaf, 1.0, &mut lc)?;
    }
    Ok(TopDocs {
        total_hits: collector.total_hits(),
        score_docs: collector.top_docs().to_vec(),
    })
}

/// Every match of `query` over `leaves`, as global doc ids with scores, in
/// doc-id order (`COMPLETE` score mode: nothing pruned).
pub fn search_all(leaves: &[OpenSegment<'_>], query: &dyn DocumentQuery) -> Result<Vec<ScoreDoc>> {
    let rewritten = rewrite(query, leaves)?;
    let query: &dyn DocumentQuery = rewritten.as_deref().unwrap_or(query);
    let mut all = AllHits::default();
    for leaf in leaves {
        let mut lc = LeafCollector::new(&mut all, leaf.doc_base);
        query.score_leaf(leaf, 1.0, &mut lc)?;
    }
    Ok(all.hits)
}

/// A collector keeping every hit.
#[derive(Debug, Default)]
struct AllHits {
    hits: Vec<ScoreDoc>,
}

impl ScoringCollector for AllHits {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.hits.push(ScoreDoc { doc_id, score });
    }
}

/// `BoostQuery`: `query` with its scores multiplied by `boost`, the way
/// `createWeight(searcher, scoreMode, boost)` passes it down.
#[derive(Debug)]
pub struct Boosted {
    query: Box<dyn DocumentQuery>,
    boost: f32,
}

impl Boosted {
    /// `BoostQuery(query, boost)`.
    ///
    /// # Errors
    /// A boost that is negative (`-0.0` included) or not finite, with Java's
    /// message.
    pub fn new(query: Box<dyn DocumentQuery>, boost: f32) -> Result<Self> {
        if !boost.is_finite() || boost.is_sign_negative() {
            return Err(Error::InvalidQuery(format!(
                "boost must be a positive float, got {}",
                lucene_util::geo::java_float_string(boost)
            )));
        }
        Ok(Boosted { query, boost })
    }

    /// The query boosted.
    pub fn query(&self) -> &dyn DocumentQuery {
        &*self.query
    }

    /// What its scores are multiplied by.
    pub fn boost(&self) -> f32 {
        self.boost
    }
}

impl DocumentQuery for Boosted {
    fn reads_no_terms(&self) -> bool {
        self.query.reads_no_terms()
    }

    fn equals(&self, other: &dyn DocumentQuery) -> bool {
        same_class::<Self>(other).is_some_and(|o| {
            self.boost.to_bits() == o.boost.to_bits() && self.query.equals(&*o.query)
        })
    }

    fn constant_score(&self) -> bool {
        self.query.constant_score()
    }

    fn sim_term(&self, boost: f32) -> Option<SimTerm<'_>> {
        self.query.sim_term(boost * self.boost)
    }

    fn needs_rewrite(&self) -> bool {
        self.query.needs_rewrite()
    }

    /// `BoostQuery.rewrite`: the inner query rewritten, the boost kept.
    fn rewrite(&self, leaves: &[OpenSegment<'_>]) -> Result<Option<Box<dyn DocumentQuery>>> {
        Ok(self.query.rewrite(leaves)?.map(|query| {
            let boost = self.boost;
            Box::new(Boosted { query, boost }) as Box<dyn DocumentQuery>
        }))
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.query.score_leaf(leaf, boost * self.boost, collector)
    }

    fn leaf_scorer<'a>(
        &self,
        leaf: &OpenSegment<'a>,
        boost: f32,
        top_scores: bool,
    ) -> Result<Option<LeafScorer<'a>>> {
        self.query.leaf_scorer(leaf, boost * self.boost, top_scores)
    }

    // `BoostQuery.createWeight` is the inner query's own weight: what that
    // asks of the segment and of a filter stands.
    fn score_leaf_filtered(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        filter: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.query
            .score_leaf_filtered(leaf, boost * self.boost, filter, collector)
    }

    fn identity(&self, id: &mut crate::identity::Identity) {
        self.query.identity(id);
    }

    fn is_cacheable(&self, reader: Option<&crate::directory_reader::SegmentReader>) -> bool {
        self.query.is_cacheable(reader)
    }

    fn scores_leaf(&self, leaf: &OpenSegment<'_>) -> Result<bool> {
        self.query.scores_leaf(leaf)
    }

    fn needs_live_docs(&self) -> bool {
        self.query.needs_live_docs()
    }

    fn empty_filter_matches_nothing(&self) -> bool {
        self.query.empty_filter_matches_nothing()
    }

    fn field(&self) -> Option<&str> {
        self.query.field()
    }
}

/// `MatchNoDocsQuery`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MatchNoDocs;

impl DocumentQuery for MatchNoDocs {
    /// `MatchNoDocsQuery.equals`: `sameClassAs` alone.
    fn equals(&self, other: &dyn DocumentQuery) -> bool {
        same_class::<Self>(other).is_some()
    }

    fn score_leaf(
        &self,
        _leaf: &OpenSegment<'_>,
        _boost: f32,
        _collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        Ok(())
    }
}

/// `MatchAllDocsQuery`: every live document, at the boost.
#[derive(Debug, Clone, Copy, Default)]
pub struct MatchAllDocs;

impl DocumentQuery for MatchAllDocs {
    /// `MatchAllDocsQuery.equals`: `sameClassAs` alone.
    fn equals(&self, other: &dyn DocumentQuery) -> bool {
        same_class::<Self>(other).is_some()
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        let max_doc = reader(leaf)?.max_doc;
        for doc in 0..max_doc {
            collect_live(leaf, doc, boost, collector);
        }
        Ok(())
    }
}

/// `FieldExistsQuery`: every live document with a value for `field` (its
/// norms, else its doc values), at the boost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldExists {
    pub field: String,
}

impl DocumentQuery for FieldExists {
    equals_by_value!();

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        let r = reader(leaf)?;
        match r.field_exists_docs(&self.field)? {
            ExistsDocs::None => {}
            ExistsDocs::All => {
                for doc in 0..r.max_doc {
                    collect_live(leaf, doc, boost, collector);
                }
            }
            ExistsDocs::Bits(bits) => {
                for doc in 0..r.max_doc {
                    if bits.get_doc(doc) {
                        collect_live(leaf, doc, boost, collector);
                    }
                }
            }
        }
        Ok(())
    }
}

/// The leaf's reader, which every document query needs.
pub fn reader<'a>(leaf: &OpenSegment<'a>) -> Result<&'a SegmentReader> {
    leaf.reader
        .ok_or_else(|| Error::DocumentQuery("a document query needs the segment's reader".into()))
}

/// The leaf's `FieldInfo` for `field`.
pub fn field_info<'a>(leaf: &OpenSegment<'a>, field: &str) -> Result<Option<&'a FieldInfo>> {
    Ok(reader(leaf)?
        .field_infos()
        .fields
        .iter()
        .find(|f| f.name == field))
}

/// Collects `doc` at `score` when it is live.
#[inline]
pub fn collect_live(
    leaf: &OpenSegment<'_>,
    doc: i32,
    score: f32,
    collector: &mut dyn ScoringCollector,
) {
    if leaf.live_docs.is_none_or(|bits| bits.get_doc(doc)) {
        collector.collect(doc, score);
    }
}

#[cfg(test)]
mod tests;
