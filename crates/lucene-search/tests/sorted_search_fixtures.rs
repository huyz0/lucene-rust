#![allow(clippy::arithmetic_side_effects)]
//! **Sorted searches against real Lucene.**
//!
//! `fixtures/src/GenSortedSearch.java` writes a three-segment, 60,000
//! document corpus with deletions and numeric fields indexed as doc values
//! and points, and records `TopFieldCollector`'s answer for every
//! combination of seven queries (one with a phrase), eighteen sorts (numeric types, selectors,
//! directions, missing values, several keys, the score and the document), two
//! page sizes and two total-hits thresholds -- then the next page twice, once
//! after the last hit and once after its values alone (OpenSearch's
//! `search_after`).
//!
//! Each run compares the hits' documents and sort values, and the total with
//! its relation: under a threshold of 100 the numeric comparators skip with
//! the points, and the count Lucene reaches before they do is compared too.

use std::collections::HashMap;

use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::index_searcher::{Escalation, IndexSearcher};
use lucene_search::query::{MatchAllDocsQuery, PointsRangeQuery};
use lucene_search::top_field::{
    search_sorted_escalating, search_sorted_min_score, search_sorted_sliced,
    search_sorted_tracking, FieldDoc, Selector, SortField, SortType,
};
use lucene_search::{BooleanQuery, Clause, PhraseQuery, TermQuery};
use lucene_store::FsDirectory;

fn fixture_dir() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/sorted_search_index"
    )
    .to_string()
}

struct Manifest(HashMap<String, String>);

impl Manifest {
    fn load() -> Self {
        let text = std::fs::read_to_string(format!("{}/manifest.properties", fixture_dir()))
            .expect("run scripts/gen-fixtures.sh --only GenSortedSearch");
        Manifest(
            text.lines()
                .filter_map(|l| l.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        )
    }

    fn get(&self, key: &str) -> &str {
        self.0
            .get(key)
            .unwrap_or_else(|| panic!("manifest key {key} missing"))
    }
}

fn field_doc(s: &str) -> FieldDoc {
    let mut parts = s.split(':');
    let doc = parts.next().unwrap().parse().unwrap();
    FieldDoc {
        doc,
        values: parts.map(|v| v.parse().unwrap()).collect(),
        terms: Vec::new(),
    }
}

fn hits(s: &str) -> Vec<FieldDoc> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(',').map(field_doc).collect()
}

fn sort(spec: &str) -> Vec<SortField> {
    spec.split(',')
        .map(|k| {
            let p: Vec<&str> = k.split(':').collect();
            SortField {
                nested: None,
                rewritten: None,
                convert: lucene_search::top_field::ChildConvert::None,
                uninverted: false,
                no_pruning: false,
                field: p[0].to_string(),
                ty: match p[1] {
                    "score" => SortType::Score,
                    "doc" => SortType::Doc,
                    "long" => SortType::Long,
                    "int" => SortType::Int,
                    "double" => SortType::Double,
                    "float" => SortType::Float,
                    other => panic!("type {other}"),
                },
                selector: if p[2] == "max" {
                    Selector::Max
                } else {
                    Selector::Min
                },
                reverse: p[3] == "true",
                missing: p[4].parse().unwrap(),
            }
        })
        .collect()
}

/// GenMixedBooleanScoring's grammar, as far as these queries use it.
fn parse(toks: &[String], at: &mut usize) -> Clause {
    let mut next = || {
        *at += 1;
        toks[*at - 1].clone()
    };
    assert_eq!(next(), "(");
    let op = next();
    let q = match op.as_str() {
        "all" => Clause::MatchAllDocs(MatchAllDocsQuery::new(0)),
        "t" => Clause::Term(TermQuery::new("body", next().into_bytes())),
        "p" => {
            let mut words = Vec::new();
            while toks[*at] != ")" {
                *at += 1;
                words.push(toks[*at - 1].clone());
            }
            Clause::Phrase(PhraseQuery::new("body", words))
        }
        "r" => {
            let min = next().parse().unwrap();
            let max = next().parse().unwrap();
            Clause::PointsRange(PointsRangeQuery::new("r", min, max))
        }
        "b" => {
            let mut b = BooleanQuery::new();
            b.minimum_should_match = next().parse().unwrap();
            while toks[*at] == "(" {
                *at += 1;
                let occur = toks[*at].clone();
                *at += 1;
                let c = parse(toks, at);
                match occur.as_str() {
                    "+" => b.must.push(c),
                    "#" => b.filter.push(c),
                    "?" => b.should.push(c),
                    "-" => b.must_not.push(c),
                    other => panic!("occur {other}"),
                }
                assert_eq!(toks[*at], ")");
                *at += 1;
            }
            Clause::Boolean(Box::new(b))
        }
        other => panic!("op {other}"),
    };
    assert_eq!(toks[*at], ")");
    *at += 1;
    q
}

fn query(text: &str) -> BooleanQuery {
    let toks: Vec<String> = text
        .replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(str::to_string)
        .collect();
    match parse(&toks, &mut 0) {
        Clause::Boolean(b) => *b,
        other => {
            let mut b = BooleanQuery::new();
            b.must.push(other);
            b
        }
    }
}

/// `ContextIndexSearcher.search` visits a time-series shard's segments last first when it is
/// sorted by its timestamp ascending, and a collector keeps the first of equal keys it sees: a
/// match-all sorted by a score that every document shares keeps the first documents of the
/// segment visited first, whether the search is one slice or several.
#[test]
fn a_slice_visits_its_segments_in_the_order_it_is_given() {
    let reader = DirectoryReader::open(&FsDirectory::open(fixture_dir())).expect("open reader");
    let mut opened = reader.open_segments().expect("open postings");
    opened.open_points().expect("open points");
    let segments = opened.as_open_segments();
    let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
    let n = segments.len();
    let all = BooleanQuery {
        must: vec![Clause::MatchAllDocs(MatchAllDocsQuery::new(0))],
        ..BooleanQuery::default()
    };
    let by_score = sort("body:score:min:false:0");
    let first_docs = |slices: &[Vec<usize>]| -> Vec<i32> {
        search_sorted_sliced(
            &segments,
            reader.segment_readers(),
            &all,
            &norms,
            &by_score,
            5,
            1_000_000,
            None,
            slices,
        )
        .unwrap()
        .hits
        .iter()
        .map(|h| h.doc)
        .collect()
    };
    let last_base = segments[n - 1].doc_base;
    // Deletions leave gaps: the first five live documents of the first (or last) segment.
    let ascending = first_docs(&[(0..n).collect()]);
    assert!(ascending.iter().all(|&d| d < segments[1].doc_base));
    let last_first = first_docs(&[(0..n).rev().collect()]);
    assert_eq!(last_first.len(), 5);
    assert!(last_first.iter().all(|&d| d >= last_base), "{last_first:?}");
    // Several slices each visit their own segments in the order given, their hits merged.
    let first_slice_reversed = first_docs(&[vec![1, 0], (2..n).collect()]);
    assert_eq!(first_slice_reversed.len(), 5);
    assert!(first_slice_reversed.iter().all(|&d| d < last_base + 5));
    // A max-score search over several slices, the first not in natural order, still collects
    // every segment (it runs as one collector over all of them, not over the first slice alone).
    let tracked = |slices: &[Vec<usize>]| {
        let top = search_sorted_min_score(
            &segments,
            reader.segment_readers(),
            &all,
            &norms,
            &by_score,
            5,
            1_000_000,
            None,
            true,
            slices,
            None,
        )
        .unwrap();
        (
            top.total,
            top.hits.iter().map(|h| h.doc).collect::<Vec<_>>(),
        )
    };
    let whole = tracked(&[(0..n).collect()]);
    assert_eq!(tracked(&[vec![1, 0], (2..n).collect()]), whole);
    assert_eq!(tracked(&[vec![n - 1], (0..n - 1).collect()]), whole);
}

#[test]
fn sorted_searches_match_real_lucene() {
    let m = Manifest::load();
    let reader = DirectoryReader::open(&FsDirectory::open(fixture_dir())).expect("open reader");
    assert_eq!(reader.segment_readers().len(), 3, "three-segment fixture");
    let mut opened = reader.open_segments().expect("open postings");
    opened.open_points().expect("open points");
    let segments = opened.as_open_segments();
    assert!(segments.iter().any(|s| s.live_docs.is_some()));
    let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();

    let runs: usize = m.get("run_count").parse().unwrap();
    assert!(runs > 1000, "the fixture records every combination");
    let mut failures = Vec::new();
    let mut pruned = 0;
    let mut tracked = 0;
    let mut sliced_runs = 0;
    let mut escalating_runs = 0;
    let mut doc_led_exact = 0;
    let mut searcher_runs = 0;
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    for r in 0..runs {
        let k = format!("run.{r}");
        let text = m.get(&format!("{k}.query"));
        let spec = m.get(&format!("{k}.sort"));
        let top_n: usize = m.get(&format!("{k}.top_n")).parse().unwrap();
        let threshold: u64 = match m.get(&format!("{k}.threshold")) {
            "max" => u64::MAX,
            n => n.parse().unwrap(),
        };
        let after = m.0.get(&format!("{k}.after")).map(|s| field_doc(s));
        let track = m.0.contains_key(&format!("{k}.track"));
        tracked += usize::from(track);
        let got = search_sorted_tracking(
            &segments,
            reader.segment_readers(),
            &query(text),
            &norms,
            &sort(spec),
            top_n,
            threshold,
            after.as_ref(),
            track,
        )
        .unwrap_or_else(|e| panic!("{text} by {spec}: {e}"));
        let want = hits(m.get(&format!("{k}.hits")));
        let total: u64 = m.get(&format!("{k}.total")).parse().unwrap();
        let gte = m.get(&format!("{k}.relation")) == "gte";
        pruned += usize::from(gte);
        let got_gte =
            got.total.relation == lucene_search::collector::TotalHitsRelation::GreaterThanOrEqualTo;
        // An exact count must match. Past the threshold both engines report
        // a lower bound, and how far past depends on when each starts
        // skipping (Lucene's match-all and filter conjunctions collect whole
        // 4096-document windows first); all that is promised is that it
        // exceeds the threshold.
        let total_ok = if track {
            // Beside a MaxScoreCollector nothing is skipped on either side:
            // the count is the same, bound or not.
            got_gte == gte && got.total.value == total
        } else if gte && spec.starts_with(":doc:") && !text.starts_with("(b 0 (?") {
            // Led by the document id, both stop at the same hit
            // (`DocComparator`'s competitive iterator empties once the top
            // hits are in, skipping every later segment whole) -- except
            // under a pure disjunction, whose `BooleanScorer` Lucene runs a
            // 2048-document window at a time, consulting the iterator per
            // window.
            doc_led_exact += 1;
            got_gte && got.total.value == total
        } else if gte {
            got_gte && got.total.value > threshold
        } else {
            !got_gte && got.total.value == total
        };
        let max_ok = !track
            || match m.get(&format!("{k}.max_score")) {
                "nan" => got.max_score.is_nan(),
                bits => got.max_score.to_bits() as i32 == bits.parse::<i32>().unwrap(),
            };
        if !max_ok {
            failures.push(format!(
                "run {r}: {text} by {spec}: max score {} ({:#x}), Lucene {}",
                got.max_score,
                got.max_score.to_bits(),
                m.get(&format!("{k}.max_score"))
            ));
        }
        // The same through `IndexSearcher::search_sorted`, whose threshold
        // is `IndexSearcher`'s 1000: the same hits; Lucene's exact count
        // when it is at most 1000, a bound past 1000 otherwise.
        if !track {
            let td = searcher
                .search_sorted(
                    reader.segment_readers(),
                    &query(text),
                    top_n,
                    &sort(spec),
                    after.as_ref(),
                )
                .unwrap_or_else(|e| panic!("{text} by {spec}, IndexSearcher: {e}"));
            let td_gte = td.total.relation
                == lucene_search::collector::TotalHitsRelation::GreaterThanOrEqualTo;
            // Lucene's bound under its own lower threshold says nothing
            // about a count to 1000.
            let td_total_ok = if gte {
                true
            } else if total <= 1000 {
                !td_gte && td.total.value == total
            } else {
                td_gte && td.total.value > 1000
            };
            searcher_runs += 1;
            if td.hits != want || !td_total_ok {
                failures.push(format!(
                    "run {r}: {text} by {spec}, IndexSearcher: {:?} total {} gte {td_gte}, Lucene total {total} gte {gte}",
                    td.hits.iter().take(4).collect::<Vec<_>>(),
                    td.total.value,
                ));
            }
        }
        // As a concurrent search runs it: slices of the segments, each its
        // own collector, the hits merged.
        if !track {
            let n = segments.len();
            // A slice's segments by doc base, as `LeafSlice` keeps them; the order they are given
            // in is the order they are visited in (see
            // `a_slice_visits_its_segments_in_the_order_it_is_given`).
            let slices = [(n / 2..n).collect::<Vec<_>>(), (0..n / 2).collect()];
            let sliced = search_sorted_sliced(
                &segments,
                reader.segment_readers(),
                &query(text),
                &norms,
                &sort(spec),
                top_n,
                threshold,
                after.as_ref(),
                &slices,
            )
            .unwrap_or_else(|e| panic!("{text} by {spec}, sliced: {e}"));
            sliced_runs += 1;
            let sliced_gte = sliced.total.relation
                == lucene_search::collector::TotalHitsRelation::GreaterThanOrEqualTo;
            // Each slice counts to its own threshold: past Lucene's, the sum
            // is past it too (exact or not); below it, it is exact.
            let sliced_total_ok = if gte {
                sliced.total.value > threshold
            } else {
                !sliced_gte && sliced.total.value == total
            };
            if sliced.hits != want || !sliced_total_ok {
                failures.push(format!(
                    "run {r}: {text} by {spec}, sliced {slices:?}\n  got    {:?} total {} gte {sliced_gte}\n  Lucene {:?} total {total} gte {gte}",
                    sliced.hits.iter().take(4).collect::<Vec<_>>(),
                    sliced.total.value,
                    want.iter().take(4).collect::<Vec<_>>(),
                ));
            }
        }
        // As the escalating search runs it, handing its remaining segments on
        // after the first one (three collectors), or keeping them (one).
        if !track {
            for (name, width) in [
                ("three", three as fn() -> usize),
                ("one", one as fn() -> usize),
            ] {
                let escalated = search_sorted_escalating(
                    &segments,
                    reader.segment_readers(),
                    &query(text),
                    &norms,
                    &sort(spec),
                    (top_n, threshold),
                    after.as_ref(),
                    None,
                    Escalation {
                        after: std::time::Duration::ZERO,
                        min_left: std::time::Duration::ZERO,
                        slices: width,
                        step: 1,
                    },
                )
                .unwrap_or_else(|e| panic!("{text} by {spec}, escalating {name}: {e}"));
                escalating_runs += 1;
                let e_gte = escalated.total.relation
                    == lucene_search::collector::TotalHitsRelation::GreaterThanOrEqualTo;
                let e_total_ok = if gte {
                    escalated.total.value > threshold
                } else {
                    !e_gte && escalated.total.value == total
                };
                if escalated.hits != want || !e_total_ok {
                    failures.push(format!(
                        "run {r}: {text} by {spec}, escalating {name}\n  got    {:?} total {} gte {e_gte}\n  Lucene {:?} total {total} gte {gte}",
                        escalated.hits.iter().take(4).collect::<Vec<_>>(),
                        escalated.total.value,
                        want.iter().take(4).collect::<Vec<_>>(),
                    ));
                }
            }
        }
        if got.hits != want || !total_ok {
            failures.push(format!(
                "run {r}: {text} by {spec}, top {top_n}, threshold {threshold}, after {after:?}\n  got    {:?} total {} gte {got_gte}\n  Lucene {:?} total {total} gte {gte}",
                got.hits.iter().take(4).collect::<Vec<_>>(),
                got.total.value,
                want.iter().take(4).collect::<Vec<_>>(),
            ));
        }
    }
    assert!(pruned > 100, "the threshold runs must prune: {pruned}");
    assert!(searcher_runs > 1000, "IndexSearcher runs: {searcher_runs}");
    assert!(sliced_runs > 1000, "sliced runs: {sliced_runs}");
    assert!(escalating_runs > 2000, "escalating runs: {escalating_runs}");
    assert!(doc_led_exact >= 20, "doc-led pruned runs: {doc_led_exact}");
    assert!(tracked > 200, "tracked max-score runs: {tracked}");
    assert!(
        failures.is_empty(),
        "{} of {runs} runs disagree with Lucene:\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

fn three() -> usize {
    3
}

fn one() -> usize {
    1
}
