#![allow(clippy::arithmetic_side_effects)]
//! **`IndexSearcher` as an object, and the collector combinators, against
//! real Lucene.**
//!
//! Reuses `fixtures/src/GenMinScore.java`'s index (three segments, two with
//! deletions) and its record of Lucene's top 10 per query with the total
//! counted exactly (`threshold=max`, `min=0`: every match passes). Each
//! query then runs through [`IndexSearcher`] six ways -- `search(query, n)`,
//! `search(query, collector)` with a `TopScoreDocCollector`, a
//! `MultiCollector` of two of them, a `PositiveScoresOnlyCollector` (every
//! score here is positive), a `CachingCollector` replayed into a fresh one,
//! and `search(query, collectorManager)` over two concurrent slices through
//! a `MultiCollectorManager` -- and every way must return Lucene's hits,
//! score bits and total. `count(query)` must equal Lucene's total.

use crate::extended_support;

use std::collections::HashMap;

use extended_support::{fixture, scored_hits, Grammar, Manifest};
use lucene_search::collector::{ScoreDoc, TopDocsCollector, TotalHitsRelation};
use lucene_search::collectors::{
    BoxCollector, CachingCollector, CollectorManager, MultiCollector, MultiCollectorManager,
    PositiveScoresOnlyCollector,
};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::Result;
use lucene_store::FsDirectory;

struct TopManager;

#[test]
fn scoreless_slices_replay_only_into_scoreless_collectors() {
    use lucene_search::collector::{ScoreMode, ScoringCollector};
    use lucene_search::collectors::CachingCollectorManager;
    struct Docs(Vec<i32>);
    impl ScoringCollector for Docs {
        fn collect(&mut self, doc: i32, _: f32) {
            self.0.push(doc);
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::CompleteNoScores
        }
    }
    struct Manager;
    impl CollectorManager for Manager {
        type Collector = Docs;
        type Output = Vec<Vec<i32>>;
        fn new_collector(&self) -> Result<Docs> {
            Ok(Docs(vec![]))
        }
        fn reduce(&self, cs: Vec<Docs>) -> Result<Self::Output> {
            Ok(cs.into_iter().map(|c| c.0).collect())
        }
    }
    assert!(CachingCollectorManager::new(Manager, false, None, None).is_err());
    assert!(CachingCollectorManager::new(Manager, false, Some(0.1), Some(1)).is_err());
    let cache = CachingCollectorManager::new(Manager, false, None, Some(1)).unwrap();
    let mut cs = vec![];
    for d in [3, 8] {
        let mut c = cache.new_collector().unwrap();
        c.collect(d, 0.0);
        cs.push(c);
    }
    let first = cache.reduce(cs).unwrap();
    assert_eq!(first, vec![vec![3], vec![8]]);
    assert_eq!(first, cache.replay(&Manager).unwrap());
    assert!(cache.replay(&TopManager).is_err());
}

impl CollectorManager for TopManager {
    type Collector = TopDocsCollector;
    type Output = (Vec<ScoreDoc>, u64);
    fn new_collector(&self) -> Result<TopDocsCollector> {
        Ok(TopDocsCollector::with_total_hits_threshold(10, u64::MAX))
    }
    fn reduce(&self, collectors: Vec<TopDocsCollector>) -> Result<Self::Output> {
        let total = collectors.iter().map(|c| c.total_hits().value).sum();
        let mut all: Vec<ScoreDoc> = collectors
            .iter()
            .flat_map(|c| c.top_docs().to_vec())
            .collect();
        all.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap()
                .then(a.doc_id.cmp(&b.doc_id))
        });
        all.truncate(10);
        Ok((all, total))
    }
}

fn bits(h: &[ScoreDoc]) -> Vec<(i32, u32)> {
    h.iter().map(|h| (h.doc_id, h.score.to_bits())).collect()
}

#[test]
fn index_searcher_and_collectors_match_real_lucene() {
    let dir = fixture("min_score_index");
    let m = Manifest::load(&format!("{dir}/manifest.properties"));
    let reader = DirectoryReader::open(&FsDirectory::open(&dir)).expect("open reader");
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
    let mut searcher = IndexSearcher::new(&segments, &norms).unwrap();
    assert!(IndexSearcher::new(&segments, &norms[..1]).is_err());
    assert_eq!(searcher.max_doc(), 9000);
    assert_eq!(searcher.segment_of(3000), Some(1));
    assert_eq!(searcher.segment_of(9000), None);
    assert!(searcher.set_slices(vec![vec![7]]).is_err());
    searcher.set_slices(vec![vec![0], vec![2, 1]]).unwrap();
    assert_eq!(searcher.slices().len(), 2);
    let grammar = Grammar {
        text: "body",
        range: "r",
    };

    let runs: usize = m.get("run_count").parse().unwrap();
    let mut checked = 0;
    let mut explained = 0;
    for r in 0..runs {
        let k = format!("run.{r}");
        if m.get(&format!("{k}.min")) != "0" || m.get(&format!("{k}.threshold")) != "max" {
            continue;
        }
        checked += 1;
        let text = m.get(&format!("{k}.query"));
        let q = grammar.query(text);
        let want = scored_hits(m.get(&format!("{k}.hits")));
        let total: u64 = m.get(&format!("{k}.total")).parse().unwrap();

        // search(query, n): exact up to 1000.
        let td = searcher.search(&q, 10).unwrap();
        let got: Vec<(i32, u32)> = td
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score.to_bits()))
            .collect();
        assert_eq!(got, want, "{text}: search(query, 10)");
        assert_eq!(td.total_hits.value.min(1000), total.min(1000), "{text}");

        // search(query, collector).
        let mut c = TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
        searcher.search_collector(&q, &mut c).unwrap();
        assert_eq!(bits(c.top_docs()), want, "{text}: collector");
        assert_eq!(c.total_hits().value, total, "{text}: collector total");

        // MultiCollector of two.
        let mut a = TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
        let mut b = TopDocsCollector::with_total_hits_threshold(3, u64::MAX);
        {
            let mut multi = MultiCollector::wrap(vec![
                Some(Box::new(&mut a) as BoxCollector<'_>),
                Some(Box::new(&mut b)),
            ])
            .unwrap();
            searcher.search_collector(&q, &mut multi).unwrap();
        }
        assert_eq!(bits(a.top_docs()), want, "{text}: multi a");
        assert_eq!(
            bits(b.top_docs()),
            want.iter().take(3).copied().collect::<Vec<_>>(),
            "{text}: multi b"
        );

        // PositiveScoresOnlyCollector.
        let mut p = PositiveScoresOnlyCollector::new(TopDocsCollector::with_total_hits_threshold(
            10,
            u64::MAX,
        ));
        searcher.search_collector(&q, &mut p).unwrap();
        assert_eq!(bits(p.inner().top_docs()), want, "{text}: positive");

        // CachingCollector, replayed.
        let mut cc = CachingCollector::create(true, 64.0);
        searcher.search_collector(&q, &mut cc).unwrap();
        assert!(cc.is_cached());
        let mut replayed = TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
        cc.replay(&mut replayed).unwrap();
        assert_eq!(bits(replayed.top_docs()), want, "{text}: replay");
        assert_eq!(replayed.total_hits().value, total);

        // search(query, collectorManager): two slices, concurrently.
        let (top, top2) = (TopManager, TopManager);
        let cache = lucene_search::collectors::CachingCollectorManager::new(
            TopManager,
            true,
            Some(4.0),
            None,
        )
        .unwrap();
        assert!(!cache.is_cached());
        assert!(cache.replay(&top).is_err());
        let (first, n) = searcher.search_manager(&q, &cache).unwrap();
        assert_eq!(bits(&first), want);
        assert_eq!(n, total);
        let (second, n) = cache.replay(&top).unwrap();
        assert_eq!(bits(&second), want);
        assert_eq!(n, total);
        let tiny = lucene_search::collectors::CachingCollectorManager::new(
            TopManager,
            false,
            None,
            Some(0),
        )
        .unwrap();
        let (_, n) = searcher.search_manager(&q, &tiny).unwrap();
        assert_eq!(n, total);
        assert_eq!(tiny.is_cached(), total == 0);
        if total > 0 {
            assert!(tiny.replay(&top).is_err());
        }
        let (hits, t) = searcher.search_manager(&q, &top).unwrap();
        assert_eq!(bits(&hits), want, "{text}: manager");
        assert_eq!(t, total);
        // The escalating search: one collector for the first segment, then
        // the rest in slices (at once with a zero wait), or never.
        fn two() -> usize {
            2
        }
        fn three() -> usize {
            3
        }
        fn many() -> usize {
            64
        }
        fn one() -> usize {
            1
        }
        let zero = std::time::Duration::ZERO;
        let never = std::time::Duration::MAX;
        for (label, after, min_left, slices) in [
            ("two", zero, zero, two as fn() -> usize),
            ("three", zero, zero, three),
            ("more than segments", zero, zero, many),
            ("one", zero, zero, one),
            ("never", never, never, three),
        ] {
            let escalation = lucene_search::index_searcher::Escalation {
                after,
                min_left,
                slices,
                step: 1,
            };
            let (hits, t) = searcher
                .search_manager_escalating(&q, &top, escalation)
                .unwrap();
            assert_eq!(bits(&hits), want, "{text}: escalating {label}");
            assert_eq!(t, total, "{text}: escalating {label}");
        }
        let mm = MultiCollectorManager::new(vec![&top, &top2]).unwrap();
        let out = searcher.search_manager(&q, &mm).unwrap();
        for o in &out {
            let (hits, t) = o.downcast_ref::<(Vec<ScoreDoc>, u64)>().unwrap();
            assert_eq!(bits(hits), want, "{text}: multi manager");
            assert_eq!(*t, total);
        }

        assert_eq!(searcher.count(&q).unwrap(), total, "{text}: count");

        // explain(query, doc) over three segments: reader-wide statistics,
        // so each hit's explanation is Lucene's score for it, bit for bit.
        for &(doc, score) in &want {
            let e = searcher.explain(&q, doc).unwrap();
            assert!(e.matched, "{text}: explain {doc}");
            assert_eq!(e.value.to_bits(), score, "{text}: explain {doc}\n{e}");
        }
        explained += want.len();
    }
    assert!(explained >= 30, "hits explained: {explained}");

    // Lucene's own `IndexSearcher.explain` text for each query's top hit, and
    // `searchAfter(fourth hit, query, 10)`.
    let queries: usize = m.get("query_count").parse().unwrap();
    let (mut texts, mut pages) = (0, 0);
    for i in 0..queries {
        let k = format!("q.{i}");
        let text = m.get(&format!("{k}.query"));
        let q = grammar.query(text);
        if let Some(want) = m.0.get(&format!("{k}.explain")) {
            let doc: i32 = m.get(&format!("{k}.explain_doc")).parse().unwrap();
            let got = searcher.explain(&q, doc).unwrap().to_string();
            assert_eq!(got.replace('\n', "\\n"), *want, "{text}: explain {doc}");
            texts += 1;
        }
        if let Some(after) = m.0.get(&format!("{k}.after")) {
            let (doc, score) = scored_hits(after)[0];
            let after = ScoreDoc {
                doc_id: doc,
                score: f32::from_bits(score),
            };
            let td = searcher.search_after(after, &q, 10).unwrap();
            let got: Vec<(i32, u32)> = td
                .score_docs
                .iter()
                .map(|h| (h.doc, h.score.to_bits()))
                .collect();
            assert_eq!(
                got,
                scored_hits(m.get(&format!("{k}.after_hits"))),
                "{text}: after"
            );
            // Exact below the threshold; past it, a lower bound whose value
            // depends on where each engine's scorer starts skipping (as for
            // `search(query, 10)` above).
            let want_total: u64 = m.get(&format!("{k}.after_total")).parse().unwrap();
            assert_eq!(
                td.total_hits.value.min(1000),
                want_total.min(1000),
                "{text}: after total"
            );
            let relation = match td.total_hits.relation {
                TotalHitsRelation::EqualTo => "eq",
                TotalHitsRelation::GreaterThanOrEqualTo => "gte",
            };
            assert_eq!(relation, m.get(&format!("{k}.after_relation")), "{text}");
            pages += 1;
        }
    }
    assert!(texts >= 8 && pages >= 7, "explained {texts}, paged {pages}");
    assert!(searcher.explain(&grammar.query("(t w0)"), 9000).is_err());
    assert!(checked >= 9, "one run per query: {checked}");
}

/// `search(query, 10)`'s lower-bound total for `MUST` + `SHOULD` shapes,
/// recorded by `fixtures/src/AppendSearcherTotalsManifest.java` over
/// `GenMixedBooleanScoring`'s index. Past the 1000-hit threshold the count
/// is every document `ReqOptSumScorer` hands the collector under
/// `DefaultBulkScorer`, so it is exact only if the scorer skips exactly the
/// blocks Lucene's does: a `CommonTermsQuery` rewritten to `+rare f1 f2`
/// once counted lower here than in Lucene, with the same top hits.
#[test]
fn searcher_lower_bound_totals_match_real_lucene() {
    use lucene_search::common_terms::CommonTermsQuery;
    use lucene_search::query_visitor::Occur;
    use lucene_search::BooleanQuery;

    let dir = fixture("mixed_boolean_scoring_index");
    let m = Manifest::load(&format!("{dir}/manifest.properties"));
    let reader = DirectoryReader::open(&FsDirectory::open(&dir)).expect("open reader");
    let mut opened = reader.open_segments().expect("open postings");
    opened.open_points().expect("open points");
    let mut segments = opened.as_open_segments();
    for seg in &mut segments {
        // No query cache, as the generator's `setQueryCache(null)`.
        seg.cache = None;
    }
    let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let grammar = Grammar {
        text: "body",
        range: "n",
    };

    let count: usize = m.get("searcher_total.count").parse().unwrap();
    assert!(count >= 7, "shapes recorded: {count}");
    let mut failures = Vec::new();
    for i in 0..count {
        let k = format!("searcher_total.{i}");
        let text = m.get(&format!("{k}.query"));
        let q = match text.strip_prefix("ct ") {
            Some(rest) => {
                let mut parts = rest.split(' ');
                let max_freq: f32 = parts.next().unwrap().parse().unwrap();
                let mut ct = CommonTermsQuery::new(Occur::Should, Occur::Should, max_freq).unwrap();
                for t in parts {
                    ct.add("body", t);
                }
                // `search` takes a boolean; a lone `MUST` rewrites to its
                // clause (`BooleanQuery.rewrite`), so this is Java's bare
                // `CommonTermsQuery`.
                let mut b = BooleanQuery::new();
                b.must.push(ct.into());
                b
            }
            None => grammar.query(text),
        };
        let td = searcher.search(&q, 10).unwrap();
        let got: Vec<(i32, u32)> = td
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score.to_bits()))
            .collect();
        let want = scored_hits(m.get(&format!("{k}.hits")));
        let total: u64 = m.get(&format!("{k}.total")).parse().unwrap();
        let relation = match td.total_hits.relation {
            TotalHitsRelation::EqualTo => "eq",
            TotalHitsRelation::GreaterThanOrEqualTo => "gte",
        };
        let want_relation = m.get(&format!("{k}.relation"));
        if got != want || td.total_hits.value != total || relation != want_relation {
            failures.push(format!(
                "{text}: total {} {relation}, Lucene {total} {want_relation}; hits equal: {}",
                td.total_hits.value,
                got == want
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
