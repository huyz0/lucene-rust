//! Clauses that print alike but are not equal, in one boolean query: each must
//! keep its own say, whichever comes first.

use std::sync::Arc;

use lucene_index::document::{self as d, Document, IndexableField, Store};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

use crate::directory_reader::DirectoryReader;
use crate::extended_query::ExtendedQuery;
use crate::function::index_reader_functions as reader_functions;
use crate::function::valuesource::*;
use crate::function::{
    FunctionMatchQuery, FunctionQuery, FunctionRangeQuery, FunctionScoreQuery, ValueSource,
};
use crate::identity::Identity;
use crate::index_searcher::{IndexSearcher, SegmentNorms};
use crate::query::{BooleanQuery, Clause, MatchAllDocsQuery, TermQuery};
use crate::values_source::{self as dvs, DoubleValuesSource};

fn index(docs: Vec<Vec<Box<dyn IndexableField>>>) -> (TempDir, DirectoryReader) {
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let tmp = TempDir::new("source-identity");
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

/// The hits (document, score) of `q`'s search.
fn hits(reader: &DirectoryReader, q: &BooleanQuery) -> Vec<(i32, f32)> {
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let fields: Vec<String> = reader.segment_readers()[0]
        .field_infos()
        .fields
        .iter()
        .map(|f| f.name.clone())
        .collect();
    let owned = reader.field_norms_by_field(&fields).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let top = searcher.search(q, 10).unwrap();
    assert_eq!(
        searcher.count(q).unwrap(),
        top.score_docs.len() as u64,
        "{q:?}"
    );
    top.score_docs.iter().map(|h| (h.doc, h.score)).collect()
}

/// `a` and `b` both required, in either order: no document has both.
fn never_both(reader: &DirectoryReader, a: impl Into<Clause>, b: impl Into<Clause>) {
    let (a, b) = (a.into(), b.into());
    for q in [[a.clone(), b.clone()], [b, a]] {
        let q = BooleanQuery::new().with_must(q);
        assert_eq!(hits(reader, &q), [], "{q:?}");
    }
}

fn numeric(name: &str, v: i64) -> Box<dyn IndexableField> {
    Box::new(d::NumericDocValuesField::new(name, v))
}

fn all() -> Clause {
    Clause::MatchAllDocs(MatchAllDocsQuery::new(0))
}

fn between(source: Arc<dyn ValueSource>, lower: &str, upper: &str) -> FunctionRangeQuery {
    FunctionRangeQuery::new(source, Some(lower), Some(upper), true, true)
}

#[test]
fn coverings_of_other_predicates() {
    let (_t, reader) = index(vec![vec![numeric("m", 1)]]);
    let covering = |accept: bool| {
        let one = FunctionMatchQuery::new(dvs::constant(1.0), Arc::new(move |_| accept));
        let min = dvs::long_from_long_field("m");
        let q = crate::sandbox::search::covering::CoveringQuery::new([one.into()], min).unwrap();
        Clause::Extended(Box::new(ExtendedQuery::Covering(q)))
    };
    let q = BooleanQuery::new().with_must([covering(true)]);
    assert_eq!(hits(&reader, &q).len(), 1);
    never_both(&reader, covering(true), covering(false));
}

#[test]
fn statistics_of_other_terms() {
    let (_t, reader) = index(vec![vec![Box::new(d::StringField::new(
        "a",
        "b:c",
        Store::No,
    ))]]);
    let accept: Arc<dyn Fn(f64) -> bool + Send + Sync> = Arc::new(|x| x > 0.5);
    let positive = |s: Arc<dyn DoubleValuesSource>| FunctionMatchQuery::new(s, accept.clone());
    never_both(
        &reader,
        positive(reader_functions::doc_freq("a", b"b:c")),
        positive(reader_functions::doc_freq("a:b", b"c")),
    );
    // Terms that are no UTF-8 decode to the same text.
    let (_t, reader) = index(vec![vec![Box::new(d::StringField::from_bytes(
        "a",
        vec![0xff],
        Store::No,
    ))]]);
    never_both(
        &reader,
        positive(reader_functions::total_term_freq("a", &[0xff])),
        positive(reader_functions::total_term_freq("a", &[0xfe])),
    );
}

#[test]
fn vector_functions_of_other_operands() {
    let between = "), ByteKnnVectorFieldSource(";
    let names = [
        "a".to_string(),
        format!("b{between}c"),
        format!("a{between}b"),
        "c".to_string(),
    ];
    // The operand pairs' vectors: (0,0) and (0,3), then (0,1) and (0,0).
    let docs = [[0u8, 0, 0, 3], [0, 1, 0, 0]].map(|values| {
        std::iter::zip(&names, values)
            .map(|(n, v)| -> Box<dyn IndexableField> {
                let euclidean = lucene_codecs::field_infos::VectorSimilarityFunction::Euclidean;
                Box::new(d::KnnByteVectorField::new(n.clone(), vec![v], euclidean).unwrap())
            })
            .collect()
    });
    let (_t, reader) = index(docs.into());
    let score = |x: usize, y: usize| {
        let field = |i: usize| Arc::new(ByteKnnVectorFieldSource::new(names[i].clone()));
        Clause::from(FunctionQuery::new(Arc::new(
            ByteVectorSimilarityFunction::new(
                lucene_codecs::field_infos::VectorSimilarityFunction::Euclidean,
                field(x),
                field(y),
            ),
        )))
    };
    for q in [[score(0, 1), score(2, 3)], [score(2, 3), score(0, 1)]] {
        let got = hits(&reader, &BooleanQuery::new().with_must(q));
        assert_eq!(got[0], (1, 1.5));
        assert_eq!(got[1].0, 0);
        assert!((got[1].1 - 1.1).abs() < 1e-6, "{got:?}");
    }
}

#[test]
fn decoders_of_one_field() {
    let (_t, reader) = index(vec![vec![numeric("v", 1)]]);
    let scored = |s| Clause::from(FunctionScoreQuery::new(all(), s));
    let long = scored(dvs::from_long_field("v"));
    // The bits of 1 are a double that rounds to the float zero.
    let double = scored(dvs::from_double_field("v"));
    for should in [[long.clone(), double.clone()], [double, long]] {
        let q = BooleanQuery {
            should: should.into(),
            minimum_should_match: 1,
            ..Default::default()
        };
        assert_eq!(hits(&reader, &q), [(0, 1.0)]);
    }
}

#[test]
fn ranges_over_other_sources() {
    let (_t, reader) = index(vec![vec![
        numeric("f", 1),
        Box::new(d::StringField::new("body", "a", Store::No)),
    ]]);
    // A float constant reads the lower bound as 1, a double one does not.
    never_both(
        &reader,
        between(Arc::new(ConstValueSource::new(1.0)), "1.00000001", "2"),
        between(
            Arc::new(DoubleConstValueSource::new(1.0)),
            "1.00000001",
            "2",
        ),
    );
    let freq = |indexed: &str| {
        let s = TermFreqValueSource::new("body", "shown", "body", indexed);
        between(Arc::new(s), "1", "1")
    };
    never_both(&reader, freq("a"), freq("b"));
    // The inner queries leave their bounds out of their text.
    let inner = |v: i64| {
        let q = crate::extended_query::NumericDocValuesRangeQuery::new("f", v, v);
        between(
            Arc::new(QueryValueSource::new(Clause::from(q), 0.0)),
            "1",
            "1",
        )
    };
    never_both(&reader, inner(1), inner(2));
}

#[test]
fn span_queries_of_other_payload_decoders() {
    use crate::spans::payloads::{PayloadDecoder, PayloadFunction, PayloadScoreQuery};
    use crate::spans::SpanNode;
    let (_t, reader) = index(vec![vec![Box::new(d::TextField::new("f", "a", Store::No))]]);
    let scored = |q: SpanNode, lower: &str| {
        let q = Clause::Extended(Box::new(ExtendedQuery::Span(q)));
        between(Arc::new(QueryValueSource::new(q, 0.0)), lower, "1")
    };
    let payload = |decoder| {
        let inner = SpanNode::Term {
            field: "f".into(),
            term: b"a".to_vec(),
        };
        let q = PayloadScoreQuery::new(inner, PayloadFunction::Average, decoder, false);
        scored(SpanNode::PayloadScore(Box::new(q)), "1")
    };
    never_both(
        &reader,
        payload(PayloadDecoder::Float),
        payload(PayloadDecoder::Custom(Arc::new(|_| 0.0))),
    );
}

#[test]
fn block_join_combiners_of_one_name() {
    use crate::join::{ParentsChildrenBlockJoinQuery, QueryBitSetProducer, ScoreCombiner};
    let kind = |k: &str| -> Vec<Box<dyn IndexableField>> {
        vec![Box::new(d::StringField::new("type", k, Store::No))]
    };
    let (_t, reader) = index(vec![kind("child"), kind("parent")]);
    let is = |k: &str| Clause::Term(TermQuery::new("type", k));
    let parents = Arc::new(QueryBitSetProducer::new(
        BooleanQuery::new().with_must([is("parent")]),
    ));
    let join = |combiner| {
        let one = |k: &str| Clause::from(crate::query::ConstantScoreQuery::new(is(k), 1.0));
        let mut q =
            ParentsChildrenBlockJoinQuery::new(parents.clone(), one("parent"), one("child"), 1)
                .unwrap();
        q.combiner = combiner;
        Clause::from(q)
    };
    let sum = join(ScoreCombiner::Sum);
    let alone = hits(&reader, &BooleanQuery::new().with_must([sum.clone()]));
    let zero = join(ScoreCombiner::Custom {
        name: "sum".into(),
        combine: Arc::new(|_, _| 0.0),
    });
    for q in [[sum.clone(), zero.clone()], [zero, sum]] {
        assert_eq!(hits(&reader, &BooleanQuery::new().with_must(q)), alone);
    }
}

#[test]
fn equal_sources_stay_equal() {
    let same = |a: Arc<dyn DoubleValuesSource>, b: Arc<dyn DoubleValuesSource>| {
        dvs::same_values(a.as_ref(), b.as_ref())
    };
    assert!(same(dvs::from_long_field("v"), dvs::from_long_field("v")));
    assert!(!same(dvs::from_long_field("v"), dvs::from_long_field("w")));
    assert!(same(
        reader_functions::doc_freq("f", b"t"),
        reader_functions::doc_freq("f", b"t")
    ));
    assert!(same(
        dvs::from_query(BooleanQuery::new().with_must([Clause::Term(TermQuery::new("f", "t"))])),
        dvs::from_query(BooleanQuery::new().with_must([Clause::Term(TermQuery::new("f", "t"))])),
    ));
    let decode: Arc<dyn Fn(i64) -> f64 + Send + Sync> = Arc::new(|v| v as f64);
    let custom = |f: &Arc<dyn Fn(i64) -> f64 + Send + Sync>| {
        dvs::from_field("v", dvs::Decoder::Custom(Arc::clone(f)))
    };
    assert!(same(custom(&decode), custom(&decode)));
    let other: Arc<dyn Fn(i64) -> f64 + Send + Sync> = Arc::new(|v| v as f64);
    assert!(!same(custom(&decode), custom(&other)));
    let late = |x: f32| -> Arc<dyn DoubleValuesSource> {
        let function = lucene_codecs::field_infos::VectorSimilarityFunction::Cosine;
        Arc::new(
            dvs::LateInteractionFloatValuesSource::with_function("v", vec![vec![x]], function)
                .unwrap(),
        )
    };
    assert!(same(late(1.0), late(1.0)));
    assert!(!same(late(1.0), late(2.0)));
    let span = |b: u8| {
        let term = crate::spans::SpanNode::Term {
            field: "b".into(),
            term: vec![b],
        };
        QueryValueSource::new(Clause::Extended(Box::new(ExtendedQuery::Span(term))), 0.0)
    };
    assert!(crate::function::same_source(&span(0xff), &span(0xff)));
    assert!(!crate::function::same_source(&span(0xff), &span(0xfe)));
}

/// Builds every list twice: an entry equals its twin and nothing else.
fn all_differ(build: impl Fn() -> Vec<Identity>) {
    use std::hash::{BuildHasher, RandomState};
    let (once, again) = (build(), build());
    let state = RandomState::new();
    for (i, a) in once.iter().enumerate() {
        for (j, b) in again.iter().enumerate() {
            assert_eq!(a == b, i == j, "entries {i} and {j}: {a:?} and {b:?}");
        }
        assert_eq!(state.hash_one(a), state.hash_one(&again[i]), "entry {i}");
        assert!(a.ram_bytes() > 0);
    }
}

#[test]
fn every_parameter_of_a_function_is_compared() {
    use crate::function::valuesource::functions::{BoolFn, CompareFn, FloatFn, MultiBoolFn};
    use NumericSelector::{Max as High, Min as Low};
    let float_fn = |by: f32| -> Arc<FloatFn> { Arc::new(move |d, v| Ok(v.float_val(d)? + by)) };
    let bool_fn = |not: bool| -> Arc<BoolFn> { Arc::new(move |d, v| Ok(v.exists(d)? != not)) };
    let multi_fn = |not: bool| -> Arc<MultiBoolFn> { Arc::new(move |_, _| Ok(not)) };
    let compare = |not: bool| -> Arc<CompareFn> { Arc::new(move |_, _, _| Ok(not)) };
    let (floats, bools) = (
        [float_fn(0.0), float_fn(1.0)],
        [bool_fn(false), bool_fn(true)],
    );
    let (multis, compares) = (
        [multi_fn(false), multi_fn(true)],
        [compare(false), compare(true)],
    );
    all_differ(|| {
        let mut all = Vec::new();
        let mut add = |s: &dyn ValueSource| all.push(Identity::of_function(s));
        let c = |v: f32| -> Arc<dyn ValueSource> { Arc::new(ConstValueSource::new(v)) };
        let (x, y) = (|| c(1.0), || c(2.0));

        add(&ConstValueSource::new(1.0));
        add(&ConstValueSource::new(2.0));
        add(&DoubleConstValueSource::new(1.0));
        add(&DoubleConstValueSource::new(2.0));
        add(&LiteralValueSource::new("a"));
        add(&LiteralValueSource::new("b"));
        add(&ConstKnnFloatValueSource::new(vec![1.0]).unwrap());
        add(&ConstKnnFloatValueSource::new(vec![1.0, 1.0]).unwrap());
        add(&ConstKnnByteVectorValueSource::new(vec![1]));
        add(&ConstKnnByteVectorValueSource::new(vec![2]));

        for f in &floats {
            add(&SimpleFloatFunction::new("f", x(), Arc::clone(f)));
        }
        add(&SimpleFloatFunction::new("g", x(), Arc::clone(&floats[0])));
        add(&SimpleFloatFunction::new("f", y(), Arc::clone(&floats[0])));
        for (a, b) in [(x(), y()), (y(), x())] {
            add(&DivFloatFunction::new(Arc::clone(&a), Arc::clone(&b)));
            add(&PowFloatFunction::new(Arc::clone(&a), Arc::clone(&b)));
            let list = || vec![Arc::clone(&a), Arc::clone(&b)];
            add(&SumFloatFunction::new(list()));
            add(&ProductFloatFunction::new(list()));
            add(&MaxFloatFunction::new(list()));
            add(&MinFloatFunction::new(list()));
            add(&DefFunction::new(list()));
            add(&VectorValueSource::new(list()));
        }
        for (s, m, b) in [
            (x(), 1.0, 2.0),
            (y(), 1.0, 2.0),
            (x(), 2.0, 2.0),
            (x(), 1.0, 1.0),
        ] {
            add(&LinearFloatFunction::new(Arc::clone(&s), m, b));
            add(&ScaleFloatFunction::new(Arc::clone(&s), m, b));
            add(&ReciprocalFloatFunction::new(Arc::clone(&s), m, b, 0.0));
            let map = |target, other| {
                RangeMapFloatFunction::with_constants(Arc::clone(&s), m, b, target, other)
            };
            add(&map(3.0, None));
            add(&map(4.0, None));
            add(&map(3.0, Some(4.0)));
            add(&map(3.0, Some(5.0)));
        }
        add(&ReciprocalFloatFunction::new(x(), 1.0, 2.0, 1.0));
        for f in &bools {
            add(&SimpleBoolFunction::new("f", x(), Arc::clone(f)));
        }
        add(&SimpleBoolFunction::new("g", x(), Arc::clone(&bools[0])));
        add(&SimpleBoolFunction::new("f", y(), Arc::clone(&bools[0])));
        for f in &multis {
            add(&MultiBoolFunction::new("f", vec![x()], Arc::clone(f)));
        }
        add(&MultiBoolFunction::new(
            "g",
            vec![x()],
            Arc::clone(&multis[0]),
        ));
        add(&MultiBoolFunction::new(
            "f",
            vec![x(), x()],
            Arc::clone(&multis[0]),
        ));
        for f in &compares {
            add(&ComparisonBoolFunction::new(x(), y(), "f", Arc::clone(f)));
        }
        add(&ComparisonBoolFunction::new(
            x(),
            y(),
            "g",
            Arc::clone(&compares[0]),
        ));
        add(&ComparisonBoolFunction::new(
            y(),
            x(),
            "f",
            Arc::clone(&compares[0]),
        ));
        add(&IfFunction::new(x(), y(), y()));
        add(&IfFunction::new(x(), x(), y()));
        add(&IfFunction::new(y(), y(), y()));

        for f in ["a", "b"] {
            add(&IntFieldSource::new(f));
            add(&LongFieldSource::new(f));
            add(&FloatFieldSource::new(f));
            add(&DoubleFieldSource::new(f));
            add(&BytesRefFieldSource::new(f));
            add(&NormValueSource::new(f));
            add(&SumTotalTermFreqValueSource::new(f));
            add(&FloatKnnVectorFieldSource::new(f));
            add(&ByteKnnVectorFieldSource::new(f));
            add(&JoinDocFreqValueSource::new(f, "q"));
            for by in [Low, High] {
                add(&MultiValuedIntFieldSource::new(f, by));
                add(&MultiValuedLongFieldSource::new(f, by));
                add(&MultiValuedFloatFieldSource::new(f, by));
                add(&MultiValuedDoubleFieldSource::new(f, by));
            }
            for by in [SetSelector::Min, SetSelector::MiddleMax] {
                add(&SortedSetFieldSource::with_selector(f, by));
            }
        }
        add(&JoinDocFreqValueSource::new("a", "b"));
        for missing in [1u8, 2] {
            let v = missing;
            add(&MultiValuedIntFieldSource::with_missing(
                "a",
                Low,
                Some(v.into()),
            ));
            add(&MultiValuedLongFieldSource::with_missing(
                "a",
                Low,
                Some(v.into()),
            ));
            add(&MultiValuedFloatFieldSource::with_missing(
                "a",
                Low,
                Some(v.into()),
            ));
            add(&MultiValuedDoubleFieldSource::with_missing(
                "a",
                Low,
                Some(v.into()),
            ));
        }
        for (n, name) in [(1, "x"), (2, "x"), (1, "y")] {
            let names = [(n, name.to_string())].into();
            add(&EnumFieldSource::new(
                "a",
                names,
                [("x".to_string(), 1)].into(),
            ));
        }
        let names = [(1, "x".to_string())].into();
        add(&EnumFieldSource::new(
            "a",
            names,
            [("x".to_string(), 2)].into(),
        ));

        let terms: [(&str, &str, &str, &[u8]); 5] = [
            ("f", "v", "i", b"t"),
            ("g", "v", "i", b"t"),
            ("f", "w", "i", b"t"),
            ("f", "v", "j", b"t"),
            ("f", "v", "i", b"\xff"),
        ];
        for (f, v, i, t) in terms {
            add(&DocFreqValueSource::new(f, v, i, t));
            add(&IDFValueSource::new(f, v, i, t));
            add(&TermFreqValueSource::new(f, v, i, t));
            add(&TFValueSource::new(f, v, i, t));
            add(&TotalTermFreqValueSource::new(f, v, i, t));
        }
        add(&NumDocsValueSource::new());
        add(&MaxDocValueSource::new());

        use lucene_codecs::field_infos::VectorSimilarityFunction::{Cosine, Euclidean};
        for (how, a, b) in [
            (Cosine, x(), y()),
            (Euclidean, x(), y()),
            (Cosine, y(), x()),
        ] {
            add(&FloatVectorSimilarityFunction::new(
                how,
                Arc::clone(&a),
                Arc::clone(&b),
            ));
            add(&ByteVectorSimilarityFunction::new(how, a, b));
        }
        let from = crate::function::from_double_values_source;
        add(from(dvs::constant(1.0)).as_ref());
        add(from(dvs::constant(2.0)).as_ref());
        all
    });
}

#[test]
fn every_parameter_of_a_values_source_is_compared() {
    use lucene_codecs::field_infos::VectorSimilarityFunction::{Cosine, Euclidean};
    use reader_functions as r;
    all_differ(|| {
        let mut all = Vec::new();
        let mut add = |s: Arc<dyn DoubleValuesSource>| all.push(Identity::of_values(s.as_ref()));
        for f in ["a", "b"] {
            add(dvs::from_double_field(f));
            add(dvs::from_float_field(f));
            add(dvs::from_long_field(f));
            add(dvs::to_double_values_source(dvs::long_from_long_field(f)));
            for v in [1u8, 2] {
                add(dvs::float_vector_similarity(f, vec![f32::from(v)]));
                add(dvs::byte_vector_similarity(f, vec![v]));
            }
            for how in [None, Some(Cosine), Some(Euclidean)] {
                add(dvs::full_precision_float_vector_similarity(
                    f,
                    vec![1.0],
                    how,
                ));
            }
            add(r::sum_doc_freq(f));
            add(r::doc_count(f));
            for t in [b"t", b"u"] {
                add(r::doc_freq(f, t));
                add(r::total_term_freq(f, t));
                add(r::term_freq(f, t));
            }
        }
        add(r::max_doc());
        add(r::num_docs());
        add(r::num_deleted_docs());
        add(dvs::scores());
        for v in [1i16, 2] {
            add(dvs::constant(f64::from(v)));
            add(dvs::to_double_values_source(dvs::long_constant(v.into())));
            let source: Arc<dyn ValueSource> = Arc::new(ConstValueSource::new(v.into()));
            add(crate::function::as_double_values_source(source));
        }
        all
    });
    all_differ(|| {
        let mut all = Vec::new();
        let mut add = |s: Arc<dyn dvs::LongValuesSource>| all.push(Identity::of_longs(s.as_ref()));
        for f in ["a", "b"] {
            add(dvs::long_from_long_field(f));
            add(r::sum_total_term_freq(f));
        }
        for v in [1i16, 2] {
            add(dvs::long_constant(v.into()));
            add(dvs::to_long_values_source(dvs::constant(v.into())));
            add(dvs::to_sortable_long_values_source(dvs::constant(v.into())));
            let source: Arc<dyn ValueSource> = Arc::new(ConstValueSource::new(v.into()));
            add(crate::function::as_long_values_source(source));
        }
        all
    });
}
