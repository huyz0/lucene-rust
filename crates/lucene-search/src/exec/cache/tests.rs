#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
use super::key::{hash_clause, KEYS, KEY_MEMO, KEY_MEMO_BYTES};
use super::*;
use crate::query::{BoostQuery, RegexpQuery, WildcardQuery};

/// A key for a test entry: a term clause named `name`.
fn key(name: &str) -> CacheKey {
    CacheKey::new(Clause::Term(TermQuery::new("k", name)))
}

/// **The node's budget holds across segments**: sets past it go least
/// recently used first, from whichever segment holds them, and a set
/// too large for the budget is not kept.
#[test]
fn the_node_budget_evicts_the_oldest_set_of_any_segment() {
    let set = |n: usize| Arc::new(CachedSet::Docs(vec![0; n]));
    let budget = 32 * (Entry::charge(&set(256)) + key("s00").ram_bytes());
    let node: &'static Node = Box::leak(Box::new(Node::new(budget)));
    let (a, b) = (
        SegmentQueryCache::in_node(node),
        SegmentQueryCache::in_node(node),
    );
    for i in 0..32 {
        let c = if i % 2 == 0 { &a } else { &b };
        c.insert(key(&format!("s{i:02}")), set(256));
    }
    assert_eq!(node.bytes.load(Relaxed), budget);
    assert_eq!(node.evictions.load(Relaxed), 0);
    // One more evicts the oldest, which is a's first, though b inserted.
    b.insert(key("new"), set(256));
    assert_eq!(node.bytes.load(Relaxed), budget);
    assert!(
        !lock(&a.inner).entries.contains_key(&key("s00")),
        "the oldest set went"
    );
    assert!(lock(&a.inner).entries.contains_key(&key("s02")));
    assert!(lock(&b.inner).entries.contains_key(&key("new")));
    assert_eq!(node.evictions.load(Relaxed), 1);
    // Past a sixteenth of the budget: not kept at all.
    b.insert(key("huge"), set(1024));
    assert!(!lock(&b.inner).entries.contains_key(&key("huge")));
    // A segment's cache going away gives its bytes back.
    let held = {
        let inner = lock(&a.inner);
        inner.bytes + inner.entries.len() * key("s00").ram_bytes()
    };
    drop(a);
    assert_eq!(node.bytes.load(Relaxed), budget - held);
}

#[test]
fn zero_budget_evicts_empty_sets_and_bypasses_cache_materialization() {
    let node: &'static Node = Box::leak(Box::new(Node::new(64 << 10)));
    let cache = SegmentQueryCache::in_node(node);
    let other = SegmentQueryCache::in_node(node);
    cache.insert(key("empty"), Arc::new(CachedSet::Docs(Vec::new())));
    assert_eq!(
        cache.stats(),
        (1, Entry::charge(&CachedSet::Docs(Vec::new())))
    );
    other.insert(key("empty"), Arc::new(CachedSet::Docs(Vec::new())));
    cache.insert(key("later"), Arc::new(CachedSet::Docs(Vec::new())));
    node.budget.store(0, Relaxed);
    evict_node(node);
    let query = Clause::Prefix(PrefixQuery::new("f", "q"));
    for _ in 0..5 {
        let result = cache.scorer(&query, 20_000, || panic!("cache must be bypassed"));
        assert!(result.unwrap().is_none());
    }
    cache.insert(key("empty"), Arc::new(CachedSet::Docs(Vec::new())));
    assert_eq!(cache.stats(), (0, 0));
    assert_eq!(other.stats(), (0, 0));
    assert_eq!(lock(&cache.inner).entries.capacity(), 0);
}

#[test]
fn closed_segment_registrations_do_not_grow_under_budget() {
    let node: &'static Node = Box::leak(Box::new(Node::new(64 << 10)));
    for _ in 0..256 {
        let cache = SegmentQueryCache::in_node(node);
        cache.insert(key("empty"), Arc::new(CachedSet::Docs(Vec::new())));
        assert_eq!(cache.stats().0, 1);
    }
    assert_eq!(node.bytes.load(Relaxed), 0);
    assert!(lock(&node.caches).len() <= 4);
}

fn bits_scorer(bits: FixedBitSet) -> CachedScorer {
    let cardinality = bits.cardinality() as i64;
    CachedScorer::new(Arc::new(CachedSet::Bits { bits, cardinality }))
}

/// Lucene 10.6's `TestBitSetIterator.testDocIDRunEndScanIsBounded`
/// (branch_10_6, #16849): one call scans at most `MAX_RUN_END_SCAN` bits
/// past the current document.
#[test]
fn a_bit_set_run_end_scan_is_bounded() {
    let max = MAX_RUN_END_SCAN;
    let n = 2 * max + 5;
    let mut bits = FixedBitSet::new(n as usize);
    bits.set_range(0, n as usize);
    let mut s = bits_scorer(bits);
    assert_eq!(s.next_doc().unwrap(), 0);
    assert_eq!(s.doc_id_run_end(), max);
    assert_eq!(s.advance(10).unwrap(), 10);
    assert_eq!(s.doc_id_run_end(), 10 + max);
    assert_eq!(s.advance(2 * max).unwrap(), 2 * max);
    assert_eq!(s.doc_id_run_end(), n);
}

/// `TestBitSetIterator.testRandomDocIDRunEndLongRuns`: whatever is
/// remembered between calls, each run end is the bounded scan from the
/// current document.
#[test]
fn a_bit_set_run_end_resumes_to_the_bounded_scan() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    for _ in 0..10 {
        let n = 1 + next(4 * MAX_RUN_END_SCAN as u64) as usize;
        let mut bits = FixedBitSet::new(n);
        for _ in 0..1 + next(10) {
            let start = next(n as u64) as usize;
            let end = start + next((n - start) as u64 + 1) as usize;
            bits.set_range(start, end);
        }
        let expected = |doc: usize| {
            let len = doc + (n - doc).min(MAX_RUN_END_SCAN as usize);
            let mut end = doc + 1;
            while end < len && bits.get(end) {
                end += 1;
            }
            end as i32
        };
        let mut s = bits_scorer(bits.clone());
        let mut d = s.next_doc().unwrap();
        while d != NO_MORE_DOCS {
            assert!(bits.get(d as usize));
            assert_eq!(s.doc_id_run_end(), expected(d as usize), "doc {d} of {n}");
            d = s.advance(d + 1 + next(5_000) as i32).unwrap();
        }
    }
}

#[test]
fn a_dropped_bit_set_goes_back_to_the_pool_cleared() {
    // Test threads are shared, so this keys on a length of its own.
    const LEN: usize = 2_011;
    let mut bits = FixedBitSet::new(LEN);
    bits.set(3);
    bits.set(LEN - 1);
    let held = crate::bit_set_pool::held(LEN);
    drop(Arc::new(CachedSet::Bits {
        bits,
        cardinality: 2,
    }));
    assert_eq!(crate::bit_set_pool::held(LEN), held + 1);
    let back = crate::bit_set_pool::take(LEN).expect("pooled");
    assert_eq!(back.cardinality(), 0, "handed back cleared");
    // A doc list holds no bit set: nothing is pooled.
    drop(CachedSet::Docs(vec![1, 2]));
    assert_eq!(crate::bit_set_pool::held(LEN), held);
}
use crate::exec::leaf::DocList;
use crate::query::{
    BooleanQuery, DisjunctionMaxQuery, MatchAllDocsQuery, PhraseQuery, PrefixQuery, TermQuery,
};

/// `ConstantScoreScorer` over a cached iterator: the constant as score
/// and bound; under `TOP_SCORES` a threshold past it empties the
/// iterator (no membership, no run, no bits, nothing left to advance
/// to); a threshold at it, or a scorer not pruning, leaves it be.
#[test]
fn a_constant_cached_scorer_empties_like_constant_score_scorer() {
    let mut bits = FixedBitSet::new(100);
    for d in [3, 4, 50] {
        bits.set(d);
    }
    for set in [
        CachedSet::Bits {
            bits,
            cardinality: 3,
        },
        CachedSet::Docs(vec![3, 4, 50]),
    ] {
        let set = Arc::new(set);
        let mut s = CachedScorer::constant(Arc::clone(&set), 2.5, true);
        assert_eq!(s.next_doc().unwrap(), 3);
        assert_eq!(s.score().unwrap(), 2.5);
        assert_eq!(s.max_score(NO_MORE_DOCS).unwrap(), 2.5);
        s.set_min_competitive_score(2.5).unwrap();
        assert_eq!(s.next_doc().unwrap(), 4, "a tie still competes");
        s.set_min_competitive_score(3.0).unwrap();
        assert!(s.contains(50).is_none());
        assert_eq!(s.doc_id_run_end(), 5);
        assert!(s.constant_bits().is_none());
        assert_eq!(s.advance(10).unwrap(), NO_MORE_DOCS);
        let mut t = CachedScorer::constant(set, 1.0, false);
        t.set_min_competitive_score(9.0).unwrap();
        assert_eq!(t.advance(40).unwrap(), 50, "not pruning: never emptied");
    }
}

fn list(docs: Vec<i32>) -> Result<Option<BoxScorer<'static>>> {
    Ok(Some(Box::new(DocList::new(docs, Vec::new()))))
}

fn hit(r: Option<CacheResult>) -> BoxScorer<'static> {
    match r {
        Some(CacheResult::Hit(s)) => Box::new(CachedScorer::new(s)),
        _ => panic!("expected a cached scorer"),
    }
}

#[test]
fn the_policy_shapes_follow_usage_tracking() {
    let term = Clause::Term(TermQuery::new("f", "t"));
    assert_eq!(shape(&term), (false, false, true));
    assert_eq!(
        shape(&Clause::MatchAllDocs(MatchAllDocsQuery::new(3))),
        (false, false, true)
    );
    assert_eq!(
        shape(&Clause::Boolean(Box::new(BooleanQuery::new()))),
        (false, true, true)
    );
    let mut b = BooleanQuery::new();
    b.must.push(term.clone());
    assert_eq!(shape(&Clause::Boolean(Box::new(b))), (false, true, false));
    let empty = DisjunctionMaxQuery::new(Vec::<Clause>::new(), 0.0);
    assert_eq!(
        shape(&Clause::DisjunctionMax(Box::new(empty))),
        (false, true, true)
    );
    assert_eq!(
        shape(&Clause::Prefix(PrefixQuery::new("f", "p"))),
        (true, false, false)
    );
    assert_eq!(
        shape(&Clause::Phrase(PhraseQuery::new("f", ["a", "b"]))),
        (false, false, false)
    );
}

#[test]
fn a_clause_is_cached_after_the_policy_threshold_and_served_from_then_on() {
    let cache = SegmentQueryCache::default();
    assert!(format!("{cache:?}").contains("SegmentQueryCache"));
    let phrase = Clause::Phrase(PhraseQuery::new("f", ["a", "b"]));
    // Never for a small segment, nor for a term.
    assert!(cache
        .scorer(&phrase, 9_999, || list(vec![1]))
        .unwrap()
        .is_none());
    let term = Clause::Term(TermQuery::new("f", "t"));
    assert!(cache
        .scorer(&term, 20_000, || list(vec![1]))
        .unwrap()
        .is_none());
    // A phrase is an ordinary query: cached on its fifth use.
    for _ in 0..4 {
        let r = cache
            .scorer(&phrase, 20_000, || panic!("not cached yet"))
            .unwrap();
        assert!(r.is_none());
    }
    let mut s = hit(cache
        .scorer(&phrase, 20_000, || list(vec![3, 9, 17]))
        .unwrap());
    assert_eq!(cache.stats().0, 1);
    let mut again = hit(cache
        .scorer(&phrase, 20_000, || panic!("served from the cache"))
        .unwrap());
    // Sparse: a doc list.
    for scorer in [&mut s, &mut again] {
        assert_eq!(scorer.cost(), 3);
        assert_eq!(scorer.contains(3), None, "a doc list has no random access");
        assert_eq!(scorer.next_doc().unwrap(), 3);
        assert_eq!(scorer.doc_id_run_end(), 4);
        assert_eq!(scorer.advance(10).unwrap(), 17);
        assert_eq!(scorer.score().unwrap(), 0.0);
        assert_eq!(scorer.max_score(NO_MORE_DOCS).unwrap(), 0.0);
        assert_eq!(scorer.next_doc().unwrap(), NO_MORE_DOCS);
    }
}

#[test]
fn disabling_query_results_leaves_column_caching_intact() {
    let cache = SegmentQueryCache::default();
    let phrase = Clause::Phrase(PhraseQuery::new("f", ["a", "b"]));
    for _ in 0..5 {
        cache.scorer(&phrase, 20_000, || list(vec![3])).unwrap();
    }
    assert_eq!(cache.stats().0, 1);
    cache.disable_query_results();
    for _ in 0..6 {
        assert!(cache
            .scorer(&phrase, 20_000, || panic!("bypassed"))
            .unwrap()
            .is_none());
    }
    let view = cache.empty_view();
    for _ in 0..6 {
        assert!(view
            .scorer(&phrase, 20_000, || panic!("view bypasses caching"))
            .unwrap()
            .is_none());
    }
    let ordinary = SegmentQueryCache::default().empty_view();
    for _ in 0..5 {
        ordinary.scorer(&phrase, 20_000, || list(vec![3])).unwrap();
    }
    assert_eq!(ordinary.stats().0, 1);
    let mut build = || Ok(SortColumn::Ords(vec![7; 20_000]));
    assert!(cache
        .sort_column("f", 20_000, &mut build)
        .unwrap()
        .is_none());
    assert!(cache
        .sort_column("f", 20_000, &mut build)
        .unwrap()
        .is_some());
}

#[test]
fn an_uncacheable_clause_is_counted_but_never_cached() {
    // `CachingWrapperWeight`: `onUse` first, then the `isCacheable`
    // short-circuit, so the uses still count once it becomes cacheable
    // (a reopened segment without the doc-values update).
    let cache = SegmentQueryCache::default();
    let phrase = Clause::Phrase(PhraseQuery::new("f", ["a", "b"]));
    for _ in 0..6 {
        let r = cache
            .scorer_if_cacheable(
                &phrase,
                20_000,
                false,
                || Ok(false),
                || panic!("never built"),
            )
            .unwrap();
        assert!(r.is_none());
    }
    assert_eq!(cache.stats().0, 0);
    let _ = hit(cache
        .scorer_if_cacheable(&phrase, 20_000, true, || Ok(false), || list(vec![5]))
        .unwrap());
    assert_eq!(cache.stats().0, 1);
    assert!(cache
        .scorer_if_cacheable(
            &phrase,
            20_000,
            false,
            || Ok(false),
            || panic!("not served either")
        )
        .unwrap()
        .is_none());
}

#[test]
fn dense_sets_are_bitsets_with_runs_and_empty_ones_match_nothing() {
    let cache = SegmentQueryCache::default();
    let prefix = Clause::Prefix(PrefixQuery::new("f", "p"));
    // Costly: cached on the second use. 300 of 20,000 is over 1%.
    assert!(cache
        .scorer(&prefix, 20_000, || panic!("first use"))
        .unwrap()
        .is_none());
    let dense: Vec<i32> = (100..400).collect();
    let mut s = hit(cache.scorer(&prefix, 20_000, || list(dense)).unwrap());
    assert_eq!(s.cost(), 300);
    assert_eq!(s.next_doc().unwrap(), 100);
    assert_eq!(s.doc_id_run_end(), 400);
    assert_eq!(s.advance(399).unwrap(), 399);
    assert_eq!(s.advance(400).unwrap(), NO_MORE_DOCS);
    let other = Clause::Prefix(PrefixQuery::new("f", "q"));
    assert!(cache
        .scorer(&other, 20_000, || panic!("first use"))
        .unwrap()
        .is_none());
    let r = cache.scorer(&other, 20_000, || Ok(None)).unwrap();
    assert!(matches!(r, Some(CacheResult::Empty)));
    // The empty answer is cached, as `LRUQueryCache` keeps `DocIdSet.EMPTY`.
    let r = cache
        .scorer(&other, 20_000, || panic!("cached empty"))
        .unwrap();
    assert!(matches!(r, Some(CacheResult::Empty)));
    // So is a set that turned out empty once built.
    let none = Clause::Prefix(PrefixQuery::new("f", "r"));
    assert!(cache
        .scorer(&none, 20_000, || panic!("first use"))
        .unwrap()
        .is_none());
    let r = cache.scorer(&none, 20_000, || list(Vec::new())).unwrap();
    assert!(matches!(r, Some(CacheResult::Hit(_))));
    let r = cache.scorer(&none, 20_000, || panic!("cached")).unwrap();
    assert!(matches!(r, Some(CacheResult::Empty)));
}

/// Two searches building the same set at once: the second insert
/// replaces the first, and the byte count stays that of one entry.
#[test]
fn a_racing_second_insert_replaces_the_first() {
    let cache = SegmentQueryCache::default();
    let set = || Arc::new(CachedSet::Docs(vec![1, 2, 3]));
    cache.insert(key("q"), set());
    cache.insert(key("q"), set());
    assert_eq!(cache.stats(), (1, Entry::charge(&set())));
}

#[test]
fn the_least_recently_used_entries_are_evicted_past_the_bounds() {
    let cache = SegmentQueryCache::default();
    for i in 0..(MAX_ENTRIES + 6) {
        let q = Clause::Prefix(PrefixQuery::new("f", format!("p{i}")));
        assert!(cache
            .scorer(&q, 20_000, || panic!("first use"))
            .unwrap()
            .is_none());
        hit(cache.scorer(&q, 20_000, || list(vec![1, 2])).unwrap());
    }
    let (entries, bytes) = cache.stats();
    assert_eq!(entries, MAX_ENTRIES);
    assert!(bytes > MAX_ENTRIES * 8 && bytes <= MAX_BYTES);
    // The first ones went; the last is still served.
    let last = Clause::Prefix(PrefixQuery::new("f", format!("p{}", MAX_ENTRIES + 5)));
    hit(cache.scorer(&last, 20_000, || panic!("cached")).unwrap());
    // The first one went, and the policy's history (256 uses) has
    // forgotten it too: it is a first use again, then cached on the next.
    let first = Clause::Prefix(PrefixQuery::new("f", "p0"));
    assert!(cache
        .scorer(&first, 20_000, || list(vec![5]))
        .unwrap()
        .is_none());
    let r = cache.scorer(&first, 20_000, || list(vec![5])).unwrap();
    assert!(
        matches!(r, Some(CacheResult::Hit(_))),
        "rebuilt after eviction"
    );
    // The scorer can still use a set too large to retain in the cache.
    let huge = Clause::Prefix(PrefixQuery::new("f", "huge"));
    let max_doc = i32::try_from(MAX_BYTES * 8 + 64).unwrap();
    assert!(cache
        .scorer(&huge, max_doc, || panic!("first use"))
        .unwrap()
        .is_none());
    hit(cache
        .scorer(&huge, max_doc, || list((0..max_doc / 50).collect()))
        .unwrap());
    assert!(cache.stats().1 <= MAX_BYTES);
}

#[test]
fn a_sort_column_is_decoded_on_its_second_use_within_the_budget() {
    let cache = SegmentQueryCache::default();
    let ords = |n: usize| move || Ok(SortColumn::Ords(vec![7; n]));
    let col = |key: &str, max_doc: i32, n: usize| cache.sort_column(key, max_doc, &mut ords(n));
    // A small segment never caches.
    assert!(col("k", 100, 100).unwrap().is_none());
    assert!(col("k", 100, 100).unwrap().is_none());
    // First use: nothing; second: built; afterwards: the same column,
    // whatever the builder would say.
    assert!(col("f", 20_000, 20_000).unwrap().is_none());
    let built = col("f", 20_000, 20_000).unwrap().unwrap();
    assert!(matches!(&*built, SortColumn::Ords(v) if v.len() == 20_000));
    let again = cache
        .sort_column("f", 20_000, &mut || -> Result<SortColumn> {
            unreachable!()
        })
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&built, &again));
    // A column past the budget is built once, handed back uncached, and
    // not retried.
    let big = MAX_COLUMN_BYTES / 4 + 1;
    assert!(col("g", 20_000, big).unwrap().is_none());
    assert!(col("g", 20_000, big).unwrap().is_some());
    assert!(col("g", 20_000, big).unwrap().is_none());
    // A failed build is the search's error.
    assert!(col("h", 20_000, 1).unwrap().is_none());
    let err = cache.sort_column("h", 20_000, &mut || -> Result<SortColumn> {
        Err(crate::top_field::SortError::NoKeys.into())
    });
    assert!(err.is_err());
    // The process-wide count holds this cache's columns while it lives
    // (other tests' caches come and go concurrently, so no upper bound).
    assert!(sort_column_bytes() >= 20_000 * 4);
    drop(cache);
    let longs = SortColumn::Longs {
        values: vec![1, 2],
        has: FixedBitSet::new(2),
    };
    assert_eq!(longs.ram_bytes(), 16 + 8);
}

/// A clause keyed again takes its first key; a different clause at the
/// same address gets its own; an equal clause elsewhere gets an equal
/// key.
#[test]
fn a_clause_is_keyed_once_per_search() {
    let kept = |k: ClauseKey<'_>| match k {
        ClauseKey::Kept(k) => k,
        ClauseKey::Borrowed { .. } => panic!("small clauses are kept"),
    };
    let mut c = Clause::Prefix(PrefixQuery::new("f", "a"));
    let first = kept(clause_key(&c));
    assert!(Arc::ptr_eq(&first.clause, &kept(clause_key(&c)).clause));
    assert_eq!(*first.clause, c);
    c = Clause::Prefix(PrefixQuery::new("f", "b"));
    let other = kept(clause_key(&c));
    assert_ne!(first, other);
    assert_eq!(*other.clause, c);
    let elsewhere = Box::new(Clause::Prefix(PrefixQuery::new("f", "a")));
    assert_eq!(kept(clause_key(&elsewhere)), first);
    // Past the memo's size, the oldest is keyed again, alike.
    let many: Vec<Clause> = (0..KEY_MEMO + 2)
        .map(|i| Clause::Prefix(PrefixQuery::new("f", format!("m{i}"))))
        .collect();
    let keys: Vec<CacheKey> = many.iter().map(|m| kept(clause_key(m))).collect();
    let again = kept(clause_key(&many[0]));
    assert!(!Arc::ptr_eq(&again.clause, &keys[0].clause));
    assert_eq!(again, keys[0]);
}

/// A key carries its hash, taken once: equal clauses give an equal key and
/// hash, different ones a different key, and a map that keeps the hash as
/// is finds both, by an owned key or by a clause it does not own.
// A key's functions are told apart by address, which nothing inside them changes.
#[allow(clippy::mutable_key_type)]
#[test]
fn a_key_carries_its_hash_and_the_map_keeps_it() {
    let a = key("same");
    let b = key("same");
    let c = key("other");
    assert_eq!(a, b);
    assert_eq!(a.hash, b.hash);
    assert_ne!(a, c);
    let mut map: HashMap<CacheKey, u32, BuildHasherDefault<PassThrough>> = HashMap::default();
    map.insert(a, 1);
    map.insert(c.clone(), 2);
    assert_eq!(map.get(&b), Some(&1));
    assert_eq!(map.get(&c), Some(&2));
    assert_eq!(map.get(&key("absent")), None);
    let probe = Clause::Term(TermQuery::new("k", "same"));
    let (hash, bytes) = hash_clause(&probe);
    let borrowed = ClauseKey::Borrowed {
        clause: &probe,
        hash,
        bytes,
    };
    assert_eq!(map.get(borrowed.as_key()), Some(&1));
    // A hash that disagrees is a miss, whatever the clause.
    let wrong = ClauseKey::Borrowed {
        clause: &probe,
        hash: hash ^ 1,
        bytes,
    };
    assert_eq!(map.get(wrong.as_key()), None);
    assert_eq!(*borrowed.into_owned().clause, probe);
}

/// What the key compares is the clause's own equality (`Query.equals`),
/// not its printed form: two clauses that print alike but differ are two
/// keys, and two that are equal but print differently are one.
#[test]
fn keys_compare_clauses_not_their_text() {
    use crate::function::FunctionMatchQuery;
    // Equal clauses: one key.
    let (a, b) = (
        Clause::from(BoostQuery::new(
            Clause::Prefix(PrefixQuery::new("f", "a")),
            1.0,
        )),
        Clause::from(BoostQuery::new(
            Clause::Prefix(PrefixQuery::new("f", "a")),
            1.0,
        )),
    );
    assert_eq!(CacheKey::new(a), CacheKey::new(b));
    // Two predicates that print alike: two keys.
    let predicate = |f: Arc<dyn Fn(f64) -> bool + Send + Sync>| {
        Clause::from(FunctionMatchQuery::new(
            crate::values_source::constant(1.0),
            f,
        ))
    };
    let (p, q) = (
        predicate(Arc::new(|v| v > 0.0)),
        predicate(Arc::new(|v| v < 0.0)),
    );
    assert_eq!(format!("{p:?}"), format!("{q:?}"));
    assert_ne!(CacheKey::new(p.clone()), CacheKey::new(q));
    assert_eq!(CacheKey::new(p.clone()), CacheKey::new(p));
    // Every core clause kind hashes its parameters: one changed parameter
    // changes the hash.
    let pairs = [
        (
            Clause::Term(TermQuery::new("f", "a")),
            Clause::Term(TermQuery::new("f", "b")),
        ),
        (
            Clause::Wildcard(WildcardQuery::new("f", "a*")),
            Clause::Wildcard(WildcardQuery::new("f", "b*")),
        ),
        (
            Clause::Regexp(RegexpQuery::new("f", "a.")),
            Clause::Regexp(RegexpQuery::new("f", "b.")),
        ),
        (
            Clause::TermInSet(crate::query::TermInSetQuery::new("f", ["a", "b"])),
            Clause::TermInSet(crate::query::TermInSetQuery::new("f", ["a", "c"])),
        ),
        (
            Clause::from(DisjunctionMaxQuery::new(
                vec![Clause::Term(TermQuery::new("f", "a"))],
                0.1,
            )),
            Clause::from(DisjunctionMaxQuery::new(
                vec![Clause::Term(TermQuery::new("f", "a"))],
                0.2,
            )),
        ),
        (
            Clause::from(BooleanQuery::new().with_filter([Clause::Term(TermQuery::new("f", "a"))])),
            Clause::from(
                BooleanQuery::new().with_must_not([Clause::Term(TermQuery::new("f", "a"))]),
            ),
        ),
    ];
    for (x, y) in pairs {
        assert_ne!(hash_clause(&x).0, hash_clause(&y).0, "{x:?} and {y:?}");
        assert_ne!(CacheKey::new(x), CacheKey::new(y));
    }
}

/// A timing run, not a check: 100 segments' caches each asked for three
/// cached filters, the lookups a search of 100 segments makes.
/// `cargo test -p lucene-search --release --lib cache_lookup_timing -- --ignored --nocapture`
#[test]
#[ignore = "a timing run; prints its numbers"]
fn cache_lookup_timing() {
    let clauses: Vec<Clause> = ["alpha", "beta", "gamma"]
        .iter()
        .map(|p| {
            Clause::Prefix(PrefixQuery::new(
                "a_long_field_name_for_a_realistic_key",
                *p,
            ))
        })
        .collect();
    let caches: Vec<SegmentQueryCache> = (0..100).map(|_| SegmentQueryCache::default()).collect();
    for c in &caches {
        for cl in &clauses {
            for _ in 0..6 {
                let _ = c
                    .scorer_if_cacheable(cl, 20_000, true, || Ok(false), || list(vec![5]))
                    .unwrap();
            }
        }
    }
    let rounds = 2_000;
    let mut best = std::time::Duration::MAX;
    for _ in 0..7 {
        let t = std::time::Instant::now();
        for _ in 0..rounds {
            for c in &caches {
                for cl in &clauses {
                    let r = c
                        .scorer_if_cacheable(cl, 20_000, true, || Ok(false), || panic!("hit"))
                        .unwrap();
                    std::hint::black_box(r);
                }
            }
        }
        best = best.min(t.elapsed());
    }
    println!(
        "300 lookups: {:.1} us",
        best.as_secs_f64() * 1e6 / f64::from(rounds)
    );
}

#[test]
fn exact_bit_probes_move_only_on_hits_and_stop_after_pruning() -> Result<()> {
    let mut bits = FixedBitSet::new(66);
    bits.set(2);
    bits.set(65);
    let mut s = CachedScorer::constant(
        Arc::new(CachedSet::Bits {
            bits,
            cardinality: 2,
        }),
        3.,
        true,
    );
    assert_eq!(s.advance_exact_cheap(-1), Some(false));
    assert_eq!(s.doc_id(), -1);
    assert_eq!(s.advance_exact_cheap(2), Some(true));
    assert_eq!(s.advance_exact_cheap(64), Some(false));
    assert_eq!(s.doc_id(), 2);
    s.set_min_competitive_score(3.)?;
    assert_eq!(s.advance_exact_cheap(65), Some(true));
    assert_eq!(s.advance_exact_cheap(66), Some(false));
    assert_eq!(s.doc_id(), 65);
    s.set_min_competitive_score(3.5)?;
    assert_eq!(s.advance_exact_cheap(65), None);
    assert!(s.constant_bits().is_none());
    assert_eq!(s.next_doc()?, NO_MORE_DOCS);
    let mut sparse = CachedScorer::new(Arc::new(CachedSet::Docs(vec![2])));
    assert_eq!(sparse.advance_exact_cheap(2), None);
    assert_eq!(sparse.next_doc()?, 2);
    Ok(())
}

#[test]
fn numeric_group_column_charges_members_and_value_order_to_the_cache() -> Result<()> {
    let cache = SegmentQueryCache::default();
    let mut build = || {
        Ok(SortColumn::Groups {
            ids: vec![0, -1, 1, 0],
            values: vec![50, 10],
            groups: 3,
            starts: vec![0, 1, 3, 4],
            members: vec![1, 0, 3, 2],
            by_value: vec![1, 0],
        })
    };
    assert!(cache
        .sort_column("groups", MIN_SEGMENT_SIZE, &mut build)?
        .is_none());
    let first = cache
        .sort_column("groups", MIN_SEGMENT_SIZE, &mut build)?
        .unwrap();
    let again = cache
        .sort_column("groups", MIN_SEGMENT_SIZE, &mut || unreachable!())?
        .unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(lock(&cache.columns).bytes, 72);
    Ok(())
}

#[test]
fn cached_filter_windows_mask_edges_and_resume_at_the_first_unseen_match() {
    let mut bits = FixedBitSet::new(4200);
    let ids = [0, 1, 63, 64, 65, 4158, 4159, 4160, 4199];
    for &id in &ids {
        bits.set(id);
    }
    let set = Arc::new(CachedSet::Bits {
        bits,
        cardinality: ids.len() as i64,
    });
    let mut scorer = CachedScorer::new(set.clone());
    for (min, end, next) in [
        (1, 63, 63),
        (63, 4159, 4159),
        (4159, 4160, 4160),
        (4160, 8192, NO_MORE_DOCS),
    ] {
        // Another clause's marks, everywhere: or-ed into, never cleared.
        let other = 0x8000_0000_0000_0002u64;
        let mut words = [other; 65];
        assert!(scorer.fill_filter_bits(min, end, &mut words).unwrap());
        let mut expected = [other; 65];
        for &id in &ids {
            if (min..end).contains(&(id as i32)) {
                expected[(id >> 6) - (min as usize >> 6)] |= 1u64 << (id & 63);
            }
        }
        assert_eq!(words, expected);
        assert_eq!(scorer.doc_id(), next);
    }
    for mut skipped in [
        CachedScorer::constant(set.clone(), 1.0, false),
        CachedScorer::constant(set, 0.0, true),
        CachedScorer::new(Arc::new(CachedSet::Docs(vec![1]))),
    ] {
        assert!(!skipped.fill_filter_bits(0, 64, &mut [0]).unwrap());
        assert_eq!(skipped.doc_id(), -1);
    }
}

#[test]
fn dense_exclusion_masks_obey_admission_and_cache_limits() {
    let term = Clause::Term(TermQuery::new("body", "common"));
    let max_doc = MIN_SEGMENT_SIZE + 17;
    let mut bits = FixedBitSet::new(max_doc as usize);
    bits.set_range(0, max_doc as usize);
    bits.clear(63);
    bits.clear(8192);
    let dense_cost = bits.cardinality() as i64;
    let fresh = |b: &FixedBitSet| {
        let b = b.clone();
        move || -> Result<Option<BoxScorer<'static>>> { Ok(Some(Box::new(bits_scorer(b)))) }
    };
    let empty = FixedBitSet::new(max_doc as usize);
    let cache = SegmentQueryCache::default();
    let disabled = cache.empty_view();
    disabled.disable_query_results();
    let small = SegmentQueryCache::in_node(Box::leak(Box::new(Node::new(512))));
    for _ in 0..6 {
        for c in [&disabled, &small] {
            assert!(c
                .dense_exclusion(&term, max_doc, dense_cost, fresh(&bits))
                .unwrap()
                .is_none());
            assert_eq!(c.stats().0, 0);
        }
        assert!(cache
            .dense_exclusion(&term, max_doc, 0, fresh(&empty))
            .unwrap()
            .is_none());
    }
    for _ in 0..4 {
        assert!(cache
            .dense_exclusion(&term, max_doc, dense_cost, || panic!("not admitted yet"))
            .unwrap()
            .is_none());
    }
    let mut mask = hit(cache
        .dense_exclusion(&term, max_doc, dense_cost, fresh(&bits))
        .unwrap());
    assert_eq!(mask.cost(), i64::from(max_doc - 2));
    assert_eq!(mask.advance(63).unwrap(), 64);
    assert_eq!(mask.advance(8192).unwrap(), 8193);
    assert_eq!(mask.advance(max_doc - 1).unwrap(), max_doc - 1);
    assert_eq!(mask.next_doc().unwrap(), NO_MORE_DOCS);
    assert!(cache
        .scorer(&term, max_doc, || panic!("ordinary term"))
        .unwrap()
        .is_none());
}

/// `CachingWrapperWeight` fills its cache from a scorer of its own. A mask
/// build that stops part way (a scorer that cannot fill bits past its
/// first window) declines, and the search's own exclusion scorer is never
/// advanced, so the uncached path still sees every exclusion.
#[test]
fn an_exclusion_mask_never_moves_the_callers_scorer() {
    struct FirstWindowOnly(BoxScorer<'static>, bool);
    impl Scorer for FirstWindowOnly {
        fn doc_id(&self) -> i32 {
            self.0.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.0.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.0.advance(target)
        }
        fn score(&mut self) -> Result<f32> {
            self.0.score()
        }
        fn cost(&self) -> i64 {
            self.0.cost()
        }
        fn max_score(&mut self, up_to: i32) -> Result<f32> {
            self.0.max_score(up_to)
        }
        fn fill_filter_bits(&mut self, min: i32, max: i32, words: &mut [u64]) -> Result<bool> {
            if std::mem::replace(&mut self.1, false) {
                return self.0.fill_filter_bits(min, max, words);
            }
            Ok(false)
        }
    }
    let term = Clause::Term(TermQuery::new("body", "common"));
    let max_doc = MIN_SEGMENT_SIZE + 17;
    let mut bits = FixedBitSet::new(max_doc as usize);
    bits.set_range(0, max_doc as usize);
    let cost = bits.cardinality() as i64;
    let cache = SegmentQueryCache::default();
    let callers = bits_scorer(bits.clone());
    for _ in 0..6 {
        let b = bits.clone();
        let answer = cache
            .exclusion_mask(&term, max_doc, cost, move || {
                Ok(Some(Box::new(FirstWindowOnly(
                    Box::new(bits_scorer(b)),
                    true,
                ))))
            })
            .unwrap();
        assert!(answer.is_none());
        assert_eq!(callers.doc_id(), -1);
    }
    assert_eq!(cache.stats().0, 0);
}

#[test]
fn metadata_pushing_an_entry_over_the_limit_preserves_the_hot_set() {
    // Allow enough node memory that only the segment limit applies.
    let node = Box::leak(Box::new(Node::new(MAX_BYTES * 32)));
    let cache = SegmentQueryCache::in_node(node);
    cache.insert(key("hot"), Arc::new(CachedSet::Docs(vec![42])));
    let before = cache.stats();
    let large = Arc::new(CachedSet::Bits {
        bits: FixedBitSet::new((MAX_BYTES - 8) * 8),
        cardinality: 0,
    });
    assert!(large.ram_bytes() < MAX_BYTES);
    assert!(Entry::charge(&large) + key("large").ram_bytes() > MAX_BYTES);
    cache.insert(key("large"), large);
    assert_eq!(cache.stats(), before);
    assert_eq!(node.evictions.load(Relaxed), 0);
    assert_eq!(node.bytes.load(Relaxed), before.1 + key("hot").ram_bytes());
}

/// An exact total over a constant cached bit set: once the queue is full
/// every later hit ties on score and loses on doc id, so the rest of the
/// window is counted by popcount instead of collected hit by hit. Same top
/// hits and total as collecting every match.
#[test]
fn an_exact_count_over_constant_bits_counts_past_a_full_queue_by_popcount() {
    use crate::collector::{ScoreMode, ScoringCollector, TopDocsCollector};
    use crate::exec::{bulk::Bulk, Mode};
    /// Forwards to the queue, counting the hits collected one at a time.
    struct Counted(TopDocsCollector, u64);
    impl ScoringCollector for Counted {
        fn collect(&mut self, doc: i32, score: f32) {
            self.1 += 1;
            self.0.collect(doc, score);
        }
        fn score_mode(&self) -> ScoreMode {
            self.0.score_mode()
        }
        fn count_losing_hits(&mut self, n: u64, score: f32) -> bool {
            self.0.count_losing_hits(n, score)
        }
    }
    const LEN: usize = 10_000;
    let mut bits = FixedBitSet::new(LEN);
    let mut cardinality = 0;
    for d in (0..LEN).step_by(3) {
        bits.set(d);
        cardinality += 1;
    }
    let mut live = FixedBitSet::new(LEN);
    for d in (0..LEN).filter(|d| d % 7 != 0) {
        live.set(d);
    }
    for live_docs in [None, Some(&live)] {
        let matches: Vec<i32> = (0..LEN)
            .filter(|&d| d % 3 == 0 && live_docs.is_none_or(|l| l.get(d)))
            .map(|d| d as i32)
            .collect();
        let set = Arc::new(CachedSet::Bits {
            bits: bits.clone(),
            cardinality,
        });
        let mut bulk = Bulk::scorer(Box::new(CachedScorer::constant(set, 2.0, false)));
        let mut c = Counted(TopDocsCollector::with_total_hits_threshold(10, u64::MAX), 0);
        bulk.score(Mode::Complete, live_docs, &mut c, 0, LEN as i32)
            .unwrap();
        assert_eq!(c.1, 16, "the hits up to the first try past a full queue");
        assert_eq!(c.0.total_hits().value, matches.len() as u64);
        let top: Vec<i32> = c.0.top_docs().iter().map(|h| h.doc_id).collect();
        assert_eq!(top, matches[..10]);
    }
}

#[test]
fn predicate_keys_compare_functions_and_hold_them() {
    use crate::function::FunctionMatchQuery;
    use crate::query::{BooleanQuery, BoostQuery, ConstantScoreQuery, DisjunctionMaxQuery};
    let capture = Arc::new(1.0);
    let weak = Arc::downgrade(&capture);
    let a = Clause::from(FunctionMatchQuery::new(
        crate::values_source::constant(1.0),
        Arc::new(move |v| v == *capture),
    ));
    let b = Clause::from(FunctionMatchQuery::new(
        crate::values_source::constant(1.0),
        Arc::new(|v| v < 0.0),
    ));
    let nested = |x: Clause, y: Clause| {
        let disj = Clause::from(DisjunctionMaxQuery::new(vec![x], 0.0));
        let boost = Clause::from(BoostQuery::new(disj, 2.0));
        let must = Clause::from(ConstantScoreQuery::new(boost, 1.0));
        Clause::from(BooleanQuery::new().with_must([must]).with_must_not([y]))
    };
    let key = CacheKey::new(nested(a.clone(), b.clone()));
    assert_eq!(key, CacheKey::new(nested(a.clone(), b.clone())));
    // The same text, functions exchanged: a different clause.
    let swapped = CacheKey::new(nested(b, a));
    assert_eq!(format!("{:?}", key.clause), format!("{:?}", swapped.clause));
    assert_ne!(key, swapped);
    // As `LRUQueryCache` holds the query, a key holds its clause and what
    // it captures: while the key lives, no other value takes its address.
    KEYS.with(|keys| keys.borrow_mut().clear());
    assert!(weak.upgrade().is_some());
    drop((key, swapped));
    assert!(weak.upgrade().is_none());
    assert!(self::key("q").ram_bytes() >= super::key::QUERY_DEFAULT_RAM_BYTES_USED);
}

#[test]
fn uncacheable_predicates_sample_without_source_keys_or_memo_retention() {
    use crate::function::FunctionMatchQuery;
    use crate::values_source::{BoxDoubleValues, DoubleValuesSource, ValuesContext};
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct Calls {
        describe: AtomicUsize,
        equality: AtomicUsize,
    }
    struct Source(Arc<Calls>, &'static str);
    impl DoubleValuesSource for Source {
        fn get_values<'c>(
            &self,
            _: &ValuesContext<'c>,
            _: usize,
            _: Option<BoxDoubleValues<'c>>,
        ) -> Result<BoxDoubleValues<'c>> {
            unreachable!()
        }
        fn needs_scores(&self) -> bool {
            false
        }
        fn is_cacheable(&self, _: &ValuesContext<'_>, _: usize) -> bool {
            false
        }
        fn describe(&self) -> String {
            self.0.describe.fetch_add(1, Relaxed);
            "script".into()
        }
        fn identity(&self, id: &mut crate::identity::Identity) {
            self.0.equality.fetch_add(1, Relaxed);
            id.of_type::<Self>().text(self.1);
        }
    }

    let calls = Arc::new(Calls::default());
    let counts = || (calls.describe.load(Relaxed), calls.equality.load(Relaxed));
    let source = |name| Arc::new(Source(calls.clone(), name));
    let filter = Arc::new(|v: f64| v > 0.0);
    let clause = Clause::from(FunctionMatchQuery::new(source("one"), filter.clone()));
    let cache = SegmentQueryCache::default();
    let sample = |q: &Clause| {
        assert!(cache
            .scorer_if_cacheable(q, 20_000, false, || Ok(false), || panic!("uncacheable"))
            .unwrap()
            .is_none());
    };

    let wide = Clause::from(BooleanQuery::new().with_filter(vec![clause.clone(); 64]));
    let dismax = Clause::from(DisjunctionMaxQuery::new(vec![clause.clone(); 64], 0.0));
    let narrow = Clause::from(BooleanQuery::new().with_filter([clause.clone()]));
    // Wide clauses only sample shape. No predicate or other child is read.
    let terms = vec![Clause::Term(TermQuery::new("f", "x")); 64];
    let plain = Clause::from(BooleanQuery::new().with_filter(terms.clone()));
    let plain_dismax = Clause::from(DisjunctionMaxQuery::new(terms, 0.0));
    assert_eq!(uncacheable_hash(&wide), uncacheable_hash(&plain));
    assert_eq!(uncacheable_hash(&dismax), uncacheable_hash(&plain_dismax));
    assert_ne!(uncacheable_hash(&wide), uncacheable_hash(&dismax));
    let owners = Arc::strong_count(&filter);
    for _ in 0..4 {
        sample(&clause);
        sample(&wide);
        sample(&dismax);
        sample(&narrow);
    }
    assert_eq!(counts(), (0, 0));
    assert_eq!(Arc::strong_count(&filter), owners);
    assert_eq!(cache.stats(), (0, 0));

    // Approximate samples must never admit a result. Two sources with
    // the same description and predicate each need five eligible uses.
    let other = Clause::from(FunctionMatchQuery::new(source("two"), filter));
    for _ in 0..4 {
        for q in [&clause, &other] {
            assert!(cache
                .scorer(q, 20_000, || panic!("cold"))
                .unwrap()
                .is_none());
        }
    }
    let mut first = hit(cache.scorer(&clause, 20_000, || list(vec![3])).unwrap());
    assert_eq!(first.next_doc().unwrap(), 3);
    let mut second = hit(cache.scorer(&other, 20_000, || list(vec![7])).unwrap());
    assert_eq!(second.next_doc().unwrap(), 7);

    // Once memoized, a subsequent uncacheable leaf must bypass even the
    // memo's equality comparison and the existing cached hit.
    let before = counts();
    assert_eq!(before.0, 0, "a key never prints its clause");
    assert!(before.1 > 0);
    sample(&clause);
    assert_eq!(counts(), before);
    let mut again = hit(cache.scorer(&clause, 20_000, || panic!("cached")).unwrap());
    assert_eq!(again.next_doc().unwrap(), 3);
    assert_eq!(cache.stats().0, 2);
}

#[test]
fn compound_admission_counts_each_sibling_of_a_shared_predicate_separately() {
    let cache = SegmentQueryCache::default();
    let shared = Clause::from(crate::function::FunctionMatchQuery::new(
        crate::values_source::constant(1.0),
        Arc::new(|v| v > 0.0),
    ));
    let query = |tenant| {
        Clause::from(BooleanQuery::new().with_filter([
            shared.clone(),
            Clause::Term(TermQuery::new("tenant", format!("tenant_{tenant}"))),
        ]))
    };
    let cold = |q: &Clause| {
        assert!(cache
            .scorer(q, 20_000, || panic!("cold"))
            .unwrap()
            .is_none());
    };
    for tenant in 0..16 {
        cold(&query(tenant));
    }
    // Composite admission needs four uses of the same full query.
    let first = query(0);
    cold(&first);
    cold(&first);
    let mut scorer = hit(cache.scorer(&first, 20_000, || list(vec![5])).unwrap());
    assert_eq!(scorer.next_doc().unwrap(), 5);
    cold(&query(1));
    assert_eq!(cache.stats().0, 1);
}

#[test]
fn ineligible_ordinary_clauses_reuse_keys_and_nested_wide_filters_skip_them() {
    KEYS.with(|keys| keys.borrow_mut().clear());
    let term = Clause::Term(TermQuery::new("tenant", "a"));
    let ordinary = Clause::from(BooleanQuery::new().with_filter([term.clone()]));
    let nested = Clause::from(
        BooleanQuery::new()
            .with_filter([Clause::from(DisjunctionMaxQuery::new(vec![term; 64], 0.0))]),
    );
    let hash = uncacheable_hash(&ordinary);
    let first = KEYS.with(|keys| keys.borrow()[0].1.clone());
    assert_eq!(hash, first.hash);
    for _ in 0..9 {
        assert_eq!(uncacheable_hash(&ordinary), hash);
        uncacheable_hash(&nested);
    }
    KEYS.with(|keys| {
        let keys = keys.borrow();
        assert_eq!(keys.len(), 1);
        assert!(Arc::ptr_eq(&first.clause, &keys[0].1.clause));
    });
}

/// A worker thread outlives its requests: what it keeps of the clauses it
/// keyed is bounded in bytes, not only in clauses.
#[test]
fn the_keys_a_thread_keeps_are_bounded_in_bytes() {
    KEYS.with(|keys| keys.borrow_mut().clear());
    let wide = |field: &str, len: usize| Clause::Term(TermQuery::new(field, "x".repeat(len)));
    let held = || KEYS.with(|keys| keys.borrow().iter().map(|k| k.1.bytes).sum::<usize>());
    let kept = |c: &Clause| match clause_key(c) {
        ClauseKey::Kept(k) => k,
        ClauseKey::Borrowed { .. } => panic!("under the budget"),
    };
    let clauses: Vec<Clause> = (0..6)
        .map(|i| wide(&format!("f{i}"), KEY_MEMO_BYTES / 4))
        .collect();
    for c in &clauses {
        assert!(kept(c).bytes > KEY_MEMO_BYTES / 4, "five would not fit");
        assert!(held() <= KEY_MEMO_BYTES, "{}", held());
    }
    let last = clauses.last().unwrap();
    let key = kept(last);
    assert!(Arc::ptr_eq(&key.clause, &kept(last).clause), "still kept");
    // One past the budget alone is borrowed, not copied or kept, and
    // evicts nothing.
    let before = held();
    let huge = wide("f", KEY_MEMO_BYTES);
    let ClauseKey::Borrowed { clause, hash, .. } = clause_key(&huge) else {
        panic!("too wide to keep");
    };
    assert!(std::ptr::eq(clause, &huge));
    assert_eq!(hash, clause_key(&huge).hash());
    assert_eq!(held(), before);
}

/// **A doc-values update keeps what no doc value decides**: the sets of
/// postings and points clauses and the usage history go on to the reopened
/// segment; a set read from doc values does not, and a set the older reader
/// builds afterwards stays with it.
#[test]
fn a_doc_values_update_keeps_the_sets_of_postings_and_points() {
    use crate::extended_query::NumericDocValuesRangeQuery;
    let node: &'static Node = Box::leak(Box::new(Node::new(1 << 20)));
    let cache = SegmentQueryCache::in_node(node);
    let max_doc = MIN_SEGMENT_SIZE;
    let ask = |cache: &SegmentQueryCache, q: &Clause| {
        cache.scorer(q, max_doc, || Ok(None)).unwrap().is_some()
    };
    let prefix = Clause::Prefix(PrefixQuery::new("f", "q"));
    let either = {
        let mut b = crate::query::BooleanQuery::new();
        b.should = vec![prefix.clone(), Clause::Prefix(PrefixQuery::new("f", "r"))];
        Clause::Boolean(Box::new(b))
    };
    let range = Clause::from(NumericDocValuesRangeQuery::new("n", 1, 2));
    for q in [&prefix, &either, &range] {
        while !ask(&cache, q) {}
    }
    let twice = Clause::Prefix(PrefixQuery::new("f", "seen once"));
    assert!(!ask(&cache, &twice));
    assert_eq!(cache.stats().0, 3);

    let next = cache.after_doc_values_update();
    assert_eq!(next.stats().0, 2);
    assert!(ask(&next, &prefix) && ask(&next, &either));
    // Each query once, though both readers hold the two that went along.
    assert_eq!(node.queries(), 3);
    assert_eq!(
        node.bytes.load(Relaxed),
        cache.stats().1 + next.stats().1 + 3 * super::key::QUERY_DEFAULT_RAM_BYTES_USED
    );
    // Its second use overall: the history went along too.
    assert!(ask(&next, &twice));
    assert_eq!((cache.stats().0, next.stats().0), (3, 3));
    cache.disable_query_results();
    assert!(cache.after_doc_values_update().query_results_disabled());
}

#[test]
fn a_joins_key_holds_its_parents_functions() {
    use crate::function::FunctionMatchQuery;
    use crate::join::{QueryBitSetProducer, ScoreMode, ToParentBlockJoinQuery};
    use crate::query::{BooleanQuery, TermQuery};
    let join = |min: f64| {
        let parents = FunctionMatchQuery::new(
            crate::values_source::constant(1.0),
            Arc::new(move |v| v >= min),
        );
        let parents = QueryBitSetProducer::new(BooleanQuery::new().with_filter([parents]));
        let child = TermQuery::new("body", "a");
        Clause::from(ToParentBlockJoinQuery::new(
            child,
            Arc::new(parents),
            ScoreMode::None,
        ))
    };
    let (a, b) = (CacheKey::new(join(1.0)), CacheKey::new(join(2.0)));
    assert_eq!(format!("{:?}", a.clause), format!("{:?}", b.clause));
    assert_eq!(a.hash, b.hash, "the predicate is left to equality");
    assert_ne!(a, b);
}

/// A timing run, not a check: one search of `segments` segments asking each
/// segment's cache for one cached clause, a fresh copy of the clause per
/// search as each request decodes its own.
/// `cargo test -p lucene-search --release --lib cache_key_timing -- --ignored --nocapture`
#[test]
#[ignore = "a timing run; prints its numbers"]
fn cache_key_timing() {
    let wide = Clause::TermInSet(crate::query::TermInSetQuery::new(
        "id",
        (0..65_536u32).map(|i| format!("{i:020}").into_bytes()),
    ));
    let small = Clause::from(
        BooleanQuery::new()
            .with_filter([
                Clause::Term(TermQuery::new("status", "200")),
                Clause::Prefix(PrefixQuery::new("host", "web")),
            ])
            .with_must_not([Clause::Term(TermQuery::new("deleted", "true"))]),
    );
    for (name, clause, segments, rounds) in [
        ("terms_in_set_65536x20", &wide, 50, 20),
        ("bool_3_leaves", &small, 50, 2_000),
    ] {
        // A budget every segment's entry fits in.
        let node: &'static Node = Box::leak(Box::new(Node::new(4 << 30)));
        let caches: Vec<SegmentQueryCache> = (0..segments)
            .map(|_| SegmentQueryCache::in_node(node))
            .collect();
        for c in &caches {
            for _ in 0..6 {
                let _ = c
                    .scorer_if_cacheable(clause, 20_000, true, || Ok(false), || list(vec![5]))
                    .unwrap();
            }
        }
        assert!(caches.iter().all(|c| c.stats().0 == 1), "{name}: cached");
        let sets: usize = caches.iter().map(|c| c.stats().1).sum();
        println!(
            "{name}: node charged {} KiB, of which {} KiB the cached sets",
            node.bytes.load(Relaxed) >> 10,
            sets >> 10
        );
        let copies: Vec<Clause> = (0..rounds).map(|_| clause.clone()).collect();
        let mut best = std::time::Duration::MAX;
        for _ in 0..5 {
            let t = std::time::Instant::now();
            for copy in &copies {
                for c in &caches {
                    let r = c
                        .scorer_if_cacheable(copy, 20_000, true, || Ok(false), || panic!("hit"))
                        .unwrap();
                    std::hint::black_box(r);
                }
            }
            best = best.min(t.elapsed());
        }
        println!(
            "{name}: {segments} segments, {:.1} us per search",
            best.as_secs_f64() * 1e6 / rounds as f64
        );
    }
}

/// The usage policy counts uses by the key's hash, as Java counts
/// `hashCode`s: queries of one kind that differ must not share a count, or
/// one-off queries would reach the caching threshold together.
#[test]
fn queries_of_one_kind_do_not_share_a_usage_count() {
    use crate::extended_query::{ExtendedQuery, SynonymQuery};
    let synonym = |a: &str, b: &str| {
        Clause::Extended(Box::new(ExtendedQuery::Synonym(SynonymQuery {
            field: "body".into(),
            terms: vec![(a.as_bytes().to_vec(), 1.0), (b.as_bytes().to_vec(), 1.0)],
        })))
    };
    let queries: Vec<Clause> = (0..8).map(|i| synonym("x", &format!("y{i}"))).collect();
    let hashes: std::collections::HashSet<u64> = queries.iter().map(|q| hash_clause(q).0).collect();
    assert_eq!(hashes.len(), queries.len());
    assert_eq!(hash_clause(&queries[0]), hash_clause(&synonym("x", "y0")));
    // One use each of eight different queries caches none of them.
    let cache = SegmentQueryCache::default();
    for q in &queries {
        assert!(cache
            .scorer(q, 20_000, || panic!("one use is not enough"))
            .unwrap()
            .is_none());
    }
    assert_eq!(cache.stats().0, 0);
}

/// `LRUQueryCache.uniqueQueries`: a query cached in several segments is one
/// instance, charged once, and its bytes go when its last entry does.
#[test]
fn a_query_in_several_segments_is_one_instance_charged_once() {
    let node: &'static Node = Box::leak(Box::new(Node::new(64 << 20)));
    let caches: Vec<SegmentQueryCache> = (0..3).map(|_| SegmentQueryCache::in_node(node)).collect();
    let set = || Arc::new(CachedSet::Docs(vec![1, 2, 3]));
    let wide = || {
        CacheKey::new(Clause::TermInSet(crate::query::TermInSetQuery::new(
            "id",
            (0..1000u32).map(|i| format!("{i:08}").into_bytes()),
        )))
    };
    let query = wide().ram_bytes();
    assert!(query > super::key::QUERY_DEFAULT_RAM_BYTES_USED);
    // Each segment is given its own copy, as separate searches would.
    for c in &caches {
        c.insert(wide(), set());
    }
    let sets: usize = caches.iter().map(|c| c.stats().1).sum();
    assert_eq!(node.bytes.load(Relaxed), sets + query, "the query once");
    assert_eq!(node.queries(), 1);
    let instances: Vec<Arc<Clause>> = caches
        .iter()
        .map(|c| Arc::clone(&lock(&c.inner).entries.keys().next().unwrap().clause))
        .collect();
    assert!(instances.iter().all(|i| Arc::ptr_eq(i, &instances[0])));
    // The same query stored again in a segment that has it: still once.
    caches[0].insert(wide(), set());
    assert_eq!(node.bytes.load(Relaxed), sets + query);
    // Evicted from one segment, dropped with another: still held by the third.
    assert!(lock(&caches[0].inner).evict_oldest() > 0);
    let mut caches = caches.into_iter();
    drop(caches.next());
    drop(caches.next());
    let last = caches.next().unwrap();
    assert_eq!(node.queries(), 1);
    assert_eq!(node.bytes.load(Relaxed), last.stats().1 + query);
    drop(last);
    assert_eq!(node.queries(), 0);
    assert_eq!(node.bytes.load(Relaxed), 0);
}

/// A query's `equals` compares floats by `floatToIntBits`: a `NaN` boost
/// equals itself, so the query is found again rather than stored anew, and
/// `0.0` and `-0.0` are two queries.
#[test]
fn floats_compare_as_java_compares_them() {
    let boosted = |b: f32| {
        Clause::from(BoostQuery::new(
            Clause::Prefix(PrefixQuery::new("f", "a")),
            b,
        ))
    };
    assert_eq!(
        CacheKey::new(boosted(f32::NAN)),
        CacheKey::new(boosted(f32::NAN))
    );
    assert_ne!(CacheKey::new(boosted(0.0)), CacheKey::new(boosted(-0.0)));
    let cache = SegmentQueryCache::default();
    for _ in 0..8 {
        let nan = boosted(f32::NAN);
        let _ = cache.scorer(&nan, 20_000, || list(vec![4])).unwrap();
    }
    assert_eq!(cache.stats().0, 1, "found again, not stored anew");
}
