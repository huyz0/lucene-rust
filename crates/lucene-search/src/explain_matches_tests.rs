//! `explain`, `matches`, `visit` and the scores as values of a query,
//! against what a search and the query it wraps or rewrites to give; and
//! merged terms sought in any order.

use crate::directory_reader::DirectoryReader;
use crate::extended_query::{
    BayesianScoreQuery, CombinedFieldQuery, ExtendedQuery, LogOddsFusionQuery, NGramPhraseQuery,
};
use crate::function::FunctionScoreQuery;
use crate::intervals::{IntervalQuery, IntervalsSource, PayloadFilter};
use crate::positions_tests::{hits, index, must, with_searcher};
use crate::query::{BoostQuery, Clause, ConstantScoreQuery, FuzzyQuery, PhraseQuery, TermQuery};
use crate::query_visitor::{extract_terms, Term};
use crate::rescorer::{DoubleValuesSourceRescorer, QueryRescorer, Rescorer};
use crate::values_source::{self, ValuesContext};

fn extended(q: ExtendedQuery) -> Clause {
    Clause::Extended(Box::new(q))
}

fn term(field: &str, term: &str) -> Clause {
    Clause::Term(TermQuery::new(field, term))
}

fn gapped(terms: [&str; 2], slop: u32) -> PhraseQuery {
    PhraseQuery {
        slop,
        positions: vec![0, 2],
        ..PhraseQuery::new("f", terms)
    }
}

fn by_value(q: impl Into<Clause>, value: f64) -> FunctionScoreQuery {
    FunctionScoreQuery::boost_by_value(q, values_source::constant(value))
}

fn boosted(q: impl Into<Clause>, boost: f32) -> Clause {
    Clause::Boost(Box::new(BoostQuery::new(q.into(), boost)))
}

/// Every document `explain` says matches, with its value: what a search
/// gives.
fn check_explained(r: &DirectoryReader, q: impl Into<Clause>, max_doc: i32) {
    let q = q.into();
    let found = hits(r, q.clone(), None);
    let explained: Vec<_> = with_searcher(r, |s| {
        (0..max_doc)
            .map(|d| (d, s.explain(&must(q.clone()), d).unwrap()))
            .filter(|(_, e)| e.matched)
            .map(|(d, e)| (d, e.value))
            .collect()
    });
    assert!(!found.is_empty(), "{q:?}");
    assert_eq!(explained, found, "{q:?}");
}

/// `(field, start, end)` of each match of `q` in `doc`; `None` when it does
/// not match.
fn positions(r: &DirectoryReader, q: &Clause, doc: i32) -> Option<Vec<(String, i32, i32)>> {
    with_searcher(r, |s| {
        let m = crate::matches::matches(s, q, doc).unwrap()?;
        let mut out = Vec::new();
        for f in m.fields() {
            let mut it = m.get_matches(&f).unwrap().unwrap();
            while it.next().unwrap() {
                out.push((f.clone(), it.start_position(), it.end_position()));
            }
        }
        Some(out)
    })
}

fn names(q: &Clause) -> Vec<Term> {
    extract_terms(q).into_iter().collect()
}

#[test]
fn a_phrase_with_gaps_is_explained_at_its_own_positions() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0), ("x", 1), ("b", 2)])],
        &[("f", &[("a", 0), ("b", 1)])],
        &[("f", &[("a", 0), ("a", 1), ("b", 4), ("b", 9)])],
    ]]);
    for slop in [0, 1, 2] {
        check_explained(&r, gapped(["a", "b"], slop), 3);
    }
    let n = extended(ExtendedQuery::NGramPhrase(NGramPhraseQuery::new(
        2,
        PhraseQuery::new("f", ["a", "x", "b"]),
    )));
    check_explained(&r, n, 3);
}

#[test]
fn a_boosted_function_over_a_phrase_is_explained_from_the_confirmed_phrase() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0), ("b", 1)])],
        &[("f", &[("a", 0), ("b", 1), ("a", 2), ("b", 3)])],
        &[("f", &[("b", 0), ("a", 1)])],
    ]]);
    let phrase = PhraseQuery::new("f", ["a", "b"]);
    let function = extended(ExtendedQuery::FunctionScore(by_value(phrase, 2.0)));
    check_explained(&r, function.clone(), 3);
    check_explained(&r, boosted(function, 3.0), 3);
}

#[test]
fn a_fuzzy_query_is_explained_over_the_readers_best_terms() {
    let (_dir, r) = index(&[
        &[&[("f", &[("lake", 0)])]],
        &[&[("f", &[("lane", 0)])]],
        &[&[("f", &[("lake", 0), ("lake", 1), ("lane", 2)])]],
    ]);
    for expansions in [1, 50] {
        let q = Clause::Fuzzy(
            FuzzyQuery::new("f", "lake")
                .with_max_edits(1)
                .with_max_expansions(expansions),
        );
        check_explained(&r, q.clone(), 3);
        check_explained(&r, boosted(q.clone(), 2.5), 3);
        let constant = Clause::ConstantScore(Box::new(ConstantScoreQuery::new(q, 2.0)));
        check_explained(&r, constant, 3);
    }
}

#[test]
fn a_wrapped_query_keeps_its_terms_and_matches() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0), ("b", 1), ("a", 2)]), ("g", &[("a", 3)])],
        &[("f", &[("b", 0)])],
    ]]);
    let (fa, fb) = (term("f", "a"), term("f", "b"));
    let f = |start, end| ("f".to_string(), start, end);

    let wrappers = [
        ExtendedQuery::FunctionScore(by_value(fa.clone(), 2.0)),
        ExtendedQuery::BayesianScore(BayesianScoreQuery::new(fa.clone(), 1.0, 0.0, 0.5).unwrap()),
    ];
    for q in wrappers.map(extended) {
        assert_eq!(names(&q), names(&fa));
        assert_eq!(positions(&r, &q, 0), Some(vec![f(0, 0), f(2, 2)]), "{q:?}");
        assert_eq!(positions(&r, &q, 1), None);
    }

    // a minimum score decides whether there is a match, not which
    for (min, want) in [(0.0, Some(vec![f(0, 0), f(2, 2)])), (1e9, None)] {
        let q = FunctionScoreQuery {
            min_score: Some(min),
            ..by_value(fa.clone(), 2.0)
        };
        let q = extended(ExtendedQuery::FunctionScore(q));
        assert_eq!(positions(&r, &q, 0), want);
    }

    let fusion = LogOddsFusionQuery::new([fa.clone(), fb.clone()], 0.5, None, None).unwrap();
    let fusion = extended(ExtendedQuery::LogOddsFusion(fusion));
    assert_eq!(names(&fusion), [names(&fa), names(&fb)].concat());
    assert_eq!(
        positions(&r, &fusion, 0),
        Some(vec![f(0, 0), f(1, 1), f(2, 2)])
    );
    assert_eq!(positions(&r, &fusion, 1), Some(vec![f(0, 0)]));

    let combined = CombinedFieldQuery::new("a", [("f", 1.0), ("g", 1.0)]).unwrap();
    let combined = extended(ExtendedQuery::CombinedField(combined));
    assert_eq!(
        positions(&r, &combined, 0),
        Some(vec![f(0, 0), f(2, 2), ("g".to_string(), 3, 3)])
    );
    assert_eq!(positions(&r, &combined, 1), None);
}

/// Visited as the phrase given, matched as the shorter one it rewrites to.
#[test]
fn an_ngram_phrase_shows_every_gram_and_matches_across_them() {
    let (_dir, r) = index(&[&[&[("f", &[("ab", 0), ("bc", 1), ("cd", 2)])]]]);
    let q = extended(ExtendedQuery::NGramPhrase(NGramPhraseQuery::new(
        2,
        PhraseQuery::new("f", ["ab", "bc", "cd"]),
    )));
    assert_eq!(
        names(&q),
        ["ab", "bc", "cd"].map(|t| Term::new("f", t)).to_vec()
    );
    assert_eq!(positions(&r, &q, 0), Some(vec![("f".to_string(), 0, 2)]));
}

/// Java checks each source as it is asked for its matches, whichever other
/// source named the same term first.
#[test]
fn a_payload_filter_needs_payloads_after_a_plain_source_of_its_term() {
    let (_dir, r) = index(&[&[&[("f", &[("a", 0), ("a", 1)])]]]);
    let plain = || IntervalsSource::Term(b"a".to_vec());
    let filtered = || IntervalsSource::PayloadFilteredTerm {
        term: b"a".to_vec(),
        filter: PayloadFilter::new(|_| true),
    };
    for sources in [vec![plain(), filtered()], vec![filtered(), plain()]] {
        let q = extended(ExtendedQuery::Interval(IntervalQuery::new(
            "f",
            IntervalsSource::Block(sources),
        )));
        let refused = with_searcher(&r, |s| crate::matches::matches(s, &q, 0).is_err());
        assert!(refused);
    }
}

/// Forty documents over two segments, those with an even number matching
/// `a`, each at a frequency of its own.
fn numbered() -> (
    lucene_store::byte_buffers_directory::ByteBuffersDirectory,
    DirectoryReader,
) {
    let tokens: Vec<Vec<(&str, i32)>> = (0..40)
        .map(|d| {
            let term = if d % 2 == 0 { "a" } else { "b" };
            (0..=d % 7).map(|p| (term, p)).collect()
        })
        .collect();
    let docs: Vec<_> = tokens.iter().map(|t| [("f", t.as_slice())]).collect();
    let docs: Vec<crate::positions_tests::Doc<'_>> = docs.iter().map(|d| d.as_slice()).collect();
    index(&[&docs[..25], &docs[25..]])
}

/// A query's scores as a values source are the search's own, whether a
/// caller reads a document, a batch, or every document of the leaf.
#[test]
fn a_querys_scores_as_values_are_the_searchs() {
    let (_dir, r) = numbered();
    let found = hits(&r, term("f", "a"), None);
    let source = values_source::from_clause(term("f", "a"));
    let want = |doc: i32| found.iter().find(|h| h.0 == doc).map(|h| f64::from(h.1));
    with_searcher(&r, |s| {
        let ctx = ValuesContext::new(s);
        for (leaf, base, max_doc) in [(0, 0, 25), (1, 25, 15)] {
            let mut each = source.get_values(&ctx, leaf, None).unwrap();
            let mut pairs = source.get_values(&ctx, leaf, None).unwrap();
            assert!(pairs.batch_capable());
            for doc in 0..max_doc {
                let value = each
                    .advance_exact(doc)
                    .unwrap()
                    .then(|| each.double_value().unwrap());
                assert_eq!(value, want(base + doc), "{doc}");
            }
            for doc in (0..max_doc - 1).step_by(2) {
                let (mut out, mut has) = ([0.0; 2], [false; 2]);
                pairs
                    .fill_batch(&[doc, doc + 1], &[0.0; 2], &mut out, &mut has)
                    .unwrap();
                for i in 0..2 {
                    let value = has[i].then_some(out[i]);
                    assert_eq!(value, want(base + doc + i as i32), "{doc}");
                }
            }
        }
    });
}

#[test]
fn rescorers_score_the_first_pass_hits_and_explain_the_second() {
    let (_dir, r) = numbered();
    let found = hits(&r, term("f", "a"), None);
    with_searcher(&r, |s| {
        let ctx = ValuesContext::new(s);
        let all = must(Clause::MatchAllDocs(crate::query::MatchAllDocsQuery::new(
            i32::MAX,
        )));
        let first = s.search(&all, 40).unwrap();
        let source = values_source::from_clause(term("f", "a"));
        let by_source = DoubleValuesSourceRescorer::new(
            source,
            std::sync::Arc::new(|_, present, value| if present { value as f32 } else { 0.0 }),
        );
        let mut rescored = by_source.rescore(&ctx, &first, 40).unwrap().score_docs;
        rescored.retain(|h| h.score > 0.0);
        rescored.sort_by_key(|h| h.doc);
        let rescored: Vec<_> = rescored.iter().map(|h| (h.doc, h.score)).collect();
        assert_eq!(rescored, found);

        let by_query = QueryRescorer::with_weight(must(term("f", "a")), 2.0);
        let one = crate::Explanation::match_(1.0, "first");
        for (doc, matched) in [(26, true), (27, false)] {
            let e = by_query.explain(&ctx, &one, doc).unwrap();
            let second = &e.details[1];
            assert_eq!(second.matched, matched);
            if matched {
                let own = s.explain(&must(term("f", "a")), doc).unwrap();
                assert_eq!(e.value, 1.0 + 2.0 * own.value);
                assert_eq!(second.details, [own]);
            } else {
                assert_eq!(e.value, 1.0);
            }
        }
    });
}

/// Seeks onwards, backwards and after `next`, against the sorted terms.
#[test]
fn a_merged_terms_enum_seeks_from_wherever_it_stands() {
    use lucene_codecs::blocktree::SeekStatus;
    let terms: Vec<Vec<String>> = (0..3)
        .map(|leaf| {
            (0..60)
                .filter(|n| n % (leaf + 2) == 0)
                .map(|n| format!("t{n:02}"))
                .collect()
        })
        .collect();
    let tokens: Vec<Vec<(&str, i32)>> = terms
        .iter()
        .map(|t| t.iter().zip(0..).map(|(t, p)| (t.as_str(), p)).collect())
        .collect();
    let docs: Vec<_> = tokens.iter().map(|t| [("f", t.as_slice())]).collect();
    let docs: Vec<[crate::positions_tests::Doc<'_>; 1]> =
        docs.iter().map(|d| [d.as_slice()]).collect();
    let segments: Vec<_> = docs.iter().map(|d| d.as_slice()).collect();
    let (_dir, r) = index(&segments);
    let all: std::collections::BTreeSet<&str> =
        terms.iter().flatten().map(String::as_str).collect();
    let merged = crate::multi_terms::MultiTerms::get_terms(&r, "f")
        .unwrap()
        .unwrap();
    let mut te = merged.iterator().unwrap();
    // a fixed walk over targets between, on and past the terms
    let mut at = 0usize;
    for step in 0..400usize {
        at = match step % 5 {
            0 => (at * 31 + 17) % 64,
            4 => at,
            _ => at + step % 3,
        };
        let target = format!("t{at:02}");
        let want = all.range(target.as_str()..).next().copied();
        let status = te.try_seek_ceil(target.as_bytes()).unwrap();
        let here = te.term().map(|t| String::from_utf8(t.to_vec()).unwrap());
        match want {
            None => assert_eq!(status, SeekStatus::End),
            Some(w) => {
                assert_eq!(here.as_deref(), Some(w), "{target}");
                assert_eq!(status == SeekStatus::Found, w == target);
                let holds = terms.iter().filter(|t| t.iter().any(|t| t == w)).count();
                assert_eq!(te.doc_freq().unwrap(), i32::try_from(holds).unwrap());
                if step % 7 == 0 {
                    let after = all.range(w..).nth(1).copied();
                    let next = te
                        .next()
                        .unwrap()
                        .map(|t| String::from_utf8(t.to_vec()).unwrap());
                    assert_eq!(next.as_deref(), after);
                }
            }
        }
    }
}
