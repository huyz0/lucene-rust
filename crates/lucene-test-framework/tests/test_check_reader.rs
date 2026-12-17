//! `TestUtil.checkReader` over a real multi-segment index with every kind
//! of field and some deletions, directly and through the test framework's
//! reader views; and the failures it reports when a view lies.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lucene_index::buffered_updates::Term;
use lucene_index::document::IndexOptions;
use lucene_index::document::{
    BinaryDocValuesField, Document, Field, FieldType, IntPoint, KnnByteVectorField,
    KnnFloatVectorField, NumericDocValuesField, SortedDocValuesField, SortedNumericDocValuesField,
    SortedSetDocValuesField, Store, StringField, TextField, VectorSimilarityFunction,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::reader::filter::{FilterLeafReader, LeafFilter};
use lucene_search::reader::{
    ByteVectorValues, DocIdSetIterator, DocValuesIterator, FloatVectorValues, IntersectVisitor,
    LeafReader, NumericDocValues, PointValues, Terms, TermsEnum,
};
use lucene_search::Result;
use lucene_store::ByteBuffersDirectory;
use lucene_test_framework::index::asserting_leaf_reader::AssertingLeafReader;
use lucene_test_framework::index::reader_wrappers::{
    AllDeletedFilterReader, FieldFilterLeafReader,
};
use lucene_test_framework::util::check_reader::{check_leaf_reader, check_reader};
use lucene_util::fixed_bit_set::FixedBitSet;

fn index(dir: &ByteBuffersDirectory) {
    let mut w = IndexWriter::open(
        dir,
        Vec::new(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )
    .unwrap();
    let mut body = FieldType::copy_of(&TextField::type_stored());
    body.set_store_term_vectors(true).unwrap();
    body.set_store_term_vector_positions(true).unwrap();
    body.set_store_term_vector_offsets(true).unwrap();
    body.set_index_options(IndexOptions::DocsAndFreqsAndPositionsAndOffsets)
        .unwrap();
    for seg in 0..3 {
        for i in 0..40 {
            let k = seg * 40 + i;
            let mut d = Document::new();
            d.add(StringField::new("id", k.to_string(), Store::Yes));
            let text = format!("word{} common w{} common tail{}", k % 7, k % 3, k);
            d.add(Field::from_string("body", text, body.clone()).unwrap());
            d.add(NumericDocValuesField::new("n", i64::from(k)));
            d.add(BinaryDocValuesField::new(
                "b",
                vec![u8::try_from(k).unwrap()],
            ));
            d.add(SortedDocValuesField::new("s", format!("s{}", k % 5)));
            d.add(SortedSetDocValuesField::new("ss", format!("ss{}", k % 4)));
            d.add(SortedSetDocValuesField::new("ss", format!("tt{}", k % 2)));
            d.add(SortedNumericDocValuesField::new("sn", i64::from(k % 9)));
            d.add(SortedNumericDocValuesField::new("sn", -i64::from(k)));
            d.add(IntPoint::new("p", &[k, -k]).unwrap());
            if k % 3 != 0 {
                d.add(IntPoint::new("p1", &[k % 11]).unwrap());
                let f = f32::from(u8::try_from(k % 13).unwrap());
                d.add(
                    KnnFloatVectorField::new(
                        "fv",
                        vec![f, 1.0, -f],
                        VectorSimilarityFunction::Euclidean,
                    )
                    .unwrap(),
                );
                d.add(
                    KnnByteVectorField::new(
                        "bv",
                        vec![1, 2, u8::try_from(k % 100).unwrap()],
                        VectorSimilarityFunction::Euclidean,
                    )
                    .unwrap(),
                );
            }
            w.add_fields_document(&d).unwrap();
        }
        w.delete_documents_by_term(&[Term::new("id", (seg * 40 + 3).to_string())])
            .unwrap();
        w.commit().unwrap();
    }
    w.close().unwrap();
}

fn open() -> (ByteBuffersDirectory, DirectoryReader) {
    let dir = ByteBuffersDirectory::new();
    index(&dir);
    let reader = DirectoryReader::open(&dir).unwrap();
    (dir, reader)
}

#[test]
fn a_real_index_passes() {
    let (_dir, reader) = open();
    assert!(reader.segment_readers().len() > 1);
    assert!(reader.num_docs() < reader.max_doc());
    check_reader(&reader).unwrap();
    for leaf in reader.segment_readers() {
        check_leaf_reader(leaf, false).unwrap();
    }
}

#[test]
fn reader_views_pass() {
    let (_dir, reader) = open();
    for leaf in reader.segment_readers() {
        let inner: Arc<dyn LeafReader> = Arc::new(leaf.clone());
        check_leaf_reader(&AssertingLeafReader::new(inner.clone()), true).unwrap();
        let fields: HashSet<String> = ["body", "ss", "p"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        check_leaf_reader(
            &FieldFilterLeafReader::new(inner.clone(), fields.clone(), false),
            true,
        )
        .unwrap();
        check_leaf_reader(
            &FieldFilterLeafReader::new(inner.clone(), fields, true),
            true,
        )
        .unwrap();
        check_leaf_reader(&AllDeletedFilterReader::new(inner), true).unwrap();
    }
}

/// What a lying view gets wrong.
#[derive(Clone, Copy, Debug)]
enum Lie {
    NoTerms,
    RepeatedTerm,
    WrongOrdinal,
    NoDocuments,
    WrongDocFreq,
    ZeroTotal,
    WrongTotal,
    SeekFails,
    SeekWrongTerm,
    SeekChangesFreq,
    ZeroFreq,
    DocPastEnd,
    DuplicateDoc,
    BulkSkipped,
    BulkDoc,
    BulkFreq,
    BadPosition,
    HugePosition,
    PositionRewind,
    StartNegative,
    StartRewind,
    EndNegative,
    InvertedOffsets,
    AdvanceRewind,
    AdvanceZero,
    AdvanceNegative,
    ImpactsDoc,
    ImpactsFreq,
    MissingBounds,
    SumDocFreq,
    SumTotalTermFreq,
    DocCount,
    DocCountLow,
    Size,
    HasFreqs,
    NoMin,
    NoMax,
    MinAfterTerms,
    MaxBeforeTerms,
    DriftingNumeric,
    ZeroNorms,
    ShortLiveDocs,
    PointSize,
    PointDocCount,
    PointDims,
    VectorDimension,
    ByteVectorDimension,
}

struct Liar {
    lie: Lie,
    calls: AtomicUsize,
    live: FixedBitSet,
}

struct LyingTerms<'a>(Box<dyn Terms + 'a>, Lie);

/// A single broken answer from an otherwise real terms iterator.
struct FaultyTermsEnum<'a> {
    inner: Box<dyn TermsEnum + 'a>,
    fault: Lie,
    ordinal: i64,
    reads: u32,
    sought: bool,
}

use lucene_codecs::blocktree::SeekStatus;
use lucene_search::reader::{MaterializedPostings, PostingsEnum, PostingsFlags};
impl TermsEnum for FaultyTermsEnum<'_> {
    fn next(&mut self) -> Result<Option<&[u8]>> {
        self.ordinal += 1;
        self.reads = 0;
        match self.fault {
            Lie::NoTerms => Ok(None),
            Lie::RepeatedTerm if self.ordinal == 1 => Ok(self.inner.term()),
            _ => self.inner.next(),
        }
    }
    fn term(&self) -> Option<&[u8]> {
        if matches!(self.fault, Lie::SeekWrongTerm) {
            Some(b"wrong")
        } else {
            self.inner.term()
        }
    }
    fn try_seek_ceil(&mut self, target: &[u8]) -> Result<SeekStatus> {
        self.sought = true;
        if matches!(self.fault, Lie::SeekFails) {
            return Ok(SeekStatus::End);
        }
        self.inner.try_seek_ceil(target)
    }
    fn ord(&self) -> Result<i64> {
        Ok(self.ordinal + i64::from(matches!(self.fault, Lie::WrongOrdinal)))
    }
    fn doc_freq(&mut self) -> Result<i32> {
        let df = self.inner.doc_freq()?;
        Ok(match self.fault {
            Lie::NoDocuments => 0,
            Lie::WrongDocFreq => df + 1,
            Lie::SeekChangesFreq if self.sought => df + 1,
            _ => df,
        })
    }
    fn total_term_freq(&mut self) -> Result<i64> {
        let tf = self.inner.total_term_freq()?;
        Ok(match self.fault {
            Lie::ZeroTotal => 0,
            Lie::WrongTotal => tf + 1,
            _ => tf,
        })
    }
    fn postings(&mut self, flags: PostingsFlags) -> Result<Box<dyn PostingsEnum>> {
        use lucene_codecs::postings::Position;
        self.reads += 1;
        let mut docs = vec![0];
        let mut freq = 2;
        let mut position = Position {
            position: 1,
            start_offset: 2,
            end_offset: 4,
            payload: Vec::new(),
        };
        match self.fault {
            Lie::ZeroFreq => freq = 0,
            Lie::DocPastEnd => docs[0] = 1000,
            Lie::DuplicateDoc => docs.push(0),
            Lie::BulkSkipped if self.reads == 2 => docs.clear(),
            Lie::BulkDoc if self.reads == 2 => docs[0] = 2,
            Lie::BulkFreq if self.reads == 2 => freq = 3,
            Lie::BadPosition => position.position = -1,
            Lie::HugePosition => position.position = i32::MAX,
            Lie::PositionRewind => position.position = 0,
            Lie::StartNegative => position.start_offset = -1,
            Lie::StartRewind => position.start_offset = 0,
            Lie::EndNegative => position.end_offset = -1,
            Lie::InvertedOffsets => position.end_offset = 1,
            Lie::AdvanceRewind if flags == PostingsFlags::Positions => position.position = 0,
            Lie::AdvanceZero if flags == PostingsFlags::Positions => freq = 0,
            Lie::AdvanceNegative if flags == PostingsFlags::Positions => position.position = -1,
            Lie::ImpactsDoc if flags == PostingsFlags::Freqs => docs[0] = 2,
            Lie::ImpactsFreq if flags == PostingsFlags::Freqs => freq = 3,
            _ => return self.inner.postings(flags),
        }
        if flags == PostingsFlags::Positions {
            docs[0] = 6;
        }
        let first = Position {
            position: 1,
            start_offset: 1,
            end_offset: 2,
            payload: Vec::new(),
        };
        let n = docs.len();
        Ok(Box::new(MaterializedPostings::new(
            docs,
            vec![freq; n],
            Some(vec![vec![first, position]; n]),
        )?))
    }
    fn impacts(
        &mut self,
        flags: PostingsFlags,
    ) -> Result<Box<dyn lucene_search::reader::ImpactsEnum>> {
        self.inner.impacts(flags)
    }
}

impl Terms for LyingTerms<'_> {
    fn iterator(&self) -> Result<Box<dyn TermsEnum + '_>> {
        Ok(Box::new(FaultyTermsEnum {
            inner: self.0.iterator()?,
            fault: self.1,
            ordinal: -1,
            reads: 0,
            sought: false,
        }))
    }
    fn size(&self) -> i64 {
        self.0.size() + i64::from(matches!(self.1, Lie::Size))
    }
    fn sum_total_term_freq(&self) -> i64 {
        self.0.sum_total_term_freq() + i64::from(matches!(self.1, Lie::SumTotalTermFreq))
    }
    fn sum_doc_freq(&self) -> i64 {
        self.0.sum_doc_freq() + i64::from(matches!(self.1, Lie::SumDocFreq))
    }
    fn doc_count(&self) -> i32 {
        self.0.doc_count() + i32::from(matches!(self.1, Lie::DocCount))
            - i32::from(matches!(self.1, Lie::DocCountLow))
    }
    fn has_freqs(&self) -> bool {
        self.0.has_freqs() != matches!(self.1, Lie::HasFreqs)
    }
    fn has_offsets(&self) -> bool {
        self.0.has_offsets()
    }
    fn has_positions(&self) -> bool {
        self.0.has_positions()
    }
    fn has_payloads(&self) -> bool {
        self.0.has_payloads()
    }
    fn min(&self) -> Result<Option<Vec<u8>>> {
        match self.1 {
            Lie::NoMin | Lie::MissingBounds => Ok(None),
            Lie::MinAfterTerms => Ok(Some(vec![0xff])),
            _ => self.0.min(),
        }
    }
    fn max(&self) -> Result<Option<Vec<u8>>> {
        match self.1 {
            Lie::NoMax | Lie::MissingBounds => Ok(None),
            Lie::MaxBeforeTerms => Ok(Some(vec![0x01])),
            _ => self.0.max(),
        }
    }
}

/// A numeric iterator whose values are shifted by `delta`, or all zero.
struct Shifted<'a>(Box<dyn NumericDocValues + 'a>, i64, bool);

impl DocIdSetIterator for Shifted<'_> {
    fn doc_id(&self) -> i32 {
        self.0.doc_id()
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.0.next_doc()
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.0.advance(target)
    }
    fn cost(&self) -> i64 {
        self.0.cost()
    }
}

impl DocValuesIterator for Shifted<'_> {
    fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.0.advance_exact(target)
    }
}

impl NumericDocValues for Shifted<'_> {
    fn long_value(&self) -> i64 {
        if self.2 {
            0
        } else {
            self.0.long_value() + self.1
        }
    }
}

struct LyingPoints<'a>(Box<dyn PointValues + 'a>, Lie);

impl PointValues for LyingPoints<'_> {
    fn intersect(&self, visitor: &mut dyn IntersectVisitor) -> Result<()> {
        self.0.intersect(visitor)
    }
    fn estimate_point_count(&self, visitor: &mut dyn IntersectVisitor) -> Result<i64> {
        self.0.estimate_point_count(visitor)
    }
    fn min_packed_value(&self) -> &[u8] {
        self.0.min_packed_value()
    }
    fn max_packed_value(&self) -> &[u8] {
        self.0.max_packed_value()
    }
    fn num_dimensions(&self) -> i32 {
        self.0.num_dimensions() + i32::from(matches!(self.1, Lie::PointDims))
    }
    fn num_index_dimensions(&self) -> i32 {
        self.0.num_index_dimensions()
    }
    fn bytes_per_dimension(&self) -> i32 {
        self.0.bytes_per_dimension()
    }
    fn size(&self) -> i64 {
        self.0.size() + i64::from(matches!(self.1, Lie::PointSize))
    }
    fn doc_count(&self) -> i32 {
        self.0.doc_count() + i32::from(matches!(self.1, Lie::PointDocCount))
    }
}

struct WideFloats<'a>(Box<dyn FloatVectorValues + 'a>);

impl FloatVectorValues for WideFloats<'_> {
    fn dimension(&self) -> usize {
        self.0.dimension() + 1
    }
    fn size(&self) -> i32 {
        self.0.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        self.0.ord_to_doc(ord)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<f32>> {
        self.0.vector_value(ord)
    }
}

struct WideBytes<'a>(Box<dyn ByteVectorValues + 'a>);

impl ByteVectorValues for WideBytes<'_> {
    fn dimension(&self) -> usize {
        self.0.dimension() + 1
    }
    fn size(&self) -> i32 {
        self.0.size()
    }
    fn ord_to_doc(&self, ord: i32) -> Result<i32> {
        self.0.ord_to_doc(ord)
    }
    fn vector_value(&self, ord: i32) -> Result<Vec<u8>> {
        self.0.vector_value(ord)
    }
}

impl LeafFilter for Liar {
    fn wrap_terms<'a>(
        &'a self,
        field: &str,
        terms: Box<dyn Terms + 'a>,
    ) -> Result<Box<dyn Terms + 'a>> {
        if field == "body" {
            Ok(Box::new(LyingTerms(terms, self.lie)))
        } else {
            Ok(terms)
        }
    }
    fn wrap_numeric<'a>(
        &'a self,
        _field: &str,
        values: Box<dyn NumericDocValues + 'a>,
    ) -> Result<Box<dyn NumericDocValues + 'a>> {
        if !matches!(self.lie, Lie::DriftingNumeric) {
            return Ok(values);
        }
        let n = self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Shifted(
            values,
            i64::try_from(n % 2).unwrap(),
            false,
        )))
    }
    fn wrap_norms<'a>(
        &'a self,
        _field: &str,
        values: Box<dyn NumericDocValues + 'a>,
    ) -> Result<Box<dyn NumericDocValues + 'a>> {
        Ok(Box::new(Shifted(
            values,
            0,
            matches!(self.lie, Lie::ZeroNorms),
        )))
    }
    fn wrap_points<'a>(
        &'a self,
        _field: &str,
        values: Box<dyn PointValues + 'a>,
    ) -> Result<Box<dyn PointValues + 'a>> {
        Ok(Box::new(LyingPoints(values, self.lie)))
    }
    fn wrap_float_vectors<'a>(
        &'a self,
        _field: &str,
        values: Box<dyn FloatVectorValues + 'a>,
    ) -> Result<Box<dyn FloatVectorValues + 'a>> {
        if matches!(self.lie, Lie::VectorDimension) {
            Ok(Box::new(WideFloats(values)))
        } else {
            Ok(values)
        }
    }
    fn wrap_byte_vectors<'a>(
        &'a self,
        _field: &str,
        values: Box<dyn ByteVectorValues + 'a>,
    ) -> Result<Box<dyn ByteVectorValues + 'a>> {
        if matches!(self.lie, Lie::ByteVectorDimension) {
            Ok(Box::new(WideBytes(values)))
        } else {
            Ok(values)
        }
    }
    fn live_docs<'a>(&'a self, inner: Option<&'a FixedBitSet>) -> Option<&'a FixedBitSet> {
        if matches!(self.lie, Lie::ShortLiveDocs) {
            Some(&self.live)
        } else {
            inner
        }
    }
}

#[test]
fn lying_views_fail_with_lucenes_messages() {
    let (_dir, reader) = open();
    let inner: Arc<dyn LeafReader> = Arc::new(reader.segment_readers()[0].clone());
    let mut live = FixedBitSet::new(3);
    live.set(0);
    for (lie, message) in [
        (Lie::NoTerms, "minTerm is non-null"),
        (Lie::RepeatedTerm, "terms out of order"),
        (Lie::WrongOrdinal, "ord mismatch"),
        (Lie::NoDocuments, "docfreq: 0"),
        (Lie::WrongDocFreq, "!= tot docs"),
        (Lie::ZeroTotal, "totalTermFreq: 0"),
        (Lie::WrongTotal, "!= recomputed totalTermFreq"),
        (Lie::SeekFails, "seek to last term"),
        (Lie::SeekWrongTerm, "seeked to the wrong term"),
        (Lie::SeekChangesFreq, "docFreq for last term"),
        (Lie::ZeroFreq, "freq 0"),
        (Lie::DocPastEnd, ">= maxDoc"),
        (Lie::DuplicateDoc, "<= lastDoc"),
        (Lie::BulkSkipped, "not found by PostingsEnum"),
        (Lie::BulkDoc, "as next doc"),
        (Lie::BulkFreq, "as term freq"),
        (Lie::BadPosition, "pos -1"),
        (Lie::HugePosition, "MAX_POSITION"),
        (Lie::PositionRewind, "< lastPos"),
        (Lie::StartNegative, "startOffset -1"),
        (Lie::StartRewind, "< lastStartOffset"),
        (Lie::EndNegative, "endOffset -1"),
        (Lie::InvertedOffsets, "< startOffset"),
        (Lie::AdvanceRewind, "< lastPosition"),
        (Lie::AdvanceZero, "termFreq 0"),
        (Lie::AdvanceNegative, "position -1"),
        (Lie::ImpactsDoc, "Wrong next doc"),
        (Lie::ImpactsFreq, "Wrong freq"),
        (Lie::MissingBounds, "minTerm=null"),
        (Lie::SumDocFreq, "!= recomputed sumDocFreq"),
        (Lie::SumTotalTermFreq, "!= recomputed sumTotalTermFreq"),
        (Lie::DocCount, "docCount > maxDoc"),
        (Lie::DocCountLow, "> docCount="),
        (Lie::Size, "termCount mismatch"),
        (Lie::HasFreqs, "should have hasFreqs=true but got false"),
        (Lie::NoMin, "has null minTerm but non-null maxTerm"),
        (Lie::NoMax, "has non-null minTerm but null maxTerm"),
        (Lie::MinAfterTerms, "invalid term"),
        (Lie::MaxBeforeTerms, "invalid term"),
        (Lie::DriftingNumeric, "report different values"),
        (Lie::ZeroNorms, "its norm value is 0"),
        (Lie::ShortLiveDocs, "!= maxDoc"),
        (Lie::PointSize, "claims to have size="),
        (Lie::PointDocCount, "claims to have docCount="),
        (Lie::PointDims, "but FieldInfo says"),
        (Lie::VectorDimension, "has vector values of dimension"),
        (Lie::ByteVectorDimension, "has vector values of dimension"),
    ] {
        let liar = Liar {
            lie,
            calls: AtomicUsize::new(0),
            live: live.clone(),
        };
        let view = FilterLeafReader::new(inner.clone(), Box::new(liar));

        // Isolate the metadata mismatch from errors reading the sparse vectors.
        if matches!(lie, Lie::VectorDimension | Lie::ByteVectorDimension) {
            let floats = view.float_vector_values("fv").unwrap().unwrap();
            let bytes = view.byte_vector_values("bv").unwrap().unwrap();
            assert_eq!(floats.size(), bytes.size());
            assert_eq!(floats.ord_to_doc(0).unwrap(), 1);
            assert_eq!(bytes.ord_to_doc(0).unwrap(), 1);
            assert_eq!(floats.vector_value(0).unwrap(), [1.0, 1.0, -1.0]);
            assert_eq!(bytes.vector_value(0).unwrap(), [1, 2, 1]);
        }
        let Err(e) = check_leaf_reader(&view, true) else {
            panic!("undetected: {lie:?}")
        };
        assert!(e.contains(message), "{lie:?}: {e}");
    }
}

/// Indexes Lucene itself wrote -- postings with positions and offsets,
/// term vectors, every doc-values type, points, vectors -- pass.
#[test]
fn lucene_written_indexes_pass() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data");
    for name in [
        "document_fields/index",
        "doc_values_index",
        "points_index",
        "term_vectors_index",
        "vectors_index",
        "geo_points/index",
        "highlight/tvindex",
    ] {
        let dir = lucene_store::FsDirectory::open(data.join(name));
        let reader = DirectoryReader::open(&dir).unwrap();
        check_reader(&reader).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// A field whose dictionary or value stream is inconsistent. The same
/// iterator can be reached through next_doc or advance_exact, so errors
/// that affect only one access path are observable.
#[derive(Clone, Copy, Debug)]
enum Fault {
    MissingExact,
    Drift,
    ShortCount,
    Empty,
    Negative,
    Overflow,
    OutOfOrder,
    Hole,
    ExtraTerm,
    DuplicateTerm,
}
struct BadValues {
    fault: Fault,
    doc: i32,
    exact: bool,
    previous: Option<i64>,
}
impl BadValues {
    fn new(fault: Fault) -> Self {
        Self {
            fault,
            doc: -1,
            exact: false,
            previous: None,
        }
    }
    fn count(&self) -> i32 {
        match self.fault {
            Fault::Empty => 0,
            Fault::ShortCount if self.exact => 1,
            _ => 2,
        }
    }
    fn value(&mut self) -> i64 {
        let n = match self.previous {
            None => i64::from(matches!(self.fault, Fault::Drift) && self.exact),
            Some(_) => match self.fault {
                Fault::OutOfOrder => -1,
                Fault::Overflow => 4,
                Fault::Hole => 2,
                _ => 1,
            },
        };
        self.previous = Some(n);
        n
    }
    fn dictionary_size(&self) -> i32 {
        if matches!(self.fault, Fault::Hole | Fault::ExtraTerm) {
            3
        } else {
            2
        }
    }
    fn term(&self, ord: i64) -> Vec<u8> {
        if matches!(self.fault, Fault::DuplicateTerm) {
            vec![0]
        } else {
            vec![ord as u8]
        }
    }
}
impl DocIdSetIterator for BadValues {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc + 1)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.previous = None;
        self.doc = if target < 2 {
            target
        } else {
            lucene_search::reader::NO_MORE_DOCS
        };
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        2
    }
}
impl DocValuesIterator for BadValues {
    fn advance_exact(&mut self, target: i32) -> Result<bool> {
        self.exact = true;
        self.advance(target)?;
        Ok(!matches!(self.fault, Fault::MissingExact))
    }
}
use lucene_search::reader::{
    BinaryDocValues, SortedDocValues, SortedNumericDocValues, SortedSetDocValues,
};
impl BinaryDocValues for BadValues {
    fn binary_value(&self) -> &[u8] {
        if self.exact {
            b"second"
        } else {
            b"first"
        }
    }
}
impl SortedDocValues for BadValues {
    fn ord_value(&self) -> i32 {
        match self.fault {
            Fault::Negative => -1,
            Fault::Overflow => 3,
            Fault::Drift if self.exact => 1,
            Fault::Hole => self.doc * 2,
            _ => self.doc,
        }
    }
    fn lookup_ord(&mut self, ord: i32) -> Result<Vec<u8>> {
        Ok(self.term(i64::from(ord)))
    }
    fn value_count(&self) -> i32 {
        self.dictionary_size()
    }
}
impl SortedSetDocValues for BadValues {
    fn doc_value_count(&self) -> i32 {
        self.count()
    }
    fn next_ord(&mut self) -> Result<i64> {
        Ok(self.value())
    }
    fn lookup_ord(&mut self, ord: i64) -> Result<Vec<u8>> {
        Ok(self.term(ord))
    }
    fn value_count(&self) -> i64 {
        i64::from(self.dictionary_size())
    }
}
impl SortedNumericDocValues for BadValues {
    fn doc_value_count(&self) -> i32 {
        self.count()
    }
    fn next_value(&mut self) -> Result<i64> {
        Ok(self.value())
    }
}

struct BrokenColumn(&'static str, Fault);
macro_rules! wrap_bad_column {
    ($name:ident,$ty:ident) => {
        fn $name<'a>(&'a self, field: &str, inner: Box<dyn $ty + 'a>) -> Result<Box<dyn $ty + 'a>> {
            if field == self.0 {
                Ok(Box::new(BadValues::new(self.1)))
            } else {
                Ok(inner)
            }
        }
    };
}
impl LeafFilter for BrokenColumn {
    wrap_bad_column!(wrap_binary, BinaryDocValues);
    wrap_bad_column!(wrap_sorted, SortedDocValues);
    wrap_bad_column!(wrap_sorted_set, SortedSetDocValues);
    wrap_bad_column!(wrap_sorted_numeric, SortedNumericDocValues);
}
#[test]
fn the_checker_detects_invalid_dictionaries_and_disagreeing_access_paths() {
    let (_dir, reader) = open();
    let leaf = Arc::new(reader.segment_readers()[0].clone());
    for (fields, fault, reason) in [
        (
            &["s", "sn", "ss", "b"][..],
            Fault::MissingExact,
            "advanceExact did not find",
        ),
        (&["s", "sn", "ss", "b"], Fault::Drift, "different"),
        (&["s", "ss"], Fault::Hole, "holes in its ords"),
        (&["s", "ss"], Fault::Overflow, "ord out of bounds"),
        (&["s", "ss"], Fault::ExtraTerm, "wrong maxOrd"),
        (&["s", "ss"], Fault::DuplicateTerm, "ords out of order"),
        (&["s"], Fault::Negative, "-1 ord"),
        (&["sn", "ss"], Fault::Empty, "docValueCount=0"),
        (&["sn", "ss"], Fault::ShortCount, "different value count"),
        (&["sn", "ss"], Fault::OutOfOrder, "out of order"),
    ] {
        for &field in fields {
            let view = FilterLeafReader::new(leaf.clone(), Box::new(BrokenColumn(field, fault)));
            let error = check_leaf_reader(&view, false).unwrap_err();
            assert!(error.contains(reason), "{field}/{fault:?}: {error}");
        }
    }
}

struct BadVector(fn(&mut lucene_search::reader::TermVectorsDocument));
impl LeafFilter for BadVector {
    fn term_vectors(
        &self,
        inner: &dyn LeafReader,
        doc: i32,
    ) -> Result<Option<lucene_search::reader::TermVectorsDocument>> {
        let mut vectors = inner.term_vectors(doc)?.unwrap();
        (self.0)(&mut vectors);
        Ok(Some(vectors))
    }
}

#[test]
fn term_vector_metadata_and_contents_must_agree_with_postings() {
    let (_dir, reader) = open();
    let leaf = Arc::new(reader.segment_readers()[0].clone());
    let id = leaf.field_infos().field_by_name("id").unwrap().number;
    for (edit, reason) in [
        (
            BadVector(|v| v.fields[0].field_number = i32::MAX),
            "not in the field infos",
        ),
        (
            BadVector(|v| v.fields[0].terms.reverse()),
            "terms out of order",
        ),
        (BadVector(|v| v.fields[0].terms[0].freq = 0), "termFreq 0"),
        (
            BadVector(|v| v.fields[0].terms[0].positions = Some(vec![-1])),
            "positions out of order",
        ),
        (
            BadVector(|v| v.fields[0].terms[0].term = b"absent".to_vec()),
            "does not exist",
        ),
        (
            BadVector(|v| v.fields[0].terms[0].term = b"tail1".to_vec()),
            "not found in postings",
        ),
        (
            BadVector(|v| v.fields[0].terms[0].freq += 1),
            "differs from postings freq",
        ),
        (
            BadVector(|v| v.fields[0].terms[0].positions = Some(vec![99])),
            "differs from postings pos",
        ),
        (
            BadVector(|v| v.fields[0].terms[0].start_offsets = Some(vec![99])),
            "differ from postings offsets",
        ),
    ] {
        let view = FilterLeafReader::new(leaf.clone(), Box::new(edit));
        let error = check_leaf_reader(&view, reason != "terms out of order").unwrap_err();
        assert!(error.contains(reason), "{reason}: {error}");
    }
    assert_eq!(id, 0);
    let view = FilterLeafReader::new(leaf, Box::new(BadVector(|v| v.fields[0].field_number = 0)));
    assert!(check_leaf_reader(&view, false)
        .unwrap_err()
        .contains("storeTermVector=false"));
}
