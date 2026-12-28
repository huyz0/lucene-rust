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
