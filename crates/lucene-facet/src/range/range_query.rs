//! `LongRange.getQuery` / `DoubleRange.getQuery`'s query: the documents
//! whose value (or one of whose values) is in the range, each scored the
//! boost (`ConstantScoreWeight`).
//!
//! As Java's `ValueSourceQuery`/`MultiValueSourceQuery` do, the fast-match
//! query's documents lead and only their values are read. They are collected
//! into a set first, where Java walks them through a `TwoPhaseIterator`.

use std::fmt;
use std::sync::Arc;

use crate::multi_double_values_source::MultiDoubleValuesSource;
use crate::multi_long_values_source::MultiLongValuesSource;
use lucene_search::collector::ScoringCollector;
use lucene_search::directory_reader::SegmentReader;
use lucene_search::document::{collect_live, reader, DocumentQuery};
use lucene_search::extended_query::DocumentClause;
use lucene_search::identity::Identity;
use lucene_search::multi_segment::OpenSegment;
use lucene_search::query::{BooleanQuery, Clause};
use lucene_search::values_source::{DoubleValuesSource, LongValuesSource, ValuesContext};
use lucene_search::Result;
use lucene_util::fixed_bit_set::FixedBitSet;

/// The values a [`RangeQuery`] checks, and the range they must fall in.
#[derive(Clone)]
pub(crate) enum RangeValues {
    Long {
        min: i64,
        max: i64,
        source: Arc<dyn LongValuesSource>,
    },
    MultiLong {
        min: i64,
        max: i64,
        source: Arc<dyn MultiLongValuesSource>,
    },
    Double {
        min: f64,
        max: f64,
        source: Arc<dyn DoubleValuesSource>,
    },
    MultiDouble {
        min: f64,
        max: f64,
        source: Arc<dyn MultiDoubleValuesSource>,
    },
}

impl RangeValues {
    fn describe(&self) -> String {
        match self {
            RangeValues::Long { source, .. } => source.describe(),
            RangeValues::MultiLong { source, .. } => source.describe(),
            RangeValues::Double { source, .. } => source.describe(),
            RangeValues::MultiDouble { source, .. } => source.describe(),
        }
    }
}

/// The range check as a document query (`ValueSourceQuery` /
/// `MultiValueSourceQuery` without the fast-match query).
#[derive(Clone)]
struct ValueSourceQuery {
    values: RangeValues,
}

impl fmt::Debug for ValueSourceQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ValueSourceQuery({})", self.values.describe())
    }
}

/// Collects the documents of `leaf` whose value `accept` takes: every
/// document's, or only those `filter` holds.
fn check(
    leaf: &OpenSegment<'_>,
    max_doc: i32,
    filter: Option<&FixedBitSet>,
    boost: f32,
    collector: &mut dyn ScoringCollector,
    mut accept: impl FnMut(i32) -> Result<bool>,
) -> Result<()> {
    let Some(filter) = filter else {
        for doc in 0..max_doc {
            if accept(doc)? {
                collect_live(leaf, doc, boost, collector);
            }
        }
        return Ok(());
    };
    let mut next = filter.next_set_bit(0);
    while let Some(at) = next {
        let doc = i32::try_from(at).unwrap_or(i32::MAX);
        if accept(doc)? {
            collect_live(leaf, doc, boost, collector);
        }
        next = filter.next_set_bit(at.saturating_add(1));
    }
    Ok(())
}

impl DocumentQuery for ValueSourceQuery {
    fn identity(&self, id: &mut Identity) {
        match &self.values {
            RangeValues::Long { min, max, source } => {
                id.num(0).long(*min).long(*max).longs(source.as_ref());
            }
            RangeValues::MultiLong { min, max, source } => {
                source.identity(id.num(1).long(*min).long(*max));
            }
            RangeValues::Double { min, max, source } => {
                id.num(2).double(*min).double(*max).values(source.as_ref());
            }
            RangeValues::MultiDouble { min, max, source } => {
                source.identity(id.num(3).double(*min).double(*max));
            }
        }
    }

    fn is_cacheable(&self, reader: Option<&SegmentReader>) -> bool {
        reader.is_some_and(|r| {
            let ctx = ValuesContext::for_reader(r);
            match &self.values {
                RangeValues::Long { source, .. } => source.is_cacheable(&ctx, 0),
                RangeValues::MultiLong { source, .. } => source.is_cacheable(&ctx, 0),
                RangeValues::Double { source, .. } => source.is_cacheable(&ctx, 0),
                RangeValues::MultiDouble { source, .. } => source.is_cacheable(&ctx, 0),
            }
        })
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.score_leaf_filtered(leaf, boost, None, collector)
    }

    /// The fast-match query's `Weight.scorer` is null: so is this one's.
    fn empty_filter_matches_nothing(&self) -> bool {
        true
    }

    fn score_leaf_filtered(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        filter: Option<&FixedBitSet>,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        let r = reader(leaf)?;
        let ctx = ValuesContext::for_reader(r);
        let max_doc = r.max_doc;
        match &self.values {
            RangeValues::Long { min, max, source } => {
                let mut v = source.get_values(&ctx, 0, None)?;
                check(leaf, max_doc, filter, boost, collector, |doc| {
                    Ok(v.advance_exact(doc)? && (*min..=*max).contains(&v.long_value()?))
                })
            }
            RangeValues::Double { min, max, source } => {
                let mut v = source.get_values(&ctx, 0, None)?;
                check(leaf, max_doc, filter, boost, collector, |doc| {
                    Ok(v.advance_exact(doc)? && (*min..=*max).contains(&v.double_value()?))
                })
            }
            RangeValues::MultiLong { min, max, source } => {
                let mut v = source.get_values(&ctx, 0)?;
                check(leaf, max_doc, filter, boost, collector, |doc| {
                    if v.advance_exact(doc)? {
                        for _ in 0..v.get_value_count() {
                            if (*min..=*max).contains(&v.next_value()?) {
                                return Ok(true);
                            }
                        }
                    }
                    Ok(false)
                })
            }
            RangeValues::MultiDouble { min, max, source } => {
                let mut v = source.get_values(&ctx, 0)?;
                check(leaf, max_doc, filter, boost, collector, |doc| {
                    if v.advance_exact(doc)? {
                        for _ in 0..v.get_value_count() {
                            if (*min..=*max).contains(&v.next_value()?) {
                                return Ok(true);
                            }
                        }
                    }
                    Ok(false)
                })
            }
        }
    }
}

/// `Range.getQuery`'s query: [`RangeQuery::clause`] is it as a clause,
/// its [`fmt::Display`] Java's `toString` (`Filter(<range>)`).
#[derive(Clone)]
pub struct RangeQuery {
    range: String,
    fast_match_query: Option<BooleanQuery>,
    values: RangeValues,
}

impl RangeQuery {
    pub(crate) fn new(
        range: String,
        fast_match_query: Option<BooleanQuery>,
        values: RangeValues,
    ) -> Self {
        RangeQuery {
            range,
            fast_match_query,
            values,
        }
    }

    /// The query as a clause of the scorer tree.
    pub fn clause(&self) -> Clause {
        let check = DocumentClause::new(
            format!("Filter({})", self.range),
            Arc::new(ValueSourceQuery {
                values: self.values.clone(),
            }),
        );
        match &self.fast_match_query {
            None => check,
            Some(fast) => check.with_filter(Clause::from(fast.clone())),
        }
        .into()
    }
}

impl From<RangeQuery> for Clause {
    fn from(q: RangeQuery) -> Self {
        q.clause()
    }
}

impl fmt::Display for RangeQuery {
    /// `toString(field)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Filter({})", self.range)
    }
}

impl fmt::Debug for RangeQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests;
