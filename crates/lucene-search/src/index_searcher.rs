//! `IndexSearcher` as an object: the segments of one reader, their norms, a
//! similarity and a slicing, with `search`/`count`/`explain` and the
//! collector-driven entry points (`search(Query, Collector)`,
//! `search(Query, CollectorManager)`).
//!
//! Every method is a thin front over the free functions this crate already
//! had ([`crate::multi_segment`], [`crate::explain`]); what the object adds is
//! Lucene's shape -- the state `IndexSearcher` carries between calls, which
//! the rescorers ([`crate::rescorer`]), values sources
//! ([`crate::values_source`]) and reference managers
//! ([`crate::reference_manager`]) are written against.
//!
//! A collector is driven the way `IndexSearcher.search(List<LeafReaderContext>,
//! Weight, Collector)` drives one: the leaves in doc-base order, each document
//! shifted to its global id ([`LeafCollector`]), statistics reader-wide
//! (`IndexSearcher.collectionStatistics`/`termStatistics`).
//!
//! `setTimeout(queryTimeout)` wraps every leaf's bulk scorer in a
//! `TimeLimitingBulkScorer` ([`crate::exec::score_segment_time_limited`]),
//! which asks the timeout before each window of documents; a leaf it stops
//! keeps what it collected, the search moves on to the next leaf (which asks
//! again), and [`IndexSearcher::timed_out`] reports it from then on, as
//! Java's `partialResult` does (it is never reset).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::collector::{LeafCollector, ScoreMode, ScoringCollector};
use crate::collectors::CollectorManager;
use crate::explain::{explain_clause_with_stats, Explanation};
use crate::field_norms::FieldNorms;
use crate::multi_segment::{
    rewrite_points_ranges, search_boolean_query_multi_segment_maxscore_counting, OpenSegment,
};
use crate::query::{BooleanQuery, Clause};
use crate::reader::exitable::{QueryTimeout, TimeLimit};
use crate::similarities::{CollectionStatistics, Similarity, TermStatistics};
use crate::top_docs::{ShardScoreDoc, TopDocs};
use crate::{Error, Result};

/// `IndexSearcher.TOTAL_HITS_THRESHOLD`: `search(query, n)` counts hits
/// exactly up to this many.
pub const TOTAL_HITS_THRESHOLD: u64 = 1000;

/// Per-segment norms, as the multi-segment functions take them.
pub type SegmentNorms<'s, 'a> = Option<&'s HashMap<String, FieldNorms<'a>>>;

/// `IndexSearcher.termStatistics(term, docFreq, totalTermFreq)` and
/// `collectionStatistics(field)` as a subclass overrides them (Java's
/// `ShardIndexSearcher` sums every node's): handed this searcher's own
/// statistics, the statistics scoring uses instead. Every scored term's
/// statistics pass through it, under every similarity, in every search but
/// [`IndexSearcher::count`], which does not score.
pub trait StatisticsSource: Send + Sync {
    /// `termStatistics`: `local` is the reader's (`super.termStatistics`),
    /// asked only for a term the reader holds.
    ///
    /// # Errors
    /// Whatever gathering the statistics reports.
    fn term_statistics(
        &self,
        field: &str,
        term: &[u8],
        local: TermStatistics,
    ) -> Result<TermStatistics>;

    /// `collectionStatistics`: `local` is the reader's
    /// (`super.collectionStatistics`, `None` where no document has the
    /// field); `None` back keeps the reader's.
    ///
    /// # Errors
    /// Whatever gathering the statistics reports.
    fn collection_statistics(
        &self,
        field: &str,
        local: Option<CollectionStatistics>,
    ) -> Result<Option<CollectionStatistics>>;
}

/// When [`IndexSearcher::search_manager_escalating`] hands the rest of a
/// search to other threads.
#[derive(Debug, Clone, Copy)]
pub struct Escalation {
    /// The least time a search runs alone before it may be handed on.
    pub after: std::time::Duration,
    /// The least time a search must still have to go, by the share of the
    /// documents it has covered, for a hand-off to repay its cost.
    pub min_left: std::time::Duration,
    /// How many collectors the rest may be dealt to, asked at the moment of
    /// the hand-off (so it can follow the load then); 1 keeps the search
    /// on its thread.
    pub slices: fn() -> usize,
    /// Segments searched between looks at the clock; at least 1.
    pub step: usize,
}

/// `IndexSearcher` over already-opened segments.
pub struct IndexSearcher<'s, 'a> {
    segments: &'s [OpenSegment<'a>],
    norms: &'s [SegmentNorms<'s, 'a>],
    similarity: Option<&'s dyn Similarity>,
    statistics: Option<&'s dyn StatisticsSource>,
    slices: Vec<Vec<usize>>,
    /// Whether `segments` ascend by `docBase`, as a reader's leaves do.
    in_order: bool,
    /// `queryTimeout`.
    timeout: Option<Arc<dyn QueryTimeout>>,
    /// `partialResult`: set by the first search a timeout stopped.
    partial_result: AtomicBool,
    /// Test-framework ScorerIndexSearcher dispatch, carried to every slice.
    #[cfg(any(test, feature = "asserting"))]
    pub(crate) scorer_only: bool,
}

impl<'s, 'a> IndexSearcher<'s, 'a> {
    /// `new IndexSearcher(reader)`: every segment in one slice (no executor),
    /// the default BM25 similarity. `norms` has one entry per segment.
    ///
    /// # Errors
    /// [`Error::IllegalArgument`] when `norms` does not have one entry per
    /// segment.
    pub fn new(segments: &'s [OpenSegment<'a>], norms: &'s [SegmentNorms<'s, 'a>]) -> Result<Self> {
        if segments.len() != norms.len() {
            return Err(Error::IllegalArgument(format!(
                "{} segments but {} norms entries",
                segments.len(),
                norms.len()
            )));
        }
        Ok(Self {
            segments,
            norms,
            similarity: None,
            statistics: None,
            slices: vec![(0..segments.len()).collect()],
            in_order: segments.is_sorted_by_key(|s| s.doc_base),
            timeout: None,
            partial_result: AtomicBool::new(false),
            #[cfg(any(test, feature = "asserting"))]
            scorer_only: false,
        })
    }

    fn scorer_only_enabled(&self) -> bool {
        #[cfg(any(test, feature = "asserting"))]
        {
            self.scorer_only
        }
        #[cfg(not(any(test, feature = "asserting")))]
        {
            false
        }
    }

    /// `setTimeout(queryTimeout)`: every search from now on asks `timeout`
    /// before each window of documents a leaf's bulk scorer scores; `None`
    /// removes it.
    pub fn set_timeout(&mut self, timeout: Option<Arc<dyn QueryTimeout>>) {
        self.timeout = timeout;
    }

    /// `getTimeout()`.
    pub fn timeout(&self) -> Option<&Arc<dyn QueryTimeout>> {
        self.timeout.as_ref()
    }

    /// `timedOut()`: whether any search so far hit the timeout (its results
    /// were partial).
    pub fn timed_out(&self) -> bool {
        self.partial_result.load(Ordering::Relaxed)
    }

    /// Run a collection that cannot use partial results. A timed search
    /// needs its own interruption flag because callers can reuse this
    /// searcher concurrently and its public flag is cumulative.
    pub(crate) fn require_complete<T>(
        &self,
        collect: impl FnOnce(&Self) -> Result<T>,
    ) -> Result<T> {
        let Some(timeout) = &self.timeout else {
            return collect(self);
        };
        let local = Self {
            segments: self.segments,
            norms: self.norms,
            similarity: self.similarity,
            statistics: self.statistics,
            slices: self.slices.clone(),
            in_order: self.in_order,
            timeout: Some(Arc::clone(timeout)),
            partial_result: AtomicBool::new(false),
            #[cfg(any(test, feature = "asserting"))]
            scorer_only: self.scorer_only,
        };
        let result = collect(&local);
        let interrupted = local.timed_out();
        if interrupted {
            self.partial_result.store(true, Ordering::Relaxed);
        }
        let value = result?;
        if interrupted || timeout.should_exit() {
            return Err(Error::ExitingReader("collection cancelled".into()));
        }
        Ok(value)
    }

    /// `setSimilarity(similarity)`.
    pub fn set_similarity(&mut self, similarity: &'s dyn Similarity) {
        self.similarity = Some(similarity);
    }

    /// `getSimilarity()`: `None` is the default BM25.
    pub fn similarity(&self) -> Option<&'s dyn Similarity> {
        self.similarity
    }

    /// Overrides `termStatistics`/`collectionStatistics` with `source`
    /// (`None`: the reader's own, the default).
    pub fn set_statistics(&mut self, source: Option<&'s dyn StatisticsSource>) {
        self.statistics = source;
    }

    /// The [`StatisticsSource`] set, if any.
    pub fn statistics(&self) -> Option<&'s dyn StatisticsSource> {
        self.statistics
    }

    /// `collectionStatistics(field)`: the field's `docCount`,
    /// `sumTotalTermFreq` and `sumDocFreq` summed over the segments holding
    /// it, with the reader's `maxDoc`; `None` when no document has the
    /// field. Through the [`StatisticsSource`], when one is set.
    ///
    /// # Errors
    /// Whatever the [`StatisticsSource`] reports.
    pub fn collection_statistics(&self, field: &str) -> Result<Option<CollectionStatistics>> {
        let (mut doc_count, mut sum_total_term_freq, mut sum_doc_freq) = (0i64, 0i64, 0i64);
        for seg in self.segments {
            if let Some(terms) = seg.fields.field(field) {
                doc_count += i64::from(terms.doc_count);
                sum_total_term_freq += terms.sum_total_term_freq;
                sum_doc_freq += terms.sum_doc_freq;
            }
        }
        let local = (doc_count > 0).then(|| CollectionStatistics {
            max_doc: i64::from(self.max_doc()),
            doc_count,
            sum_total_term_freq,
            sum_doc_freq,
        });
        match self.statistics {
            Some(source) => Ok(source.collection_statistics(field, local)?.or(local)),
            None => Ok(local),
        }
    }

    /// `termStatistics(term, docFreq, totalTermFreq)` over
    /// `TermStates.build(searcher, term)`: the term's `docFreq` and
    /// `totalTermFreq` summed over the segments (deleted documents
    /// included); `None` when no segment holds it. Through the
    /// [`StatisticsSource`], when one is set.
    ///
    /// # Errors
    /// Whatever reading the terms dictionaries, or the
    /// [`StatisticsSource`], reports.
    pub fn term_statistics(&self, field: &str, term: &[u8]) -> Result<Option<TermStatistics>> {
        let query = BooleanQuery {
            should: vec![Clause::Term(crate::query::TermQuery::new(field, term))],
            ..BooleanQuery::default()
        };
        let global = crate::multi_segment::global_boolean_stats_with_similarity(
            self.segments,
            &query,
            None,
        )?;
        let Some(stats) = global.term(field, term).filter(|s| s.doc_freq > 0) else {
            return Ok(None);
        };
        let local = TermStatistics {
            doc_freq: stats.doc_freq,
            total_term_freq: stats.total_term_freq,
            term: Some(std::sync::Arc::from(term)),
        };
        match self.statistics {
            Some(source) => source.term_statistics(field, term, local).map(Some),
            None => Ok(Some(local)),
        }
    }

    /// The slices a [`CollectorManager`] search runs (`getSlices()`): each a
    /// list of segment indices. Java builds them from its executor; here the
    /// caller does.
    ///
    /// # Errors
    /// [`Error::SliceOutOfRange`] for a segment index the searcher lacks.
    pub fn set_slices(&mut self, slices: Vec<Vec<usize>>) -> Result<()> {
        for &s in slices.iter().flatten() {
            if s >= self.segments.len() {
                return Err(Error::SliceOutOfRange {
                    segment: s,
                    segments: self.segments.len(),
                });
            }
        }
        self.slices = slices;
        Ok(())
    }

    /// `getSlices()`.
    pub fn slices(&self) -> &[Vec<usize>] {
        &self.slices
    }

    /// `getIndexReader().leaves()`.
    pub fn segments(&self) -> &'s [OpenSegment<'a>] {
        self.segments
    }

    /// The norms of segment `i`.
    pub fn norms(&self, i: usize) -> SegmentNorms<'s, 'a> {
        self.norms.get(i).copied().flatten()
    }

    /// `getIndexReader().maxDoc()`: the last segment's doc base plus its
    /// `maxDoc`, `0` when a segment's `maxDoc` is unknown.
    pub fn max_doc(&self) -> i32 {
        self.segments
            .iter()
            .map(|s| s.doc_base.saturating_add(s.max_doc.unwrap_or(0)))
            .max()
            .unwrap_or(0)
    }

    /// `ReaderUtil.subIndex(doc, leaves)`: the segment holding global `doc`.
    pub fn segment_of(&self, doc: i32) -> Option<usize> {
        let best = if self.in_order {
            let after = self.segments.partition_point(|s| s.doc_base <= doc);
            after.checked_sub(1)
        } else {
            (0..self.segments.len())
                .filter(|&i| self.segments[i].doc_base <= doc)
                .max_by_key(|&i| self.segments[i].doc_base)
        };
        best.filter(|&i| {
            let s = &self.segments[i];
            s.max_doc.is_none_or(|m| doc - s.doc_base < m)
        })
    }

    /// `search(query, n)`: the top `n` by score, counted exactly up to
    /// [`TOTAL_HITS_THRESHOLD`] (`TopScoreDocCollectorManager(n, 1000)`).
    /// Under a similarity other than the default, or a timeout, this is one
    /// `TopScoreDocCollector` over the leaves in order (Java's single slice);
    /// a timeout leaves the relation what the collector counted, as Java
    /// does -- [`Self::timed_out`] is the flag.
    pub fn search(&self, query: &BooleanQuery, n: usize) -> Result<TopDocs> {
        // Only a hint: a page it could not fetch is retried by the read.
        let _ = crate::prefetch::prefetch_query(self.segments, query);
        let sim = self.similarity.filter(|s| !s.is_default_bm25());
        if sim.is_some()
            || self.timeout.is_some()
            || self.statistics.is_some()
            || self.scorer_only_enabled()
        {
            let mut c = crate::collector::TopDocsCollector::with_total_hits_threshold(
                n,
                TOTAL_HITS_THRESHOLD,
            );
            self.search_collector(query, &mut c)?;
            return Ok(TopDocs {
                total_hits: c.total_hits(),
                score_docs: c
                    .top_docs()
                    .iter()
                    .map(|h| ShardScoreDoc::new(h.doc_id, h.score))
                    .collect(),
            });
        }
        let rescored = self.rewrite_rescore(query)?;
        let rewritten = rewrite_structure(rescored.unwrap_or_else(|| query.clone()));
        let query = &rewritten;
        let (hits, total_hits) = search_boolean_query_multi_segment_maxscore_counting(
            self.segments,
            query,
            self.norms,
            n,
            TOTAL_HITS_THRESHOLD,
        )?;
        Ok(TopDocs {
            total_hits,
            score_docs: hits
                .into_iter()
                .map(|h| ShardScoreDoc::new(h.doc_id, h.score))
                .collect(),
        })
    }

    /// [`Self::search`] under the default BM25 with `source`'s statistics in
    /// place of the segments' own, pruning as that search does (one after
    /// [`Self::set_statistics`] visits every match). A term that brings its
    /// own document frequency, above zero, keeps it; one that a function
    /// query or a multi-term rewrite scores is not looked for. The searcher's norms
    /// must hold the average length `source`'s collection statistics give.
    ///
    /// # Errors
    /// As [`Self::search`], and whatever `source` reports.
    pub fn search_with_statistics(
        &self,
        query: &BooleanQuery,
        n: usize,
        source: &dyn StatisticsSource,
    ) -> Result<TopDocs> {
        // Only a hint: a page it could not fetch is retried by the read.
        let _ = crate::prefetch::prefetch_query(self.segments, query);
        let rescored = self.rewrite_rescore(query)?;
        let query = rewrite_structure(rescored.unwrap_or_else(|| query.clone()));
        let (hits, total_hits) = crate::multi_segment::maxscore_counting_with_statistics(
            self.segments,
            &query,
            self.norms,
            n,
            TOTAL_HITS_THRESHOLD,
            source,
            self.time_limit(),
        )?;
        Ok(TopDocs {
            total_hits,
            score_docs: hits
                .into_iter()
                .map(|h| ShardScoreDoc::new(h.doc_id, h.score))
                .collect(),
        })
    }

    /// `searchAfter(after, query, n)`: the top `n` below `after` (a global
    /// document id and its score; a hit ties it only with a larger id), counted
    /// as [`Self::search`] counts (`TopScoreDocCollectorManager(n, after,
    /// 1000)`).
    pub fn search_after(
        &self,
        after: crate::collector::ScoreDoc,
        query: &BooleanQuery,
        n: usize,
    ) -> Result<TopDocs> {
        // Only a hint: a page it could not fetch is retried by the read.
        let _ = crate::prefetch::prefetch_query(self.segments, query);
        let mut c =
            crate::collector::TopDocsCollector::with_total_hits_threshold(n, TOTAL_HITS_THRESHOLD)
                .with_after(after);
        self.search_collector(query, &mut c)?;
        Ok(TopDocs {
            total_hits: c.total_hits(),
            score_docs: c
                .top_docs()
                .iter()
                .map(|h| ShardScoreDoc::new(h.doc_id, h.score))
                .collect(),
        })
    }

    /// `search(query, n, sort)` / `searchAfter(after, query, n, sort)`: the
    /// top `n` by `sort`, counted exactly up to [`TOTAL_HITS_THRESHOLD`]
    /// (`TopFieldCollectorManager(sort, n, after, 1000)`). `readers[i]` is
    /// the segment reader segment `i` was opened from (its doc values and
    /// field infos), which this object does not hold; see
    /// [`crate::top_field::search_sorted`]. A score key, and the function
    /// queries' preparation, use the searcher's similarity.
    pub fn search_sorted(
        &self,
        readers: &[crate::directory_reader::SegmentReader],
        query: &BooleanQuery,
        n: usize,
        sort: &[crate::top_field::SortField],
        after: Option<&crate::top_field::FieldDoc>,
    ) -> Result<crate::top_field::TopFieldDocs> {
        // Only a hint: a page it could not fetch is retried by the read.
        let _ = crate::prefetch::prefetch_query(self.segments, query);
        self.sorted(readers, query, n, sort, TOTAL_HITS_THRESHOLD, after)
    }

    /// [`Self::search_sorted`] counting every hit
    /// (`TopFieldCollectorManager(sort, n, after, Integer.MAX_VALUE)`), as
    /// the facet searches do.
    pub fn search_sorted_counting_all(
        &self,
        readers: &[crate::directory_reader::SegmentReader],
        query: &BooleanQuery,
        n: usize,
        sort: &[crate::top_field::SortField],
        after: Option<&crate::top_field::FieldDoc>,
    ) -> Result<crate::top_field::TopFieldDocs> {
        self.sorted(readers, query, n, sort, u64::MAX, after)
    }

    /// The sorted searches: the query and the sort rewritten against the
    /// reader, then collected under the searcher's timeout.
    fn sorted(
        &self,
        readers: &[crate::directory_reader::SegmentReader],
        query: &BooleanQuery,
        n: usize,
        sort: &[crate::top_field::SortField],
        total_hits_threshold: u64,
        after: Option<&crate::top_field::FieldDoc>,
    ) -> Result<crate::top_field::TopFieldDocs> {
        let norms: Vec<SegmentNorms<'s, 'a>> =
            (0..self.segments.len()).map(|i| self.norms(i)).collect();
        let rescored = self.rewrite_rescore(query)?;
        let query = rewrite_structure(rescored.unwrap_or_else(|| query.clone()));
        let sort =
            crate::top_field::rewrite_sort(sort, &crate::values_source::ValuesContext::new(self))?;
        crate::top_field::search_sorted_leaves_with_statistics(
            self.segments,
            readers,
            &query,
            &norms,
            &sort,
            n,
            total_hits_threshold,
            after,
            false,
            None,
            None,
            None,
            self.similarity.filter(|s| !s.is_default_bm25()),
            self.statistics,
            self.scorer_only_enabled(),
            self.time_limit(),
        )
    }

    pub(crate) fn time_limit(&self) -> Option<TimeLimit<'_>> {
        self.timeout.as_deref().map(|timeout| TimeLimit {
            timeout,
            partial: &self.partial_result,
        })
    }

    /// `search(query, collector)`: every segment, in doc-base order, into
    /// one collector, which sees global document ids.
    pub fn search_collector<C: ScoringCollector + ?Sized>(
        &self,
        query: &BooleanQuery,
        collector: &mut C,
    ) -> Result<()> {
        let order: Vec<usize> = (0..self.segments.len()).collect();
        self.search_leaves(query, &order, collector)
    }

    /// `search(leaves, weight, collector)` over the segments `slice` names
    /// (a `CollectorManager` slice): statistics reader-wide, the segments in
    /// doc-base order, documents shifted to global ids.
    pub fn search_slice_collector<C: ScoringCollector + ?Sized>(
        &self,
        query: &BooleanQuery,
        slice: &[usize],
        collector: &mut C,
    ) -> Result<()> {
        for &s in slice {
            if s >= self.segments.len() {
                return Err(Error::SliceOutOfRange {
                    segment: s,
                    segments: self.segments.len(),
                });
            }
        }
        self.search_leaves(query, slice, collector)
    }

    /// The query rewritten against the reader and its reader-wide statistics.
    /// `RescoreTopNQuery.rewrite(searcher)` for a query holding one (see
    /// [`crate::rescorer::rewrite_rescore_clauses`]; a vector-backed source
    /// needs the vectors, so such a query is rewritten by the caller with
    /// them first).
    ///
    /// Every search starts here, so the rewritten query's clauses are
    /// counted here too (`IndexSearcher.rewrite` ends with its
    /// `NumClausesCheckVisitor`), against the fixed
    /// [`crate::extended_query::MAX_CLAUSE_COUNT`]: a host that raises its
    /// own limit must not route searches through here.
    fn rewrite_rescore(&self, query: &BooleanQuery) -> Result<Option<BooleanQuery>> {
        if !crate::rescorer::has_rescore_clauses(query) {
            crate::query_visitor::check_num_clauses(query)?;
            return Ok(None);
        }
        let ctx = crate::values_source::ValuesContext::new(self);
        let rewritten = crate::rescorer::rewrite_rescore_clauses(query, &ctx)?;
        crate::query_visitor::check_num_clauses(rewritten.as_ref().unwrap_or(query))?;
        Ok(rewritten)
    }

    /// `rewrite(query)`: the query as every search here scores it -- its
    /// points ranges and rescore clauses rewritten against the segments,
    /// then [`rewrite_structure`]d.
    ///
    /// # Errors
    /// Whatever rewriting a rescore clause reports.
    pub fn rewrite(&self, query: &BooleanQuery) -> Result<BooleanQuery> {
        let rewritten = self.rewrite_against_segments(query)?;
        // One owned copy rewritten in place: no second clone, no comparison
        // with the original.
        Ok(rewrite_structure(
            rewritten.unwrap_or_else(|| query.clone()),
        ))
    }

    /// The points ranges and rescore clauses of `query` rewritten against
    /// the segments; `None` when neither moved.
    fn rewrite_against_segments(&self, query: &BooleanQuery) -> Result<Option<BooleanQuery>> {
        let rescored = self.rewrite_rescore(query)?;
        let base = rescored.as_ref().unwrap_or(query);
        Ok(rewrite_points_ranges(base, self.segments).or(rescored))
    }

    /// The query rewritten against the segments (and its rescore clauses)
    /// and [`rewrite_structure`]d -- always `Some` -- with its reader-wide
    /// statistics: what every search here does before scoring a segment.
    pub(crate) fn prepare(
        &self,
        query: &BooleanQuery,
    ) -> Result<(Option<BooleanQuery>, crate::GlobalStats)> {
        self.prepare_with(query, true)
    }

    /// [`Self::prepare`] keeping the query's own clauses where they are
    /// (`structure: false`): for a caller that splits the rewritten query
    /// back into its parts and rewrites each one itself, as
    /// `DrillSidewaysQuery` does.
    pub(crate) fn prepare_with(
        &self,
        query: &BooleanQuery,
        structure: bool,
    ) -> Result<(Option<BooleanQuery>, crate::GlobalStats)> {
        let rewritten = if structure {
            Some(self.rewrite(query)?)
        } else {
            self.rewrite_against_segments(query)?
        };
        let mut global = crate::multi_segment::global_boolean_stats_with_similarity(
            self.segments,
            rewritten.as_ref().unwrap_or(query),
            self.similarity.filter(|s| !s.is_default_bm25()),
        )?;
        if let Some(source) = self.statistics {
            global.override_statistics(source)?;
        }
        let merged = match structure {
            true => crate::multi_segment::merge_terms(
                Some(&global),
                rewritten.as_ref().unwrap_or(query),
            )?,
            false => return Ok((rewritten, global)),
        };
        let rewritten = match merged {
            std::borrow::Cow::Owned(q) => Some(q),
            std::borrow::Cow::Borrowed(_) => rewritten,
        };
        Ok((rewritten, global))
    }

    /// `search(leaves, weight, collector)` over the segments `order` names.
    fn search_leaves<C: ScoringCollector + ?Sized>(
        &self,
        query: &BooleanQuery,
        order: &[usize],
        collector: &mut C,
    ) -> Result<()> {
        let (rewritten, global) = self.prepare(query)?;
        self.search_prepared(
            rewritten.as_ref().unwrap_or(query),
            &global,
            order,
            collector,
        )
    }

    fn search_prepared<C: ScoringCollector + ?Sized>(
        &self,
        query: &BooleanQuery,
        global: &crate::GlobalStats,
        order: &[usize],
        collector: &mut C,
    ) -> Result<()> {
        let sim = self.similarity.filter(|s| !s.is_default_bm25());
        let mut order = order.to_vec();
        order.sort_by_key(|&i| self.segments[i].doc_base);
        for i in order {
            let seg = &self.segments[i];
            let norms = self.norms(i);
            let mut leaf = LeafCollector::new(&mut *collector, seg.doc_base);
            #[cfg(any(test, feature = "asserting"))]
            if self.scorer_only {
                if crate::test_support::scorer_only::score_leaf(
                    seg,
                    query,
                    norms,
                    global,
                    sim,
                    &mut leaf,
                    self.timeout.as_deref(),
                )? {
                    self.partial_result.store(true, Ordering::Relaxed);
                }
                continue;
            }
            if let Some(timeout) = &self.timeout {
                // `searchLeaf`: `new TimeLimitingBulkScorer(scorer,
                // queryTimeout)`; a `TimeExceededException` marks the
                // result partial and the next leaf is searched.
                if crate::search_boolean_query_scored_segment_time_limited(
                    seg,
                    query,
                    norms,
                    global,
                    sim,
                    &mut leaf,
                    || timeout.should_exit(),
                )? {
                    self.partial_result.store(true, Ordering::Relaxed);
                }
                continue;
            }
            match sim {
                Some(sim) => crate::search_boolean_query_scored_segment_with_similarity(
                    seg, query, norms, global, sim, &mut leaf,
                )?,
                None => crate::search_boolean_query_scored_segment(
                    seg,
                    query,
                    norms,
                    Some(global),
                    &mut leaf,
                )?,
            }
        }
        Ok(())
    }

    /// `search(query, collectorManager)`: a collector per slice, the slices
    /// concurrently when there are several, then `reduce` over the
    /// collectors in slice order.
    pub fn search_manager<M: CollectorManager>(
        &self,
        query: &BooleanQuery,
        manager: &M,
    ) -> Result<M::Output> {
        let (rewritten, global) = self.prepare(query)?;
        let query = rewritten.as_ref().unwrap_or(query);
        let parallel = self.slices.len() > 1;
        let run = |slice: &[usize]| -> Result<M::Collector> {
            let mut c = manager.new_collector()?;
            self.search_prepared(query, &global, slice, &mut c)?;
            Ok(c)
        };
        let collectors = if self.slices.is_empty() {
            vec![manager.new_collector()?]
        } else {
            crate::slices::run_slices_if(parallel, &self.slices, run)
                .into_iter()
                .collect::<Result<Vec<_>>>()?
        };
        manager.reduce(collectors)
    }

    /// [`Self::search_manager`] that stays on the calling thread until it
    /// knows the search is long, then hands the segments it has not yet
    /// searched to other threads.
    ///
    /// The search is long when it has run for `escalation.after` and, going
    /// by the share of the documents it has covered in that time, still
    /// has `escalation.min_left` to go. A query that finishes first pays
    /// nothing for the others: no pool thread is woken and the one
    /// collector sees every segment, as in [`Self::search_collector`]. At
    /// the moment of the hand-off `escalation.slices` says how many
    /// collectors the rest may be dealt to (1 or none keeps the search on
    /// its thread, and it asks again a few segments on).
    ///
    /// The rest is not split in advance. Each collector claims the next
    /// segment, in document order, until none is left, so the calling
    /// thread also drains it: threads of a busy pool that start late claim
    /// less or nothing, and the search never waits on a thread that has not
    /// started. The collectors are reduced in the order: the one that ran
    /// first, then the claiming ones.
    ///
    /// # Errors
    /// As [`Self::search_manager`].
    pub fn search_manager_escalating<M: CollectorManager>(
        &self,
        query: &BooleanQuery,
        manager: &M,
        escalation: Escalation,
    ) -> Result<M::Output> {
        let (rewritten, global) = self.prepare(query)?;
        let query = rewritten.as_ref().unwrap_or(query);
        let mut order: Vec<usize> = (0..self.segments.len()).collect();
        order.sort_by_key(|&i| self.segments[i].doc_base);
        // The documents of every segment, when each says how many it has:
        // without that the share covered says nothing about the time left.
        let sizes: Option<Vec<u64>> = order
            .iter()
            .map(|&i| {
                self.segments[i]
                    .max_doc
                    .map(|d| u64::try_from(d).unwrap_or(0))
            })
            .collect();
        let total: u64 = sizes.iter().flatten().sum();
        let mut first = manager.new_collector()?;
        let started = std::time::Instant::now();
        let (mut done, mut covered) = (0, 0u64);
        let mut slices = 1;
        while done < order.len() {
            let end = (done + escalation.step.max(1)).min(order.len());
            self.search_prepared(query, &global, &order[done..end], &mut first)?;
            if let Some(sizes) = &sizes {
                covered += sizes[done..end].iter().sum::<u64>();
            }
            done = end;
            if sizes.is_some() && order.len() - done > 1 && covered > 0 {
                let spent = started.elapsed();
                if spent >= escalation.after {
                    let left = spent.as_nanos() * u128::from(total - covered) / u128::from(covered);
                    if left >= escalation.min_left.as_nanos() {
                        slices = (escalation.slices)();
                        if slices > 1 {
                            break;
                        }
                    }
                }
            }
        }
        let mut collectors = vec![first];
        let rest = &order[done..];
        if !rest.is_empty() {
            let n = slices.min(rest.len()).max(1);
            let next = std::sync::atomic::AtomicUsize::new(0);
            // One lane a collector; each claims its segments from `next`.
            let lanes: Vec<Vec<usize>> = vec![Vec::new(); n];
            let run = |_: &[usize]| -> Result<M::Collector> {
                let mut c = manager.new_collector()?;
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&segment) = rest.get(at) else {
                        return Ok(c);
                    };
                    self.search_prepared(query, &global, &[segment], &mut c)?;
                }
            };
            for c in crate::slices::run_slices_if(n > 1, &lanes, run) {
                collectors.push(c?);
            }
        }
        manager.reduce(collectors)
    }

    /// `count(query)`: the number of live matches.
    pub fn count(&self, query: &BooleanQuery) -> Result<u64> {
        struct Count(u64);
        impl ScoringCollector for Count {
            fn collect(&mut self, _doc: i32, _score: f32) {
                self.0 += 1;
            }
            fn score_mode(&self) -> ScoreMode {
                ScoreMode::CompleteNoScores
            }
            fn add_hits(&mut self, n: u64) -> bool {
                self.0 += n;
                true
            }
            fn collect_range(&mut self, min: i32, max: i32, _score: f32) {
                self.0 += u64::try_from(max.saturating_sub(min)).unwrap_or(0);
            }
        }
        // `TotalHitCountCollector`: each leaf asks `Weight.count` first, so a
        // lone term is its `docFreq` and an `exists` its field statistics,
        // without iterating postings or gathering scoring statistics. Any
        // leaf without that answer counts through the search as before.
        // Only the leaves without that answer are searched.
        let mut c = Count(0);
        if self.timeout.is_none() && !self.scorer_only_enabled() {
            let rewritten = self.rewrite(query)?;
            let mut rest = Vec::new();
            for (i, seg) in self.segments.iter().enumerate() {
                match crate::count_boolean_query_shortcut(seg, &rewritten)? {
                    Some(n) => c.0 = c.0.saturating_add(n),
                    None => rest.push(i),
                }
            }
            if rest.is_empty() {
                return Ok(c.0);
            }
            let searched = rest.iter().filter_map(|&i| self.segments.get(i));
            let _ = crate::prefetch::prefetch_among(searched, query);
            // A count scores nothing, so with the default similarity each
            // leaf takes the segment count path: its query cache first,
            // then the bit-set count plans, then the search.
            if self.similarity.is_none_or(|s| s.is_default_bm25()) {
                let (prepared, global) = self.prepare(query)?;
                let prepared = prepared.as_ref().unwrap_or(query);
                for i in rest {
                    let n = crate::count_boolean_query_segment_with(
                        &self.segments[i],
                        prepared,
                        Some(&global),
                    )?;
                    c.0 = c.0.saturating_add(n);
                }
                return Ok(c.0);
            }
            self.search_leaves(query, &rest, &mut c)?;
            return Ok(c.0);
        }
        self.search_collector(query, &mut c)?;
        Ok(c.0)
    }

    /// Whether a search of `query` that reads scores can find other documents
    /// than one that does not: a scored block join's bulk scorer reads the
    /// live documents for the children, its scorer for the parents.
    pub fn scores_change_matches(&self, query: &BooleanQuery) -> bool {
        self.segments.iter().any(|s| s.live_docs.is_some())
            && crate::multi_segment::has_block_join(query)
    }

    /// `explain(query, doc)` for a global document id: the query rewritten
    /// and its reader-wide statistics gathered as for a search
    /// (`createWeight` over the whole reader), then the document explained in
    /// its segment (`ReaderUtil.subIndex`, `weight.explain(leaf, doc -
    /// docBase)`) by [`explain_clause_with_stats`] -- so a term's `n` and `N`
    /// are the reader's, and the value is the score a search gives the
    /// document.
    ///
    /// # Errors
    /// [`Error::IllegalArgument`] for a document outside every segment, and
    /// whatever [`explain_clause_with_stats`] reports.
    pub fn explain(&self, query: &BooleanQuery, doc: i32) -> Result<Explanation> {
        let i = self
            .segment_of(doc)
            .ok_or_else(|| Error::IllegalArgument(format!("doc {doc} is in no segment")))?;
        let (rewritten, global) = self.prepare(query)?;
        let query = rewritten.as_ref().unwrap_or(query);
        let seg = &self.segments[i];
        // `IndexSearcher.explain(weight, doc)`: a deleted document is not
        // explained.
        if seg
            .live_docs
            .is_some_and(|live| !live.get_doc(doc - seg.doc_base))
        {
            return Ok(Explanation::no_match(format!("Document {doc} is deleted")));
        }
        // `IndexSearcher.explain` explains `rewrite(query)`: a one-clause
        // boolean is its clause.
        let mut clause = Clause::Boolean(Box::new(query.clone())).rewrite();
        if let Some(max_doc) = seg.max_doc {
            set_match_all_max_doc(&mut clause, max_doc);
        }
        crate::explain::with_leaf(
            seg.max_doc,
            seg.doc_base,
            seg.reader,
            self.similarity.filter(|s| !s.is_default_bm25()),
            || {
                explain_clause_with_stats(
                    seg.fields,
                    seg.doc_in,
                    seg.pos_in,
                    seg.pay_in,
                    seg.live_docs,
                    seg.points,
                    &clause,
                    doc - seg.doc_base,
                    self.norms(i),
                    Some(&global),
                )
            },
        )
    }

    /// `weight.scorer(leaf)` run to the end: every document of segment
    /// `leaf` that `query` matches, leaf-local and ascending, with its score
    /// (`ScoreMode.COMPLETE`, reader-wide statistics). With
    /// `include_deleted`, deleted documents are scored too, as a `Scorer`
    /// (which never reads live docs) reports them.
    pub fn leaf_scores(
        &self,
        query: &BooleanQuery,
        leaf: usize,
        include_deleted: bool,
    ) -> Result<Vec<(i32, f32)>> {
        let (rewritten, global) = self.prepare(query)?;
        self.leaf_scores_prepared(
            rewritten.as_ref().unwrap_or(query),
            &global,
            leaf,
            include_deleted,
        )
    }

    /// `QueryRescorer.rescore`'s second pass on segment `leaf`: one
    /// `COMPLETE` scorer, advanced to each of `docs` (leaf-local, ascending)
    /// and scored where it lands on it -- `None` where the query does not
    /// match. Deleted documents score as any other, a `Scorer` never reading
    /// live docs. Only the hits are visited, not every match of the leaf.
    pub(crate) fn leaf_scores_at(
        &self,
        query: &BooleanQuery,
        global: &crate::GlobalStats,
        leaf: usize,
        docs: &[i32],
    ) -> Result<Vec<Option<f32>>> {
        let seg = self.segments.get(leaf).ok_or(Error::SliceOutOfRange {
            segment: leaf,
            segments: self.segments.len(),
        })?;
        let ctx = crate::exec::LeafContext {
            fields: seg.fields,
            doc_in: seg.doc_in,
            pos_in: seg.pos_in,
            pay_in: seg.pay_in,
            live_docs: None,
            points: seg.points,
            norms: self.norms(leaf),
            global: Some(global),
            max_doc: seg.max_doc,
            cache: seg.cache,
            reader: seg.reader,
            similarity: self.similarity.filter(|s| !s.is_default_bm25()),
        };
        let mode = crate::exec::Mode::Complete;
        let Some(mut scorer) =
            crate::exec::build::build_boolean_root(&ctx, query, 1.0, mode, true)?
        else {
            return Ok(vec![None; docs.len()]);
        };
        let mut out = Vec::with_capacity(docs.len());
        for &target in docs {
            // `if (targetDoc > scorer.docID()) iterator.advance(targetDoc)`.
            let mut doc = scorer.doc_id();
            if target > doc {
                doc = crate::exec::exact_advance(&mut *scorer, target)?;
            }
            out.push(if doc == target {
                Some(scorer.score()?)
            } else {
                None
            });
        }
        Ok(out)
    }

    /// [`Self::leaf_scores`] for a query already [`Self::prepare`]d (its
    /// rewritten form and reader-wide statistics): for a caller scoring
    /// several leaves, which would otherwise rewrite the query and gather
    /// every segment's statistics again for each one.
    pub(crate) fn leaf_scores_prepared(
        &self,
        query: &BooleanQuery,
        global: &crate::GlobalStats,
        leaf: usize,
        include_deleted: bool,
    ) -> Result<Vec<(i32, f32)>> {
        struct All(Vec<(i32, f32)>);
        impl ScoringCollector for All {
            fn collect(&mut self, doc: i32, score: f32) {
                self.0.push((doc, score));
            }
        }
        let seg = self.segments.get(leaf).ok_or(Error::SliceOutOfRange {
            segment: leaf,
            segments: self.segments.len(),
        })?;
        let sim = self.similarity.filter(|s| !s.is_default_bm25());
        let one = OpenSegment {
            live_docs: if include_deleted { None } else { seg.live_docs },
            ..*seg
        };
        let mut all = All(Vec::new());
        match sim {
            Some(sim) => crate::search_boolean_query_scored_segment_with_similarity(
                &one,
                query,
                self.norms(leaf),
                global,
                sim,
                &mut all,
            )?,
            None => crate::search_boolean_query_scored_segment(
                &one,
                query,
                self.norms(leaf),
                Some(global),
                &mut all,
            )?,
        }
        all.0.sort_by_key(|&(d, _)| d);
        Ok(all.0)
    }
}

/// `IndexSearcher.rewrite(query)` before `createWeight`:
/// [`Clause::rewrite`]'s structural rules (`BooleanQuery.rewrite`'s
/// duplicate `SHOULD`/`MUST` clauses summed into one boosted clause,
/// flattened disjunctions, collapsed boosts), so a search scores the query
/// [`IndexSearcher::explain`] explains. A query rewriting to a lone clause
/// runs as that clause, the one `MUST` clause of a boolean. Takes the
/// query owned and returns it rewritten whether or not anything changed:
/// one pass over a copy the caller already holds, never a deep comparison.
///
/// Only this searcher's entry points rewrite: the free multi-segment
/// functions (`lucene-ffi`'s search among them) score the query as given,
/// relying on the JVM's `searcher.rewrite` before encoding.
fn rewrite_structure(query: BooleanQuery) -> BooleanQuery {
    match Clause::Boolean(Box::new(query)).rewrite() {
        Clause::Boolean(b) => *b,
        other => BooleanQuery {
            must: vec![other],
            ..BooleanQuery::default()
        },
    }
}

/// A `MatchAllDocsQuery` built without a `maxDoc` (a query parsed once for
/// the whole reader) matches every document of the leaf it is explained in,
/// as its scorer does (`DocIdSetIterator.all(context.reader().maxDoc())`).
fn set_match_all_max_doc(clause: &mut Clause, max_doc: i32) {
    match clause {
        Clause::MatchAllDocs(m) => m.max_doc = max_doc,
        Clause::Boolean(b) => {
            for c in b
                .must
                .iter_mut()
                .chain(b.should.iter_mut())
                .chain(b.filter.iter_mut())
                .chain(b.must_not.iter_mut())
            {
                set_match_all_max_doc(c, max_doc);
            }
        }
        Clause::DisjunctionMax(d) => {
            for c in &mut d.disjuncts {
                set_match_all_max_doc(c, max_doc);
            }
        }
        Clause::ConstantScore(c) => set_match_all_max_doc(&mut c.inner, max_doc),
        Clause::Boost(b) => set_match_all_max_doc(&mut b.inner, max_doc),
        Clause::Extended(e) => match e.as_mut() {
            crate::extended_query::ExtendedQuery::FunctionScore(f) => {
                set_match_all_max_doc(&mut f.in_query, max_doc);
            }
            #[cfg(any(test, feature = "asserting"))]
            crate::extended_query::ExtendedQuery::Test(t) if t.delegates_query_semantics() => {
                set_match_all_max_doc(t.query_mut(), max_doc);
            }
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{rewrite_structure, set_match_all_max_doc};
    use crate::query::{
        BoostQuery, ConstantScoreQuery, DisjunctionMaxQuery, MatchAllDocsQuery, TermQuery,
    };
    use crate::{BooleanQuery, Clause};

    #[test]
    fn a_match_all_takes_the_leafs_max_doc_wherever_it_is_nested() {
        let all = || Clause::MatchAllDocs(MatchAllDocsQuery::new(0));
        let mut b = BooleanQuery::new();
        b.must.push(all());
        b.should
            .push(Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new(
                vec![all(), Clause::Term(TermQuery::new("f", "t"))],
                0.0,
            ))));
        b.filter
            .push(Clause::ConstantScore(Box::new(ConstantScoreQuery::new(
                all(),
                1.0,
            ))));
        b.must_not
            .push(Clause::Boost(Box::new(BoostQuery::new(all(), 2.0))));
        let mut clause = Clause::Boolean(Box::new(b));
        set_match_all_max_doc(&mut clause, 7);
        let text = format!("{clause:?}");
        assert_eq!(text.matches("max_doc: 7").count(), 4, "{text}");
        assert!(!text.contains("max_doc: 0"), "{text}");
    }

    #[test]
    fn a_search_runs_the_query_booleanquery_rewrite_returns() {
        let t = || Clause::Term(TermQuery::new("f", "w1"));
        // Java's `IndexSearcher.rewrite`: `w1 w1^1000` is `w1^1001`, the
        // query `explain` explains and Lucene scores
        let dup = BooleanQuery::new()
            .with_should([t(), Clause::Boost(Box::new(BoostQuery::new(t(), 1000.0)))]);
        let want =
            BooleanQuery::new().with_must([Clause::Boost(Box::new(BoostQuery::new(t(), 1001.0)))]);
        assert_eq!(rewrite_structure(dup), want);
        // still a boolean after the rewrite: returned as one
        let two = BooleanQuery::new().with_should([t(), Clause::Term(TermQuery::new("f", "w2"))]);
        let nested = BooleanQuery::new()
            .with_should([Clause::Boolean(Box::new(two.clone()))])
            .with_must([Clause::Term(TermQuery::new("f", "w3"))]);
        // the nested pure disjunction flattened into the outer `SHOULD`s
        let flat = BooleanQuery::new()
            .with_must([Clause::Term(TermQuery::new("f", "w3"))])
            .with_should([t(), Clause::Term(TermQuery::new("f", "w2"))]);
        assert_eq!(rewrite_structure(nested), flat);
        // nothing to rewrite
        assert_eq!(rewrite_structure(two.clone()), two);
    }

    /// Every search runs `IndexSearcher.rewrite`'s clause count over the
    /// whole query, not only the builders that add clauses.
    #[test]
    fn every_search_counts_the_clauses_of_the_whole_tree() {
        let terms = |field: &str| -> Vec<Clause> {
            (0..600)
                .map(|i| Clause::Term(TermQuery::new(field, format!("t{i}"))))
                .collect()
        };
        let query = BooleanQuery::new().with_should([
            Clause::from(BooleanQuery::new().with_should(terms("a"))),
            Clause::from(BooleanQuery::new().with_should(terms("b"))),
        ]);
        let searcher = super::IndexSearcher::new(&[], &[]).unwrap();
        let refused = |r: crate::Result<()>| {
            assert_eq!(
                r.unwrap_err().to_string(),
                crate::extended_query::TOO_MANY_NESTED_CLAUSES
            );
        };
        refused(searcher.search(&query, 10).map(drop));
        refused(searcher.count(&query).map(drop));
        refused(searcher.rewrite(&query).map(drop));
        let small = BooleanQuery::new().with_should([Clause::Term(TermQuery::new("a", "x"))]);
        assert_eq!(searcher.count(&small).unwrap(), 0);
    }
}
