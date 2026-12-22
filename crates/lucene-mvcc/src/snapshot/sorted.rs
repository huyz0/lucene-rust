//! The first documents of a snapshot in the order of some of their columns.

use std::cmp::Ordering;
use std::sync::Arc;

use lucene_codecs::blocktree::BlockTreeFields;
use lucene_codecs::field_infos::{DocValuesType, FieldInfo, FieldInfos, IndexOptions};
use lucene_codecs::points::PointsReader;
use lucene_search::directory_reader::{OpenedSegments, SegmentReader};
use lucene_search::multi_segment::OpenSegment;
use lucene_search::points_query::PointsInput;
use lucene_search::query::{BooleanQuery, Clause, MatchAllDocsQuery};
use lucene_search::reader::LeafReader;
use lucene_search::top_field::{
    self, FedTopField, FieldComparator, FieldComparatorSource, FieldDoc, LeafCtx,
    LeafFieldComparator, Selector, SortField, SortType, SortValue,
};
use lucene_util::fixed_bit_set::FixedBitSet;

use super::{ColumnSegment, Hit, Snapshot, Source};
use crate::{Error, Result};

/// What [`Snapshot::search_sorted`] sorts by, the first key first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortKey {
    /// The query's BM25 score, best first.
    Score,
    /// A field's doc values: numbers as `i64`s, strings by their bytes. Of
    /// several values of a document its least counts, or its greatest when
    /// `descending`.
    Field {
        name: String,
        descending: bool,
        /// Whether documents without a value come first, whatever the
        /// direction: SQL's `NULLS FIRST`.
        nulls_first: bool,
    },
}

impl SortKey {
    /// `name` ascending, documents without a value last: SQL's `ASC`.
    pub fn ascending(name: impl Into<String>) -> Self {
        SortKey::Field {
            name: name.into(),
            descending: false,
            nulls_first: false,
        }
    }

    /// `name` descending, documents without a value first: SQL's `DESC`.
    pub fn descending(name: impl Into<String>) -> Self {
        SortKey::Field {
            name: name.into(),
            descending: true,
            nulls_first: true,
        }
    }
}

/// A key as the collector takes it, and the one that tells documents
/// without a value from those with the value they sort as.
struct Key {
    sort: SortField,
    absent: Option<SortField>,
}

impl Key {
    fn new(info: &FieldInfo, descending: bool, nulls_first: bool) -> Self {
        let name = info.name.as_str();
        // `reverse` turns the place of the missing around as well.
        let missing_last = nulls_first == descending;
        let mut absent = None;
        let mut sort = match info.doc_values_type {
            DocValuesType::Binary => SortField::string_val(name, descending),
            DocValuesType::Sorted | DocValuesType::SortedSet => SortField::string(name, descending),
            _ => {
                // `reverse` is of "has none", which sorts after "has one".
                let source = Arc::new(Absent(info.doc_values_type));
                absent = Some(SortField::with_source(name, source, nulls_first));
                SortField::numeric(name, SortType::Long, descending)
            }
        };
        sort.missing = match (absent.is_some(), missing_last) {
            (true, true) => i64::MAX,
            (true, false) => i64::MIN,
            (false, last) => i64::from(last),
        };
        if descending {
            sort.selector = Selector::Max;
        }
        // Skipping takes the field's terms for its values, which an analysed
        // field's are not, and points of 8 bytes.
        sort.no_pruning = info.index_options != IndexOptions::None
            || (info.point_dimension_count > 0
                && (info.point_index_dimension_count, info.point_num_bytes) != (1, 8));
        Key { sort, absent }
    }

    /// Whether a document without a value comes before the others, rather
    /// than after them.
    fn absent_first(&self) -> bool {
        (self.sort.missing == i64::MAX) == self.sort.reverse
    }

    fn put_absent_last(&mut self) {
        self.sort.missing = self.last();
        if let Some(absent) = &mut self.absent {
            absent.reverse = false;
        }
    }

    /// The number that sorts last.
    fn last(&self) -> i64 {
        match self.sort.reverse {
            true => i64::MIN,
            false => i64::MAX,
        }
    }

    /// For documents that all have a value: they sort as they did, and the
    /// search may skip those behind the last hit, which it cannot while one
    /// without a value could come first.
    fn never_absent(&mut self) {
        self.absent = None;
        self.sort.missing = self.last();
    }
}

/// A key of a document: 0 with a value of the field, of this type, 1 without.
struct Absent(DocValuesType);

/// Tells, for ascending documents, whether each has a value.
type Has<'a> = Box<dyn FnMut(i32) -> lucene_search::Result<bool> + 'a>;

/// For the numeric field `field` of type `of`; `None` when no document of
/// `reader` has one.
fn has_value<'a>(
    reader: &'a SegmentReader,
    field: &str,
    of: DocValuesType,
) -> lucene_search::Result<Option<Has<'a>>> {
    Ok(if of == DocValuesType::Numeric {
        let values = reader.numeric_doc_values(field)?;
        values.map(|mut v| Box::new(move |doc| v.advance_exact(doc)) as Has<'a>)
    } else {
        let values = reader.sorted_numeric_doc_values(field)?;
        values.map(|mut v| Box::new(move |doc| v.advance_exact(doc)) as Has<'a>)
    })
}

struct AbsentIn<'a>(Option<Has<'a>>);

impl FieldComparatorSource for Absent {
    fn new_comparator(&self, field: &str, _: usize, _: bool) -> Box<dyn FieldComparator> {
        Box::new(AbsentOf(field.to_string(), self.0))
    }
}

struct AbsentOf(String, DocValuesType);

impl FieldComparator for AbsentOf {
    fn leaf<'a>(
        &self,
        ctx: LeafCtx<'a>,
    ) -> lucene_search::Result<Box<dyn LeafFieldComparator + 'a>> {
        let has = has_value(ctx.reader, &self.0, self.1)?;
        Ok(Box::new(AbsentIn(has)))
    }

    fn compare_values(&self, a: &SortValue, b: &SortValue) -> Ordering {
        match (a, b) {
            (SortValue::Long(a), SortValue::Long(b)) => a.cmp(b),
            _ => Ordering::Equal,
        }
    }
}

impl LeafFieldComparator for AbsentIn<'_> {
    fn value(&mut self, doc: i32, _: f32) -> lucene_search::Result<SortValue> {
        let has = self.0.as_mut().map_or(Ok(false), |has| has(doc))?;
        Ok(SortValue::Long(i64::from(!has)))
    }
}

impl Snapshot {
    /// The first `k` documents in the order of `keys`, of those `query`
    /// matches when given; among equal ones the one indexed first. A hit's
    /// score is 0 unless [`SortKey::Score`] is among the keys, which without
    /// a query orders nothing.
    ///
    /// A number that is no integer sorts right when it is stored as one that
    /// does. A numeric field that has points as well must have the same
    /// values in both: a sealed segment is skipped through by them.
    ///
    /// # Errors
    /// [`Error::NoColumn`] for a field without doc values, and as
    /// [`Self::search`] for `query`.
    pub fn search_sorted(
        &self,
        query: Option<&BooleanQuery>,
        keys: &[SortKey],
        k: usize,
    ) -> Result<Vec<Hit>> {
        let mut fields = Vec::new();
        let mut sort = Vec::new();
        // The numeric keys' fields.
        let mut numbers = Vec::new();
        let mut scored = false;
        for key in keys {
            match key {
                SortKey::Field {
                    name,
                    descending,
                    nulls_first,
                } => {
                    let info = self.schema.field(name);
                    let info = info.filter(|f| f.doc_values_type != DocValuesType::None);
                    let info = info.ok_or_else(|| Error::NoColumn(name.clone()))?;
                    fields.push(name.as_str());
                    let key = Key::new(info, *descending, *nulls_first);
                    numbers.extend(key.absent.as_ref().map(|_| info.number));
                    sort.push(key);
                }
                // A second time it orders nothing.
                SortKey::Score if query.is_some() && !scored => {
                    scored = true;
                    sort.push(Key {
                        sort: SortField::score(),
                        absent: None,
                    });
                }
                SortKey::Score => {}
            }
        }
        if sort.is_empty() {
            sort.push(Key {
                sort: SortField::doc(),
                absent: None,
            });
        }
        let k = k.min(self.len());
        if k == 0 {
            return Ok(Vec::new());
        }
        if let (Some(query), true, 1) = (query, scored, sort.len()) {
            return self.search(query, k);
        }
        let scores = match query.filter(|_| scored) {
            Some(query) => Some(self.scores(query)?),
            None => None,
        };
        let filter = query.filter(|_| scores.is_none());
        let filter = filter.map(|q| Clause::Boolean(Box::new(q.clone())));
        let columns = Columns::open(self, &fields, filter.as_ref())?;
        let docs = match scores {
            Some(scores) => Some(scores),
            None => columns.few(),
        };
        let docs = docs.as_deref();
        for (key, field) in sort.iter_mut().filter(|k| k.absent.is_some()).zip(&numbers) {
            if columns.all_have(*field) {
                key.never_absent();
            }
        }
        let hits = match (sort.as_mut_slice(), numbers.as_slice()) {
            ([key], [field]) if key.absent.is_some() && key.absent_first() => {
                // Those without a value, and then the others: a search that
                // has them last can skip what is behind its last hit.
                let mut first = columns.absent(*field, k)?;
                let rest = k.saturating_sub(first.len());
                if rest > 0 {
                    key.put_absent_last();
                    let others = columns.first(&sort, rest, docs)?;
                    let absent = first.len();
                    first.extend(others);
                    let (before, others) = first.split_at(absent);
                    let others = others.iter().filter(|d| before.binary_search(d).is_err());
                    before.iter().chain(others).copied().collect()
                } else {
                    first
                }
            }
            _ => columns.first(&sort, k, docs)?,
        };
        let score = |doc: i32| {
            let found = docs.and_then(|s| {
                let at = s.binary_search_by_key(&doc, |(doc, _)| *doc).ok()?;
                s.get(at)
            });
            found.map_or(0.0, |(_, score)| *score)
        };
        hits.iter().map(|&doc| self.hit(doc, score(doc))).collect()
    }

    /// The documents `query` matches, ascending, each with the score
    /// [`Self::search`] gives it.
    fn scores(&self, query: &BooleanQuery) -> Result<Vec<(i32, f32)>> {
        let all = self.best(query, self.len())?.score_docs.into_iter();
        let mut scores: Vec<(i32, f32)> = all.map(|h| (h.doc, h.score)).collect();
        scores.sort_unstable_by_key(|(doc, _)| *doc);
        Ok(scores)
    }
}

/// Of how many documents one must be shown for a search over all of them.
const FEW: usize = 8;

/// The documents `segment` shows, ascending.
fn shown_docs(segment: &ColumnSegment) -> impl Iterator<Item = i32> + '_ {
    let all = usize::try_from(segment.reader().max_doc).unwrap_or(0);
    let mut from = 0;
    std::iter::from_fn(move || {
        let doc = match segment.live() {
            Some(live) => live.next_set_bit(from)?,
            None => from,
        };
        from = doc.saturating_add(1);
        i32::try_from(doc).ok().filter(|_| doc < all)
    })
}

/// Whether every document of `reader`, seen or not, has a value of the
/// numeric field `number`.
fn has_all(reader: &SegmentReader, number: i32) -> bool {
    let Some((meta, _)) = reader.doc_values_for_field(number) else {
        return false;
    };
    match (
        meta.numeric_entry(number),
        meta.sorted_numeric_entry(number),
    ) {
        (Some(e), _) => e.is_dense(),
        (_, Some(e)) => e.numeric.is_dense(),
        _ => false,
    }
}

/// A snapshot's columns, open to be searched.
struct Columns<'a> {
    segments: Vec<ColumnSegment>,
    readers: Vec<SegmentReader>,
    /// For each segment, the opened files of a sealed one.
    sealed: Vec<Option<OpenedSegments<'a>>>,
    no_terms: BlockTreeFields,
    no_fields: FieldInfos,
}

impl<'a> Columns<'a> {
    fn open(snapshot: &'a Snapshot, fields: &[&str], filter: Option<&Clause>) -> Result<Self> {
        let segments = snapshot.columns(fields, filter)?;
        let mut sealed = Vec::with_capacity(segments.len());
        for segment in &segments {
            let part = snapshot.parts.get(segment.part);
            sealed.push(match part.map(|p| &p.source) {
                Some(Source::Sealed(s)) => {
                    let mut opened = s.reader.open_segments()?;
                    opened.open_points()?;
                    Some(opened)
                }
                _ => None,
            });
        }
        Ok(Columns {
            readers: segments.iter().map(|s| s.reader().clone()).collect(),
            segments,
            sealed,
            no_terms: BlockTreeFields::empty(),
            no_fields: FieldInfos { fields: Vec::new() },
        })
    }

    /// What a run has: a segment without any would not be asked about a
    /// field it has no value of, but refused.
    fn no_points(&self) -> PointsInput<'_> {
        PointsInput {
            reader: PointsReader::with_meta(&[], &[], &[]),
            field_infos: &self.no_fields,
        }
    }

    fn open_segments<'b>(&'b self, no_points: &'b PointsInput<'b>) -> Vec<OpenSegment<'b>> {
        let each = self.segments.iter().zip(&self.sealed);
        each.map(|(segment, sealed)| {
            let opened = sealed.as_ref().and_then(|s| s.as_open_segments().pop());
            let run = OpenSegment {
                fields: &self.no_terms,
                doc_in: None,
                pos_in: None,
                pay_in: None,
                live_docs: None,
                doc_base: 0,
                max_doc: Some(segment.reader().max_doc),
                cache: None,
                points: Some(no_points),
                reader: Some(segment.reader()),
                index_sort_prefix: false,
                termless: None,
                similarity: None,
            };
            OpenSegment {
                live_docs: segment.live(),
                doc_base: segment.doc_base(),
                // Its masks are not the reader's deletions.
                cache: None,
                ..opened.unwrap_or(run)
            }
        })
        .collect()
    }

    /// The first `k` of the documents by `keys`: of `docs`, by number and
    /// score, when given.
    fn first(&self, keys: &[Key], k: usize, docs: Option<&[(i32, f32)]>) -> Result<Vec<i32>> {
        let run = |sort: &[SortField]| match docs {
            Some(docs) => self.sort_docs(sort, k, docs),
            None => self.sort(sort, k),
        };
        let both = |keys: &[Key]| {
            let both = keys.iter().flat_map(|k| [Some(&k.sort), k.absent.as_ref()]);
            both.flatten().cloned().collect::<Vec<_>>()
        };
        // Those without a value likely come first: tell them apart at once.
        let at_once = keys
            .first()
            .is_some_and(|k| k.absent.is_some() && k.absent_first());
        let mut hits = Vec::new();
        if !at_once {
            hits = run(&keys.iter().map(|k| k.sort.clone()).collect::<Vec<_>>())?;
        }
        // A document without a number sorts as the least or the greatest
        // there is. Unless a hit has that very value, nothing it was
        // compared with needed to be told apart from it.
        let alike = |h: &FieldDoc| {
            let mut values = keys.iter().zip(&h.values);
            values.any(|(k, v)| k.absent.is_some() && *v == k.sort.missing)
        };
        if at_once || hits.iter().any(alike) {
            hits = run(&both(keys))?;
        }
        Ok(hits.iter().map(|h| h.doc).collect())
    }

    /// The documents, ascending, when they are few among those of their
    /// segments: sorting them one by one beats a search, which reckons that
    /// it matches everything.
    fn few(&self) -> Option<Vec<(i32, f32)>> {
        let (mut shown, mut all) = (0usize, 0usize);
        for s in &self.segments {
            let docs = usize::try_from(s.reader().max_doc).unwrap_or(0);
            all = all.saturating_add(docs);
            shown = shown.saturating_add(s.live().map_or(docs, FixedBitSet::cardinality));
        }
        if shown.saturating_mul(FEW) > all {
            return None;
        }
        let mut docs = Vec::with_capacity(shown);
        for s in &self.segments {
            docs.extend(shown_docs(s).map(|doc| (s.doc_base().saturating_add(doc), 0.0)));
        }
        Some(docs)
    }

    /// The first `k` documents without a value of the numeric field
    /// `number`, ascending.
    fn absent(&self, number: i32, k: usize) -> Result<Vec<i32>> {
        let mut out = Vec::new();
        for segment in &self.segments {
            let reader = segment.reader();
            if out.len() >= k || has_all(reader, number) {
                continue;
            }
            let mut info = reader.field_infos().fields.iter();
            let info = info.find(|f| f.number == number);
            let mut has = match info {
                Some(f) => has_value(reader, &f.name, f.doc_values_type)?,
                None => None,
            };
            for doc in shown_docs(segment) {
                if !has.as_mut().map_or(Ok(false), |has| has(doc))? {
                    out.push(segment.doc_base().saturating_add(doc));
                    if out.len() >= k {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether every document of the segments, seen or not, has a value of
    /// the numeric field `number`.
    fn all_have(&self, number: i32) -> bool {
        self.readers.iter().all(|r| has_all(r, number))
    }

    /// Whether most documents are in segments with neither points nor a skip
    /// index of the first key's field.
    fn mostly_blind(&self, sort: &[SortField]) -> Result<bool> {
        let (mut blind, mut all) = (0i64, 0i64);
        for (reader, sealed) in self.readers.iter().zip(&self.sealed) {
            let info = sort
                .first()
                .and_then(|k| reader.field_infos().field_by_name(&k.field));
            let Some(info) = info else {
                continue;
            };
            let docs = i64::from(reader.max_doc);
            all = all.saturating_add(docs);
            let points = sealed.is_some() && info.point_dimension_count > 0;
            if !points && reader.doc_values_skip_index(info.number)?.is_none() {
                blind = blind.saturating_add(docs);
            }
        }
        Ok(blind.saturating_mul(2) > all)
    }

    fn sort(&self, sort: &[SortField], k: usize) -> Result<Vec<FieldDoc>> {
        let no_points = self.no_points();
        let segments = self.open_segments(&no_points);
        let mut all = BooleanQuery::new();
        all.filter
            .push(Clause::MatchAllDocs(MatchAllDocsQuery::new(i32::MAX)));
        let norms = vec![None; segments.len()];
        let mut sort = sort.to_vec();
        if sort.len() == 1 && self.mostly_blind(&sort)? {
            // The same order, but not for a search that bounds a single key
            // first. Over runs without an index that took four to five times
            // as long as reading each run once: see `benches/mvcc.rs`.
            sort.push(SortField::doc());
        }
        // Nobody asks for the total: as little as possible is counted.
        let total = u64::try_from(k).unwrap_or(u64::MAX);
        let readers = &self.readers;
        let top =
            top_field::search_sorted(&segments, readers, &all, &norms, &sort, k, total, None)?;
        Ok(top.hits)
    }

    /// Sorts `docs`, by number and score, all of them of the snapshot.
    fn sort_docs(
        &self,
        sort: &[SortField],
        k: usize,
        docs: &[(i32, f32)],
    ) -> Result<Vec<FieldDoc>> {
        let no_points = self.no_points();
        let segments = self.open_segments(&no_points);
        let mut top = FedTopField::new(sort, k)?;
        let mut rest = docs;
        let ends = segments.iter().skip(1).map(|s| s.doc_base);
        let ends = ends.chain([i32::MAX]);
        for ((segment, reader), end) in segments.iter().zip(&self.readers).zip(ends) {
            let (own, later) = rest.split_at(rest.partition_point(|(doc, _)| *doc < end));
            rest = later;
            let mut leaf = top.leaf(reader, segment)?;
            for (doc, score) in own {
                top.collect(&mut leaf, doc.saturating_sub(segment.doc_base), *score)?;
            }
            top.finish(leaf)?;
        }
        Ok(top.top_docs().hits)
    }
}
