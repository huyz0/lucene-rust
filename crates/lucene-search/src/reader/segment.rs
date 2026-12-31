//! The reader API over one segment: [`SegmentReader`] as a [`LeafReader`]
//! and [`CodecReader`], and [`DirectoryReader`] as a [`CompositeReader`].
//!
//! Every access object reads through the codec readers the segment already
//! holds -- `blocktree` for terms and postings, the doc-values column readers
//! (`NumericReader`, `BinaryReader`, `SortedNumericReader`, the terms
//! dictionary), `NormsReader`, the BKD `PointsReader`, stored fields, term
//! vectors and flat vectors. No format is decoded here that the codec crate
//! does not already decode.

use std::sync::Arc;

use lucene_codecs::blocktree::{self, FieldTerms, SeekStatus};
use lucene_codecs::doc_values::{
    self, BinaryReader, NumericEntry, NumericReader, SortedNumericReader, SortedSetKind,
};
use lucene_codecs::field_infos::{DocValuesType, FieldInfo, FieldInfos, IndexOptions};
use lucene_codecs::postings::{DocInput, PayInput, PosInput};
use lucene_codecs::terms_dict::TermsDict;
use lucene_index::segment_info::IndexSortField;
use lucene_util::fixed_bit_set::FixedBitSet;

use super::{
    BinaryDocValues, ByteVectorValues, CacheHelper, CodecReader, CompositeReader, DocIdSetIterator,
    DocValuesIterator, DynVisitor, FloatVectorValues, IndexReader, IntersectVisitor, LeafReader,
    LeafReaderContext, MaterializedPostings, NumericDocValues, PointValues, PostingsEnum,
    PostingsFlags, SortedDocValues, SortedNumericDocValues, SortedSetDocValues, StoredFieldVisitor,
    SubReader, TermState, TermVectorsDocument, Terms, TermsEnum, NO_MORE_DOCS,
};
use crate::directory_reader::{DirectoryReader, SegmentReader};
use crate::{Error, Result};

// ---------------------------------------------------------------------------
// Documents with a value
// ---------------------------------------------------------------------------

/// The documents of a doc-values (or norms) field that have a value: the
/// `IndexedDISI` a sparse field records, decoded once, or the whole segment.
#[derive(Debug, Clone)]
pub(crate) enum DocSet {
    Empty,
    /// Every document below this bound.
    Dense(i32),
    Sparse(Arc<SparseDocs>),
}

/// A sparse field's documents, ascending, with a rank index over them: a
/// bit per document of the segment and, per 64-bit word, how many documents
/// come before it -- so a document's position among them (what
/// `IndexedDISI`'s rank tables give Java) is a lookup, not a search.
#[derive(Debug)]
pub(crate) struct SparseDocs {
    docs: Vec<i32>,
    words: Vec<u64>,
    ranks: Vec<u32>,
}

impl SparseDocs {
    /// The rank index over `docs`, a set within a segment of `max_doc`
    /// documents. Everything is sized from `max_doc`, never from a document:
    /// the documents come off disk, and one near `i32::MAX` in a ten-document
    /// segment would otherwise size a ~400 MB bit set. A document outside
    /// `0..max_doc`, or not strictly above the one before it, is corruption.
    pub(crate) fn new(mut docs: Vec<i32>, max_doc: i32) -> Result<Self> {
        // The cache counts capacity: a list grown by doubling would cost up
        // to twice what [`Self::heap_bytes_for`] predicts.
        docs.shrink_to_fit();
        let mut last = -1i32;
        for &d in &docs {
            if d <= last || d >= max_doc {
                return Err(lucene_store::Error::Corrupted(format!(
                    "docs-with-field document {d} after {last} in a segment of {max_doc}: \
                     out of order or past the segment"
                ))
                .into());
            }
            last = d;
        }
        // ALLOC: sized from the segment, which every document was checked
        // against above.
        let mut words = vec![0u64; usize::try_from(max_doc).unwrap_or(0).div_ceil(64)];
        for &d in &docs {
            // Checked in `0..max_doc` above, so every word exists.
            if let Some(w) = usize::try_from(d).ok().and_then(|d| words.get_mut(d >> 6)) {
                *w |= 1u64 << (d & 63);
            }
        }
        let mut ranks = Vec::with_capacity(words.len());
        let mut before = 0u32;
        for w in &words {
            ranks.push(before);
            before = before.saturating_add(w.count_ones());
        }
        Ok(Self { docs, words, ranks })
    }

    fn len(&self) -> usize {
        self.docs.len()
    }

    /// What [`Self::heap_bytes`] comes to for `count` documents in a segment
    /// of `max_doc`, before decoding anything.
    pub(crate) fn heap_bytes_for(count: i64, max_doc: i32) -> usize {
        let words = usize::try_from(max_doc).unwrap_or(0).div_ceil(64);
        usize::try_from(count)
            .unwrap_or(usize::MAX)
            .saturating_mul(4)
            .saturating_add(words.saturating_mul(12))
            .saturating_add(std::mem::size_of::<Self>())
    }

    /// The bytes this set holds on the heap, which the cache's budget counts.
    pub(crate) fn heap_bytes(&self) -> usize {
        let words = self.words.capacity().saturating_mul(8);
        let lists = self
            .docs
            .capacity()
            .saturating_add(self.ranks.capacity())
            .saturating_mul(4);
        words
            .saturating_add(lists)
            .saturating_add(std::mem::size_of::<Self>())
    }

    fn get(&self, i: usize) -> Option<i32> {
        self.docs.get(i).copied()
    }

    /// How many documents are below `target`, and whether `target` is one.
    fn rank(&self, target: i32) -> (usize, bool) {
        let Ok(t) = usize::try_from(target) else {
            return (0, false);
        };
        let w = t >> 6;
        match (self.words.get(w), self.ranks.get(w)) {
            (Some(&word), Some(&before)) => {
                let bit = 1u64 << (t & 63);
                let below = (word & (bit - 1)).count_ones();
                let rank = usize::try_from(before.saturating_add(below)).unwrap_or(usize::MAX);
                (rank, word & bit != 0)
            }
            _ => (self.docs.len(), false),
        }
    }
}

impl DocSet {
    /// `docsWithFieldOffset`'s three shapes: `-2` empty, `-1` dense, else the
    /// `IndexedDISI` at `[offset, offset + length)` of `data`.
    pub(crate) fn read(
        data: &[u8],
        offset: i64,
        length: i64,
        dense_rank_power: u8,
        max_doc: i32,
    ) -> Result<Self> {
        match offset {
            -2 => Ok(DocSet::Empty),
            -1 => Ok(DocSet::Dense(max_doc)),
            _ => {
                let region = Self::region(data, offset, length)?;
                // Bounded by the segment as it decodes: a corrupt region
                // cannot grow the list past `max_doc` entries.
                let docs = lucene_codecs::indexed_disi::decode_doc_ids_below(
                    region,
                    dense_rank_power,
                    max_doc,
                )?;
                Ok(DocSet::Sparse(Arc::new(SparseDocs::new(docs, max_doc)?)))
            }
        }
    }

    /// The bytes `[offset, offset + length)` of `data`, or corruption when
    /// they are not all there.
    fn region(data: &[u8], offset: i64, length: i64) -> Result<&[u8]> {
        Ok(usize::try_from(offset)
            .ok()
            .zip(usize::try_from(length).ok())
            .and_then(|(o, l)| data.get(o..o.checked_add(l)?))
            .ok_or_else(|| {
                lucene_store::Error::Corrupted(format!(
                    "docs-with-field region {offset}+{length} outside its file"
                ))
            })?)
    }

    /// [`Self::read`] through `reader`'s cache of decoded sets: a sparse
    /// field's documents are decoded once per segment core, not once per
    /// iterator, while the process-wide budget keeps them
    /// ([`crate::sparse_docs_cache`]: the grouping
    /// collectors open a field's values in every segment for every selector,
    /// and decoding them was a tenth of a grouping search).
    pub(crate) fn cached(
        reader: &SegmentReader,
        data: &[u8],
        offset: i64,
        length: i64,
        dense_rank_power: u8,
    ) -> Result<Self> {
        if offset < 0 {
            return Self::read(data, offset, length, dense_rank_power, reader.max_doc);
        }
        let key = (data.as_ptr() as usize, offset);
        if let Some(docs) = reader.docs_with_field.get(key) {
            return Ok(DocSet::Sparse(docs));
        }
        let set = Self::read(data, offset, length, dense_rank_power, reader.max_doc)?;
        if let DocSet::Sparse(docs) = &set {
            reader.docs_with_field.insert(key, docs);
        }
        Ok(set)
    }

    fn of_numeric(reader: &SegmentReader, data: &[u8], e: &NumericEntry) -> Result<Self> {
        Self::cached(
            reader,
            e.disi.backing(data),
            e.docs_with_field_offset,
            e.docs_with_field_length,
            e.dense_rank_power,
        )
    }

    fn len(&self) -> i64 {
        match self {
            DocSet::Empty => 0,
            DocSet::Dense(n) => i64::from(*n),
            DocSet::Sparse(v) => v.len() as i64,
        }
    }
}

/// Where a doc-values (or norms) field records its documents with a value,
/// and how many there are: what [`DvCursor::open`] needs to choose between
/// the cached set, decoding it, and walking it in place.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DocsRegion {
    offset: i64,
    length: i64,
    jump_table_entry_count: i16,
    dense_rank_power: u8,
    /// Documents with a value.
    count: i64,
}

impl DocsRegion {
    /// The `IndexedDISI` of `count` documents at `[offset, offset + length)`
    /// (tests).
    #[cfg(test)]
    pub(crate) fn at(offset: i64, length: i64, jump_table_entry_count: i16, count: i64) -> Self {
        Self {
            offset,
            length,
            jump_table_entry_count,
            dense_rank_power: lucene_codecs::indexed_disi::DEFAULT_DENSE_RANK_POWER,
            count,
        }
    }

    /// A NUMERIC field, or a SORTED one's ordinals: `numValues` is its
    /// documents with a value.
    fn numeric(e: &NumericEntry) -> Self {
        Self {
            offset: e.docs_with_field_offset,
            length: e.docs_with_field_length,
            jump_table_entry_count: e.jump_table_entry_count,
            dense_rank_power: e.dense_rank_power,
            count: e.num_values,
        }
    }

    /// A SORTED_NUMERIC field, or a multi-valued SORTED_SET's ordinals,
    /// whose `numValues` counts values rather than documents.
    fn multi(e: &doc_values::SortedNumericEntry) -> Self {
        Self {
            count: i64::from(e.num_docs_with_field),
            ..Self::numeric(&e.numeric)
        }
    }

    fn binary(e: &doc_values::BinaryEntry) -> Self {
        Self {
            offset: e.docs_with_field_offset,
            length: e.docs_with_field_length,
            jump_table_entry_count: e.jump_table_entry_count,
            dense_rank_power: e.dense_rank_power,
            count: i64::from(e.num_docs_with_field),
        }
    }

    fn norms(e: &lucene_codecs::norms::NormsEntry) -> Self {
        Self {
            offset: e.docs_with_field_offset,
            length: e.docs_with_field_length,
            jump_table_entry_count: e.jump_table_entry_count,
            dense_rank_power: e.dense_rank_power,
            count: i64::from(e.num_docs_with_field),
        }
    }
}

/// A sparse field's documents walked in place through their `IndexedDISI`
/// and its jump table, as Java's iterators do: for a set too large for the
/// cache, which would otherwise be decoded whole by every iterator --
/// milliseconds per iterator on a multi-million-document segment, for an
/// `advanceExact` that needs one block.
#[derive(Debug, Clone)]
struct LazyDocs<'a> {
    disi: lucene_codecs::indexed_disi::DisiCursor<'a>,
    region: &'a [u8],
    dense_rank_power: u8,
    max_doc: i32,
    count: i64,
    /// The current document's position among the field's documents, when
    /// the last `advance_exact` found it.
    index: Option<usize>,
}

/// A forward cursor over a [`DocSet`]: the `DocIdSetIterator` half every
/// segment doc-values iterator shares.
#[derive(Debug, Clone)]
pub(crate) struct DvCursor<'a> {
    docs: DocSet,
    /// `Some` while a sparse set is walked in place (`docs` is then unused):
    /// `advance_exact` reads it block by block, and the first `next_doc` or
    /// `advance` decodes it into `docs`.
    lazy: Option<LazyDocs<'a>>,
    /// Sparse: the index of the next entry past the current document.
    next: usize,
    doc: i32,
}

impl<'a> DvCursor<'a> {
    pub(crate) fn new(docs: DocSet) -> Self {
        Self {
            docs,
            lazy: None,
            next: 0,
            doc: -1,
        }
    }

    /// The cursor over `region` of `reader`'s `data`: the core's cached set
    /// when it holds one; a set decoded now and kept when the cache would
    /// keep it; otherwise the region walked in place ([`LazyDocs`]).
    pub(crate) fn open(reader: &SegmentReader, data: &'a [u8], region: DocsRegion) -> Result<Self> {
        Self::open_in(&reader.docs_with_field, reader.max_doc, data, region)
    }

    /// [`Self::open`] for a segment of `max_doc` documents whose core keeps
    /// its sets in `cache`.
    pub(crate) fn open_in(
        cache: &crate::directory_reader::DocsWithFieldCache,
        max_doc: i32,
        data: &'a [u8],
        region: DocsRegion,
    ) -> Result<Self> {
        let DocsRegion {
            offset,
            length,
            jump_table_entry_count,
            dense_rank_power,
            count,
        } = region;
        if offset < 0 {
            return Ok(Self::new(DocSet::read(
                data,
                offset,
                length,
                dense_rank_power,
                max_doc,
            )?));
        }
        let key = (data.as_ptr() as usize, offset);
        if let Some(docs) = cache.get(key) {
            return Ok(Self::new(DocSet::Sparse(docs)));
        }
        if cache.keeps(SparseDocs::heap_bytes_for(count, max_doc)) {
            let set = DocSet::read(data, offset, length, dense_rank_power, max_doc)?;
            if let DocSet::Sparse(docs) = &set {
                cache.insert(key, docs);
            }
            return Ok(Self::new(set));
        }
        let bytes = DocSet::region(data, offset, length)?;
        Ok(Self {
            docs: DocSet::Empty,
            lazy: Some(LazyDocs {
                disi: lucene_codecs::indexed_disi::DisiCursor::new(
                    bytes,
                    dense_rank_power,
                    jump_table_entry_count,
                ),
                region: bytes,
                dense_rank_power,
                max_doc,
                count,
                index: None,
            }),
            next: 0,
            doc: -1,
        })
    }

    /// How many documents have a value (the iterator's `cost`).
    pub(crate) fn cost(&self) -> i64 {
        match &self.lazy {
            Some(l) => l.count,
            None => self.docs.len(),
        }
    }

    /// Decodes a set walked in place, for `next_doc` and `advance`, which
    /// visit documents rather than test them; positioned where the walk is.
    fn decode(&mut self) -> Result<()> {
        let Some(lazy) = self.lazy.take() else {
            return Ok(());
        };
        let docs = lucene_codecs::indexed_disi::decode_doc_ids_below(
            lazy.region,
            lazy.dense_rank_power,
            lazy.max_doc,
        )?;
        let docs = Arc::new(SparseDocs::new(docs, lazy.max_doc)?);
        if self.doc >= 0 {
            let (at, found) = docs.rank(self.doc);
            self.next = if found { at + 1 } else { at };
        }
        self.docs = DocSet::Sparse(docs);
        Ok(())
    }

    pub(crate) fn next_doc(&mut self) -> Result<i32> {
        self.decode()?;
        self.doc = match &self.docs {
            DocSet::Empty => NO_MORE_DOCS,
            DocSet::Dense(n) => {
                let d = self.doc.saturating_add(1);
                if d < *n {
                    d
                } else {
                    NO_MORE_DOCS
                }
            }
            DocSet::Sparse(v) => match v.get(self.next) {
                Some(d) => {
                    self.next += 1;
                    d
                }
                None => NO_MORE_DOCS,
            },
        };
        Ok(self.doc)
    }

    pub(crate) fn advance(&mut self, target: i32) -> Result<i32> {
        self.decode()?;
        self.doc = match &self.docs {
            DocSet::Empty => NO_MORE_DOCS,
            DocSet::Dense(n) => {
                if target < *n {
                    target
                } else {
                    NO_MORE_DOCS
                }
            }
            DocSet::Sparse(v) => {
                // Not behind the current position (the iterator contract).
                let at = v.rank(target).0.max(self.next.min(v.len()));
                match v.get(at) {
                    Some(d) => {
                        self.next = at + 1;
                        d
                    }
                    None => {
                        self.next = v.len();
                        NO_MORE_DOCS
                    }
                }
            }
        };
        Ok(self.doc)
    }

    /// The current document's position among a sparse field's documents
    /// (the `IndexedDISI` rank the cursor already found); `None` for a
    /// dense field, whose readers index by document.
    pub(crate) fn sparse_index(&self) -> Option<i64> {
        if let Some(l) = &self.lazy {
            return l.index.and_then(|i| i64::try_from(i).ok());
        }
        match &self.docs {
            DocSet::Sparse(_) => i64::try_from(self.next.checked_sub(1)?).ok(),
            _ => None,
        }
    }

    pub(crate) fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.doc = target;
        if let Some(l) = &mut self.lazy {
            if target < 0 || target >= l.max_doc {
                l.index = None;
                return Ok(false);
            }
            // A step back is outside the contract; answer it from the
            // region's start rather than refusing it.
            if target < l.disi.doc_id() {
                l.disi.reset();
            }
            l.index = l.disi.advance_exact(target)?;
            return Ok(l.index.is_some());
        }
        Ok(match &self.docs {
            DocSet::Empty => false,
            DocSet::Dense(n) => target < *n,
            DocSet::Sparse(v) => {
                let (at, found) = v.rank(target);
                self.next = if found { at + 1 } else { at };
                found
            }
        })
    }
}

/// Implements `DocIdSetIterator` and `DocValuesIterator` for a struct with a
/// `cur: DvCursor`, a `load(&mut self) -> Result<()>` that reads the
/// value of `cur.doc` and a `miss(&mut self)` that forgets it (a document
/// `advanceExact` found without a value).
macro_rules! dv_iterator {
    ($ty:ident) => {
        impl DocIdSetIterator for $ty<'_> {
            fn doc_id(&self) -> i32 {
                self.cur.doc
            }
            fn next_doc(&mut self) -> Result<i32> {
                let d = self.cur.next_doc()?;
                if d != NO_MORE_DOCS {
                    self.load()?;
                }
                Ok(d)
            }
            fn advance(&mut self, target: i32) -> Result<i32> {
                let d = self.cur.advance(target)?;
                if d != NO_MORE_DOCS {
                    self.load()?;
                }
                Ok(d)
            }
            fn cost(&self) -> i64 {
                self.cur.cost()
            }
        }
        impl DocValuesIterator for $ty<'_> {
            fn advance_exact(&mut self, target: i32) -> Result<bool> {
                let found = self.cur.advance_exact(target)?;
                if found {
                    self.load()?;
                } else {
                    self.miss();
                }
                Ok(found)
            }
        }
    };
}

mod fixed_binary;
pub use fixed_binary::{LocalFixedBinaryColumn, LocalFixedBinaryCursor};

struct SegNumeric<'a> {
    cur: DvCursor<'a>,
    reader: NumericReader<'a>,
    value: i64,
}

impl SegNumeric<'_> {
    fn miss(&mut self) {
        self.value = 0;
    }

    fn load(&mut self) -> Result<()> {
        self.value = match self.cur.sparse_index() {
            Some(i) => self.reader.value_at_index(i)?,
            None => self.reader.value(self.cur.doc)?.unwrap_or(0),
        };
        Ok(())
    }
}
dv_iterator!(SegNumeric);

impl NumericDocValues for SegNumeric<'_> {
    fn long_value(&self) -> i64 {
        self.value
    }
}

struct SegNorms<'a> {
    cur: DvCursor<'a>,
    reader: lucene_codecs::norms::NormsReader<'a>,
    value: i64,
}

impl SegNorms<'_> {
    fn miss(&mut self) {
        self.value = 0;
    }

    fn load(&mut self) -> Result<()> {
        self.value = self.reader.value(self.cur.doc)?.unwrap_or(0);
        Ok(())
    }
}
dv_iterator!(SegNorms);

impl NumericDocValues for SegNorms<'_> {
    fn long_value(&self) -> i64 {
        self.value
    }
}

struct SegBinary<'a> {
    cur: DvCursor<'a>,
    reader: BinaryReader<'a>,
    value: &'a [u8],
    /// A masked field's value: the stored bytes through the mask (`masked`), which no file holds.
    shown: Vec<u8>,
    masked: bool,
}

impl SegBinary<'_> {
    fn miss(&mut self) {
        self.value = &[];
        self.shown.clear();
    }

    fn load(&mut self) -> Result<()> {
        if self.masked {
            self.shown.clear();
            if let Some(v) = self.reader.value_ref(self.cur.doc)? {
                self.shown.extend_from_slice(v);
            }
        } else {
            self.value = self.reader.value(self.cur.doc)?.unwrap_or_default();
        }
        Ok(())
    }
}
dv_iterator!(SegBinary);

impl BinaryDocValues for SegBinary<'_> {
    fn binary_value(&self) -> &[u8] {
        if self.masked {
            &self.shown
        } else {
            self.value
        }
    }
}

/// BINARY values of the `Substring90` format, decompressed a block at a
/// time.
struct SegSubstring<'a> {
    cur: DvCursor<'a>,
    index: lucene_codecs::substring::SubstringIndex<'a>,
    block: lucene_codecs::substring::Block,
    at: Option<usize>,
}

impl SegSubstring<'_> {
    fn miss(&mut self) {
        self.at = None;
    }

    fn load(&mut self) -> Result<()> {
        let doc = self.cur.doc;
        self.index
            .read_block(i64::from(doc) >> self.index.block_shift(), &mut self.block)?;
        self.at = self.block.docs().binary_search(&doc).ok();
        Ok(())
    }
}
dv_iterator!(SegSubstring);

impl BinaryDocValues for SegSubstring<'_> {
    fn binary_value(&self) -> &[u8] {
        self.at.map(|k| self.block.value(k)).unwrap_or_default()
    }
}

struct SegSorted<'a> {
    cur: DvCursor<'a>,
    ords: NumericReader<'a>,
    terms: TermsDict<'a>,
    ord: i32,
}

impl SegSorted<'_> {
    fn miss(&mut self) {
        self.ord = -1;
    }

    fn load(&mut self) -> Result<()> {
        let ord = match self.cur.sparse_index() {
            Some(i) => self.ords.value_at_index(i)?,
            None => self.ords.value(self.cur.doc)?.unwrap_or(0),
        };
        self.ord = i32::try_from(ord)
            .map_err(|_| lucene_store::Error::Corrupted(format!("sorted ordinal {ord}")))?;
        Ok(())
    }
}
dv_iterator!(SegSorted);

impl SortedDocValues for SegSorted<'_> {
    fn ord_value(&self) -> i32 {
        self.ord
    }
    fn lookup_ord(&mut self, ord: i32) -> Result<Vec<u8>> {
        Ok(self.terms.lookup_ord(i64::from(ord))?.to_vec())
    }
    fn value_count(&self) -> i32 {
        i32::try_from(self.terms.size()).unwrap_or(i32::MAX)
    }
    // SENTINEL: negative = absent, `-insertionPoint-1` (`SortedDocValues.lookupTerm`).
    fn lookup_term(&mut self, key: &[u8]) -> Result<i32> {
        let ord = dict_lookup_term(&mut self.terms, key)?;
        Ok(i32::try_from(ord).unwrap_or(i32::MIN))
    }
}

/// `Lucene90DocValuesProducer`'s `lookupTerm(key)`: `TermsDict.seekCeil`
/// (the terms index, then one block) -- the ordinal when found, else
/// `-ord - 1` with `ord` the insertion point (the value count past the end).
// SENTINEL: negative = absent, `-insertionPoint-1`.
fn dict_lookup_term(terms: &mut TermsDict<'_>, key: &[u8]) -> Result<i64> {
    use lucene_codecs::terms_dict::SeekStatus;
    // `TermsDict::seek_ceil` spelled out: the doc-values dictionary's own,
    // already fallible -- not the block tree's infallible one.
    Ok(match TermsDict::seek_ceil(terms, key)? {
        SeekStatus::Found => terms.ord(),
        SeekStatus::NotFound => terms.ord().saturating_neg().saturating_sub(1),
        SeekStatus::End => terms.size().saturating_neg().saturating_sub(1),
    })
}

struct SegSortedNumeric<'a> {
    cur: DvCursor<'a>,
    reader: SortedNumericReader<'a>,
    values: Vec<i64>,
    upto: usize,
}

impl SegSortedNumeric<'_> {
    fn miss(&mut self) {
        self.values.clear();
    }

    #[inline(always)]
    fn load(&mut self) -> Result<()> {
        if let Some(i) = self.cur.sparse_index() {
            return self.load_rank(i);
        }
        self.reader.values(self.cur.doc, &mut self.values)?;
        self.upto = 0;
        Ok(())
    }

    /// [`Self::load`] for a sparse field, by the rank the cursor found.
    #[inline(never)]
    fn load_rank(&mut self, rank: i64) -> Result<()> {
        self.reader.values_at_rank(rank, &mut self.values)?;
        self.upto = 0;
        Ok(())
    }
}
dv_iterator!(SegSortedNumeric);

impl SortedNumericDocValues for SegSortedNumeric<'_> {
    fn doc_value_count(&self) -> i32 {
        self.values.len() as i32
    }
    fn next_value(&mut self) -> Result<i64> {
        let v = self.values.get(self.upto).copied().ok_or_else(|| {
            Error::IllegalState("nextValue called more than docValueCount times".into())
        })?;
        self.upto += 1;
        Ok(v)
    }
    fn take_values(&mut self) -> Option<&[i64]> {
        let rest = self.values.get(self.upto..).unwrap_or_default();
        self.upto = self.values.len();
        Some(rest)
    }
}

/// A SORTED_SET field, in either on-disk shape.
enum SetOrds<'a> {
    Single(NumericReader<'a>),
    Multi(SortedNumericReader<'a>),
}

struct SegSortedSet<'a> {
    cur: DvCursor<'a>,
    ords: SetOrds<'a>,
    terms: TermsDict<'a>,
    values: Vec<i64>,
    upto: usize,
}

impl SegSortedSet<'_> {
    fn miss(&mut self) {
        self.values.clear();
    }

    #[inline(always)]
    fn load(&mut self) -> Result<()> {
        if let Some(i) = self.cur.sparse_index() {
            return self.load_rank(i);
        }
        match &mut self.ords {
            SetOrds::Single(r) => {
                self.values.clear();
                if let Some(o) = r.value(self.cur.doc)? {
                    self.values.push(o);
                }
            }
            SetOrds::Multi(r) => r.values(self.cur.doc, &mut self.values)?,
        }
        self.upto = 0;
        Ok(())
    }

    /// [`Self::load`] for a sparse field, by the rank the cursor found.
    #[inline(never)]
    fn load_rank(&mut self, rank: i64) -> Result<()> {
        match &mut self.ords {
            SetOrds::Single(r) => {
                self.values.clear();
                self.values.push(r.value_at_index(rank)?);
            }
            SetOrds::Multi(r) => r.values_at_rank(rank, &mut self.values)?,
        }
        self.upto = 0;
        Ok(())
    }
}
dv_iterator!(SegSortedSet);

impl SortedSetDocValues for SegSortedSet<'_> {
    fn doc_value_count(&self) -> i32 {
        self.values.len() as i32
    }
    fn next_ord(&mut self) -> Result<i64> {
        let v = self.values.get(self.upto).copied().ok_or_else(|| {
            Error::IllegalState("nextOrd called more than docValueCount times".into())
        })?;
        self.upto += 1;
        Ok(v)
    }
    fn take_ords(&mut self) -> Option<&[i64]> {
        let rest = self.values.get(self.upto..).unwrap_or_default();
        self.upto = self.values.len();
        Some(rest)
    }
    fn lookup_ord(&mut self, ord: i64) -> Result<Vec<u8>> {
        Ok(self.terms.lookup_ord(ord)?.to_vec())
    }
    fn value_count(&self) -> i64 {
        self.terms.size()
    }
    // SENTINEL: negative = absent, `-insertionPoint-1` (`SortedSetDocValues.lookupTerm`).
    fn lookup_term(&mut self, key: &[u8]) -> Result<i64> {
        dict_lookup_term(&mut self.terms, key)
    }
}

// ---------------------------------------------------------------------------
// Direct columns
// ---------------------------------------------------------------------------

/// The documents of a segment a [`DirectColumn`] walk visits.
#[derive(Debug, Clone, Copy)]
pub enum DocFilter<'b> {
    /// Every document.
    All,
    /// The documents whose bits are set in these words.
    Bits(&'b [u64]),
    /// These documents, ascending and distinct.
    Docs(&'b [i32]),
}

/// A column's values by rank among the documents that have one.
enum ColumnValues<'a> {
    /// One value per document (`NUMERIC`, `SORTED`'s ordinals, a
    /// singleton `SORTED_NUMERIC` or `SORTED_SET`).
    Single(NumericReader<'a>),
    /// Any number per document.
    Multi(SortedNumericReader<'a>),
}

/// A segment's doc-values column read straight off the codec: the
/// documents with a value (the decoded set the iterators share) and the
/// values by rank, walked against a set of documents without an iterator
/// object, a virtual call or a second `IndexedDISI` walk per document --
/// what `DocValues.unwrapSingleton` and the JIT's monomorphic calls give
/// Java's counting loops.
pub struct DirectColumn<'a> {
    docs: DocSet,
    values: ColumnValues<'a>,
    buf: Vec<i64>,
}

impl SegmentReader {
    /// `field`'s column when its doc-values type is `kind` (`NUMERIC`,
    /// `SORTED`, `SORTED_NUMERIC` or `SORTED_SET`); `None` for another
    /// type, a field without doc values, or no column.
    ///
    /// # Errors
    /// Whatever decoding the documents with a value reports.
    pub fn direct_column(
        &self,
        field: &str,
        kind: DocValuesType,
    ) -> Result<Option<DirectColumn<'_>>> {
        let column = match kind {
            DocValuesType::Numeric => self
                .dv_field(field, kind, |m, n| m.numeric_entry(n))
                .map(|(e, data)| self.single_column(data, e)),
            DocValuesType::Sorted => self
                .dv_field(field, kind, |m, n| m.sorted_entry(n))
                .map(|(e, data)| self.single_column(data, &e.ords)),
            DocValuesType::SortedNumeric => self
                .dv_field(field, kind, |m, n| m.sorted_numeric_entry(n))
                .map(|(e, data)| self.multi_column(data, e)),
            DocValuesType::SortedSet => self
                .dv_field(field, kind, |m, n| m.sorted_set_entry(n))
                .map(|(e, data)| match &e.kind {
                    SortedSetKind::Single(s) => self.single_column(data, &s.ords),
                    SortedSetKind::Multi { ords, .. } => self.multi_column(data, ords),
                }),
            _ => None,
        };
        column.transpose()
    }

    fn single_column<'s>(
        &'s self,
        data: &'s [u8],
        e: &'s NumericEntry,
    ) -> Result<DirectColumn<'s>> {
        Ok(DirectColumn {
            docs: DocSet::of_numeric(self, data, e)?,
            values: ColumnValues::Single(NumericReader::new(data, e)),
            buf: Vec::new(),
        })
    }

    /// A singleton is read as its one value per document.
    fn multi_column<'s>(
        &'s self,
        data: &'s [u8],
        e: &'s doc_values::SortedNumericEntry,
    ) -> Result<DirectColumn<'s>> {
        if e.addresses.is_none() {
            return self.single_column(data, &e.numeric);
        }
        Ok(DirectColumn {
            docs: DocSet::of_numeric(self, data, &e.numeric)?,
            values: ColumnValues::Multi(SortedNumericReader::new(data, e)),
            buf: Vec::new(),
        })
    }
}

/// `f(word index, mask)` for each word of `0..words` overlapping `lo..hi`,
/// the mask keeping the bits inside it.
#[inline(always)]
fn for_each_word_in(
    lo: usize,
    hi: usize,
    words: usize,
    mut f: impl FnMut(usize, u64) -> Result<()>,
) -> Result<()> {
    if lo >= hi {
        return Ok(());
    }
    let last = hi.div_ceil(64).min(words);
    for wi in lo / 64..last {
        let base = wi * 64;
        let mut mask = u64::MAX;
        if base < lo {
            mask &= u64::MAX << (lo - base);
        }
        // `base < hi`: the word starts below `hi`.
        if hi - base < 64 {
            mask &= (1u64 << (hi - base)) - 1;
        }
        f(wi, mask)?;
    }
    Ok(())
}

/// `g(doc, doc)` for each document of `filter` in `lo..hi` (`hi` at most
/// the dense field's document count): a dense field's rank is its document.
#[inline(always)]
fn walk_dense(
    filter: DocFilter<'_>,
    lo: usize,
    hi: usize,
    mut g: impl FnMut(i32, usize) -> Result<()>,
) -> Result<()> {
    match filter {
        DocFilter::All => {
            for doc in lo..hi {
                g(doc as i32, doc)?;
            }
        }
        DocFilter::Bits(words) => for_each_word_in(lo, hi, words.len(), |wi, mask| {
            let mut w = words[wi] & mask;
            while w != 0 {
                let doc = wi * 64 + w.trailing_zeros() as usize;
                g(doc as i32, doc)?;
                w &= w - 1;
            }
            Ok(())
        })?,
        DocFilter::Docs(docs) => {
            let start = docs.partition_point(|&d| (d as i64) < lo as i64);
            for &doc in docs.get(start..).unwrap_or_default() {
                if doc as i64 >= hi as i64 {
                    break;
                }
                g(doc, doc as usize)?;
            }
        }
    }
    Ok(())
}

/// `g(doc, rank)` for each document of `filter` in `lo..hi` that `docs`
/// holds, its rank among them read off the rank index.
#[inline(always)]
fn walk_sparse(
    filter: DocFilter<'_>,
    lo: usize,
    hi: usize,
    docs: &SparseDocs,
    mut g: impl FnMut(i32, usize) -> Result<()>,
) -> Result<()> {
    match filter {
        DocFilter::All => {
            let start = docs.rank(i32::try_from(lo).unwrap_or(i32::MAX)).0;
            for (rank, &doc) in (start..).zip(docs.docs.get(start..).unwrap_or_default()) {
                if doc as i64 >= hi as i64 {
                    break;
                }
                g(doc, rank)?;
            }
        }
        DocFilter::Bits(words) => {
            let n = words.len().min(docs.words.len()).min(docs.ranks.len());
            let (with, ranks) = (&docs.words[..n], &docs.ranks[..n]);
            for_each_word_in(lo, hi, n, |wi, mask| {
                let present = with[wi];
                let mut w = words[wi] & present & mask;
                if w == 0 {
                    return Ok(());
                }
                let before = ranks[wi] as usize;
                while w != 0 {
                    let bit = w.trailing_zeros();
                    let below = (present & ((1u64 << bit) - 1)).count_ones() as usize;
                    g((wi * 64 + bit as usize) as i32, before + below)?;
                    w &= w - 1;
                }
                Ok(())
            })?
        }
        DocFilter::Docs(list) => {
            let start = list.partition_point(|&d| (d as i64) < lo as i64);
            for &doc in list.get(start..).unwrap_or_default() {
                if doc as i64 >= hi as i64 {
                    break;
                }
                let (rank, found) = docs.rank(doc);
                if found {
                    g(doc, rank)?;
                }
            }
        }
    }
    Ok(())
}

impl DirectColumn<'_> {
    /// `f(doc, values)` for each document of `filter` in `lo..hi` that has
    /// a value, ascending, with its values in stored order: the calls a
    /// walk of the doc-values iterator over those documents would make.
    ///
    /// # Errors
    /// Whatever reading the column reports, and whatever `f` returns.
    #[inline]
    pub fn for_each(
        &mut self,
        filter: DocFilter<'_>,
        lo: i32,
        hi: i32,
        mut f: impl FnMut(i32, &[i64]) -> Result<()>,
    ) -> Result<()> {
        let lo = usize::try_from(lo).unwrap_or(0);
        let hi = usize::try_from(hi).unwrap_or(0);
        let Self { docs, values, buf } = self;
        let rank = |r: usize| i64::try_from(r).unwrap_or(i64::MAX);
        match (docs, values) {
            (DocSet::Empty, _) => Ok(()),
            (DocSet::Dense(n), ColumnValues::Single(r)) => {
                let hi = hi.min(usize::try_from(*n).unwrap_or(0));
                walk_dense(filter, lo, hi, |doc, _| match r.value(doc)? {
                    Some(v) => f(doc, std::slice::from_ref(&v)),
                    None => Ok(()),
                })
            }
            (DocSet::Dense(n), ColumnValues::Multi(r)) => {
                let hi = hi.min(usize::try_from(*n).unwrap_or(0));
                walk_dense(filter, lo, hi, |doc, i| {
                    r.values_at_rank(rank(i), buf)?;
                    f(doc, buf)
                })
            }
            (DocSet::Sparse(d), ColumnValues::Single(r)) => {
                walk_sparse(filter, lo, hi, d, |doc, i| {
                    let v = r.value_at_index(rank(i))?;
                    f(doc, std::slice::from_ref(&v))
                })
            }
            (DocSet::Sparse(d), ColumnValues::Multi(r)) => {
                walk_sparse(filter, lo, hi, d, |doc, i| {
                    r.values_at_rank(rank(i), buf)?;
                    f(doc, buf)
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Terms and postings
// ---------------------------------------------------------------------------

/// One field's terms in a segment, with the postings inputs they decode from.
pub(crate) struct SegmentTerms<'a> {
    pub(crate) field: &'a FieldTerms,
    pub(crate) doc_in: Option<DocInput<'a>>,
    pub(crate) pos_in: Option<PosInput<'a>>,
    pub(crate) pay_in: Option<PayInput<'a>>,
}

impl Terms for SegmentTerms<'_> {
    fn iterator(&self) -> Result<Box<dyn TermsEnum + '_>> {
        Ok(Box::new(SegmentTermsEnum {
            te: self.field.iter(),
            terms: self,
            pinned: None,
            fresh: true,
        }))
    }
    fn size(&self) -> i64 {
        self.field.num_terms
    }
    fn sum_total_term_freq(&self) -> i64 {
        self.field.sum_total_term_freq
    }
    fn sum_doc_freq(&self) -> i64 {
        self.field.sum_doc_freq
    }
    fn doc_count(&self) -> i32 {
        self.field.doc_count
    }
    fn has_freqs(&self) -> bool {
        !matches!(
            self.field.index_options(),
            IndexOptions::None | IndexOptions::Docs
        )
    }
    fn has_offsets(&self) -> bool {
        self.field.index_options() == IndexOptions::DocsAndFreqsAndPositionsAndOffsets
    }
    fn has_positions(&self) -> bool {
        matches!(
            self.field.index_options(),
            IndexOptions::DocsAndFreqsAndPositions
                | IndexOptions::DocsAndFreqsAndPositionsAndOffsets
        )
    }
    fn has_payloads(&self) -> bool {
        self.field.has_payloads()
    }
    fn min(&self) -> Result<Option<Vec<u8>>> {
        Ok(Some(self.field.min_term.clone()))
    }
    fn max(&self) -> Result<Option<Vec<u8>>> {
        Ok(Some(self.field.max_term.clone()))
    }
}

struct SegmentTermsEnum<'s> {
    te: blocktree::TermsEnum<'s>,
    terms: &'s SegmentTerms<'s>,
    /// The term and state of a `seekExact(term, state)`, until the enum
    /// moves: Java's `SegmentTermsEnum` takes the state as the current
    /// frame's without reading the dictionary.
    pinned: Option<(Vec<u8>, blocktree::SeekedTerm)>,
    /// Whether the dictionary was never read (Java's `in == null`).
    fresh: bool,
}

impl SegmentTermsEnum<'_> {
    fn stats(&mut self) -> Result<blocktree::TermStats> {
        if let Some((_, state)) = &self.pinned {
            return Ok(state.stats);
        }
        self.te.try_stats()?.ok_or_else(not_positioned)
    }
}

fn not_positioned() -> Error {
    Error::IllegalState("the TermsEnum is not positioned on a term".into())
}

impl TermsEnum for SegmentTermsEnum<'_> {
    fn next(&mut self) -> Result<Option<&[u8]>> {
        if let Some((term, _)) = self.pinned.take() {
            // `next()` after `seekExact(term, state)`: catch the frames up
            // on the term first, unless the enum never read the dictionary,
            // where Java's `in == null` branch starts from the first term.
            if !self.fresh {
                self.te.try_seek_ceil(&term)?;
            }
        }
        self.fresh = false;
        Ok(self.te.try_next_term()?)
    }
    fn term(&self) -> Option<&[u8]> {
        match &self.pinned {
            Some((term, _)) => Some(term),
            None => self.te.term(),
        }
    }
    fn try_seek_ceil(&mut self, target: &[u8]) -> Result<SeekStatus> {
        self.pinned = None;
        self.fresh = false;
        Ok(self.te.try_seek_ceil(target)?)
    }
    fn try_seek_exact(&mut self, target: &[u8]) -> Result<bool> {
        self.pinned = None;
        self.fresh = false;
        Ok(self.te.try_seek_exact(target)?)
    }
    fn doc_freq(&mut self) -> Result<i32> {
        Ok(self.stats()?.doc_freq)
    }
    fn total_term_freq(&mut self) -> Result<i64> {
        Ok(self.stats()?.total_term_freq)
    }
    fn postings(&mut self, flags: PostingsFlags) -> Result<Box<dyn PostingsEnum>> {
        let t = self.terms;
        let positional = flags.wants_positions() && t.has_positions();
        let pinned = self.pinned.as_ref().map(|(_, state)| state);
        let (docs, freqs, positions) = match (&t.pos_in, positional) {
            (Some(pos_in), true) => {
                let (p, positions) = match pinned {
                    Some(state) => t.field.postings_and_positions_for(
                        state,
                        t.doc_in.as_ref(),
                        pos_in,
                        t.pay_in.as_ref(),
                    )?,
                    None => self
                        .te
                        .try_current_postings_and_positions(
                            t.doc_in.as_ref(),
                            pos_in,
                            t.pay_in.as_ref(),
                        )?
                        .ok_or_else(not_positioned)?,
                };
                (p.docs, p.freqs, Some(positions))
            }
            _ => {
                let p = match pinned {
                    Some(state) => t.field.postings_for(state, t.doc_in.as_ref())?,
                    None => self
                        .te
                        .try_current_postings(t.doc_in.as_ref())?
                        .ok_or_else(not_positioned)?,
                };
                (p.docs, p.freqs, None)
            }
        };
        // A field without freqs, or a caller that asked for none, reads 1.
        let freqs = if freqs.len() == docs.len() && flags != PostingsFlags::None {
            freqs
        } else {
            vec![1; docs.len()]
        };
        Ok(Box::new(MaterializedPostings::new(docs, freqs, positions)?))
    }
    /// Reads `doc`'s occurrences alone: the `.doc` skip data down to its
    /// block and the `.pos`/`.pay` blocks holding them.
    fn doc_offsets(&mut self, doc: i32) -> Result<Option<Vec<(i32, i32)>>> {
        let t = self.terms;
        let Some(pos_in) = t.pos_in.as_ref().filter(|_| t.has_positions()) else {
            let mut pe = self.postings(PostingsFlags::Offsets)?;
            if pe.advance(doc)? != doc {
                return Ok(None);
            }
            return Ok(Some(vec![
                (-1, -1);
                usize::try_from(pe.freq()).unwrap_or(0)
            ]));
        };
        let term = self.term().ok_or_else(not_positioned)?.to_vec();
        let occurrences = t.field.occurrences_for_doc(
            &term,
            t.doc_in.as_ref(),
            pos_in,
            t.pay_in.as_ref(),
            doc,
        )?;
        Ok(occurrences.map(|o| o.iter().map(|p| (p.start_offset, p.end_offset)).collect()))
    }
    /// `BlockTermState` of the current term.
    fn term_state(&mut self) -> Result<TermState> {
        if let Some((_, state)) = &self.pinned {
            return Ok(TermState::block_tree(*state));
        }
        let state = self.te.try_seeked_term()?.ok_or_else(not_positioned)?;
        Ok(TermState::block_tree(state))
    }
    /// Takes a block-tree `state` as the current term's without reading the
    /// dictionary; any other state seeks by the term.
    fn seek_exact_state(&mut self, term: &[u8], state: &TermState) -> Result<()> {
        match state.as_block_tree() {
            Some(state) => {
                self.pinned = Some((term.to_vec(), *state));
                Ok(())
            }
            None => {
                if !self.try_seek_exact(term)? {
                    return Err(Error::IllegalArgument(format!(
                        "term={} does not exist",
                        super::bytes_ref_string(term)
                    )));
                }
                Ok(())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Points and vectors
// ---------------------------------------------------------------------------

struct SegPoints<'a> {
    reader: lucene_codecs::points::PointsReader<'a>,
    number: i32,
}

impl SegPoints<'_> {
    fn field(&self) -> &lucene_codecs::points::PointsField {
        self.reader
            .field(self.number)
            .expect("checked when the values were opened")
    }
}

impl PointValues for SegPoints<'_> {
    fn intersect(&self, visitor: &mut dyn IntersectVisitor) -> Result<()> {
        Ok(self
            .reader
            .intersect(self.number, &mut DynVisitor(visitor))?)
    }
    fn estimate_point_count(&self, visitor: &mut dyn IntersectVisitor) -> Result<i64> {
        Ok(self
            .reader
            .estimate_point_count(self.number, &mut DynVisitor(visitor))?)
    }
    fn min_packed_value(&self) -> &[u8] {
        &self.field().min_packed_value
    }
    fn max_packed_value(&self) -> &[u8] {
        &self.field().max_packed_value
    }
    fn num_dimensions(&self) -> i32 {
        self.field().num_dims
    }
    fn num_index_dimensions(&self) -> i32 {
        self.field().num_index_dims
    }
    fn bytes_per_dimension(&self) -> i32 {
        self.field().bytes_per_dim
    }
    fn size(&self) -> i64 {
        self.field().point_count
    }
    fn doc_count(&self) -> i32 {
        self.field().doc_count
    }
}

struct SegFloatVectors<'a>(lucene_codecs::vectors::FloatVectorValues<'a>);

impl FloatVectorValues for SegFloatVectors<'_> {
    fn dimension(&self) -> usize {
        self.0.dimension()
    }
    fn size(&self) -> i32 {
        self.0.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        Ok(self.0.ord_to_doc(ord)?)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<f32>> {
        Ok(self.0.vector(ord)?)
    }
}

struct SegByteVectors<'a>(lucene_codecs::vectors::ByteVectorValues<'a>);

impl ByteVectorValues for SegByteVectors<'_> {
    fn dimension(&self) -> usize {
        self.0.dimension()
    }
    fn size(&self) -> i32 {
        self.0.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        Ok(self.0.ord_to_doc(ord)?)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<u8>> {
        Ok(self.0.vector(ord)?.to_vec())
    }
}

// ---------------------------------------------------------------------------
// SegmentReader
// ---------------------------------------------------------------------------

impl SegmentReader {
    /// `fieldInfo(field)` when its doc-values type is `kind`, with the column
    /// (meta, data) serving it.
    /// The decoded set of the numeric field `field`, through the cache
    /// (tests).
    #[cfg(test)]
    pub(crate) fn cached_sparse_docs(&self, field: &str) -> Option<Arc<SparseDocs>> {
        let (e, data) = self.dv_field(field, DocValuesType::Numeric, |m, n| m.numeric_entry(n))?;
        match DocSet::of_numeric(self, data, e).ok()? {
            DocSet::Sparse(docs) => Some(docs),
            _ => None,
        }
    }

    /// `field`'s `Substring90` index, when its BINARY doc values are
    /// written in that format ([`lucene_codecs::substring`]).
    pub fn substring_index(
        &self,
        field: &str,
    ) -> Result<Option<lucene_codecs::substring::SubstringIndex<'_>>> {
        let Some((e, data)) = self.dv_field(field, DocValuesType::Binary, |m, n| m.binary_entry(n))
        else {
            return Ok(None);
        };
        if e.substring.is_some() && e.mask.is_some() {
            return Err(lucene_codecs::value_mask::masked_error("compressed binary values").into());
        }
        match e.substring.as_deref() {
            Some(sub) => Ok(Some(lucene_codecs::substring::SubstringIndex::new(
                data, sub,
            )?)),
            None => Ok(None),
        }
    }

    /// Where the doc-values field `field` records its documents, with the
    /// column's data (tests).
    #[cfg(test)]
    pub(crate) fn docs_region(&self, field: &str) -> Option<(DocsRegion, &[u8])> {
        let fi = self.field_infos().field_by_name(field)?;
        let (meta, data) = self.doc_values_for_field(fi.number)?;
        let region = match fi.doc_values_type {
            DocValuesType::Numeric => DocsRegion::numeric(meta.numeric_entry(fi.number)?),
            DocValuesType::Binary => DocsRegion::binary(meta.binary_entry(fi.number)?),
            DocValuesType::Sorted => DocsRegion::numeric(&meta.sorted_entry(fi.number)?.ords),
            DocValuesType::SortedNumeric => {
                DocsRegion::multi(meta.sorted_numeric_entry(fi.number)?)
            }
            DocValuesType::SortedSet => match &meta.sorted_set_entry(fi.number)?.kind {
                SortedSetKind::Single(s) => DocsRegion::numeric(&s.ords),
                SortedSetKind::Multi { ords, .. } => DocsRegion::multi(ords),
            },
            _ => return None,
        };
        let backing = match fi.doc_values_type {
            DocValuesType::Numeric => meta.numeric_entry(fi.number)?.disi.backing(data),
            DocValuesType::Binary => meta.binary_entry(fi.number)?.disi.backing(data),
            DocValuesType::Sorted => meta.sorted_entry(fi.number)?.ords.disi.backing(data),
            DocValuesType::SortedNumeric => meta
                .sorted_numeric_entry(fi.number)?
                .numeric
                .disi
                .backing(data),
            DocValuesType::SortedSet => match &meta.sorted_set_entry(fi.number)?.kind {
                SortedSetKind::Single(s) => s.ords.disi.backing(data),
                SortedSetKind::Multi { ords, .. } => ords.numeric.disi.backing(data),
            },
            _ => return None,
        };
        Some((region, backing))
    }

    fn dv_field<'s, E>(
        &'s self,
        field: &str,
        kind: DocValuesType,
        entry: impl FnOnce(&'s doc_values::DocValuesMeta, i32) -> Option<&'s E>,
    ) -> Option<(&'s E, &'s [u8])> {
        let fi: &FieldInfo = self.field_infos().field_by_name(field)?;
        if fi.doc_values_type != kind {
            return None;
        }
        let (meta, data) = self.doc_values_for_field(fi.number)?;
        Some((entry(meta, fi.number)?, data))
    }
}

crate::impl_leaf_index_reader!(SegmentReader, |s| max_doc: s.max_doc, num_docs: SegmentReader::num_docs(s), reader_cache_helper: Some(s.reader_cache_helper()));

impl LeafReader for SegmentReader {
    fn field_infos(&self) -> &FieldInfos {
        SegmentReader::field_infos(self)
    }

    fn live_docs(&self) -> Option<&FixedBitSet> {
        SegmentReader::live_docs(self)
    }

    fn terms(&self, field: &str) -> Result<Option<Box<dyn Terms + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some(postings) = &core.postings else {
                return Ok(None);
            };
            return Ok(postings
                .terms(field)
                .map_err(crate::directory_reader::Error::SimpleText)?
                .map(|terms| {
                    Box::new(super::simpletext::SimpleTextTerms(terms)) as Box<dyn Terms>
                }));
        }
        let Some(terms) = self.block_tree_fields().field(field) else {
            return Ok(None);
        };
        let (doc_in, pos_in, pay_in) = self.postings_inputs()?;
        Ok(Some(Box::new(SegmentTerms {
            field: terms,
            doc_in,
            pos_in,
            pay_in,
        })))
    }

    fn numeric_doc_values(&self, field: &str) -> Result<Option<Box<dyn NumericDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.doc_values(field, DocValuesType::Numeric)? else {
                return Ok(None);
            };
            let cursor = reader
                .numeric_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::Numeric::new(cursor))));
        }
        let Some((e, data)) =
            self.dv_field(field, DocValuesType::Numeric, |m, n| m.numeric_entry(n))
        else {
            return Ok(None);
        };
        Ok(Some(Box::new(SegNumeric {
            cur: DvCursor::open(self, e.disi.backing(data), DocsRegion::numeric(e))?,
            reader: NumericReader::new(data, e),
            value: 0,
        })))
    }

    fn binary_doc_values(&self, field: &str) -> Result<Option<Box<dyn BinaryDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.doc_values(field, DocValuesType::Binary)? else {
                return Ok(None);
            };
            let cursor = reader
                .binary_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::Binary::new(cursor))));
        }
        let Some((e, data)) = self.dv_field(field, DocValuesType::Binary, |m, n| m.binary_entry(n))
        else {
            return Ok(None);
        };
        if let Some(sub) = e.substring.as_deref() {
            if e.mask.is_some() {
                return Err(
                    lucene_codecs::value_mask::masked_error("compressed binary values").into(),
                );
            }
            return Ok(Some(Box::new(SegSubstring {
                cur: DvCursor::open(self, e.disi.backing(data), DocsRegion::binary(e))?,
                index: lucene_codecs::substring::SubstringIndex::new(data, sub)?,
                block: lucene_codecs::substring::Block::new(),
                at: None,
            })));
        }
        Ok(Some(Box::new(SegBinary {
            cur: DvCursor::open(self, e.disi.backing(data), DocsRegion::binary(e))?,
            reader: BinaryReader::new(data, e),
            value: &[],
            shown: Vec::new(),
            masked: e.mask.is_some(),
        })))
    }

    fn sorted_doc_values(&self, field: &str) -> Result<Option<Box<dyn SortedDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.doc_values(field, DocValuesType::Sorted)? else {
                return Ok(None);
            };
            let cursor = reader
                .sorted_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::Sorted::new(cursor))));
        }
        let Some((e, data)) = self.dv_field(field, DocValuesType::Sorted, |m, n| m.sorted_entry(n))
        else {
            return Ok(None);
        };
        Ok(Some(Box::new(SegSorted {
            cur: DvCursor::open(
                self,
                e.ords.disi.backing(data),
                DocsRegion::numeric(&e.ords),
            )?,
            ords: NumericReader::new(data, &e.ords),
            terms: TermsDict::open(data, &e.terms)?,
            ord: -1,
        })))
    }

    fn sorted_numeric_doc_values(
        &self,
        field: &str,
    ) -> Result<Option<Box<dyn SortedNumericDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.doc_values(field, DocValuesType::SortedNumeric)? else {
                return Ok(None);
            };
            let cursor = reader
                .sorted_numeric_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::SortedNumeric::new(
                cursor,
            ))));
        }
        let Some((e, data)) = self.dv_field(field, DocValuesType::SortedNumeric, |m, n| {
            m.sorted_numeric_entry(n)
        }) else {
            return Ok(None);
        };
        Ok(Some(Box::new(SegSortedNumeric {
            cur: DvCursor::open(self, e.numeric.disi.backing(data), DocsRegion::multi(e))?,
            reader: SortedNumericReader::new(data, e),
            values: Vec::new(),
            upto: 0,
        })))
    }

    fn sorted_set_doc_values(
        &self,
        field: &str,
    ) -> Result<Option<Box<dyn SortedSetDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.doc_values(field, DocValuesType::SortedSet)? else {
                return Ok(None);
            };
            let cursor = reader
                .sorted_set_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::SortedSet::new(cursor))));
        }
        let Some((e, data)) = self.dv_field(field, DocValuesType::SortedSet, |m, n| {
            m.sorted_set_entry(n)
        }) else {
            return Ok(None);
        };
        let (docs, ords, terms) = match &e.kind {
            SortedSetKind::Single(s) => (
                DvCursor::open(
                    self,
                    s.ords.disi.backing(data),
                    DocsRegion::numeric(&s.ords),
                )?,
                SetOrds::Single(NumericReader::new(data, &s.ords)),
                &s.terms,
            ),
            SortedSetKind::Multi { ords, terms } => (
                DvCursor::open(
                    self,
                    ords.numeric.disi.backing(data),
                    DocsRegion::multi(ords),
                )?,
                SetOrds::Multi(SortedNumericReader::new(data, ords)),
                terms,
            ),
        };
        Ok(Some(Box::new(SegSortedSet {
            cur: docs,
            ords,
            terms: TermsDict::open(data, terms)?,
            values: Vec::new(),
            upto: 0,
        })))
    }

    fn norm_values(&self, field: &str) -> Result<Option<Box<dyn NumericDocValues + '_>>> {
        if let Some(core) = &self.simpletext {
            let Some((reader, data)) = core.norms(field)? else {
                return Ok(None);
            };
            let cursor = reader
                .numeric_from_data(field, data)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(Box::new(super::simpletext::Numeric::new(cursor))));
        }
        let Some(fi) = SegmentReader::field_infos(self).field_by_name(field) else {
            return Ok(None);
        };
        if fi.omit_norms || fi.index_options == IndexOptions::None {
            return Ok(None);
        }
        let (Some(e), Some(data)) = (self.norms_entry(fi.number), self.norms_data()) else {
            return Ok(None);
        };
        // Norms record their documents exactly as doc values do, and share
        // their cache: `.nvd` is a buffer of its own, so its sets cannot
        // collide with `.dvd`'s.
        Ok(Some(Box::new(SegNorms {
            cur: DvCursor::open(self, data, DocsRegion::norms(e))?,
            reader: lucene_codecs::norms::NormsReader::new(data, e),
            value: 0,
        })))
    }

    fn point_values(&self, field: &str) -> Result<Option<Box<dyn PointValues + '_>>> {
        if let Some(core) = &self.simpletext {
            return Ok(core
                .points(field)?
                .map(|tree| Box::new(super::simpletext::Points(tree)) as Box<dyn PointValues>));
        }
        let Some(fi) = SegmentReader::field_infos(self).field_by_name(field) else {
            return Ok(None);
        };
        if fi.point_dimension_count == 0 {
            return Ok(None);
        }
        let reader = self.points_reader()?;
        Ok(reader.field(fi.number).is_some().then(|| {
            Box::new(SegPoints {
                reader,
                number: fi.number,
            }) as Box<dyn PointValues + '_>
        }))
    }

    fn float_vector_values(&self, field: &str) -> Result<Option<Box<dyn FloatVectorValues + '_>>> {
        let Some(fi) = SegmentReader::field_infos(self).field_by_name(field) else {
            return Ok(None);
        };
        if fi.vector_dimension == 0
            || fi.vector_encoding != lucene_codecs::field_infos::VectorEncoding::Float32
        {
            return Ok(None);
        }
        if let Some(core) = &self.simpletext {
            return Ok(core.vector_values::<f32>(field)?.map(|values| {
                Box::new(super::simpletext::FloatVectors(values)) as Box<dyn FloatVectorValues>
            }));
        }
        let Some(flat) = self.flat_vectors_reader_for(fi.number)? else {
            return Ok(None);
        };
        Ok(Some(Box::new(SegFloatVectors(
            flat.float_vector_values(fi.number)?,
        ))))
    }

    fn byte_vector_values(&self, field: &str) -> Result<Option<Box<dyn ByteVectorValues + '_>>> {
        let Some(fi) = SegmentReader::field_infos(self).field_by_name(field) else {
            return Ok(None);
        };
        if fi.vector_dimension == 0
            || fi.vector_encoding != lucene_codecs::field_infos::VectorEncoding::Byte
        {
            return Ok(None);
        }
        if let Some(core) = &self.simpletext {
            return Ok(core.vector_values::<u8>(field)?.map(|values| {
                Box::new(super::simpletext::ByteVectors(values)) as Box<dyn ByteVectorValues>
            }));
        }
        let Some(flat) = self.flat_vectors_reader_for(fi.number)? else {
            return Ok(None);
        };
        Ok(Some(Box::new(SegByteVectors(
            flat.byte_vector_values(fi.number)?,
        ))))
    }

    fn document(&self, doc: i32, visitor: &mut dyn StoredFieldVisitor) -> Result<()> {
        let _any = self.visit_stored_document(doc, visitor)?;
        Ok(())
    }

    fn term_vectors(&self, doc: i32) -> Result<Option<TermVectorsDocument>> {
        if let Some(core) = &self.simpletext {
            return core.term_vectors(doc).map_err(Into::into);
        }
        match self.term_vectors_reader()? {
            None => Ok(None),
            Some(r) => {
                let mut document = r.document(doc)?;
                if let (Some(d), Some(hidden)) = (document.as_mut(), self.hidden_fields()) {
                    d.fields.retain(|f| !hidden.contains(&f.field_number));
                }
                Ok(document)
            }
        }
    }

    fn index_sort(&self) -> Option<&[IndexSortField]> {
        SegmentReader::index_sort(self)
    }

    fn core_cache_helper(&self) -> Option<&CacheHelper> {
        Some(SegmentReader::core_cache_helper(self))
    }

    fn doc_values_skipper(&self, field: &str) -> Result<Option<super::DocValuesSkipper<'_>>> {
        let Some(fi) = SegmentReader::field_infos(self).field_by_name(field) else {
            return Ok(None);
        };
        if let Some(core) = &self.simpletext {
            if fi.doc_values_skip_index_type
                == lucene_codecs::field_infos::DocValuesSkipIndexType::None
            {
                return Ok(None);
            }
            let Some((reader, _)) = core.doc_values(field, fi.doc_values_type)? else {
                return Ok(None);
            };
            let cursor = reader
                .skipper(field, fi.doc_values_type)
                .map_err(crate::directory_reader::Error::SimpleText)?;
            return Ok(Some(super::DocValuesSkipper::simpletext(cursor)));
        }
        Ok(self
            .doc_values_skip_index(fi.number)?
            .map(super::DocValuesSkipper::new))
    }

    fn sorted_numeric_is_singleton(&self, field: &str) -> bool {
        if let Some(core) = &self.simpletext {
            // `SimpleTextDocValuesReader.getSortedNumeric` (Lucene 10.6, #16714).
            return core
                .doc_values(field, DocValuesType::SortedNumeric)
                .ok()
                .flatten()
                .and_then(|(reader, _)| reader.field(field))
                .is_some_and(|f| f.is_single_valued());
        }
        self.dv_field(field, DocValuesType::SortedNumeric, |m, n| {
            m.sorted_numeric_entry(n)
        })
        .is_some_and(|(e, _)| e.addresses.is_none())
    }

    fn check_integrity(&self) -> Result<()> {
        SegmentReader::check_integrity(self)
    }

    fn segment_reader(&self) -> Option<&SegmentReader> {
        Some(self)
    }
}

impl CodecReader for SegmentReader {}

// ---------------------------------------------------------------------------
// DirectoryReader
// ---------------------------------------------------------------------------

impl IndexReader for DirectoryReader {
    fn max_doc(&self) -> i32 {
        DirectoryReader::max_doc(self)
    }
    fn num_docs(&self) -> i32 {
        DirectoryReader::num_docs(self)
    }
    fn leaves(&self) -> Vec<LeafReaderContext<'_>> {
        super::composite_leaves(&self.sequential_sub_readers())
    }
    fn reader_cache_helper(&self) -> Option<&CacheHelper> {
        Some(DirectoryReader::reader_cache_helper(self))
    }
}

impl CompositeReader for DirectoryReader {
    fn sequential_sub_readers(&self) -> Vec<SubReader<'_>> {
        self.segment_readers()
            .iter()
            .map(|s| SubReader::Leaf(s))
            .collect()
    }
    fn leaf_handles(&self) -> Vec<std::sync::Arc<dyn LeafReader>> {
        self.segment_readers()
            .iter()
            .map(|s| std::sync::Arc::new(s.clone()) as std::sync::Arc<dyn LeafReader>)
            .collect()
    }
}
