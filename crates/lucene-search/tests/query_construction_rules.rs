//! What Lucene checks or compares when a query is built or rewritten, where
//! the answer shows in the hits: which clauses count as the same, how a
//! minimum rounds, when a clause limit or a dropped clause is refused, and
//! which statistics a rewritten term scores with.

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;
use std::sync::Arc;

use lucene_analysis::core_analysis::WhitespaceAnalyzer;
use lucene_analysis::Analyzer;
use lucene_codecs::field_infos::VectorSimilarityFunction;
use lucene_index::document::{
    BinaryDocValuesField, Document, Field, FieldToken, FieldTokens, FieldType, Store, StringField,
    TextField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::common_terms::CommonTermsQuery;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{
    BlendedRewrite, BlendedTermQuery, CombinedFieldQuery, ExtendedQuery, LogOddsFusionQuery,
    PointInSetQuery, PointRangeQuery, MAX_CLAUSE_COUNT,
};
use lucene_search::function::FunctionMatchQuery;
use lucene_search::fuzzy_like_this::FuzzyLikeThisQuery;
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::mlt::TermStatsReader;
use lucene_search::points_query::search_points_in_set;
use lucene_search::query::{BooleanQuery, Clause, FuzzyQuery, MatchNoDocsQuery, TermQuery};
use lucene_search::query_builder::QueryBuilder;
use lucene_search::query_visitor::{extract_terms, Occur, Term};
use lucene_search::similarities::{CollectionModel, LmJelinekMercerSimilarity, Similarity};
use lucene_search::spans::payloads::{PayloadDecoder, PayloadFunction, PayloadScoreQuery};
use lucene_search::spans::SpanNode;
use lucene_search::values_source::{
    encode_multi_vector, LateInteractionFloatValuesSource, MultiVectorSimilarity,
};
use lucene_search::{Error, Result, VecCollector};
use lucene_store::ByteBuffersDirectory;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// One segment per list of documents.
fn index(segments: Vec<Vec<Document>>) -> ByteBuffersDirectory {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_analyzer(Some(Arc::new(whitespace())));
    for docs in segments {
        for doc in &docs {
            w.add_fields_document(doc).unwrap();
        }
        w.commit().unwrap();
    }
    w.close().unwrap();
    dir
}

fn whitespace() -> Analyzer {
    Analyzer::new(WhitespaceAnalyzer::default())
}

fn text(field: &str, value: &str) -> Document {
    let mut doc = Document::new();
    doc.add(TextField::new(field, value, Store::No));
    doc
}

/// Runs `f` over a searcher of `dir`, scoring with `similarity`.
fn search<T>(
    dir: &ByteBuffersDirectory,
    similarity: Option<&dyn Similarity>,
    f: impl FnOnce(&IndexSearcher<'_, '_>) -> T,
) -> T {
    let reader = DirectoryReader::open(dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let mut searcher = IndexSearcher::new(&segments, &norms).unwrap();
    if let Some(s) = similarity {
        searcher.set_similarity(s);
    }
    f(&searcher)
}

fn hits(searcher: &IndexSearcher<'_, '_>, q: &BooleanQuery) -> Vec<(i32, f32)> {
    let top = searcher.search(q, 10).unwrap();
    top.score_docs.iter().map(|h| (h.doc, h.score)).collect()
}

fn must(c: impl Into<Clause>) -> BooleanQuery {
    BooleanQuery::new().with_must([c.into()])
}

/// A multi-vector comparator that scores every document alike.
struct Always(f32);

impl MultiVectorSimilarity for Always {
    fn compare(
        &self,
        _query: &[Vec<f32>],
        _doc: &[Vec<f32>],
        _function: VectorSimilarityFunction,
    ) -> Result<f32> {
        Ok(self.0)
    }
}

/// `LateInteractionFloatValuesSource.equals` compares the comparator, so two
/// required clauses that differ in it alone are not one clause boosted.
#[test]
fn late_interaction_sources_with_other_comparators_are_not_the_same_clause() {
    let mut doc = Document::new();
    let bytes = encode_multi_vector(&[vec![1.0]]).unwrap();
    doc.add(BinaryDocValuesField::new("v", bytes));
    let dir = index(vec![vec![doc]]);
    let source = |f: &Arc<dyn MultiVectorSimilarity>| {
        let query = vec![vec![1.0]];
        let function = VectorSimilarityFunction::DotProduct;
        LateInteractionFloatValuesSource::new("v", query, function, Arc::clone(f)).unwrap()
    };
    let positive: Arc<dyn Fn(f64) -> bool + Send + Sync> = Arc::new(|v| v > 0.0);
    let clause = |f: &Arc<dyn MultiVectorSimilarity>| {
        Clause::from(FunctionMatchQuery::new(
            Arc::new(source(f)),
            Arc::clone(&positive),
        ))
    };
    let one: Arc<dyn MultiVectorSimilarity> = Arc::new(Always(1.0));
    let zero: Arc<dyn MultiVectorSimilarity> = Arc::new(Always(0.0));
    search(&dir, None, |s| {
        for pair in [[&one, &zero], [&zero, &one]] {
            let q = BooleanQuery::new().with_must(pair.map(clause));
            assert_eq!(hits(s, &q), []);
        }
        let twice = BooleanQuery::new().with_must([&one, &one].map(clause));
        assert_eq!(hits(s, &twice).len(), 1);
    });
    assert_eq!(clause(&one), clause(&one));
    assert_ne!(clause(&one), clause(&zero));
    // The default comparator is one constant, however many sources name it.
    let default = || {
        let function = VectorSimilarityFunction::DotProduct;
        let s = LateInteractionFloatValuesSource::with_function("v", vec![vec![1.0]], function);
        let s = Arc::new(s.unwrap());
        Clause::from(FunctionMatchQuery::new(s, Arc::clone(&positive)))
    };
    assert_eq!(default(), default());
}

/// `Math.round(0.5f - 2^-25)` is 0, which leaves a query of frequent terms
/// alone requiring all of them.
#[test]
fn a_common_terms_minimum_just_under_a_half_rounds_to_zero() {
    let docs = ["a", "b", "a b"].map(|v| text("f", v));
    let dir = index(vec![Vec::from(docs)]);
    let mut q = CommonTermsQuery::new(Occur::Should, Occur::Should, 0.0).unwrap();
    q.add("f", "a");
    q.add("f", "b");
    search(&dir, None, |s| {
        for (min, want) in [
            (f32::from_bits(0x3e7f_ffff), vec![2]),
            (0.25, vec![2, 0, 1]),
        ] {
            q.high_freq_min_nr_should_match = min;
            let mut docs: Vec<i32> = hits(s, &must(q.clone())).iter().map(|h| h.0).collect();
            docs[1..].sort_unstable();
            assert_eq!(docs, want, "{min}");
        }
    });
}

/// `LogOddsFusionQuery.rewrite` builds the query of the clauses left, and
/// that constructor refuses weights that are all zero.
#[test]
fn a_fusion_left_with_no_positive_weight_is_refused() {
    let dir = index(vec![vec![text("f", "a b")]]);
    let t = |t: &str| Clause::Term(TermQuery::new("f", t));
    let fusion = |weights: Vec<f32>| {
        let none = Clause::MatchNoDocs(MatchNoDocsQuery::new());
        let q = LogOddsFusionQuery::new([none, t("a"), t("b")], 0.5, Some(weights), None);
        must(Clause::from(q.unwrap()))
    };
    search(&dir, None, |s| {
        let lost = s.search(&fusion(vec![1.0, 0.0, 0.0]), 10);
        assert!(matches!(lost, Err(Error::InvalidQuery(_))), "{lost:?}");
        assert_eq!(hits(s, &fusion(vec![0.5, 0.5, 0.0])).len(), 1);
    });
}

/// `BlendedTermQuery.Builder.add` refuses the first term past the limit,
/// before the rest of the input is read.
#[test]
fn a_blended_query_stops_reading_at_the_clause_limit() {
    let mut read = 0;
    let terms = (0..1_000_000).map(|i| {
        read = i + 1;
        ("f", format!("t{i}"), 1.0)
    });
    assert!(BlendedTermQuery::new(terms, BlendedRewrite::Boolean).is_err());
    assert_eq!(read, MAX_CLAUSE_COUNT + 1);
}

/// `QueryBuilder` adds each position's clause to a `BooleanQuery.Builder`,
/// which counts them before any rewrite merges the repeats.
#[test]
fn a_query_builder_refuses_too_many_positions_even_of_one_term() {
    let analyzer = whitespace();
    let builder = QueryBuilder::new(&analyzer);
    let words = |n: usize| vec!["x"; n].join(" ");
    let most = builder.create_boolean_query("f", &words(MAX_CLAUSE_COUNT));
    assert!(matches!(most, Ok(Some(Clause::Boolean(b))) if b.should.len() == MAX_CLAUSE_COUNT));
    let over = builder.create_boolean_query("f", &words(MAX_CLAUSE_COUNT + 1));
    assert!(matches!(over, Err(Error::InvalidQuery(_))));
}

/// `FuzzyLikeThisQuery.rewrite` builds its tree with `BooleanQuery.Builder`.
#[test]
fn a_fuzzy_like_this_rewrite_keeps_to_the_clause_limit() {
    let words: Vec<String> = (0..=MAX_CLAUSE_COUNT).map(|i| format!("t{i}")).collect();
    let dir = index(vec![vec![text("f", &words.join(" "))]]);
    search(&dir, None, |s| {
        let rewrite = |n: usize| {
            let mut q = FuzzyLikeThisQuery::new(2000, Arc::new(whitespace()));
            q.add_terms(&words[..n].join(" "), Some("f"), 0.0, 0)
                .unwrap();
            q.rewrite(s)
        };
        assert_eq!(
            rewrite(MAX_CLAUSE_COUNT).unwrap().should.len(),
            MAX_CLAUSE_COUNT
        );
        assert!(matches!(
            rewrite(MAX_CLAUSE_COUNT + 1),
            Err(Error::InvalidQuery(_))
        ));
    });
}

/// `FuzzyLikeThisQuery.newTermQuery` scores with a `docFreq` and a
/// `totalTermFreq` of 1: over two documents of one `aa` each, the
/// collection's probability of `aa` is `(1 + 1) / (2 + 1)`, not 1.
#[test]
fn a_fuzzy_like_this_term_scores_with_a_total_frequency_of_one() {
    let dir = index(vec![vec![text("f", "aa"), text("f", "aa")]]);
    let lm = LmJelinekMercerSimilarity::new(CollectionModel::Default, true, 0.5).unwrap();
    search(&dir, Some(&lm), |s| {
        let mut q = FuzzyLikeThisQuery::new(1, Arc::new(whitespace()));
        q.add_terms("aa", Some("f"), 0.0, 0).unwrap();
        let scores = hits(s, &q.rewrite(s).unwrap());
        assert_eq!(scores.len(), 2);
        for (_, score) in scores {
            assert!((score - 2.5f32.ln()).abs() < 1e-6, "{score}");
        }
    });
}

/// A segment that lists a field's statistics without its terms counts toward
/// the documents an interesting term's idf is taken over.
#[test]
fn the_document_count_of_a_field_includes_a_segment_without_its_terms() {
    let dir = index(vec![vec![text("f", "a")], vec![text("g", "c")]]);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let mut segments = opened.as_open_segments();
    let termless: HashMap<String, [i64; 4]> = [
        ("f".to_string(), [89, 89, 89, 89]),
        ("g".to_string(), [7; 4]),
    ]
    .into();
    segments[1].termless = Some(&termless);
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    assert_eq!(TermStatsReader::doc_count(&searcher, "f").unwrap(), 90);
    // Terms and statistics both: the terms' own count.
    assert_eq!(TermStatsReader::doc_count(&searcher, "g").unwrap(), 1);
}

/// `BlendedTermQuery.visit` and `CombinedFieldQuery.visit` hand over their
/// terms, of the fields the visitor accepts.
#[test]
fn blended_and_combined_queries_give_up_their_terms() {
    let want = |terms: &[(&str, &str)]| -> Vec<Term> {
        terms.iter().map(|&(f, t)| Term::new(f, t)).collect()
    };
    let blended = [("f", "a", 1.0), ("g", "b", 1.0)];
    let blended = BlendedTermQuery::new(blended, BlendedRewrite::Boolean).unwrap();
    let terms: Vec<Term> = extract_terms(&Clause::from(blended)).into_iter().collect();
    assert_eq!(terms, want(&[("f", "a"), ("g", "b")]));
    let combined = CombinedFieldQuery::new("x", [("title", 1.0), ("body", 1.0)]).unwrap();
    let combined = Clause::Extended(Box::new(ExtendedQuery::CombinedField(combined)));
    let terms: Vec<Term> = extract_terms(&combined).into_iter().collect();
    assert_eq!(terms, want(&[("body", "x"), ("title", "x")]));
}

/// Points of two dimensions of which one is indexed: queries take the indexed
/// one's shape, and what is stored behind it is not compared.
#[test]
fn point_queries_match_the_indexed_dimensions_of_a_wider_point() {
    let wide = [4, 3].map(|bytes| {
        let mut ft = FieldType::new();
        ft.set_dimensions_with_index(2, 1, bytes).unwrap();
        ft.freeze();
        ft
    });
    let pack = |v: i32, bytes: i32| v.to_be_bytes()[4 - bytes as usize..].to_vec();
    let docs = [1, 7, 10].map(|v| {
        let mut doc = Document::new();
        for (name, ft, bytes) in [("p4", &wide[0], 4), ("p3", &wide[1], 3)] {
            let point = [pack(v, bytes), pack(9, bytes)].concat();
            doc.add(Field::from_bytes(name, point, ft.clone()).unwrap());
        }
        doc
    });
    let dir = index(vec![Vec::from(docs)]);
    search(&dir, None, |s| {
        for (name, bytes) in [("p4", 4), ("p3", 3)] {
            let range = PointRangeQuery::new(name, 1, pack(5, bytes), pack(8, bytes)).unwrap();
            let range = Clause::Extended(Box::new(ExtendedQuery::PointRange(range)));
            let points = [pack(5, bytes), pack(7, bytes)];
            let set = PointInSetQuery::new(name, 1, bytes as usize, points.clone()).unwrap();
            let set = Clause::Extended(Box::new(ExtendedQuery::PointInSet(set)));
            for q in [must(range), must(set)] {
                let found: Vec<i32> = hits(s, &q).iter().map(|h| h.0).collect();
                assert_eq!(found, [1], "{name} {q:?}");
                assert_eq!(s.count(&q).unwrap(), 1, "{name} {q:?}");
            }
            // The stored dimensions are not the query's to name.
            let both = PointRangeQuery::new(
                name,
                2,
                vec![0; 2 * bytes as usize],
                vec![255; 2 * bytes as usize],
            );
            let both = Clause::Extended(Box::new(ExtendedQuery::PointRange(both.unwrap())));
            assert!(s.search(&must(both), 10).is_err());

            let input = s.segments()[0].points.unwrap();
            let number = input.field_number(name).unwrap();
            let mut found = VecCollector::default();
            search_points_in_set(&input.reader, None, number, &points, &mut found).unwrap();
            assert_eq!(found.docs, [1], "{name}");
        }
    });
}

/// `FieldMaskingSpanQuery.createWeight` is the masked query's, a payload
/// score query's included.
#[test]
fn a_masked_payload_score_still_ranks_by_payload() {
    let docs = [1, 7].map(|p| {
        let mut token = FieldToken::new("a", 0, 1);
        token.payload = Some(vec![p]);
        let tokens = FieldTokens {
            tokens: vec![token],
            ..Default::default()
        };
        let mut doc = Document::new();
        doc.add(TextField::from_token_stream("real", tokens));
        doc
    });
    let dir = index(vec![Vec::from(docs)]);
    let inner = SpanNode::term("real", "a");
    let (sum, float) = (PayloadFunction::Sum, PayloadDecoder::Float);
    let payload = PayloadScoreQuery::new(inner, sum, float, false);
    let masked = SpanNode::field_masking(SpanNode::PayloadScore(Box::new(payload)), "ghost");
    let q = must(masked);
    search(&dir, None, |s| {
        assert_eq!(hits(s, &q), [(1, 7.0), (0, 1.0)]);
        assert_eq!(s.explain(&q, 1).unwrap().value, 7.0);
        let filter = BooleanQuery::new().with_filter(q.must.clone());
        assert_eq!(s.count(&filter).unwrap(), 2);
    });
}

/// `FuzzyQuery`'s automaton walk starts before the first term, so the empty
/// term is one it can match, and the walk of a query without edits reads the
/// exact bytes, whatever they encode.
#[test]
fn a_fuzzy_query_finds_the_empty_term_and_exact_bytes() {
    let mut docs = Vec::from(["", "a", "ab"].map(|v| {
        let mut doc = Document::new();
        doc.add(StringField::new("s", v, Store::No));
        doc
    }));
    let mut raw = Document::new();
    raw.add(StringField::from_bytes("s", vec![0xff, 0x41], Store::No));
    docs.push(raw);
    let dir = index(vec![docs]);
    search(&dir, None, |s| {
        let docs = |term: &[u8], edits: u8, keep: usize| {
            let q = FuzzyQuery::new("s", term)
                .with_max_edits(edits)
                .with_max_expansions(keep);
            let mut d: Vec<i32> = hits(s, &must(Clause::Fuzzy(q)))
                .iter()
                .map(|h| h.0)
                .collect();
            d.sort_unstable();
            d
        };
        // One edit from two letters: the empty term is two away.
        assert_eq!(docs(b"ab", 1, 50), [1, 2]);
        assert_eq!(docs(b"a", 1, 50), [0, 1, 2]);
        assert_eq!(docs(b"", 0, 50), [0]);
        // An empty term's boost is `1 - 2 / 0`: it ranks last.
        assert_eq!(docs(b"ab", 2, 1), [2]);
        assert_eq!(docs(&[0xff, 0x41], 0, 50), [3]);
        assert_eq!(docs(&[0xff, 0x42], 0, 50), [] as [i32; 0]);
    });
}

/// `FuzzyQuery`'s expansions are capped by the clause limit:
/// `Math.min(BooleanQuery.getMaxClauseCount(), maxExpansions)`.
#[test]
fn a_fuzzy_query_keeps_at_most_the_clause_limit() {
    // 1,296 terms one substitution or insertion from `mm`.
    let letters: Vec<char> = ('a'..='z').chain('0'..='9').collect();
    let mut docs = Vec::new();
    for a in &letters {
        for b in &letters {
            let mut doc = Document::new();
            doc.add(StringField::new("s", format!("mm{a}{b}"), Store::No));
            docs.push(doc);
        }
    }
    let total = docs.len();
    assert!(total > MAX_CLAUSE_COUNT);
    let dir = index(vec![docs]);
    search(&dir, None, |s| {
        let q = FuzzyQuery::new("s", "mmm")
            .with_max_edits(2)
            .with_max_expansions(total);
        let count = s.count(&must(Clause::Fuzzy(q))).unwrap();
        assert_eq!(count, MAX_CLAUSE_COUNT as u64);
    });
}

/// A blended document frequency above a field's document count makes that
/// field's idf negative. Lucene still collects such a hit beside the other
/// clause's (`MaxScoreCache` bounds a block at `0` or more), but a segment
/// where the negative term is the only one collects it through
/// `BatchScoreBulkScorer`, which wants a score of at least `0`.
#[test]
fn a_blended_term_with_a_negative_idf_is_scored_like_any_other() {
    let title = || text("title", "x y");
    let blended = |terms: Vec<(&str, f32)>| {
        let terms = terms.into_iter().map(|(f, b)| (f, "x", b));
        let q = BlendedTermQuery::new(terms, BlendedRewrite::Boolean).unwrap();
        must(q)
    };
    let two = blended(vec![("body", 1.0), ("title", 2.0)]);
    let three = blended(vec![("title", 1.0), ("body", 2.0), ("body", 2.0)]);
    let body = |n: usize| (0..n).map(|_| text("body", "x z"));
    let together = index(vec![[title()].into_iter().chain(body(2)).collect()]);
    search(&together, None, |s| {
        for q in [&two, &three] {
            let found = hits(s, q);
            assert_eq!(found.iter().map(|h| h.0).collect::<Vec<_>>(), [1, 2, 0]);
            assert!(found[1].1 > 0.0 && found[2].1 < 0.0, "{found:?}");
        }
    });
    let apart = index(vec![body(2).collect(), vec![title()]]);
    search(&apart, None, |s| {
        let found: Vec<i32> = hits(s, &two).iter().map(|h| h.0).collect();
        assert_eq!(found, [0, 1]);
    });
}
