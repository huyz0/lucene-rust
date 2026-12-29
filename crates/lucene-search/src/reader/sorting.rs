//! Port of `org.apache.lucene.index.SortingCodecReader`: a [`CodecReader`]
//! whose documents are re-numbered by an index sort -- what `addIndexes`
//! uses to add an unsorted index to a sorted one, and what `OneMerge.reorder`
//! produces.
//!
//! Given a [`DocMap`] (`Sorter.DocMap`), every read of the view is the inner
//! reader's with document ids mapped: postings re-sorted by new doc id
//! (`FreqProxTermsWriter.SortingTerms`), doc values and norms re-laid in new
//! doc order (`NumericDocValuesWriter.SortingNumericDocValues` and the
//! binary/sorted/sorted-numeric/sorted-set equivalents), stored fields and
//! term vectors read at `newToOld(doc)`, points visited with `oldToNew`, live
//! docs as `in.get(newToOld(i))`, vectors re-ordered by new doc.
//!
//! [`sort_doc_map`] is `Sorter.sort(reader)` over this layer's doc values,
//! for every sort kind. It returns `None` for a reader already in order, and
//! [`SortingCodecReader::wrap`] then only relabels the reader's sort, as Java
//! does.
//!
//! The view materializes each field's doc values, and each term's postings,
//! when they are asked for, and keeps the last doc-values field and the last
//! norms field it laid out (`cachedDVs`, `cachedNorms`): asking for the same
//! one again shares it.

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use lucene_codecs::field_infos::FieldInfos;
use lucene_index::index_sorter::rank_terms;
use lucene_index::segment_info::{
    IndexSortField, IndexSortKind, SortKeyComparator, SortedNumericSelector, SortedSetSelector,
};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::multi_terms::drain_into;
use crate::{Error, Result};

use super::doc_values::{get_binary, get_numeric, get_sorted, get_sorted_numeric, get_sorted_set};
use super::{
    BinaryDocValues, ByteVectorValues, CacheHelper, CodecReader, DocIdSetIterator,
    DocValuesIterator, FloatVectorValues, ImpactsEnum, IndexReader, IntersectVisitor, LeafReader,
    LeafReaderContext, MaterializedPostings, NumericDocValues, PointValues, Position, PostingsEnum,
    PostingsFlags, Relation, SlowImpactsEnum, SortedDocValues, SortedNumericDocValues,
    SortedSetDocValues, StoredFieldVisitor, TermVectorsDocument, Terms, TermsEnum, NO_MORE_DOCS,
};

/// `Sorter.DocMap`: a permutation of a leaf's documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocMap {
    old_to_new: Vec<i32>,
    new_to_old: Vec<i32>,
}

impl DocMap {
    /// A map from `new_to_old[new] = old`.
    ///
    /// # Errors
    /// [`Error::IllegalArgument`] when `new_to_old` is not a permutation of
    /// `0..len` (`Sorter.isConsistent`).
    pub fn from_new_to_old(new_to_old: Vec<i32>) -> Result<Self> {
        let n = new_to_old.len();
        let mut old_to_new = vec![-1i32; n];
        for (new, &old) in new_to_old.iter().enumerate() {
            match usize::try_from(old)
                .ok()
                .and_then(|o| old_to_new.get_mut(o))
            {
                Some(slot) if *slot == -1 => *slot = new as i32,
                _ => {
                    return Err(Error::IllegalArgument(format!(
                        "not a permutation: old doc {old} at new doc {new}"
                    )))
                }
            }
        }
        Ok(Self {
            old_to_new,
            new_to_old,
        })
    }

    /// `oldToNew(docID)`.
    pub fn old_to_new(&self, doc: i32) -> i32 {
        self.old_to_new[doc as usize]
    }

    /// `newToOld(docID)`.
    pub fn new_to_old(&self, doc: i32) -> i32 {
        self.new_to_old[doc as usize]
    }

    /// `size()`.
    pub fn size(&self) -> i32 {
        self.new_to_old.len() as i32
    }
}

/// One document's key for one sort field, `None` when it has no value. Read
/// as Java's sorters read it (`DocValues.getSortedNumeric` and its siblings):
/// a single-valued column stands in for a multi-valued one, and an existing
/// field without the doc values asked for is an error.
fn sort_keys(reader: &dyn LeafReader, sort: &IndexSortField) -> Result<Vec<Option<i64>>> {
    let n = reader.max_doc().max(0) as usize;
    let field = &sort.field;
    let pairs: Vec<(i32, Option<i64>)> = match &sort.kind {
        IndexSortKind::Numeric(_) => collect(&mut *get_numeric(reader, field)?, |v| {
            Ok(Some(v.long_value()))
        })?,
        IndexSortKind::SortedNumeric { selector, .. } => {
            collect(&mut *get_sorted_numeric(reader, field)?, |v| {
                let values = (0..v.doc_value_count())
                    .map(|_| v.next_value())
                    .collect::<Result<Vec<_>>>()?;
                Ok(match selector {
                    SortedNumericSelector::Min => values.first().copied(),
                    SortedNumericSelector::Max => values.last().copied(),
                })
            })?
        }
        IndexSortKind::String(_) => collect(&mut *get_sorted(reader, field)?, |v| {
            Ok(Some(i64::from(v.ord_value())))
        })?,
        IndexSortKind::SortedSet { selector, .. } => {
            collect(&mut *get_sorted_set(reader, field)?, |v| {
                let ords = (0..v.doc_value_count())
                    .map(|_| v.next_ord())
                    .collect::<Result<Vec<_>>>()?;
                let count = ords.len();
                Ok(match selector {
                    SortedSetSelector::Min => ords.first(),
                    SortedSetSelector::Max => ords.last(),
                    SortedSetSelector::MiddleMin => ords.get(count.saturating_sub(1) / 2),
                    SortedSetSelector::MiddleMax => ords.get(count / 2),
                }
                .copied())
            })?
        }
        // Bytes compare by rank among the segment's distinct values, the key
        // the writer sorts a binary-sorted segment by (`index_sorter`).
        IndexSortKind::Binary(_) => {
            let values = collect(&mut *get_binary(reader, field)?, |v| {
                Ok(v.binary_value().to_vec())
            })?;
            let mut bytes = vec![None; n];
            for (d, b) in values {
                if let Some(slot) = usize::try_from(d).ok().and_then(|d| bytes.get_mut(d)) {
                    *slot = Some(b);
                }
            }
            return Ok(rank_terms(&[bytes]).pop().unwrap_or_default());
        }
    };
    let mut keys = vec![None; n];
    for (d, k) in pairs {
        if let Some(slot) = usize::try_from(d).ok().and_then(|d| keys.get_mut(d)) {
            *slot = k;
        }
    }
    Ok(keys)
}

/// `Sorter.sort`'s `comparatorWrapper`: for a reader of document blocks, the
/// document whose keys each document sorts by -- the block's parent, the next
/// document carrying the parent field.
fn block_parents(reader: &dyn LeafReader) -> Result<Option<Vec<usize>>> {
    let meta = reader.metadata();
    if !meta.has_blocks {
        return Ok(None);
    }
    let Some(field) = reader.field_infos().parent_field() else {
        return match meta.created_version_major {
            Some(major) if major >= 10 => Err(Error::IllegalState(format!(
                "parent field is not set but the index has blocks. indexCreatedVersionMajor: \
                 {major}"
            ))),
            _ => Ok(None),
        };
    };
    let n = reader.max_doc().max(0) as usize;
    let mut parents: Vec<usize> = (0..n).collect();
    let mut from = 0;
    for (doc, ()) in collect(&mut *get_numeric(reader, field)?, |_| Ok(()))? {
        let parent = doc.max(0) as usize;
        if let Some(block) = parents.get_mut(from..=parent) {
            block.fill(parent);
        }
        from = parent.saturating_add(1);
    }
    Ok(Some(parents))
}

/// `Sorter.sort(reader)`: the documents of `reader` ordered by `sort`, ties
/// by doc id; `None` when they already are in that order. A document of a
/// block sorts by its parent's keys, so blocks move whole.
///
/// # Errors
/// Doc-values read errors, [`Error::IllegalState`] for a sort field without
/// the doc values it sorts by or an index of blocks without a parent field.
pub fn sort_doc_map(reader: &dyn LeafReader, sort: &[IndexSortField]) -> Result<Option<DocMap>> {
    let mut columns = Vec::with_capacity(sort.len());
    for field in sort {
        columns.push((SortKeyComparator::new(field), sort_keys(reader, field)?));
    }
    let parents = block_parents(reader)?;
    let key_doc = |doc: i32| {
        let doc = doc as usize;
        parents.as_ref().map_or(doc, |p| p[doc])
    };
    let n = reader.max_doc().max(0) as usize;
    let mut order: Vec<i32> = (0..n as i32).collect();
    order.sort_by(|&a, &b| {
        let (ka, kb) = (key_doc(a), key_doc(b));
        columns
            .iter()
            .fold(std::cmp::Ordering::Equal, |acc, (cmp, keys)| {
                acc.then_with(|| cmp.compare(keys[ka], keys[kb]))
            })
            .then(a.cmp(&b))
    });
    if order.iter().enumerate().all(|(i, &d)| i as i32 == d) {
        return Ok(None);
    }
    DocMap::from_new_to_old(order).map(Some)
}

/// `SortingCodecReader`.
pub struct SortingCodecReader {
    in_: Arc<dyn CodecReader>,
    /// `None`: the reader was already sorted and only its sort is relabelled.
    map: Option<DocMap>,
    sort: Vec<IndexSortField>,
    live_docs: Option<FixedBitSet>,
    last_values: LastColumn,
    last_norms: LastColumn,
}

/// The last column a view laid out by new doc id, and its field.
#[derive(Default)]
struct LastColumn(Mutex<Option<(String, Arc<dyn Any + Send + Sync>)>>);

/// A column by new doc id.
type ByNewDoc<V> = Arc<Vec<Option<V>>>;

impl LastColumn {
    /// `getOrCreateDV(field, supplier)`: `field`'s column, laid out by
    /// `build` unless it is the last one.
    fn get<V: Send + Sync + 'static>(
        &self,
        field: &str,
        build: impl FnOnce() -> Result<Vec<Option<V>>>,
    ) -> Result<ByNewDoc<V>> {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((name, column)) = &*last {
            if name == field {
                if let Ok(column) = Arc::clone(column).downcast() {
                    return Ok(column);
                }
            }
        }
        // The one it replaces is freed before the new one is laid out.
        *last = None;
        let column = Arc::new(build()?);
        *last = Some((field.to_string(), Arc::clone(&column) as _));
        Ok(column)
    }
}

impl SortingCodecReader {
    /// `SortingCodecReader.wrap(reader, sort)`: sorts with [`sort_doc_map`].
    ///
    /// # Errors
    /// What [`sort_doc_map`] reports.
    pub fn wrap_sorted(reader: Arc<dyn CodecReader>, sort: Vec<IndexSortField>) -> Result<Self> {
        let map = sort_doc_map(reader.as_ref(), &sort)?;
        Self::wrap(reader, map, sort)
    }

    /// `SortingCodecReader.wrap(reader, docMap, sort)`.
    ///
    /// # Errors
    /// [`Error::IllegalArgument`] when `doc_map` is not the reader's size.
    pub fn wrap(
        reader: Arc<dyn CodecReader>,
        doc_map: Option<DocMap>,
        sort: Vec<IndexSortField>,
    ) -> Result<Self> {
        let live_docs = match &doc_map {
            Some(map) => {
                if reader.max_doc() != map.size() {
                    return Err(Error::IllegalArgument(format!(
                        "reader.maxDoc() should be equal to docMap.size(), got {} != {}",
                        reader.max_doc(),
                        map.size()
                    )));
                }
                // `SortingBits`: new doc `i` is live iff old `newToOld(i)` is.
                reader.live_docs().map(|live| {
                    let mut bits = FixedBitSet::new(live.len());
                    for new in 0..map.size() {
                        if live.get_doc(map.new_to_old(new)) && (new as usize) < bits.len() {
                            bits.set(new as usize);
                        }
                    }
                    bits
                })
            }
            None => None,
        };
        Ok(Self {
            in_: reader,
            map: doc_map,
            sort,
            live_docs,
            last_values: LastColumn::default(),
            last_norms: LastColumn::default(),
        })
    }

    /// The map this view applies, `None` when it applies none.
    pub fn doc_map(&self) -> Option<&DocMap> {
        self.map.as_ref()
    }

    /// Lays out `(old doc, value)` pairs by new doc id.
    fn by_new_doc<V>(&self, pairs: Vec<(i32, V)>) -> Vec<Option<V>> {
        let map = self.map.as_ref().expect("only called with a map");
        let mut out: Vec<Option<V>> = (0..map.size()).map(|_| None).collect();
        for (old, v) in pairs {
            out[map.old_to_new(old) as usize] = Some(v);
        }
        out
    }
}

impl IndexReader for SortingCodecReader {
    fn max_doc(&self) -> i32 {
        self.in_.max_doc()
    }
    fn num_docs(&self) -> i32 {
        self.in_.num_docs()
    }
    fn leaves(&self) -> Vec<LeafReaderContext<'_>> {
        vec![LeafReaderContext {
            reader: self,
            ord: 0,
            doc_base: 0,
        }]
    }
    fn reader_cache_helper(&self) -> Option<&CacheHelper> {
        None
    }
}

/// Collects every `(doc, value)` of a doc-values iterator.
fn collect<V, T: ?Sized + DocIdSetIterator>(
    it: &mut T,
    mut value: impl FnMut(&mut T) -> Result<V>,
) -> Result<Vec<(i32, V)>> {
    let mut out = Vec::new();
    loop {
        let d = it.next_doc()?;
        if d == NO_MORE_DOCS {
            return Ok(out);
        }
        out.push((d, value(it)?));
    }
}

impl LeafReader for SortingCodecReader {
    fn field_infos(&self) -> &FieldInfos {
        self.in_.field_infos()
    }
    fn live_docs(&self) -> Option<&FixedBitSet> {
        match self.map {
            Some(_) => self.live_docs.as_ref(),
            None => self.in_.live_docs(),
        }
    }
    fn terms(&self, field: &str) -> Result<Option<Box<dyn Terms + '_>>> {
        let Some(t) = self.in_.terms(field)? else {
            return Ok(None);
        };
        match &self.map {
            None => Ok(Some(t)),
            Some(map) => Ok(Some(Box::new(SortingTerms { in_: t, map }))),
        }
    }
    fn numeric_doc_values(&self, field: &str) -> Result<Option<Box<dyn NumericDocValues + '_>>> {
        let Some(mut v) = self.in_.numeric_doc_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_values.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| Ok(v.long_value()))?))
        })?;
        Ok(Some(Box::new(ArrayDv::new(column))))
    }
    fn binary_doc_values(&self, field: &str) -> Result<Option<Box<dyn BinaryDocValues + '_>>> {
        let Some(mut v) = self.in_.binary_doc_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_values.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| Ok(v.binary_value().to_vec()))?))
        })?;
        Ok(Some(Box::new(ArrayDv::new(column))))
    }
    fn sorted_doc_values(&self, field: &str) -> Result<Option<Box<dyn SortedDocValues + '_>>> {
        let Some(mut v) = self.in_.sorted_doc_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_values.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| Ok(v.ord_value()))?))
        })?;
        Ok(Some(Box::new(SortingSorted {
            dv: ArrayDv::new(column),
            lookup: v,
        })))
    }
    fn sorted_numeric_doc_values(
        &self,
        field: &str,
    ) -> Result<Option<Box<dyn SortedNumericDocValues + '_>>> {
        let Some(mut v) = self.in_.sorted_numeric_doc_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_values.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| {
                (0..v.doc_value_count()).map(|_| v.next_value()).collect()
            })?))
        })?;
        Ok(Some(Box::new(ArrayDv::new(column))))
    }
    fn sorted_set_doc_values(
        &self,
        field: &str,
    ) -> Result<Option<Box<dyn SortedSetDocValues + '_>>> {
        let Some(mut v) = self.in_.sorted_set_doc_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_values.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| {
                (0..v.doc_value_count()).map(|_| v.next_ord()).collect()
            })?))
        })?;
        Ok(Some(Box::new(SortingSortedSet {
            dv: ArrayDv::new(column),
            lookup: v,
        })))
    }
    fn norm_values(&self, field: &str) -> Result<Option<Box<dyn NumericDocValues + '_>>> {
        let Some(mut v) = self.in_.norm_values(field)? else {
            return Ok(None);
        };
        if self.map.is_none() {
            return Ok(Some(v));
        }
        let column = self.last_norms.get(field, || {
            Ok(self.by_new_doc(collect(&mut *v, |v| Ok(v.long_value()))?))
        })?;
        Ok(Some(Box::new(ArrayDv::new(column))))
    }
    fn point_values(&self, field: &str) -> Result<Option<Box<dyn PointValues + '_>>> {
        let Some(v) = self.in_.point_values(field)? else {
            return Ok(None);
        };
        match &self.map {
            None => Ok(Some(v)),
            Some(map) => Ok(Some(Box::new(SortingPoints { in_: v, map }))),
        }
    }
    fn float_vector_values(&self, field: &str) -> Result<Option<Box<dyn FloatVectorValues + '_>>> {
        let Some(v) = self.in_.float_vector_values(field)? else {
            return Ok(None);
        };
        match &self.map {
            None => Ok(Some(v)),
            Some(map) => {
                let ords = sorted_ords(map, v.size(), |o| v.ord_to_doc(o))?;
                Ok(Some(Box::new(SortingVectors { in_: v, ords })))
            }
        }
    }
    fn byte_vector_values(&self, field: &str) -> Result<Option<Box<dyn ByteVectorValues + '_>>> {
        let Some(v) = self.in_.byte_vector_values(field)? else {
            return Ok(None);
        };
        match &self.map {
            None => Ok(Some(v)),
            Some(map) => {
                let ords = sorted_ords(map, v.size(), |o| v.ord_to_doc(o))?;
                Ok(Some(Box::new(SortingVectors { in_: v, ords })))
            }
        }
    }
    fn document(&self, doc: i32, visitor: &mut dyn StoredFieldVisitor) -> Result<()> {
        let old = self.map.as_ref().map_or(doc, |m| m.new_to_old(doc));
        self.in_.document(old, visitor)
    }
    fn term_vectors(&self, doc: i32) -> Result<Option<TermVectorsDocument>> {
        let old = self.map.as_ref().map_or(doc, |m| m.new_to_old(doc));
        self.in_.term_vectors(old)
    }
    /// The sort it was wrapped with; `None` for an empty one (a reordered
    /// merge's view, which Java wraps with a `null` sort).
    fn metadata(&self) -> super::LeafMetaData<'_> {
        super::LeafMetaData {
            sort: self.index_sort(),
            ..self.in_.metadata()
        }
    }
    fn index_sort(&self) -> Option<&[IndexSortField]> {
        (!self.sort.is_empty()).then_some(self.sort.as_slice())
    }
    fn core_cache_helper(&self) -> Option<&CacheHelper> {
        None
    }
    fn check_integrity(&self) -> Result<()> {
        self.in_.check_integrity()
    }
    /// A view that moves no document searches the reader it views.
    fn search_nearest_vectors_with_limit(
        &self,
        field: &str,
        target: crate::knn_search::KnnTarget,
        k: usize,
        accept: Option<&FixedBitSet>,
        visited_limit: u64,
    ) -> Result<(Vec<crate::collector::ScoreDoc>, bool)> {
        if self.map.is_none() {
            return self.in_.search_nearest_vectors_with_limit(
                field,
                target,
                k,
                accept,
                visited_limit,
            );
        }
        crate::knn_search::nearest_in_leaf(self, field, target, k, accept, visited_limit)
    }
}

impl CodecReader for SortingCodecReader {}

// ---------------------------------------------------------------------------
// Postings
// ---------------------------------------------------------------------------

/// `FreqProxTermsWriter.SortingTerms`.
struct SortingTerms<'a> {
    in_: Box<dyn Terms + 'a>,
    map: &'a DocMap,
}

impl Terms for SortingTerms<'_> {
    fn iterator(&self) -> Result<Box<dyn TermsEnum + '_>> {
        Ok(Box::new(SortingTermsEnum {
            in_: self.in_.iterator()?,
            map: self.map,
            has_positions: self.in_.has_positions(),
            has_offsets: self.in_.has_offsets(),
        }))
    }
    fn intersect<'s>(
        &'s self,
        dfa: &'s lucene_codecs::automaton::ByteDfa,
        start_term: Option<&[u8]>,
    ) -> Result<Box<dyn TermsEnum + 's>> {
        Ok(Box::new(SortingTermsEnum {
            in_: self.in_.intersect(dfa, start_term)?,
            map: self.map,
            has_positions: self.in_.has_positions(),
            has_offsets: self.in_.has_offsets(),
        }))
    }
    fn size(&self) -> i64 {
        self.in_.size()
    }
    fn sum_total_term_freq(&self) -> i64 {
        self.in_.sum_total_term_freq()
    }
    fn sum_doc_freq(&self) -> i64 {
        self.in_.sum_doc_freq()
    }
    fn doc_count(&self) -> i32 {
        self.in_.doc_count()
    }
    fn has_freqs(&self) -> bool {
        self.in_.has_freqs()
    }
    fn has_offsets(&self) -> bool {
        self.in_.has_offsets()
    }
    fn has_positions(&self) -> bool {
        self.in_.has_positions()
    }
    fn has_payloads(&self) -> bool {
        self.in_.has_payloads()
    }
    fn min(&self) -> Result<Option<Vec<u8>>> {
        self.in_.min()
    }
    fn max(&self) -> Result<Option<Vec<u8>>> {
        self.in_.max()
    }
}

/// `FreqProxTermsWriter.SortingTermsEnum`.
struct SortingTermsEnum<'a> {
    in_: Box<dyn TermsEnum + 'a>,
    map: &'a DocMap,
    has_positions: bool,
    has_offsets: bool,
}

impl TermsEnum for SortingTermsEnum<'_> {
    fn next(&mut self) -> Result<Option<&[u8]>> {
        self.in_.next()
    }
    fn term(&self) -> Option<&[u8]> {
        self.in_.term()
    }
    fn try_seek_ceil(&mut self, target: &[u8]) -> Result<lucene_codecs::blocktree::SeekStatus> {
        self.in_.try_seek_ceil(target)
    }
    fn try_seek_exact(&mut self, target: &[u8]) -> Result<bool> {
        self.in_.try_seek_exact(target)
    }
    fn doc_freq(&mut self) -> Result<i32> {
        self.in_.doc_freq()
    }
    fn total_term_freq(&mut self) -> Result<i64> {
        self.in_.total_term_freq()
    }
    /// `SortingDocsEnum`/`SortingPostingsEnum`: the term's postings with
    /// every document renumbered and put back in doc-id order.
    fn postings(&mut self, flags: PostingsFlags) -> Result<Box<dyn PostingsEnum>> {
        let positional = flags.wants_positions() && self.has_positions;
        let pe = self.in_.postings(flags)?;
        let mut docs = Vec::new();
        let mut freqs = Vec::new();
        let mut positions: Option<Vec<Vec<Position>>> = positional.then(Vec::new);
        drain_into(pe, 0, &mut docs, &mut freqs, positions.as_mut())?;
        // `TimSorter` over the documents: each new number with where its old
        // one stood, in one word. Both are non-negative `i32`s.
        let mut order: Vec<u64> = docs
            .iter()
            .enumerate()
            .map(|(i, &d)| (u64::from(self.map.old_to_new(d) as u32) << 32) | i as u64)
            .collect();
        order.sort_unstable();
        let new_docs = order.iter().map(|&o| (o >> 32) as i32).collect();
        let order = || order.iter().map(|&o| (o & u64::from(u32::MAX)) as usize);
        let new_freqs = order().map(|i| freqs[i]).collect();
        // Without stored offsets `SortingPostingsEnum` reports the start it
        // was reset to (`-1`) and the end `nextDoc` reset (`0`).
        let no_offsets = !self.has_offsets;
        let new_positions = positions.map(|mut p| {
            order()
                .map(|i| {
                    let mut list = std::mem::take(&mut p[i]);
                    if no_offsets {
                        for pos in &mut list {
                            pos.start_offset = -1;
                            pos.end_offset = 0;
                        }
                    }
                    list
                })
                .collect()
        });
        Ok(Box::new(MaterializedPostings::new(
            new_docs,
            new_freqs,
            new_positions,
        )?))
    }
    fn impacts(&mut self, flags: PostingsFlags) -> Result<Box<dyn ImpactsEnum>> {
        Ok(Box::new(SlowImpactsEnum::new(self.postings(flags)?)))
    }
    fn term_state(&mut self) -> Result<super::TermState> {
        self.in_.term_state()
    }
    fn seek_exact_state(&mut self, term: &[u8], state: &super::TermState) -> Result<()> {
        self.in_.seek_exact_state(term, state)
    }
}

// ---------------------------------------------------------------------------
// Doc values in new-doc order
// ---------------------------------------------------------------------------

/// A doc-values iterator over values already laid out by (new) doc id.
struct ArrayDv<V> {
    values: ByNewDoc<V>,
    doc: i32,
    /// For multi-valued values: the next one to hand out.
    upto: usize,
}

impl<V> ArrayDv<V> {
    fn new(values: ByNewDoc<V>) -> Self {
        Self {
            values,
            doc: -1,
            upto: 0,
        }
    }

    fn value(&self) -> Option<&V> {
        usize::try_from(self.doc)
            .ok()
            .and_then(|d| self.values.get(d))
            .and_then(Option::as_ref)
    }

    fn seek_from(&mut self, from: usize) -> i32 {
        self.upto = 0;
        self.doc = self.values[from.min(self.values.len())..]
            .iter()
            .position(Option::is_some)
            .map_or(NO_MORE_DOCS, |i| (from + i) as i32);
        self.doc
    }
}

impl<V> DocIdSetIterator for ArrayDv<V> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        if self.doc == NO_MORE_DOCS {
            return Ok(NO_MORE_DOCS);
        }
        Ok(self.seek_from((self.doc + 1) as usize))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        Ok(self.seek_from(target.max(0) as usize))
    }
    fn cost(&self) -> i64 {
        self.values.iter().filter(|v| v.is_some()).count() as i64
    }
}

impl<V> DocValuesIterator for ArrayDv<V> {
    fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.doc = target;
        self.upto = 0;
        Ok(self.value().is_some())
    }
}

impl NumericDocValues for ArrayDv<i64> {
    fn long_value(&self) -> i64 {
        self.value().copied().unwrap_or(0)
    }
}

impl BinaryDocValues for ArrayDv<Vec<u8>> {
    fn binary_value(&self) -> &[u8] {
        self.value().map_or(&[], Vec::as_slice)
    }
}

impl SortedNumericDocValues for ArrayDv<Vec<i64>> {
    fn doc_value_count(&self) -> i32 {
        self.value().map_or(0, |v| v.len() as i32)
    }
    fn next_value(&mut self) -> Result<i64> {
        let v = self
            .value()
            .and_then(|v| v.get(self.upto))
            .copied()
            .ok_or_else(|| Error::IllegalState("no more values for this document".into()))?;
        self.upto += 1;
        Ok(v)
    }
}

/// `SortedDocValuesWriter.SortingSortedDocValues`: ordinals by new doc,
/// terms from the inner values.
struct SortingSorted<'a> {
    dv: ArrayDv<i32>,
    lookup: Box<dyn SortedDocValues + 'a>,
}

impl DocIdSetIterator for SortingSorted<'_> {
    fn doc_id(&self) -> i32 {
        self.dv.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.dv.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.dv.advance(target)
    }
    fn cost(&self) -> i64 {
        self.dv.cost()
    }
}

impl DocValuesIterator for SortingSorted<'_> {
    fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.dv.advance_exact(target)
    }
}

impl SortedDocValues for SortingSorted<'_> {
    fn ord_value(&self) -> i32 {
        self.dv.value().copied().unwrap_or(-1)
    }
    fn lookup_ord(&mut self, ord: i32) -> Result<Vec<u8>> {
        self.lookup.lookup_ord(ord)
    }
    fn value_count(&self) -> i32 {
        self.lookup.value_count()
    }
}

/// `SortedSetDocValuesWriter.SortingSortedSetDocValues`.
struct SortingSortedSet<'a> {
    dv: ArrayDv<Vec<i64>>,
    lookup: Box<dyn SortedSetDocValues + 'a>,
}

impl DocIdSetIterator for SortingSortedSet<'_> {
    fn doc_id(&self) -> i32 {
        self.dv.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.dv.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.dv.advance(target)
    }
    fn cost(&self) -> i64 {
        self.dv.cost()
    }
}

impl DocValuesIterator for SortingSortedSet<'_> {
    fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.dv.advance_exact(target)
    }
}

impl SortedSetDocValues for SortingSortedSet<'_> {
    fn doc_value_count(&self) -> i32 {
        self.dv.doc_value_count()
    }
    fn next_ord(&mut self) -> Result<i64> {
        self.dv.next_value()
    }
    fn lookup_ord(&mut self, ord: i64) -> Result<Vec<u8>> {
        self.lookup.lookup_ord(ord)
    }
    fn value_count(&self) -> i64 {
        self.lookup.value_count()
    }
}

// ---------------------------------------------------------------------------
// Points and vectors
// ---------------------------------------------------------------------------

/// `SortingPointValues`.
struct SortingPoints<'a> {
    in_: Box<dyn PointValues + 'a>,
    map: &'a DocMap,
}

/// `SortingIntersectVisitor`: doc ids through `oldToNew`.
struct SortingVisitor<'v> {
    inner: &'v mut dyn IntersectVisitor,
    map: &'v DocMap,
}

impl IntersectVisitor for SortingVisitor<'_> {
    fn compare(&mut self, min_packed: &[u8], max_packed: &[u8]) -> Relation {
        self.inner.compare(min_packed, max_packed)
    }
    fn visit(&mut self, doc_id: i32) {
        self.inner.visit(self.map.old_to_new(doc_id));
    }
    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        self.inner
            .visit_with_value(self.map.old_to_new(doc_id), packed_value);
    }
    /// Forwarded. Java's `SortingIntersectVisitor` keeps the interface's
    /// no-op `grow`, so a visitor that takes its `DocIdSetBuilder.BulkAdder`
    /// from `grow` (`PointRangeQuery`'s, the distance feature queries')
    /// would throw a `NullPointerException` at its first `visit` there --
    /// Java only merges through this view. The count is the same documents'
    /// under either numbering.
    fn grow(&mut self, count: usize) {
        self.inner.grow(count);
    }
}

impl PointValues for SortingPoints<'_> {
    fn intersect(&self, visitor: &mut dyn IntersectVisitor) -> Result<()> {
        self.in_.intersect(&mut SortingVisitor {
            inner: visitor,
            map: self.map,
        })
    }
    fn estimate_point_count(&self, visitor: &mut dyn IntersectVisitor) -> Result<i64> {
        self.in_.estimate_point_count(&mut SortingVisitor {
            inner: visitor,
            map: self.map,
        })
    }
    fn min_packed_value(&self) -> &[u8] {
        self.in_.min_packed_value()
    }
    fn max_packed_value(&self) -> &[u8] {
        self.in_.max_packed_value()
    }
    fn num_dimensions(&self) -> i32 {
        self.in_.num_dimensions()
    }
    fn num_index_dimensions(&self) -> i32 {
        self.in_.num_index_dimensions()
    }
    fn bytes_per_dimension(&self) -> i32 {
        self.in_.bytes_per_dimension()
    }
    fn size(&self) -> i64 {
        self.in_.size()
    }
    fn doc_count(&self) -> i32 {
        self.in_.doc_count()
    }
}

/// `SortingCodecReader.iteratorSupplier`: `(new doc, old ordinal)` for every
/// vector, in new-doc order -- the new ordinals.
fn sorted_ords(
    map: &DocMap,
    size: i32,
    ord_to_doc: impl Fn(i32) -> Result<i32>,
) -> Result<Vec<(i32, i32)>> {
    let mut ords = (0..size)
        .map(|o| Ok((map.old_to_new(ord_to_doc(o)?), o)))
        .collect::<Result<Vec<_>>>()?;
    ords.sort_unstable();
    Ok(ords)
}

/// `SortingFloatVectorValues`/`SortingByteVectorValues`.
struct SortingVectors<T: ?Sized> {
    in_: Box<T>,
    /// By new ordinal: `(new doc, old ordinal)`.
    ords: Vec<(i32, i32)>,
}

impl<T: ?Sized> SortingVectors<T> {
    fn get(&self, ord: i32) -> Result<(i32, i32)> {
        usize::try_from(ord)
            .ok()
            .and_then(|o| self.ords.get(o))
            .copied()
            .ok_or_else(|| Error::IllegalArgument(format!("vector ordinal {ord} out of range")))
    }
}

impl<'a> FloatVectorValues for SortingVectors<dyn FloatVectorValues + 'a> {
    fn dimension(&self) -> usize {
        self.in_.dimension()
    }
    fn size(&self) -> i32 {
        self.in_.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        Ok(self.get(ord)?.0)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<f32>> {
        self.in_.vector_value(self.get(ord)?.1)
    }
}

impl<'a> ByteVectorValues for SortingVectors<dyn ByteVectorValues + 'a> {
    fn dimension(&self) -> usize {
        self.in_.dimension()
    }
    fn size(&self) -> i32 {
        self.in_.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        Ok(self.get(ord)?.0)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<u8>> {
        self.in_.vector_value(self.get(ord)?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// `SortingCodecReader.getOrCreateDV`: the last field's column is laid
    /// out once, and another field takes its place.
    #[test]
    fn the_last_column_is_laid_out_once() {
        let last = LastColumn::default();
        let built = Cell::new(0);
        let get = |field: &str, value: i64| {
            last.get(field, || {
                built.set(built.get() + 1);
                Ok(vec![Some(value)])
            })
            .unwrap()
        };
        let first = get("a", 1);
        assert!(Arc::ptr_eq(&first, &get("a", 9)));
        assert_eq!(built.get(), 1);
        assert_eq!(*get("b", 2), [Some(2)]);
        assert_eq!(*get("a", 3), [Some(3)]);
        assert_eq!(built.get(), 3);
    }
}
