//! Every way a boolean with `MUST_NOT` clauses is scored (`ReqExclBulkScorer`
//! in Lucene: any bulk scorer, wrapped with the exclusions as accept docs)
//! gives what the definition gives: the positive part's hits and scores,
//! minus every document an exclusion matches. Checked over each positive
//! shape this crate scores in bulk (term, conjunction, disjunction,
//! required + optional, filters (bit sets, two-phase, batch-confirmed),
//! `minimum_should_match`, phrase), each
//! exclusion shape (dense term, mid-density term, sparse term, several
//! terms, phrase, absent term), with and without deleted documents, for top
//! hits, every hit (`COMPLETE`) and counts, and repeated past the query cache's admission so the
//! cached exclusion masks are taken too.

use std::collections::HashMap;

use lucene_index::buffered_updates::Term;
use lucene_index::document::{Document, NumericDocValuesField, Store, StringField, TextField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::collector::{ScoreMode, ScoringCollector};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::function::FunctionMatchQuery;
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::query::{BooleanQuery, Clause, ConstantScoreQuery, PhraseQuery, TermQuery};
use lucene_search::TotalHitsRelation;
use lucene_store::ByteBuffersDirectory;

/// Two segments past the query cache's minimum size (10,000 documents) and
/// one below it.
const SEGMENTS: [usize; 3] = [12_000, 10_240, 700];
/// Past the cache's admission (five uses), so cached masks are read too.
const REPEATS: usize = 7;

/// A fixed sequence, so a failure replays.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// `true` with probability `per_mille / 1000`.
    fn chance(&mut self, per_mille: u64) -> bool {
        self.next() % 1000 < per_mille
    }
}

/// Terms by how many documents in a thousand carry them.
const DENSITIES: [(&str, u64); 8] = [
    ("all", 970),
    ("half", 500),
    ("a", 400),
    ("b", 300),
    ("c", 200),
    ("q", 250),
    ("rare", 8),
    ("del", 100),
];

fn build(dir: &ByteBuffersDirectory, deletes: bool) {
    let version = LuceneVersion {
        major: 10,
        minor: 6,
        bugfix: 1,
    };
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", version).unwrap();
    let mut rng = SplitMix(0x5EED);
    for size in SEGMENTS {
        for _ in 0..size {
            let mut words = Vec::new();
            for (term, per_mille) in DENSITIES {
                if rng.chance(per_mille) {
                    // Some documents repeat a term, so frequencies differ.
                    let times = 1 + (rng.next() % 3) as usize;
                    words.extend(std::iter::repeat_n(term, times));
                }
            }
            // A filler word apart from the rest keeps lengths, and so norms,
            // varied, and breaks up `a b` phrases.
            words.extend(std::iter::repeat_n("x", (rng.next() % 4) as usize));
            let shuffle = rng.next() as usize;
            if !words.is_empty() {
                let k = shuffle % words.len();
                words.rotate_left(k);
            }
            let mut d = Document::new();
            d.add(TextField::new("body", words.join(" "), Store::No));
            d.add(NumericDocValuesField::new("n", (rng.next() % 10) as i64));
            if words.contains(&"del") {
                d.add(StringField::new("gone", "y", Store::No));
            }
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    if deletes {
        w.delete_documents_by_term(&[Term::new("gone", "y")])
            .unwrap();
        w.commit().unwrap();
    }
}

fn t(term: &str) -> Clause {
    Clause::Term(TermQuery::new("body", term))
}

/// A two-phase filter that confirms a batch of candidates at once.
fn n_below(limit: f64) -> Clause {
    FunctionMatchQuery::new(
        lucene_search::values_source::from_long_field("n"),
        std::sync::Arc::new(move |n: f64| n < limit),
    )
    .into()
}

fn phrase(a: &str, b: &str) -> Clause {
    PhraseQuery::new("body", [a, b]).into()
}

/// The positive shapes, without exclusions.
fn positives() -> Vec<(&'static str, BooleanQuery)> {
    let q = BooleanQuery::new;
    vec![
        ("a", q().with_must([t("a")])),
        ("+a +b", q().with_must([t("a"), t("b")])),
        ("+half +b", q().with_must([t("half"), t("b")])),
        ("a b c", q().with_should([t("a"), t("b"), t("c")])),
        ("+a ?b", q().with_must([t("a")]).with_should([t("b")])),
        (
            "+a +b ?c",
            q().with_must([t("a"), t("b")]).with_should([t("c")]),
        ),
        (
            "+a ?b ?c",
            q().with_must([t("a")]).with_should([t("b"), t("c")]),
        ),
        ("#a", q().with_filter([t("a")])),
        ("+a #b", q().with_must([t("a")]).with_filter([t("b")])),
        (
            "+a #(b)",
            q().with_must([t("a")])
                .with_filter([Clause::from(ConstantScoreQuery::new(t("b"), 1.0))]),
        ),
        (
            "2 of (a b c)",
            q().with_should([t("a"), t("b"), t("c")])
                .with_minimum_should_match(2),
        ),
        ("\"a b\"", q().with_must([phrase("a", "b")])),
        (
            "+\"a b\" ?c",
            q().with_must([phrase("a", "b")]).with_should([t("c")]),
        ),
        ("half", q().with_must([t("half")])),
        (
            "+a #(n<7)",
            q().with_must([t("a")]).with_filter([n_below(7.0)]),
        ),
        (
            "+half #(n<3)",
            q().with_must([t("half")]).with_filter([n_below(3.0)]),
        ),
        (
            "+a #\"b c\"",
            q().with_must([t("a")]).with_filter([phrase("b", "c")]),
        ),
        (
            "+half #\"a b\"",
            q().with_must([t("half")]).with_filter([phrase("a", "b")]),
        ),
    ]
}

/// The exclusion shapes.
fn exclusions() -> Vec<(&'static str, Vec<Clause>)> {
    vec![
        ("-all", vec![t("all")]),
        ("-half", vec![t("half")]),
        ("-q", vec![t("q")]),
        ("-rare", vec![t("rare")]),
        ("-q -rare", vec![t("q"), t("rare")]),
        ("-\"b c\"", vec![phrase("b", "c")]),
        ("-absent", vec![t("absent")]),
    ]
}

/// Every live document `query` matches, with its score.
fn all_hits(searcher: &IndexSearcher<'_, '_>, query: &BooleanQuery) -> HashMap<i32, f32> {
    let n = searcher.max_doc() as usize;
    searcher
        .search(query, n)
        .unwrap()
        .score_docs
        .into_iter()
        .map(|d| (d.doc, d.score))
        .collect()
}

/// Every match with its score, `ScoreMode.COMPLETE`: the batch paths that
/// stand in for `DefaultBulkScorer` when nothing prunes.
#[derive(Default)]
struct Complete(Vec<(i32, f32)>);

impl ScoringCollector for Complete {
    fn collect(&mut self, doc: i32, score: f32) {
        self.0.push((doc, score));
    }
    fn score_mode(&self) -> ScoreMode {
        ScoreMode::Complete
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-5 * a.abs().max(b.abs()).max(1.0)
}

fn check(searcher: &IndexSearcher<'_, '_>, deletes: bool) -> usize {
    let mut cases = 0;
    let mut excluded_by: HashMap<&str, Vec<i32>> = HashMap::new();
    for (name, clauses) in exclusions() {
        let mut docs = Vec::new();
        for c in clauses {
            docs.extend(all_hits(searcher, &BooleanQuery::new().with_must([c])).into_keys());
        }
        excluded_by.insert(name, docs);
    }
    for (pname, positive) in positives() {
        let base = all_hits(searcher, &positive);
        assert!(!base.is_empty(), "{pname} matches nothing");
        for (ename, clauses) in exclusions() {
            let excluded = &excluded_by[ename];
            let mut want: Vec<(i32, f32)> = base
                .iter()
                .filter(|(d, _)| !excluded.contains(d))
                .map(|(&d, &s)| (d, s))
                .collect();
            want.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
            let query = positive.clone().with_must_not(clauses);
            let at = format!("{pname} {ename} deletes={deletes}");
            for round in 0..REPEATS {
                let at = format!("{at} round={round}");
                assert_eq!(
                    searcher.count(&query).unwrap(),
                    want.len() as u64,
                    "count {at}"
                );
                let mut complete = Complete::default();
                searcher.search_collector(&query, &mut complete).unwrap();
                complete.0.sort_by_key(|h| h.0);
                let mut every = want.clone();
                every.sort_by_key(|h| h.0);
                assert_eq!(complete.0.len(), every.len(), "complete {at}");
                for (g, w) in complete.0.iter().zip(&every) {
                    assert!(
                        g.0 == w.0 && close(g.1, w.1),
                        "complete {at}: {g:?} vs {w:?}"
                    );
                }
                for n in [10, 1000] {
                    let got = searcher.search(&query, n).unwrap();
                    let top = &want[..n.min(want.len())];
                    assert_eq!(got.score_docs.len(), top.len(), "top {n} {at}");
                    for (g, w) in got.score_docs.iter().zip(top) {
                        // Ties may order differently by a rounding step,
                        // but every hit must be a positive one that no
                        // exclusion matches, ranked by the same scores.
                        assert!(close(g.score, w.1), "top {n} {at}: {g:?} vs {w:?}");
                        let own = base.get(&g.doc).copied();
                        assert!(
                            own.is_some_and(|s| close(s, g.score)) && !excluded.contains(&g.doc),
                            "top {n} {at}: {g:?} is excluded or not a positive hit"
                        );
                    }
                    if got.total_hits.relation == TotalHitsRelation::EqualTo {
                        assert_eq!(got.total_hits.value, want.len() as u64, "total {n} {at}");
                    } else {
                        assert!(got.total_hits.value <= want.len() as u64, "total {n} {at}");
                    }
                }
                cases += 1;
            }
        }
    }
    cases
}

#[test]
fn every_exclusion_path_scores_the_positive_hits_minus_the_excluded() {
    for deletes in [false, true] {
        let dir = ByteBuffersDirectory::new();
        build(&dir, deletes);
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let norms: Vec<SegmentNorms<'_, '_>> = owned
            .iter()
            .map(|m: &HashMap<String, FieldNorms<'_>>| Some(m))
            .collect();
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        let cases = check(&searcher, deletes);
        assert_eq!(cases, positives().len() * exclusions().len() * REPEATS);
    }
}
