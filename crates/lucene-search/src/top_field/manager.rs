//! `TopFieldCollectorManager` as a manager a search can run beside others:
//! the facet searches collect the top documents by a sort and their facets
//! in one pass.

use super::*;
use crate::collector::ScoreMode;
use crate::index_searcher::IndexSearcher;
use crate::leaf_collector::{SegmentCollector, SegmentCollectorManager};
use crate::values_source::ValuesContext;

/// `TopFieldCollectorManager(sort, numHits, after, Integer.MAX_VALUE)`:
/// every hit counted, the best `numHits` by `sort` (after `after`) kept.
pub struct TopFieldCollectorManager<'f> {
    /// The sort rewritten against the reader.
    sort: Vec<SortField>,
    num_hits: usize,
    after: Option<&'f FieldDoc>,
}

impl<'f> TopFieldCollectorManager<'f> {
    /// A manager for searches of `searcher`.
    ///
    /// # Errors
    /// A sort without keys, an `after` of another length, or what rewriting
    /// the sort reports.
    pub fn new(
        searcher: &IndexSearcher<'_, '_>,
        sort: &[SortField],
        num_hits: usize,
        after: Option<&'f FieldDoc>,
    ) -> Result<Self> {
        check_sort(sort, after)?;
        if sort.iter().any(key_reads_unscored_scorer) {
            // A search beside others hands on no scorer a key could read.
            return Err(crate::Error::IllegalArgument(
                "a sort by script cannot run beside other collectors".into(),
            ));
        }
        let sort = rewrite_sort(sort, &ValuesContext::new(searcher))?;
        Ok(Self {
            sort: reader_sort(searcher.segments(), &sort)?.into_owned(),
            num_hits: num_hits.max(1),
            after,
        })
    }

    /// `reduce(collectors)` of the slices' queues.
    ///
    /// # Errors
    /// A custom key without its comparator.
    pub fn reduce_collected(&self, slices: Vec<CollectedTopFields>) -> Result<TopFieldDocs> {
        let parts = slices.into_iter().map(|c| c.0.top_docs()).collect();
        reported(&self.sort, merge_top_docs(&self.sort, self.num_hits, parts))
    }
}

/// [`TopFieldCollectorManager`]'s collector.
pub struct TopFieldCollector<'a> {
    top: TopField,
    leaf: Option<Leaf<'a>>,
    score_mode: ScoreMode,
}

/// The queue of a [`TopFieldCollector`] whose slice is done, which unlike the
/// collector can leave its thread.
pub struct CollectedTopFields(TopField);

impl TopFieldCollector<'_> {
    /// What the collector holds once its slice is searched.
    pub fn collected(self) -> CollectedTopFields {
        CollectedTopFields(self.top)
    }
}

impl<'a> SegmentCollector<'a> for TopFieldCollector<'a> {
    fn score_mode(&self) -> ScoreMode {
        self.score_mode
    }

    fn set_next_reader(&mut self, _ord: usize, seg: &OpenSegment<'a>) -> Result<()> {
        let reader = seg
            .reader
            .ok_or_else(|| crate::Error::MissingSegmentReader("a sorted search".into()))?;
        let mut leaf = open_leaf(&mut self.top, reader, seg, i64::from(reader.max_doc))?;
        // Every hit is counted.
        leaf.early = false;
        leaf.doc_competitive = None;
        self.leaf = Some(leaf);
        Ok(())
    }

    #[inline]
    fn collect(&mut self, doc: i32, score: f32) -> Result<()> {
        let Some(leaf) = &mut self.leaf else {
            return Err(crate::Error::IllegalState(
                "TopFieldCollector.collect without a segment".into(),
            ));
        };
        leaf.score = score;
        leaf.score_doc = doc;
        leaf.collect(&mut self.top, doc, None)
    }

    /// The same documents in the same order, those the leading key alone
    /// rules out counted in one loop.
    fn collect_range(&mut self, min: i32, max: i32, score: f32) -> Result<()> {
        let by_key = |leaf: &Leaf<'_>| {
            matches!(
                leaf.keys.first(),
                Some(LeafKey::Numeric(_) | LeafKey::Str(_))
            )
        };
        let runs = self.leaf.as_ref().is_some_and(by_key);
        let mut doc = min;
        while doc < max {
            if let Some(leaf) = self.leaf.as_mut().filter(|_| runs) {
                doc = leaf.reject_run(&mut self.top, doc, max, None);
                if doc >= max {
                    break;
                }
            }
            self.collect(doc, score)?;
            doc += 1;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        match self.leaf.take() {
            Some(mut leaf) => leaf.finish(&mut self.top),
            None => Ok(()),
        }
    }
}

impl<'a> SegmentCollectorManager<'a> for TopFieldCollectorManager<'_> {
    type Collector = TopFieldCollector<'a>;
    type Output = TopFieldDocs;

    fn new_collector(&self) -> Result<TopFieldCollector<'a>> {
        Ok(TopFieldCollector {
            top: TopField::new(&self.sort, self.num_hits, u64::MAX, self.after),
            leaf: None,
            score_mode: if self.sort.iter().any(key_needs_scores) {
                ScoreMode::Complete
            } else {
                ScoreMode::CompleteNoScores
            },
        })
    }

    fn reduce(&self, collectors: Vec<TopFieldCollector<'a>>) -> Result<TopFieldDocs> {
        self.reduce_collected(collectors.into_iter().map(|c| c.collected()).collect())
    }
}

/// `TopFieldCollectorManager`'s checks of its sort and of the hit to search
/// after.
pub(super) fn check_sort(sort: &[SortField], after: Option<&FieldDoc>) -> Result<()> {
    if sort.is_empty() {
        return Err(SortError::NoKeys.into());
    }
    if let Some(a) = after {
        if a.values.len() != sort.len() {
            return Err(SortError::AfterArity {
                got: a.values.len(),
                want: sort.len(),
            }
            .into());
        }
        // A keyword key's search-after value is its term: one slot per key.
        if sort.iter().any(|k| k.ty == SortType::String) && a.terms.len() != sort.len() {
            return Err(SortError::AfterArity {
                got: a.terms.len(),
                want: sort.len(),
            }
            .into());
        }
    }
    Ok(())
}

/// `top` with its values as the comparators report them (`fillFields`), the
/// form a search-after value takes.
pub(super) fn reported(sort: &[SortField], mut top: TopFieldDocs) -> Result<TopFieldDocs> {
    report_hit_values(sort, top.hits.iter_mut())?;
    Ok(top)
}
