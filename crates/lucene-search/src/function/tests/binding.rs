//! What a source needs of the searcher, asked for from everywhere a source is
//! read, and the values it then gives.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lucene_index::document::{self as d, Document, IndexableField, Store};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

use super::super::index_reader_functions as reader_functions;
use super::super::valuesource::*;
use super::super::*;
use crate::directory_reader::DirectoryReader;
use crate::extended_query::{CombinedFieldQuery, ExtendedQuery};
use crate::index_searcher::{IndexSearcher, SegmentNorms};
use crate::query::{BooleanQuery, BoostQuery, Clause, MatchAllDocsQuery};
use crate::rescorer::{DoubleValuesSourceRescorer, RescoreTopNQuery, Rescorer};
use crate::values_source::{self as dvs, ValuesContext};

fn index(docs: Vec<Vec<Box<dyn IndexableField>>>) -> (TempDir, DirectoryReader) {
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let tmp = TempDir::new("function-binding");
    let dir = FsDirectory::open(tmp.path());
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    for fields in docs {
        let mut doc = Document::new();
        for f in fields {
            doc.add_boxed(f);
        }
        w.add_fields_document(&doc).unwrap();
    }
    w.commit().unwrap();
    drop(w);
    let reader = DirectoryReader::open(&dir).unwrap();
    (tmp, reader)
}

fn with_searcher<R>(reader: &DirectoryReader, f: impl FnOnce(&IndexSearcher<'_, '_>) -> R) -> R {
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let fields = ["a", "b"].map(String::from);
    let owned = reader.field_norms_by_field(&fields).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    f(&IndexSearcher::new(&segments, &norms).unwrap())
}

fn search(reader: &DirectoryReader, q: impl Into<Clause>) -> Result<Vec<(i32, f32)>> {
    let q = BooleanQuery::new().with_must([q.into()]);
    with_searcher(reader, |s| {
        let top = s.search(&q, 10)?;
        Ok(top.score_docs.iter().map(|h| (h.doc, h.score)).collect())
    })
}

fn all() -> Clause {
    Clause::MatchAllDocs(MatchAllDocsQuery::new(0))
}

fn numeric(name: &str, v: i64) -> Box<dyn IndexableField> {
    Box::new(d::NumericDocValuesField::new(name, v))
}

fn keyword(name: &str, v: &str) -> Box<dyn IndexableField> {
    Box::new(d::StringField::new(name, v, Store::No))
}

fn one_doc() -> (TempDir, DirectoryReader) {
    index(vec![vec![keyword("f", "x"), numeric("n", 3)]])
}

#[test]
fn a_values_source_comes_back_from_a_value_source_as_it_went_in() {
    let (_t, reader) = index(vec![
        vec![keyword("id", "0")],
        vec![keyword("id", "1"), numeric("x", 0)],
        vec![keyword("id", "2"), numeric("x", 5)],
    ]);
    let source = as_double_values_source(from_double_values_source(dvs::from_long_field("x")));
    let zero = FunctionMatchQuery::new(source, Arc::new(|v| v == 0.0));
    // The document without a value has no zero.
    let docs: Vec<i32> = search(&reader, zero).unwrap().iter().map(|h| h.0).collect();
    assert_eq!(docs, [1]);
}

#[test]
fn a_boost_by_the_score_reads_the_documents_score() {
    let (_t, reader) = one_doc();
    let scored = FunctionScoreQuery::new(all(), dvs::constant(3.0));
    let q = FunctionScoreQuery::boost_by_value(Clause::from(scored), dvs::scores());
    assert_eq!(search(&reader, q).unwrap(), [(0, 9.0)]);
}

#[test]
fn a_sort_by_a_reader_statistic_sorts_by_its_value() {
    let (_t, reader) = one_doc();
    let sort = [dvs::long_sort_field(
        reader_functions::sum_total_term_freq("f"),
        false,
        0,
    )];
    with_searcher(&reader, |s| {
        let sort = crate::top_field::rewrite_sort(&sort, &ValuesContext::new(s)).unwrap();
        let q = BooleanQuery::new().with_must([all()]);
        let top = s
            .search_sorted(reader.segment_readers(), &q, 1, &sort, None)
            .unwrap();
        assert_eq!(top.hits[0].values[0], 1);
    });
}

#[test]
fn a_rescore_by_a_reader_statistic_reads_its_value() {
    let (_t, reader) = one_doc();
    let inner = BooleanQuery::new().with_must([all()]);
    let q = RescoreTopNQuery::new(inner.clone(), reader_functions::max_doc(), 1).unwrap();
    assert_eq!(search(&reader, q).unwrap(), [(0, 1.0)]);

    let rescorer = DoubleValuesSourceRescorer::new(
        reader_functions::max_doc(),
        Arc::new(|first, _, v| first + v as f32),
    );
    with_searcher(&reader, |s| {
        let ctx = ValuesContext::new(s);
        let first = s.search(&inner, 1).unwrap();
        let top = rescorer.rescore(&ctx, &first, 1).unwrap();
        assert_eq!(top.score_docs[0].score, 2.0);
        let explained = s.explain(&inner, 0).unwrap();
        let explained = rescorer.explain(&ctx, &explained, 0).unwrap();
        assert_eq!(explained.value, 2.0);
    });
}

#[test]
fn a_rescore_inside_a_source_is_rewritten_for_the_searcher() {
    let (_t, reader) = one_doc();
    let inner = BooleanQuery::new().with_must([all()]);
    let top_n = Clause::from(RescoreTopNQuery::new(inner, dvs::constant(7.0), 1).unwrap());
    let function = FunctionQuery::new(Arc::new(QueryValueSource::new(top_n.clone(), 0.0)));
    assert_eq!(search(&reader, function).unwrap(), [(0, 7.0)]);
    // Under another source, which does not know of it.
    let sum = SumFloatFunction::new(vec![
        Arc::new(QueryValueSource::new(top_n.clone(), 0.0)),
        Arc::new(ConstValueSource::new(1.0)),
    ]);
    assert_eq!(
        search(&reader, FunctionQuery::new(Arc::new(sum))).unwrap(),
        [(0, 8.0)]
    );
    let scored = FunctionScoreQuery::new(all(), dvs::from_clause(top_n.clone()));
    assert_eq!(search(&reader, scored).unwrap(), [(0, 7.0)]);
    let sort = [sort_field(
        Arc::new(QueryValueSource::new(top_n, 0.0)),
        true,
    )];
    with_searcher(&reader, |s| {
        let sort = crate::top_field::rewrite_sort(&sort, &ValuesContext::new(s)).unwrap();
        let q = BooleanQuery::new().with_must([all()]);
        let top = s
            .search_sorted(reader.segment_readers(), &q, 1, &sort, None)
            .unwrap();
        assert_eq!(top.hits[0].doc, 0);
    });
}

#[test]
fn a_range_map_prepares_what_it_maps_to() {
    let (_t, reader) = one_doc();
    let two = || Arc::new(ConstValueSource::new(2.0));
    let scale = || Arc::new(ScaleFloatFunction::new(two(), 5.0, 10.0));
    let map = |x: f32, target, default| {
        let source = Arc::new(ConstValueSource::new(x));
        let q = RangeMapFloatFunction::new(source, 0.0, 2.0, target, default);
        search(&reader, FunctionQuery::new(Arc::new(q))).unwrap()
    };
    assert_eq!(map(1.0, scale(), None), [(0, 5.0)]);
    assert_eq!(map(3.0, two(), Some(scale())), [(0, 5.0)]);
    assert_eq!(
        map(3.0, two(), Some(Arc::new(MaxDocValueSource::new()))),
        [(0, 1.0)]
    );
}

#[test]
fn a_field_without_vectors_has_no_similarity() {
    let euclidean = lucene_codecs::field_infos::VectorSimilarityFunction::Euclidean;
    let (_t, reader) = index(vec![vec![
        keyword("f", "x"),
        Box::new(d::KnnFloatVectorField::new("v", vec![1.0], euclidean).unwrap()),
    ]]);
    with_searcher(&reader, |s| {
        let ctx = ValuesContext::new(s);
        for source in [
            dvs::float_vector_similarity("f", vec![1.0]),
            dvs::byte_vector_similarity("f", vec![1]),
        ] {
            let mut values = source.get_values(&ctx, 0, None).unwrap();
            assert!(!values.advance_exact(0).unwrap());
        }
        // Vectors of the other encoding are still refused.
        assert!(dvs::byte_vector_similarity("v", vec![1])
            .get_values(&ctx, 0, None)
            .is_err());
    });
}

#[test]
fn a_field_without_doc_values_is_refused_and_an_absent_one_is_empty() {
    let (_t, reader) = one_doc();
    with_searcher(&reader, |s| {
        let ctx = ValuesContext::new(s);
        let double = |f| dvs::from_double_field(f).get_values(&ctx, 0, None);
        let long = |f| dvs::long_from_long_field(f).get_values(&ctx, 0, None);
        assert!(double("f").is_err());
        assert!(long("f").is_err());
        assert!(!double("none").unwrap().advance_exact(0).unwrap());
        assert!(!long("none").unwrap().advance_exact(0).unwrap());
    });
    let prefix = |field: &str| {
        search(
            &reader,
            crate::extended_query::MultiTermQuery {
                source: crate::extended_query::MultiTermSource::Prefix(crate::PrefixQuery::new(
                    field, "a",
                )),
                rewrite: crate::extended_query::RewriteMethod::DocValues,
            },
        )
    };
    assert!(prefix("n").is_err());
    assert_eq!(prefix("none").unwrap(), []);
}

#[test]
fn a_field_of_a_live_segment_counts_its_terms_that_were_not_encoded() {
    let sum = || -> Arc<dyn ValueSource> { Arc::new(SumTotalTermFreqValueSource::new("f")) };
    let q = |s: Arc<dyn ValueSource>| {
        BooleanQuery::new().with_must([Clause::from(FunctionRangeQuery::new(
            s,
            Some("1"),
            Some("1"),
            true,
            true,
        ))])
    };
    let (_t, reader) = one_doc();
    let expected = with_searcher(&reader, |s| s.count(&q(sum())).unwrap());
    assert_eq!(expected, 1);
    let opened = reader.open_segments().unwrap();
    let mut segments = opened.as_open_segments();
    // The same segment as a writer's buffer gives it for a query that names
    // no term of `f`.
    let empty = lucene_codecs::blocktree::BlockTreeFields::empty();
    let stats = HashMap::from([("f".to_string(), [1i64; 4])]);
    segments[0].fields = &empty;
    segments[0].termless = Some(&stats);
    let norms: Vec<SegmentNorms<'_, '_>> = vec![None];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    assert_eq!(searcher.count(&q(sum())).unwrap(), 1);
}

#[test]
fn floating_bounds_follow_javas_grammar() {
    let double = |s: &str| parse_java_double(s).ok().map(f64::to_bits);
    let float = |s: &str| parse_java_float(s).ok().map(f32::to_bits);
    for (s, v) in [
        ("0x1p0", 1.0),
        ("-0x1.8P+1", -3.0),
        ("0x.8p0", 0.5),
        ("0xAp-1d", 5.0),
        ("0x1p-1074", f64::from_bits(1)),
        ("0x1p-1075", 0.0),
        ("0x1.8p-1075", f64::from_bits(1)),
        ("0x1.fffffffffffff7p1023", f64::MAX),
        ("0x1p1024", f64::INFINITY),
        // Half to even, and just above half.
        ("0x1.00000000000008p0", 1.0),
        ("0x1.000000000000080000000001p0", 1.0 + f64::EPSILON),
        ("0x0p99999999999999999999", 0.0),
        ("1e-3", 1e-3),
    ] {
        assert_eq!(double(s), Some(v.to_bits()), "{s}");
    }
    for (s, v) in [
        ("0x1.000001p0f", 1.0),
        ("0x1.0000011p0", 1.0 + f32::EPSILON),
        ("0x1p-149", f32::from_bits(1)),
        ("0x1p128", f32::INFINITY),
    ] {
        assert_eq!(float(s), Some(v.to_bits()), "{s}");
    }
    for s in [
        "--1",
        "+-1",
        "-+1",
        "0x1",
        "0xp0",
        "0x.p0",
        "0x1p",
        "0x1pz",
        "0x1.2.3p0",
        "0xgp0",
    ] {
        assert_eq!((double(s), float(s)), (None, None), "{s}");
    }
}

#[test]
fn a_boost_java_refuses_is_refused_by_the_search() {
    let (_t, reader) = one_doc();
    let boost = |inner: Clause, b: f32| Clause::Boost(Box::new(BoostQuery::new(inner, b)));
    for bad in [-1.0, -0.0, f32::NAN, f32::INFINITY] {
        assert!(search(&reader, boost(all(), bad)).is_err(), "{bad}");
        // Not hidden by a product, which two negatives make positive.
        let nested = boost(boost(all(), bad), bad);
        assert!(search(&reader, nested).is_err(), "{bad} twice");
    }
    // Two finite boosts whose product is not.
    let term = Clause::Term(crate::query::TermQuery::new("f", "x"));
    assert!(search(&reader, boost(boost(term.clone(), 1e30), 1e30)).is_err());
    assert_eq!(search(&reader, boost(all(), 0.0)).unwrap(), [(0, 0.0)]);
    assert_eq!(
        search(&reader, boost(boost(all(), 2.0), 3.0)).unwrap(),
        [(0, 6.0)]
    );
}

fn text(name: &str, v: &str) -> Box<dyn IndexableField> {
    Box::new(d::TextField::new(name, v, Store::No))
}

fn combined(fields: &[&str]) -> Clause {
    let fields = fields.iter().map(|f| (*f, 1.0));
    let q = CombinedFieldQuery::new("x", fields).unwrap();
    Clause::Extended(Box::new(ExtendedQuery::CombinedField(q)))
}

#[test]
fn combined_fields_agree_on_having_norms() {
    let (_t, reader) = index(vec![vec![text("a", "x"), keyword("b", "x")]]);
    let refused = search(&reader, combined(&["a", "b"])).unwrap_err();
    assert!(refused.to_string().contains("consistent"), "{refused}");
    // The leaf's own check, where no score asks for the reader's statistics.
    let filter = BooleanQuery::new().with_filter([combined(&["a", "b"])]);
    assert!(with_searcher(&reader, |s| s.search(&filter, 10).map(|_| ())).is_err());
    // A field no document has takes no side.
    assert_eq!(
        search(&reader, combined(&["a", "absent"])).unwrap().len(),
        1
    );
    assert_eq!(
        search(&reader, combined(&["b", "absent"])).unwrap().len(),
        1
    );
}

#[test]
fn combined_fields_without_norms_score_at_norm_one() {
    let doc = || vec![keyword("a", "x"), keyword("b", "x")];
    let (_t, reader) = index(vec![doc(), doc()]);
    let hits = search(&reader, combined(&["a", "b"])).unwrap();
    // Two documents of average length 2, both with the term twice, at length 1.
    let idf = (1.0f64 + 0.5 / 2.5).ln();
    let want = idf * 2.0 / (2.0 + 1.2 * (0.25 + 0.75 * 0.5));
    for (_, score) in &hits {
        assert!((f64::from(*score) - want).abs() < 1e-6, "{score} {want}");
    }
    assert_eq!(hits.len(), 2);
}

/// Reads `1 + doc % 7`, and counts how often.
struct Counted(Arc<AtomicUsize>, bool);

struct CountedValues(Arc<AtomicUsize>, bool, i32);

impl dvs::DoubleValues for CountedValues {
    fn advance_exact(&mut self, doc: i32) -> Result<bool> {
        self.2 = doc;
        Ok(true)
    }
    fn double_value(&mut self) -> Result<f64> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(f64::from(1 + self.2 % 7))
    }
    fn batch_capable(&self) -> bool {
        self.1
    }
}

impl dvs::DoubleValuesSource for Counted {
    fn get_values<'c>(
        &self,
        _ctx: &ValuesContext<'c>,
        _leaf: usize,
        _scores: Option<dvs::BoxDoubleValues<'c>>,
    ) -> Result<dvs::BoxDoubleValues<'c>> {
        Ok(Box::new(CountedValues(Arc::clone(&self.0), self.1, -1)))
    }
    fn needs_scores(&self) -> bool {
        false
    }
    fn is_cacheable(&self, _ctx: &ValuesContext<'_>, _leaf: usize) -> bool {
        false
    }
    fn describe(&self) -> String {
        "counted".into()
    }
}

#[test]
fn a_filtered_disjunction_reads_values_of_the_documents_it_keeps() {
    let doc = |i: usize| vec![keyword("f", if i % 1000 == 0 { "kept" } else { "other" })];
    let (_t, reader) = index((0..12_000).map(doc).collect());
    for batches in [false, true] {
        let reads = Arc::new(AtomicUsize::new(0));
        let leg = || {
            let source = Arc::new(Counted(Arc::clone(&reads), batches));
            Clause::Extended(Box::new(ExtendedQuery::FunctionScore(
                FunctionScoreQuery::new(all(), source),
            )))
        };
        let q = BooleanQuery::new()
            .with_filter([Clause::Term(crate::query::TermQuery::new("f", "kept"))])
            .with_should([leg(), leg()])
            .with_minimum_should_match(1);
        let hits = with_searcher(&reader, |s| s.search(&q, 20)).unwrap();
        assert_eq!(hits.score_docs.len(), 12);
        for h in &hits.score_docs {
            assert_eq!(h.score, 2.0 * (1 + h.doc % 7) as f32);
        }
        assert_eq!(reads.load(Ordering::Relaxed), 24, "batches: {batches}");
    }
}
