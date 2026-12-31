//! Phrases, spans and intervals over tokens stacked on one position, over
//! several segments, and over clauses that match nothing: the shapes where a
//! shortcut and `PhraseMatcher`/`Spans` can disagree.

use crate::directory_reader::DirectoryReader;
use crate::extended_query::ExtendedQuery;
use crate::index_searcher::IndexSearcher;
use crate::query::{BooleanQuery, Clause, MultiPhraseQuery, PhraseQuery, SpanQuery};
use crate::similarities::{RawTfSimilarity, Similarity};
use crate::spans::SpanNode;
use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_index::index_writer::{
    ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerm,
};
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

const FIELDS: [&str; 2] = ["f", "g"];

/// A document: each field's tokens as `(term, position)`.
pub(crate) type Doc<'a> = &'a [(&'a str, &'a [(&'a str, i32)])];

/// One segment per entry of `segments`.
pub(crate) fn index(segments: &[&[Doc<'_>]]) -> (ByteBuffersDirectory, DirectoryReader) {
    let dir = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        lucene_index::merge_policy::upgrade::LATEST,
    )
    .unwrap();
    w.enable_explicit_documents().unwrap();
    for (n, name) in (0..).zip(FIELDS) {
        w.register_field(
            FieldInfo::new(name, n).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        )
        .unwrap();
    }
    for docs in segments {
        let docs = docs
            .iter()
            .map(|doc| ExplicitDocument {
                stored: Vec::new(),
                fields: ExplicitFields {
                    inverted: doc.iter().map(|(f, tokens)| inverted(f, tokens)).collect(),
                    ..ExplicitFields::default()
                },
            })
            .collect();
        w.add_explicit_documents(docs).unwrap();
        w.commit().unwrap();
    }
    drop(w);
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(reader.segment_readers().len(), segments.len());
    (dir, reader)
}

fn inverted(field: &str, tokens: &[(&str, i32)]) -> InvertedField {
    let mut terms = std::collections::BTreeMap::<&str, Vec<i32>>::new();
    for &(t, p) in tokens {
        terms.entry(t).or_default().push(p);
    }
    InvertedField {
        field_number: i32::try_from(FIELDS.iter().position(|f| *f == field).unwrap()).unwrap(),
        terms: terms
            .into_iter()
            .map(|(t, mut positions)| {
                positions.sort_unstable();
                InvertedTerm {
                    term: t.as_bytes().to_vec(),
                    freq: i32::try_from(positions.len()).unwrap(),
                    positions,
                    offsets: Vec::new(),
                    payloads: Vec::new(),
                }
            })
            .collect(),
        norm: Some(1),
    }
}

pub(crate) fn must(clause: impl Into<Clause>) -> BooleanQuery {
    BooleanQuery {
        must: vec![clause.into()],
        ..Default::default()
    }
}

pub(crate) fn with_searcher<T>(
    reader: &DirectoryReader,
    f: impl FnOnce(&mut IndexSearcher<'_, '_>) -> T,
) -> T {
    let opened = reader.open_segments().unwrap();
    let mut segments = opened.as_open_segments();
    for s in &mut segments {
        s.cache = None;
    }
    let owned = reader
        .field_norms_by_field(&FIELDS.map(String::from))
        .unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    f(&mut IndexSearcher::new(&segments, &norms).unwrap())
}

/// `(doc, score)` by document, under `similarity` or the default BM25.
pub(crate) fn hits(
    reader: &DirectoryReader,
    clause: impl Into<Clause>,
    similarity: Option<&'static dyn Similarity>,
) -> Vec<(i32, f32)> {
    let query = must(clause);
    with_searcher(reader, |s| {
        if let Some(sim) = similarity {
            s.set_similarity(sim);
        }
        let mut out: Vec<_> = s
            .search(&query, 100)
            .unwrap()
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score))
            .collect();
        out.sort_by_key(|&(d, _)| d);
        out
    })
}

/// `(doc, frequency)`: the scores under a similarity that returns `freq`.
fn freqs(reader: &DirectoryReader, clause: impl Into<Clause>) -> Vec<(i32, f32)> {
    static RAW: std::sync::LazyLock<RawTfSimilarity> =
        std::sync::LazyLock::new(RawTfSimilarity::default);
    hits(reader, clause, Some(&*RAW))
}

fn docs(reader: &DirectoryReader, clause: impl Into<Clause>) -> Vec<i32> {
    hits(reader, clause, None)
        .into_iter()
        .map(|(d, _)| d)
        .collect()
}

fn has_matches(reader: &DirectoryReader, clause: impl Into<Clause>, doc: i32) -> bool {
    let clause = clause.into();
    with_searcher(reader, |s| {
        crate::matches::matches(s, &clause, doc).unwrap().is_some()
    })
}

fn extended(q: ExtendedQuery) -> Clause {
    Clause::Extended(Box::new(q))
}

/// `ExactPhraseMatcher` counts one match per occurrence of the phrase's
/// first term, whichever term is the rarest: a token repeated on its position
/// counts when it is the first term's and not when it is another's.
#[test]
fn exact_phrase_counts_the_first_terms_occurrences() {
    let (_dir, r) = index(&[&[
        // `a` twice on position 0; `b` is rarer.
        &[("f", &[("a", 0), ("a", 0), ("b", 1), ("c", 2)])],
        &[("f", &[("a", 0)])],
        &[("f", &[("a", 0), ("b", 1), ("c", 2)])],
        // `y` twice on position 1; `y` is rarer.
        &[("f", &[("x", 0), ("y", 1), ("y", 1), ("z", 2), ("a", 9)])],
        &[("f", &[("x", 0), ("y", 1), ("z", 2)])],
        &[("f", &[("x", 0)])],
    ]]);
    assert_eq!(
        freqs(&r, PhraseQuery::new("f", ["a", "b"])),
        [(0, 2.0), (2, 1.0)]
    );
    assert_eq!(
        freqs(&r, PhraseQuery::new("f", ["a", "b", "c"])),
        [(0, 2.0), (2, 1.0)]
    );
    assert_eq!(
        freqs(&r, PhraseQuery::new("f", ["x", "y"])),
        [(3, 1.0), (4, 1.0)]
    );
    assert_eq!(
        freqs(&r, PhraseQuery::new("f", ["x", "y", "z"])),
        [(3, 1.0), (4, 1.0)]
    );
    // The default similarity's own scorers.
    let bm25 = hits(&r, PhraseQuery::new("f", ["a", "b"]), None);
    assert!(bm25[0].1 > bm25[1].1);
    let bm25 = hits(&r, PhraseQuery::new("f", ["x", "y"]), None);
    assert_eq!(bm25[0].1, bm25[1].1);
}

/// `ArrayUtil.timSort(postingsFreqs)`: of two terms on the phrase's first
/// position the one that sorts first leads, and a position's fewer
/// alternatives before its more.
#[test]
fn exact_phrase_ties_on_position_are_led_by_the_smaller_term() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0), ("a", 0), ("b", 0), ("c", 1)])],
        &[("f", &[("a", 0), ("b", 0), ("c", 1)])],
        &[("f", &[("a", 0)])],
        &[("f", &[("b", 0)])],
    ]]);
    for terms in [
        [("a", 0), ("b", 0), ("c", 1)],
        [("b", 0), ("a", 0), ("c", 1)],
    ] {
        let q = PhraseQuery::with_positions("f", terms).unwrap();
        assert_eq!(freqs(&r, q), [(0, 2.0), (1, 1.0)], "{terms:?}");
    }
    // {b} (one alternative) leads {a, zz} (two), then {a} leads {b, zz}.
    for (single, wide, want) in [("b", "a", 1.0), ("a", "b", 2.0)] {
        let q = MultiPhraseQuery::with_positions(
            "f",
            [(vec![wide, "zz"], 0), (vec![single], 0), (vec!["c"], 1)],
        )
        .unwrap();
        assert_eq!(freqs(&r, q), [(0, want), (1, 1.0)], "{single}");
    }
}

/// `SloppyPhraseMatcher.gatherRptGroups`: two positions of the query with one
/// offset are not a repetition, so one occurrence serves both.
#[test]
fn sloppy_phrases_share_an_occurrence_between_equal_offsets() {
    let (_dir, r) = index(&[&[
        &[("f", &[("x", 0), ("a", 1)])],
        &[("f", &[("x", 0), ("a", 1), ("a", 2)])],
    ]]);
    let at = [("x", 0), ("a", 1), ("a", 1)];
    let phrase = PhraseQuery::with_positions("f", at).unwrap().with_slop(1);
    let multi = MultiPhraseQuery::with_positions("f", at.map(|(t, p)| (vec![t], p)))
        .unwrap()
        .with_slop(1);
    assert_eq!(freqs(&r, phrase.clone())[0], (0, 1.0));
    assert_eq!(freqs(&r, multi.clone()), freqs(&r, phrase.clone()));
    for doc in [0, 1] {
        assert!(has_matches(&r, phrase.clone(), doc), "{doc}");
        assert!(has_matches(&r, multi.clone(), doc), "{doc}");
    }
}

/// Two repeated terms: once a collision has moved a queued slot, what comes
/// off the queue next is up to Lucene's heap. The frequencies are Lucene's.
#[test]
fn two_repeated_terms_pop_in_the_heaps_order() {
    let texts = [
        "t0 t0 t0 t0 t0 t0 t0 t0 t1 t2 t2 t1 t0 t0 t1 t0 t0 t0 t0 t1 t0 t2 t0 t0 t0 t2 t1 t0 t0 t0 \
         t0 t1 t0 t1 t0 t1",
        "t0 t2 t2 t0 t1 t0 t0 t1 t0 t0 t0 t0 t0 t1 t0 t1 t0 t0 t2 t0 t0 t1 t0 t0 t1 t2 t0 t0 t1",
    ];
    let bodies = texts.map(|t| t.split_whitespace().zip(0..).collect::<Vec<_>>());
    let fields = [[("f", &bodies[0][..])], [("f", &bodies[1][..])]];
    let (_dir, r) = index(&[&[&fields[0], &fields[1]]]);
    let phrase = PhraseQuery::with_positions("f", [("t0", 0), ("t1", 2), ("t1", 3), ("t0", 3)])
        .unwrap()
        .with_slop(5);
    assert_eq!(freqs(&r, phrase), [(0, 4.65), (1, 4.433_333_4)]);
}

/// The phrase helpers a caller runs on one segment read explicit positions.
#[test]
fn direct_phrase_helpers_keep_the_gap() {
    #[derive(Default)]
    struct Hits(Vec<(i32, f32)>);
    impl crate::Collector for Hits {
        fn collect(&mut self, doc: i32) {
            self.0.push((doc, 0.0));
        }
    }
    impl crate::collector::ScoringCollector for Hits {
        fn collect(&mut self, doc: i32, score: f32) {
            self.0.push((doc, score));
        }
    }
    let docs = |h: Hits| h.0.into_iter().map(|(d, _)| d).collect::<Vec<_>>();
    // `once` holds a term in one document only, which has no `.doc` stream.
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0), ("b", 1), ("once", 1)])],
        &[("f", &[("a", 0), ("x", 1), ("b", 2), ("only", 2)])],
    ]]);
    let opened = r.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let s = &segs[0];
    for (second, slop, want) in [
        ("b", 0, vec![1]),
        ("b", 1, vec![0, 1]),
        ("only", 0, vec![1]),
        ("once", 0, vec![]),
    ] {
        let label = format!("{second}~{slop}");
        let p = PhraseQuery::with_positions("f", [("a", 0), (second, 2)])
            .unwrap()
            .with_slop(slop);
        let m = MultiPhraseQuery::with_positions("f", [(vec!["a"], 0), (vec![second], 2)])
            .unwrap()
            .with_slop(slop);
        let (doc_in, pos_in) = (s.doc_in, s.pos_in);
        let mut h = Hits::default();
        crate::search_phrase_query(s.fields, doc_in, pos_in, None, None, &p, &mut h).unwrap();
        assert_eq!(docs(h), want, "{label}");
        let mut h = Hits::default();
        crate::search_phrase_query_scored(s.fields, doc_in, pos_in, None, None, &p, None, &mut h)
            .unwrap();
        assert_eq!(docs(h), want, "scored {label}");
        let mut h = Hits::default();
        crate::search_multi_phrase_query(s.fields, doc_in, pos_in, None, None, &m, &mut h).unwrap();
        assert_eq!(docs(h), want, "multi {label}");
    }
}

/// `MultiPhraseWeight` builds one similarity over the reader: a term absent
/// from a segment still weighs that segment's hits.
#[test]
fn direct_multi_phrase_scores_equal_documents_equally_across_segments() {
    let doc: Doc<'_> = &[("f", &[("a", 0), ("b", 1)])];
    let (_dir, r) = index(&[&[doc, &[("f", &[("a", 0), ("c", 1)])]], &[doc, doc]]);
    let q = MultiPhraseQuery::new("f", [vec!["a"], vec!["b", "c"]]);
    let opened = r.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let global = crate::multi_segment::global_boolean_stats(&segs, &must(q.clone())).unwrap();
    let mut scores = Vec::new();
    for s in &segs {
        struct Scores<'a>(&'a mut Vec<f32>);
        impl crate::collector::ScoringCollector for Scores<'_> {
            fn collect(&mut self, _doc: i32, score: f32) {
                self.0.push(score);
            }
        }
        crate::search_multi_phrase_query_scored_with_stats(
            s.fields,
            s.doc_in,
            s.pos_in,
            None,
            None,
            &q,
            None,
            Some(&global),
            &mut Scores(&mut scores),
        )
        .unwrap();
    }
    assert_eq!(scores.len(), 4);
    assert!(scores.iter().all(|s| *s == scores[0]), "{scores:?}");
}

/// The path that runs each alternative of a wide position as its own phrase
/// counts what the union of them does.
#[test]
fn wide_alternatives_count_as_their_union() {
    let wide = ["p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8"];
    let (_dir, r) = index(&[&[
        // Two alternatives stacked after `a`, before `b`.
        &[("f", &[("a", 0), ("p1", 1), ("p2", 1), ("b", 2)])],
        &[("f", &[("a", 0), ("p3", 1), ("b", 2)])],
        &[("f", &[("a", 0), ("a", 0), ("p3", 1), ("p4", 1), ("b", 2)])],
        &[(
            "f",
            &[("a", 0), ("a", 3), ("p1", 1), ("p5", 4), ("b", 2), ("b", 5)],
        )],
    ]]);
    let q = |slots: Vec<Vec<&str>>| MultiPhraseQuery::new("f", slots);
    // `a` leads: one match each time it occurs.
    let want = [(0, 1.0), (1, 1.0), (2, 2.0), (3, 2.0)];
    assert_eq!(freqs(&r, q(vec![vec!["a"], wide.to_vec()])), want);
    assert_eq!(
        freqs(&r, q(vec![vec!["a"], wide.to_vec(), vec!["b"]])),
        want
    );
    let gap = MultiPhraseQuery::with_positions("f", [(vec!["a"], 3), (wide.to_vec(), 4)]).unwrap();
    assert_eq!(freqs(&r, gap), want);
    // The alternatives lead: one match for each of them.
    let want = [(0, 2.0), (1, 1.0), (2, 2.0), (3, 2.0)];
    assert_eq!(freqs(&r, q(vec![wide.to_vec(), vec!["b"]])), want);
    assert_eq!(docs(&r, q(vec![vec!["a"], wide.to_vec()])), [0, 1, 2, 3]);
}

/// `MultiPhraseWeight.getPhraseMatcher`: a position without postings is no
/// scorer.
#[test]
fn an_empty_position_matches_nothing() {
    let (_dir, r) = index(&[&[&[("f", &[("a", 0), ("b", 1)])]]]);
    let wide = vec!["a", "b", "c", "d", "e", "g", "h", "i"];
    for slots in [
        vec![wide.clone(), vec![]],
        vec![wide, vec!["b"], vec![]],
        vec![vec!["a"], vec![]],
    ] {
        assert!(docs(&r, MultiPhraseQuery::new("f", slots)).is_empty());
    }
}

/// Two branches of a disjunction that name one term advance on their own.
#[test]
fn span_branches_naming_one_term_do_not_share_its_cursor() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0)])],
        &[("f", &[("a", 0), ("b", 1)])],
        &[("f", &[("a", 0)])],
        &[("f", &[("a", 0), ("b", 1), ("a", 5)])],
    ]]);
    let a = || SpanQuery::span_term("f", "a");
    let near = SpanQuery::span_near([a(), SpanQuery::span_term("f", "b")], 0, true);
    for clauses in [vec![a(), near.clone()], vec![near.clone(), a()]] {
        let q = Clause::Span(SpanQuery::SpanOr { clauses });
        assert_eq!(freqs(&r, q), [(0, 1.0), (1, 2.0), (2, 1.0), (3, 3.0)]);
    }
}

/// `LogOddsFusionQuery.rewrite` drops the children that rewrite to
/// `MatchNoDocsQuery` before it counts them.
#[test]
fn fusion_drops_children_that_rewrite_to_nothing() {
    use crate::extended_query::{BayesianScoreQuery, LogOddsFusionQuery};
    let (_dir, r) = index(&[&[&[("f", &[("a", 0)])]]]);
    let bayes = |alpha| {
        extended(ExtendedQuery::BayesianScore(
            BayesianScoreQuery::new(
                Clause::MatchAllDocs(crate::query::MatchAllDocsQuery::new(1)),
                alpha,
                1.0,
                0.0,
            )
            .unwrap(),
        ))
    };
    let fuse = |extra: Vec<Clause>| {
        let clauses: Vec<Clause> = [bayes(1.0), bayes(2.0)].into_iter().chain(extra).collect();
        extended(ExtendedQuery::LogOddsFusion(
            LogOddsFusionQuery::new(clauses, 0.0, None, None).unwrap(),
        ))
    };
    let want = hits(&r, fuse(vec![]), None);
    assert_eq!(want.len(), 1);
    let no_terms = Vec::<Vec<u8>>::new();
    let empty_phrase = PhraseQuery::new("f", no_terms.clone());
    for nothing in [
        Clause::from(MultiPhraseQuery::new("f", Vec::<Vec<&str>>::new())),
        Clause::from(MultiPhraseQuery::new("f", vec![Vec::<&str>::new()])),
        Clause::from(empty_phrase.clone()),
        Clause::Boolean(Box::default()),
        Clause::Boolean(Box::new(must(empty_phrase))),
    ] {
        assert_eq!(
            hits(&r, fuse(vec![nothing.clone()]), None),
            want,
            "{nothing:?}"
        );
    }
    // A term no segment holds is still a signal.
    let absent = Clause::Term(crate::query::TermQuery::new("f", "absent"));
    assert_ne!(hits(&r, fuse(vec![absent]), None), want);
}

fn node(q: SpanNode) -> Clause {
    extended(ExtendedQuery::Span(q))
}

/// `SpanOrQuery`/`SpanNearQuery` take the first field any clause has: an
/// expansion to nothing in front does not hide the rest.
#[test]
fn a_leading_empty_span_disjunction_is_ignored() {
    let (_dir, r) = index(&[&[&[("f", &[("a", 0), ("b", 1)])], &[("f", &[("a", 0)])]]]);
    let empty = || SpanNode::or(vec![]).unwrap();
    let term = |t: &str| SpanNode::term("f", t);
    let or = SpanNode::or(vec![empty(), term("a")]).unwrap();
    let near = SpanNode::near(vec![or.clone(), term("b")], 0, true).unwrap();
    let plain = SpanNode::or(vec![term("a")]).unwrap();
    assert_eq!(
        hits(&r, node(or.clone()), None),
        hits(&r, node(plain), None)
    );
    assert_eq!(freqs(&r, node(near)), [(0, 1.0)]);
    assert!(has_matches(&r, node(or.clone()), 1));
    assert_eq!(crate::query_visitor::extract_terms(&node(or)).len(), 1);

    let core = SpanQuery::SpanOr {
        clauses: vec![
            SpanQuery::SpanOr { clauses: vec![] },
            SpanQuery::span_term("f", "a"),
        ],
    };
    assert_eq!(freqs(&r, Clause::Span(core.clone())), [(0, 1.0), (1, 1.0)]);
    assert_eq!(
        crate::query_visitor::extract_terms(&Clause::Span(core)).len(),
        1
    );
}

fn masked(term: &str, field: &str) -> SpanNode {
    SpanNode::FieldMasking {
        inner: Box::new(SpanNode::term("f", term)),
        field: field.into(),
    }
}

/// `SpanWeight.collStatsFromTermFields`: a mask no document has is scored
/// from the fields its terms come from.
#[test]
fn a_mask_without_documents_scores_from_its_terms_fields() {
    let (_dir, r) = index(&[&[
        &[("f", &[("a", 0)])],
        &[("f", &[("a", 0), ("b", 1)])],
        &[("f", &[("c", 0)])],
    ]]);
    let or =
        |field: &str| node(SpanNode::or(vec![masked("a", field), masked("b", field)]).unwrap());
    let got = hits(&r, or("missing"), None);
    assert_eq!(got.len(), 2);
    assert!(got[0].1 > 0.0 && got[1].1 > got[0].1, "{got:?}");
    // Every document's norm is the default one here, so the real field's
    // statistics give the real field's scores.
    assert_eq!(got, hits(&r, or("f"), None));
    let explained = with_searcher(&r, |s| s.explain(&must(or("missing")), 1).unwrap());
    assert_eq!(explained.value, got[1].1);
}

/// `searcher.collectionStatistics(maskField)` counts the whole reader.
#[test]
fn a_masks_statistics_are_the_readers() {
    let hit: Doc<'_> = &[("f", &[("a", 0)]), ("g", &[("x", 0)])];
    let other: Doc<'_> = &[("g", &[("x", 0)])];
    let small = [hit, other];
    let mut large = vec![other; 10];
    large[0] = hit;
    let (_dir, r) = index(&[&small, &large]);
    let got = hits(
        &r,
        node(SpanNode::or(vec![masked("a", "g"), masked("b", "g")]).unwrap()),
        None,
    );
    assert_eq!(got.iter().map(|h| h.0).collect::<Vec<_>>(), [0, 2]);
    assert_eq!(got[0].1, got[1].1);
    let want = crate::similarity::idf(2, 12);
    assert!((got[0].1 / want - 0.45).abs() < 0.1, "{got:?} {want}");
}

/// `IntervalsSource.visit`: an interval query reports its sources' terms,
/// on their own fields and without what it excludes.
#[test]
fn interval_queries_report_their_terms() {
    use crate::intervals::{IntervalQuery, Intervals};
    use crate::query_visitor::Term;
    let term = |t: &str| Intervals::term(t);
    let q = |source| extended(ExtendedQuery::Interval(IntervalQuery::new("f", source)));
    let source = Intervals::ordered(vec![
        Intervals::maxgaps(3, Intervals::unordered(vec![term("a"), term("b")])).unwrap(),
        Intervals::fix_field("g", Intervals::extend(term("c"), 1, 1)),
        Intervals::not_containing(term("d"), term("excluded")).unwrap(),
        Intervals::at_least(1, vec![term("e"), term("h")]),
        Intervals::or(vec![term("i"), Intervals::no_intervals("none")]).unwrap(),
        Intervals::wildcard(*b"literal", 10).unwrap(),
        Intervals::before(term("j"), term("k")).unwrap(),
    ]);
    let got: Vec<Term> = crate::query_visitor::extract_terms(&q(source))
        .into_iter()
        .collect();
    let mut want: Vec<Term> = ["a", "b", "d", "e", "h", "i", "j", "k", "literal"]
        .map(|t| Term::new("f", t))
        .into();
    want.push(Term::new("g", "c"));
    assert_eq!(got, want);
}

/// A minimum of none has no interval to minimise.
#[test]
fn at_least_zero_sources_ends() {
    use crate::intervals::{IntervalQuery, Intervals};
    let (_dir, r) = index(&[&[&[("f", &[("a", 0), ("b", 1)])]]]);
    for min in [0, -1] {
        let source = Intervals::at_least(min, vec![Intervals::term("a"), Intervals::term("b")]);
        let q = extended(ExtendedQuery::Interval(IntervalQuery::new("f", source)));
        assert!(docs(&r, q).is_empty());
    }
}

/// Two unequal disjunctions nested a dozen deep are told apart by their
/// hashes, not by comparing every leaf with every leaf.
#[test]
fn deep_interval_disjunctions_compare_by_hash() {
    use crate::intervals::{Intervals, IntervalsSource};
    fn nest(depth: usize, leaf: &str, flip: bool) -> IntervalsSource {
        if depth == 0 {
            return Intervals::term(leaf);
        }
        // Wrapped, so the disjunctions do not merge.
        let mut sides: Vec<_> = ["l", "r"]
            .iter()
            .map(|side| Intervals::extend(nest(depth - 1, &format!("{leaf}{side}"), flip), 1, 0))
            .collect();
        if flip {
            sides.reverse();
        }
        Intervals::or(sides).unwrap()
    }
    assert_eq!(nest(12, "a", false), nest(12, "a", true));
    assert_ne!(nest(12, "a", false), nest(12, "b", false));

    // Equal sources collapse, in their first place, whatever sits between.
    let many = (0..5_000).map(|i| Intervals::term(format!("t{}", i % 2_500)));
    let IntervalsSource::Disjunction { sources, .. } = Intervals::or(many.collect()).unwrap()
    else {
        panic!("a disjunction");
    };
    assert_eq!(sources.len(), 2_500);
    assert_eq!(sources[7], Intervals::term("t7"));
}

/// `ConjunctionDISI` confirms the cheaper two-phase clause first: a near that
/// fails cheaply spares its sibling's positions.
#[test]
fn span_conjunctions_confirm_the_cheapest_clause_first() {
    let mut tokens: Vec<(&str, i32)> = (0..2_000).map(|i| ("a", i)).collect();
    tokens.extend([("b", 2_000), ("d", 2_001), ("c", 2_002)]);
    let doc: Doc<'_> = &[("f", &tokens)];
    let (_dir, r) = index(&[&[doc, doc]]);
    let near = |a: &str, b: &str| {
        SpanNode::near(
            vec![SpanNode::term("f", a), SpanNode::term("f", b)],
            0,
            true,
        )
        .unwrap()
    };
    let q = SpanNode::near(vec![near("a", "b"), near("c", "d")], 0, true).unwrap();
    // The outer near and the cheap inner one, in each of two documents.
    crate::spans::NEAR_CONFIRMS.check(4..=4, || assert!(docs(&r, node(q)).is_empty()));
}

/// A near one of whose terms the segment lacks reads no postings at all.
#[test]
fn a_direct_near_missing_a_term_reads_nothing() {
    let (_dir, r) = index(&[&[&[("f", &[("a", 0), ("b", 1)])]]]);
    let opened = r.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let run = |terms: [&str; 2]| {
        let near = SpanQuery::span_near(terms.map(|t| SpanQuery::span_term("f", t)), 0, true);
        // Without a `.pos` input, reading a position is an error.
        crate::span_doc_extents(segs[0].fields, segs[0].doc_in, None, None, None, &near)
    };
    assert!(run(["absent", "a"]).unwrap().is_empty());
    assert!(run(["a", "b"]).is_err());
}

/// Disjunctions of nears that share terms, nested either way, score as the
/// span classes themselves do.
#[test]
fn shared_terms_under_disjunctions_score_as_the_span_classes() {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    const WORDS: [&str; 4] = ["a", "b", "c", "d"];
    let docs: Vec<Vec<(&str, i32)>> = (0..400)
        .map(|_| {
            let len = i32::try_from(below(9)).unwrap();
            let mut tokens: Vec<_> = (0..=len)
                .map(|p| (WORDS[usize::try_from(below(4)).unwrap()], p))
                .collect();
            tokens.dedup_by_key(|t| t.1);
            tokens
        })
        .collect();
    type Fields<'a> = [(&'a str, &'a [(&'a str, i32)]); 1];
    let fields: Vec<Fields<'_>> = docs.iter().map(|d| [("f", &d[..])]).collect();
    let segment: Vec<Doc<'_>> = fields.iter().map(|d| &d[..]).collect();
    let (_dir, r) = index(&[&segment]);

    let word = |w: &str| (SpanQuery::span_term("f", w), SpanNode::term("f", w));
    type Both = (SpanQuery, SpanNode);
    let near = |slop: i32, ordered: bool, of: Vec<Both>| -> Both {
        let (q, n): (Vec<_>, Vec<_>) = of.into_iter().unzip();
        (
            SpanQuery::span_near(q, slop.try_into().unwrap(), ordered),
            SpanNode::near(n, slop, ordered).unwrap(),
        )
    };
    let or = |of: Vec<Both>| -> Both {
        let (q, n): (Vec<_>, Vec<_>) = of.into_iter().unzip();
        (SpanQuery::span_or(q), SpanNode::or(n).unwrap())
    };
    let ab = |ordered| near(1, ordered, vec![word("a"), word("b")]);
    let bc = |ordered| near(0, ordered, vec![word("b"), word("c")]);
    for (q, node_q) in [
        or(vec![ab(true), bc(true)]),
        or(vec![ab(false), bc(true), word("b")]),
        or(vec![word("d"), or(vec![ab(true), bc(false)]), ab(true)]),
        near(3, true, vec![or(vec![ab(true), bc(true)]), word("d")]),
        near(4, false, vec![word("d"), or(vec![bc(true), ab(true)])]),
        or(vec![
            near(2, true, vec![or(vec![ab(true), word("c")]), word("d")]),
            ab(true),
        ]),
    ] {
        let got = hits(&r, Clause::Span(q), None);
        assert!(!got.is_empty());
        assert_eq!(got, hits(&r, node(node_q), None));
    }
}

/// An exact total for a lone span or interval query comes from the one pass
/// that ranks it.
#[test]
fn lone_spans_and_intervals_count_while_they_rank() {
    use crate::intervals::{IntervalQuery, Intervals};
    let interval = IntervalQuery::new("f", Intervals::term("a"));
    for lone in [
        Clause::Span(SpanQuery::span_term("f", "a")),
        node(SpanNode::term("f", "a")),
        extended(ExtendedQuery::Interval(interval)),
    ] {
        assert!(crate::multi_segment::lone_unbounded_leaf(&must(lone)));
    }
}

/// `BooleanScorer` without buckets: a count of terms beside a phrase or a
/// span marks a window of bits at a time, and a candidate a term already
/// marked skips its positions. Windows of 4096 documents are crossed, and
/// the phrase's candidates include documents whose terms are not adjacent.
#[test]
fn a_count_of_terms_beside_positions_is_their_union() {
    let tokens: Vec<Vec<(&str, i32)>> = (0..9000)
        .map(|i| {
            let mut t = vec![("x", 9)];
            if i % 3 == 0 {
                t.push(("t", 8));
            }
            if i % 5 == 0 {
                t.extend([("a", 0), ("b", 1)]);
            } else if i % 7 == 0 {
                t.extend([("a", 0), ("b", 4)]);
            }
            t
        })
        .collect();
    type Field<'a> = (&'a str, &'a [(&'a str, i32)]);
    let fields: Vec<[Field<'_>; 1]> = tokens.iter().map(|t| [("f", t.as_slice())]).collect();
    let docs: Vec<Doc<'_>> = fields.iter().map(|f| f.as_slice()).collect();
    let (_dir, r) = index(&[&docs]);
    let opened = r.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let want = (0..9000).filter(|i| i % 3 == 0 || i % 5 == 0).count() as u64;
    let phrase = Clause::Phrase(PhraseQuery::new("f", ["a", "b"]));
    let span = Clause::Span(SpanQuery::span_near(
        [
            SpanQuery::span_term("f", "a"),
            SpanQuery::span_term("f", "b"),
        ],
        0,
        true,
    ));
    for positional in [phrase, span] {
        let term = Clause::Term(crate::TermQuery::new("f", b"t".to_vec()));
        for should in [
            vec![term.clone(), positional.clone()],
            vec![positional.clone(), term.clone()],
        ] {
            let q = BooleanQuery::new().with_should(should);
            assert_eq!(crate::count_boolean_query_segment(seg, &q).unwrap(), want);
        }
        let alone = BooleanQuery::new().with_should([positional.clone(), positional]);
        let phrases = (0..9000).filter(|i| i % 5 == 0).count() as u64;
        assert_eq!(
            crate::count_boolean_query_segment(seg, &alone).unwrap(),
            phrases
        );
    }
}

/// Nested unscored disjunctions beside terms (an unscored `combined_fields`
/// is one) mark their members' blocks straight into the union's window,
/// which starts on a word: the count is the union's whatever document the
/// first match is, across windows.
#[test]
fn a_count_of_nested_disjunctions_is_their_union() {
    let tokens: Vec<Vec<(&str, i32)>> = (0..13_000)
        .map(|i| {
            let mut t = vec![("x", 0)];
            for (name, m) in [("a", 7), ("b", 11), ("c", 13), ("d", 5)] {
                if i % m == 3 {
                    t.push((name, 1));
                }
            }
            t
        })
        .collect();
    type Field<'a> = (&'a str, &'a [(&'a str, i32)]);
    let fields: Vec<[Field<'_>; 1]> = tokens.iter().map(|t| [("f", t.as_slice())]).collect();
    let docs: Vec<Doc<'_>> = fields.iter().map(|f| f.as_slice()).collect();
    let (_dir, r) = index(&[&docs]);
    let opened = r.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let term = |t: &str| Clause::Term(crate::TermQuery::new("f", t.as_bytes().to_vec()));
    let or = |a: &str, b: &str| {
        Clause::Boolean(Box::new(
            BooleanQuery::new().with_should([term(a), term(b)]),
        ))
    };
    let want = |ms: &[i32]| {
        (0..13_000)
            .filter(|i| ms.iter().any(|m| i % m == 3))
            .count() as u64
    };
    let q = BooleanQuery::new().with_should([or("a", "b"), or("c", "d")]);
    assert_eq!(
        crate::count_boolean_query_segment(seg, &q).unwrap(),
        want(&[7, 11, 13, 5])
    );
    let q = BooleanQuery::new().with_should([term("d"), or("a", "b")]);
    assert_eq!(
        crate::count_boolean_query_segment(seg, &q).unwrap(),
        want(&[5, 7, 11])
    );
    let q = BooleanQuery::new().with_should([or("a", "b"), term("c")]);
    assert_eq!(
        crate::count_boolean_query_segment(seg, &q).unwrap(),
        want(&[7, 11, 13])
    );
}
