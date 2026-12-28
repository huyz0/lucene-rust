//! `BooleanQuery.rewrite` merges two scoring clauses on one term by summing
//! their boosts, also when a clause only names the term through its rewrite
//! over the reader (`a~ OR a`).

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;
use std::sync::Arc;

use lucene_analysis::core_analysis::WhitespaceAnalyzer;
use lucene_analysis::Analyzer;
use lucene_index::document::{Document, Store, StringField, TextField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{
    BlendedRewrite, BlendedTermQuery, MultiTermQuery, MultiTermSource, RewriteMethod, SynonymQuery,
    TermRangeQuery,
};
use lucene_search::field_norms::FieldNorms;
use lucene_search::function::FunctionScoreQuery;
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::multi_segment::{
    count_boolean_query_min_score, search_boolean_query_multi_segment,
    search_boolean_query_multi_segment_maxscore, OpenSegment,
};
use lucene_search::query::{
    BooleanQuery, BoostQuery, Clause, ConstantScoreQuery, DisjunctionMaxQuery, FuzzyQuery,
    MultiPhraseQuery, PhraseQuery, TermQuery,
};
use lucene_search::top_field::{search_sorted_sliced, SortField};
use lucene_search::values_source::scores;
use lucene_store::ByteBuffersDirectory;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

type Doc = &'static [(&'static str, &'static str)];

/// One segment per list of documents; `body` is text, the rest keywords.
fn index(segments: &[&[Doc]]) -> ByteBuffersDirectory {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.set_analyzer(Some(Arc::new(Analyzer::new(WhitespaceAnalyzer::default()))));
    for docs in segments {
        for fields in *docs {
            let mut doc = Document::new();
            for (field, value) in *fields {
                match *field {
                    "body" => doc.add(TextField::new(*field, *value, Store::No)),
                    _ => doc.add(StringField::new(*field, *value, Store::No)),
                }
            }
            w.add_fields_document(&doc).unwrap();
        }
        w.commit().unwrap();
    }
    w.close().unwrap();
    dir
}

type Norms<'n, 'a> = [Option<&'n HashMap<String, FieldNorms<'a>>>];

fn with_segments<T>(
    dir: &ByteBuffersDirectory,
    f: impl FnOnce(&[OpenSegment<'_>], &Norms<'_, '_>, &DirectoryReader) -> T,
) -> T {
    let reader = DirectoryReader::open(dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let norms = reader
        .field_norms_by_field(&["body", "kw", "tag"].map(String::from))
        .unwrap();
    let norms: Vec<_> = norms.iter().map(Some).collect();
    f(&opened.as_open_segments(), &norms, &reader)
}

/// The hits of `q`, checked to be the same on every path that scores it.
fn hits(dir: &ByteBuffersDirectory, q: &BooleanQuery) -> Vec<(i32, f32)> {
    hits_of(dir, q, true)
}

/// [`hits`], checking the explanations only if `explained`: one gives a fuzzy
/// query that is still a clause a score of 1.
fn hits_of(dir: &ByteBuffersDirectory, q: &BooleanQuery, explained: bool) -> Vec<(i32, f32)> {
    with_segments(dir, |segments, norms, opened| {
        let searcher = IndexSearcher::new(segments, norms).unwrap();
        let top = searcher.search(q, 10).unwrap();
        let hits: Vec<(i32, f32)> = top.score_docs.iter().map(|h| (h.doc, h.score)).collect();
        let free = |docs: Vec<lucene_search::ScoreDoc>| -> Vec<(i32, f32)> {
            docs.iter().map(|d| (d.doc_id, d.score)).collect()
        };
        let all = search_boolean_query_multi_segment(segments, q, norms, 10).unwrap();
        assert_eq!(free(all), hits, "exhaustive");
        let keys = [SortField::score()];
        for slices in [vec![], (0..segments.len()).map(|i| vec![i]).collect()] {
            let readers = opened.segment_readers();
            let sorted =
                search_sorted_sliced(segments, readers, q, norms, &keys, 10, 1000, None, &slices)
                    .unwrap();
            let sorted: Vec<(i32, f32)> = sorted
                .hits
                .iter()
                .map(|h| (h.doc, f32::from_bits(h.values[0] as u32)))
                .collect();
            assert_eq!(sorted, hits, "sorted by score over {} slices", slices.len());
        }
        let pruned = search_boolean_query_multi_segment_maxscore(segments, q, norms, 10).unwrap();
        assert_eq!(free(pruned), hits, "pruned");
        for &(doc, score) in hits.iter().filter(|_| explained) {
            let explained = searcher.explain(q, doc).unwrap();
            assert!((explained.value - score).abs() < 1e-5, "explained");
        }
        if let Some(&(_, best)) = hits.first() {
            let (n, _) = count_boolean_query_min_score(segments, q, norms, best, 100).unwrap();
            let expected = hits.iter().filter(|h| h.1 == best).count();
            assert_eq!(n, expected as u64, "counted by minimum score");
        }
        hits
    })
}

fn should(clauses: impl IntoIterator<Item = Clause>) -> BooleanQuery {
    BooleanQuery::new().with_should(clauses.into_iter().collect::<Vec<_>>())
}

fn term(t: &str) -> Clause {
    Clause::Term(TermQuery::new("body", t))
}

/// `t` scoring with the frequencies a blended query gives it.
fn blended_term(t: &str, doc_freq: i64, total_term_freq: i64) -> Clause {
    let t = TermQuery::new("body", t).with_doc_freq(doc_freq);
    Clause::Term(t.with_total_term_freq(total_term_freq))
}

fn blended(terms: &[&str], rewrite: BlendedRewrite) -> Clause {
    let terms = terms.iter().map(|t| ("body", *t, 1.0));
    BlendedTermQuery::new(terms, rewrite).unwrap().into()
}

fn boost(c: Clause, by: f32) -> Clause {
    Clause::Boost(Box::new(BoostQuery::new(c, by)))
}

fn fuzzy(field: &str, t: &str, max_edits: u8, prefix_length: usize) -> Clause {
    let mut q = FuzzyQuery::new(field, t);
    q.max_edits = max_edits;
    q.prefix_length = prefix_length;
    Clause::Fuzzy(q)
}

/// `abcd` is in three documents, `abce` in one.
const WORDS: &[&[Doc]] = &[
    &[&[("body", "abcd x")], &[("body", "abce y z")]],
    &[
        &[("body", "abcd abcd")],
        &[("body", "abcd w")],
        &[("body", "v")],
    ],
];

/// Lucene 10.6.1's own scores for a fuzzy query and a term range that share
/// terms, however the documents are split into segments.
#[test]
fn a_range_and_a_fuzzy_query_score_a_shared_term_as_lucene_does() {
    const A: Doc = &[("kw", "abaaba")];
    const B: Doc = &[("kw", "abaab")];
    const C: Doc = &[
        ("kw", "bbb"),
        ("tag", "bba"),
        ("tag", "bbbbab"),
        ("tag", "abb"),
    ];
    let range = TermRangeQuery::new(
        "kw",
        Some(b"aaaba".to_vec()),
        Some(b"bbb".to_vec()),
        false,
        true,
    );
    let range = MultiTermQuery::new(
        MultiTermSource::TermRange(range),
        RewriteMethod::ScoringBoolean,
    );
    let q = should([
        fuzzy("kw", "abaaba", 1, 2),
        fuzzy("tag", "bb", 1, 2),
        range.into(),
    ]);
    let lucene = [
        (3, 0x3f23_1cfc),
        (0, 0x3f21_5072),
        (1, 0x3f11_2ecd),
        (2, 0x3f11_2ecd),
    ];
    for split in [&[&[A, B, B, C][..]][..], &[&[A, B], &[B, C]]] {
        let ours = hits(&index(split), &q);
        let ours: Vec<(i32, u32)> = ours.iter().map(|&(d, s)| (d, s.to_bits())).collect();
        assert_eq!(ours, lucene);
    }
}

/// The merged term keeps the statistics of the clause that names it first:
/// Lucene's rule for equal boosts, and this port's for any.
#[test]
fn a_term_beside_a_fuzzy_query_on_it_is_one_clause_with_both_boosts() {
    let dir = index(WORDS);
    let near = |w: f32| boost(blended_term("abce", 3, 5), w);
    // One edit of four characters.
    let edit = 1.0 - 1.0 / 4.0;
    let fuzzy = fuzzy("body", "abcd", 1, 0);
    let first = hits(&dir, &should([fuzzy, term("abce")]));
    let expected = should([blended_term("abcd", 3, 5), near(edit + 1.0)]);
    assert_eq!(first, hits(&dir, &expected));
    assert_eq!(first.len(), 4);

    // A blended `abce` takes the more frequent word's document frequency; a
    // written one keeps its own.
    let both = blended(&["abcd", "abce"], BlendedRewrite::Boolean);
    let plain_first = hits(&dir, &should([term("abce"), both.clone()]));
    let expected = should([boost(term("abce"), 2.0), blended_term("abcd", 3, 5)]);
    assert_eq!(plain_first, hits(&dir, &expected));
    let blended_first = hits(&dir, &should([both, term("abce")]));
    assert_ne!(plain_first, blended_first);
}

/// A plain disjunction inside another is part of it, and so is a disjunction
/// maximum that adds up its clauses.
#[test]
fn a_shared_term_merges_out_of_a_nested_disjunction() {
    let dir = index(WORDS);
    let both = || blended(&["abcd", "abce"], BlendedRewrite::Boolean);
    let nested = |clauses: Vec<Clause>| Clause::Boolean(Box::new(should(clauses)));
    let sum = |clauses| Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new(clauses, 1.0)));
    let merged = boost(blended_term("abce", 3, 5), 2.0);
    let flat = hits(&dir, &should([blended_term("abcd", 3, 5), merged]));
    for q in [
        should([both(), nested(vec![term("abce")])]),
        should([nested(vec![both()]), term("abce")]),
        should([sum(vec![both()]), nested(vec![term("abce")])]),
        BooleanQuery::new().with_must([sum(vec![both(), term("abce")])]),
        // What is rewritten to one term, or to one position's terms.
        should([
            both(),
            blended(&["abce"], BlendedRewrite::DisjunctionMax(0.1)),
        ]),
        should([both(), Clause::Phrase(PhraseQuery::new("body", ["abce"]))]),
        should([both(), MultiPhraseQuery::new("body", [["abce"]]).into()]),
        should([
            both(),
            SynonymQuery::new("body", [("abce", 1.0)]).unwrap().into(),
        ]),
    ] {
        assert_eq!(hits(&dir, &q), flat, "{q:?}");
    }
    // A boosted boolean of several terms is not taken in.
    let kept = should([nested(vec![boost(both(), 3.0)]), term("abce")]);
    let apart = should([boost(both(), 3.0), term("abce")]);
    assert_eq!(hits(&dir, &kept), hits(&dir, &apart));
}

/// Merging leaves every other use of the term alone: the same word elsewhere
/// in the query still scores with the reader's statistics.
#[test]
fn a_term_scores_with_its_own_statistics_beside_a_blended_one() {
    let dir = index(WORDS);
    let alone = |c: &Clause| hits(&dir, &BooleanQuery::new().with_must([c.clone()]));
    let score = |hits: &[(i32, f32)], doc| hits.iter().find(|h| h.0 == doc).unwrap().1;
    let max = |c: Clause| {
        Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new(vec![c, term("v")], 0.0)))
    };
    let rare = blended_term("abce", 3, 5);
    for pair in [[rare.clone(), max(term("abce"))], [max(term("abce")), rare]] {
        let both = hits(&dir, &BooleanQuery::new().with_must(pair.clone()));
        let sum = score(&alone(&pair[0]), 1) + score(&alone(&pair[1]), 1);
        assert_eq!(both, [(1, sum)]);
    }
    let q = should([fuzzy("body", "abcd", 1, 0), term("abcd"), max(term("abce"))]);
    let without = should([fuzzy("body", "abcd", 1, 0), term("abcd")]);
    let gained = score(&hits(&dir, &q), 1) - score(&hits(&dir, &without), 1);
    assert!((gained - score(&alone(&term("abce")), 1)).abs() < 1e-6);
}

/// A term as many edits away as it is long has a boost of 0, which Lucene
/// makes a constant: the clause that scores the term is not merged with it and
/// keeps its own statistics.
#[test]
fn a_fuzzy_term_that_scores_nothing_leaves_its_statistics_out() {
    let dir = index(WORDS);
    let own = hits(&dir, &should([term("abce")]));
    for q in [
        should([fuzzy("body", "ab", 2, 1), term("abce")]),
        should([term("abce"), fuzzy("body", "ab", 2, 1)]),
    ] {
        let all = hits(&dir, &q);
        assert_eq!(all[0], own[0]);
        assert!(all.len() == 4 && all[1..].iter().all(|h| h.1 == 0.0));
    }
}

/// A minimum score matches by the merged score in a clause that scores
/// nothing too, and in a count.
#[test]
fn a_minimum_score_reads_the_merged_score_in_every_position() {
    let dir = index(WORDS);
    let both = blended(&["abcd", "abce"], BlendedRewrite::Boolean);
    let shared = should([both, term("abce")]);
    let merged = boost(blended_term("abce", 3, 5), 2.0);
    let merged = hits(&dir, &should([blended_term("abcd", 3, 5), merged]));
    let score = merged.iter().find(|h| h.0 == 1).unwrap().1;
    for (min, matches) in [(score, true), (score + 0.01, false)] {
        let inner = Clause::Boolean(Box::new(shared.clone()));
        let q: Clause = FunctionScoreQuery::new(inner, scores())
            .with_min_score(min)
            .into();
        let constant = ConstantScoreQuery::new(q.clone(), 1.0);
        for q in [
            BooleanQuery::new().with_must([q.clone()]),
            BooleanQuery::new().with_filter([q]),
            BooleanQuery::new().with_must([constant]),
        ] {
            with_segments(&dir, |segments, norms, _| {
                let searcher = IndexSearcher::new(segments, norms).unwrap();
                let top = searcher.search(&q, 10).unwrap();
                assert_eq!(top.score_docs.iter().any(|h| h.doc == 1), matches, "{q:?}");
                assert_eq!(searcher.count(&q).unwrap(), top.score_docs.len() as u64);
            });
        }
    }
}

/// What Lucene does not flatten it does not merge either: a boosted rewrite,
/// a boolean asking for two of its clauses, a disjunction maximum. A required
/// clause merges only as a single term.
#[test]
fn clauses_that_stay_apart_are_scored_apart() {
    let dir = index(WORDS);
    let wide = || fuzzy("body", "abcd", 1, 0);
    let spelled = || {
        let near = boost(blended_term("abce", 3, 5), 0.75);
        Clause::Boolean(Box::new(should([blended_term("abcd", 3, 5), near])))
    };
    let two = |c: Clause| {
        let mut q = should([c, term("abcd")]);
        q.minimum_should_match = 2;
        q
    };
    let max = |c: Clause| {
        let d = DisjunctionMaxQuery::new(vec![c, term("abcd")], 0.5);
        BooleanQuery::new().with_must([Clause::DisjunctionMax(Box::new(d))])
    };
    let required = |c: Clause| BooleanQuery::new().with_must([c, term("abcd")]);
    let boosted = |c: Clause| should([boost(c, 3.0), term("abcd")]);
    for (q, expected) in [
        (two(wide()), two(spelled())),
        (max(wide()), max(spelled())),
        (required(wide()), required(spelled())),
        (boosted(wide()), boosted(spelled())),
    ] {
        assert_eq!(hits_of(&dir, &q, false), hits(&dir, &expected));
    }
    let exact = fuzzy("body", "abcd", 1, 4);
    let merged = BooleanQuery::new().with_must([boost(term("abcd"), 2.0)]);
    assert_eq!(hits(&dir, &required(exact)), hits(&dir, &merged));
}
