//! `SortField.Type.CUSTOM`: comparators and their sources
//! (`FieldComparator`, `FieldComparatorSource`), the registry a custom key
//! names its source in, and `Sort.rewrite`.

use super::{FieldDoc, SortError, SortField, SortType};
use crate::directory_reader::SegmentReader;
use crate::multi_segment::OpenSegment;
use crate::Result;
use std::sync::Arc;

/// A registered [`FieldComparatorSource`]: what [`SortType::Custom`] names.
/// A handle (not the source) so a sort key stays `Copy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CustomSortId(pub(super) u32);

/// A custom key's value, as a hit carries it: `FieldComparator.value(slot)`
/// for a comparator of longs or of bytes (`None`: the document has none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortValue {
    Long(i64),
    Bytes(Option<Vec<u8>>),
}

/// What a custom comparator reads a segment through
/// (`FieldComparator.getLeafComparator(context)`).
#[derive(Clone, Copy)]
pub struct LeafCtx<'a> {
    pub reader: &'a SegmentReader,
    pub doc_base: i32,
    /// The segment's terms, for a source that reads postings.
    pub terms: Option<LeafTerms<'a>>,
}

/// A segment's opened terms and postings.
#[derive(Clone, Copy)]
pub struct LeafTerms<'a> {
    pub(crate) fields: &'a lucene_codecs::blocktree::BlockTreeFields,
    pub(crate) doc_in: Option<&'a lucene_codecs::postings::DocInput<'a>>,
    /// The segment whole, where the comparator is opened over one.
    pub(crate) leaf: Option<crate::exec::LeafContext<'a>>,
}

impl<'a> LeafTerms<'a> {
    /// `seg`'s.
    pub fn of(seg: &OpenSegment<'a>) -> Self {
        Self {
            fields: seg.fields,
            doc_in: seg.doc_in,
            leaf: Some(crate::function::leaf_context(seg, None, None, None)),
        }
    }
}

/// `LeafFieldComparator`'s reading half: a document's value in one segment.
pub trait LeafFieldComparator {
    /// The value `doc` (segment-local) sorts by; `score` is its score when
    /// the comparator [needs scores](FieldComparator::needs_scores).
    fn value(&mut self, doc: i32, score: f32) -> Result<SortValue>;

    /// `setBottom(slot)`: the queue's bottom is now `bottom` -- called when
    /// it changes, and for a new segment's comparator when the queue is
    /// already full. A comparator that answers [`Self::compare_bottom`]
    /// itself prepares for it here; the default does nothing.
    fn set_bottom(&mut self, bottom: &SortValue) -> Result<()> {
        let _ = bottom;
        Ok(())
    }

    /// `compareBottom(doc)` when the comparator answers it without the
    /// document's [`Self::value`] (Lucene's distance comparators reject a
    /// value outside the bottom's bounding box unmeasured): `bottom`
    /// against `doc`, ascending. `None`, the default, compares `value`.
    fn compare_bottom(
        &mut self,
        bottom: &SortValue,
        doc: i32,
        score: f32,
    ) -> Result<Option<std::cmp::Ordering>> {
        let _ = (bottom, doc, score);
        Ok(None)
    }
}

/// `FieldComparator` for a custom key. Slots, the bottom and the top are
/// kept by the collector as [`SortValue`]s and compared with
/// [`Self::compare_values`], which must be the comparator's `compare` (Java's
/// contract between `compare` and `compareValues`); ascending, before the
/// sort's `reverse` applies.
pub trait FieldComparator: Send + Sync {
    /// `getLeafComparator(context)`.
    fn leaf<'a>(&self, ctx: LeafCtx<'a>) -> Result<Box<dyn LeafFieldComparator + 'a>>;
    /// `compareValues(first, second)`.
    fn compare_values(&self, a: &SortValue, b: &SortValue) -> std::cmp::Ordering;
    /// `compareTop`'s comparison of the search-after value `top` with a
    /// document's value `v`, where the comparator compares them in a form
    /// of its own (`LatLonPointDistanceComparator` holds the distance in
    /// metres as its top value, not the sort key it computes per document).
    fn compare_top(&self, top: &SortValue, v: &SortValue) -> std::cmp::Ordering {
        self.compare_values(top, v)
    }
    /// `value(slot)` of the comparable long a slot holds: the form a hit reports,
    /// and the one [`Self::compare_top`] takes back as the search-after value.
    fn hit_value(&self, value: i64) -> i64 {
        value
    }
    /// Whether values are bytes ([`FieldDoc::terms`]) rather than longs
    /// ([`FieldDoc::values`]).
    fn values_are_bytes(&self) -> bool {
        false
    }
    /// Whether [`LeafFieldComparator::value`] reads the score.
    fn needs_scores(&self) -> bool {
        false
    }
    /// Whether [`LeafFieldComparator::value`] reads the score of a scorer
    /// that was made without scoring, as a script does through
    /// `Scorable.score()` (constant scorers answer their constant, the
    /// others `0`), though the search itself needs no scores.
    fn reads_unscored_scorer(&self) -> bool {
        false
    }
}

/// `FieldComparatorSource`: makes the comparator of a `CUSTOM` key.
pub trait FieldComparatorSource: Send + Sync {
    /// Readies the source for the leaves of the reader `segments`: what it
    /// reads of one leaf that depends on the others
    /// ([`crate::join::BitSetProducer::prepare`]).
    ///
    /// # Errors
    /// What reading the segments reports.
    fn prepare(&self, segments: &[OpenSegment<'_>]) -> Result<()> {
        let _ = segments;
        Ok(())
    }

    /// `equals`, of two sources that are not the same object.
    fn same_as(&self, other: &dyn FieldComparatorSource) -> bool {
        let _ = other;
        false
    }

    /// The parent sort this source is, for [`Self::same_as`].
    fn as_join_sort(&self) -> Option<&crate::join::ToParentBlockJoinSortField> {
        None
    }

    /// `newComparator(fieldname, numHits, pruning, reversed)`.
    fn new_comparator(
        &self,
        field: &str,
        num_hits: usize,
        reverse: bool,
    ) -> Box<dyn FieldComparator>;

    /// `SortField.rewrite(searcher)` for a key of this source: the source to
    /// sort with instead, or `None` when it needs no rewriting.
    fn rewrite(
        &self,
        ctx: &crate::values_source::ValuesContext<'_>,
    ) -> Result<Option<Arc<dyn FieldComparatorSource>>> {
        let _ = ctx;
        Ok(None)
    }

    /// `toString()` of a key of this source, `reverse`'s `!` included.
    /// `SortField`'s own prints `<custom:"field": comparatorSource>`, the
    /// source by `Object.toString` (class and identity hash), which no port
    /// reproduces: the default leaves the source out.
    fn sort_field_string(&self, field: &str, reverse: bool) -> String {
        format!("<custom:\"{field}\">{}", if reverse { "!" } else { "" })
    }

    /// A hit's `FieldDoc.fields[i]` for a key of this source, as Java's
    /// `Object.toString` prints it, from the comparable long the hit carries
    /// (a source whose values are bytes never gets here).
    fn value_string(&self, value: i64) -> String {
        value.to_string()
    }
}

/// A custom key's source: the registered one, else the one the key holds
/// ([`SortField::with_source`]).
pub(super) fn key_source(
    key: &SortField,
    id: CustomSortId,
) -> Option<Arc<dyn FieldComparatorSource>> {
    registered_source(id)
        .ok()
        .or_else(|| key.rewritten.as_ref().map(|r| Arc::clone(&r.0)))
}

/// A custom key's comparator source after [`rewrite_sort`]: held by the key
/// itself (a rewritten source is bound to one reader, so it is not
/// registered process-wide). Equal as [`FieldComparatorSource::same_as`] says.
#[derive(Clone)]
pub struct RewrittenSource(pub Arc<dyn FieldComparatorSource>);

impl std::fmt::Debug for RewrittenSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RewrittenSource")
    }
}

impl PartialEq for RewrittenSource {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.same_as(other.0.as_ref())
    }
}

impl Eq for RewrittenSource {}

/// `Sort.rewrite(searcher)`: every custom key whose source rewrites
/// ([`FieldComparatorSource::rewrite`]) sorts with the rewritten source;
/// the others are kept as they are.
///
/// # Errors
/// An unknown comparator source, and whatever a rewrite reports.
pub fn rewrite_sort(
    sort: &[SortField],
    ctx: &crate::values_source::ValuesContext<'_>,
) -> Result<Vec<SortField>> {
    let mut out = Vec::with_capacity(sort.len());
    for f in sort {
        let mut f = f.clone();
        if let SortType::Custom(id) = f.ty {
            let source = match &f.rewritten {
                None => Some(registered_source(id)?),
                Some(own) if id == UNREGISTERED => Some(Arc::clone(&own.0)),
                Some(_) => None,
            };
            if let Some(r) = source.map(|s| s.rewrite(ctx)).transpose()?.flatten() {
                f.rewritten = Some(RewrittenSource(r));
            }
        }
        out.push(f);
    }
    Ok(out)
}

/// The registered source of a custom key.
pub(super) fn registered_source(id: CustomSortId) -> Result<Arc<dyn FieldComparatorSource>> {
    let all = COMPARATOR_SOURCES.read().unwrap_or_else(|e| e.into_inner());
    Ok(usize::try_from(id.0)
        .ok()
        .and_then(|i| all.get(i))
        .ok_or(SortError::UnknownComparatorSource(id.0))?
        .clone())
}

pub(super) static COMPARATOR_SOURCES: std::sync::RwLock<Vec<Arc<dyn FieldComparatorSource>>> =
    std::sync::RwLock::new(Vec::new());

/// Registers a comparator source for [`SortType::Custom`] keys; the source
/// lives for the process (Java's `SortField` holds its source by reference).
pub fn register_comparator_source(source: Arc<dyn FieldComparatorSource>) -> CustomSortId {
    let mut all = COMPARATOR_SOURCES
        .write()
        .unwrap_or_else(|e| e.into_inner());
    all.push(source);
    CustomSortId(u32::try_from(all.len() - 1).unwrap_or(u32::MAX))
}

/// The id of [`SortField::with_source`]'s keys: never registered (the
/// registry would need four billion sources to reach it), never looked up
/// (their `rewritten` source answers first).
pub(super) const UNREGISTERED: CustomSortId = CustomSortId(u32::MAX);

/// The comparator a custom key sorts with. An unknown source returns an error.
pub fn custom_comparator(
    id: CustomSortId,
    f: &SortField,
    num_hits: usize,
) -> Result<Box<dyn FieldComparator>> {
    if let Some(r) = &f.rewritten {
        return Ok(r.0.new_comparator(&f.field, num_hits, f.reverse));
    }
    Ok(registered_source(id)?.new_comparator(&f.field, num_hits, f.reverse))
}

/// Whether a key reads the score: the score itself, or a custom comparator
/// that says so.
pub fn key_needs_scores(f: &SortField) -> bool {
    match f.ty {
        SortType::Score => true,
        SortType::Custom(id) => custom_comparator(id, f, 1).is_ok_and(|c| c.needs_scores()),
        _ => false,
    }
}

/// Whether a key reads the score of a scorer made without scoring
/// ([`FieldComparator::reads_unscored_scorer`]).
pub fn key_reads_unscored_scorer(f: &SortField) -> bool {
    match f.ty {
        SortType::Custom(id) => {
            custom_comparator(id, f, 1).is_ok_and(|c| c.reads_unscored_scorer())
        }
        _ => false,
    }
}

/// Puts every hit's custom values in the form their comparators report
/// ([`FieldComparator::hit_value`]).
pub(crate) fn report_hit_values<'h>(
    sort: &[SortField],
    hits: impl Iterator<Item = &'h mut FieldDoc>,
) -> Result<()> {
    let mut custom = Vec::new();
    for (i, f) in sort.iter().enumerate() {
        if let SortType::Custom(id) = f.ty {
            custom.push((i, custom_comparator(id, f, 1)?));
        }
    }
    if custom.is_empty() {
        return Ok(());
    }
    for hit in hits {
        for (i, comparator) in &custom {
            if let Some(v) = hit.values.get_mut(*i) {
                *v = comparator.hit_value(*v);
            }
        }
    }
    Ok(())
}

/// A custom key's value as a hit carries it.
pub(super) fn sort_value_parts(v: &SortValue) -> (i64, Option<Vec<u8>>) {
    match v {
        SortValue::Long(l) => (*l, None),
        SortValue::Bytes(b) => (0, b.clone()),
    }
}

/// A hit's custom value back from its parts.
pub(super) fn sort_value_of(bytes: bool, value: i64, term: Option<&Vec<u8>>) -> SortValue {
    if bytes {
        SortValue::Bytes(term.cloned())
    } else {
        SortValue::Long(value)
    }
}
