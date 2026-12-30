//! `LRUQueryCache` for the scorer tree: a clause built without scores (a
//! `FILTER` or `MUST_NOT` clause, or any clause of a count) that keeps being
//! used is computed once per segment into a doc-id set and iterated from
//! there afterwards.
//!
//! What Lucene does, and this follows: `IndexSearcher.createWeight` wraps
//! every weight created for `COMPLETE_NO_SCORES` in a `CachingWrapperWeight`;
//! `UsageTrackingQueryCachingPolicy` decides from how often a query was seen
//! (costly queries twice, compound ones four times, others five; term,
//! match-all, match-none and empty ones never); a segment under 10,000
//! documents is never cached; the cached set is the segment core's matches,
//! before deletions, so it survives a refresh that only changes live docs; a
//! dense set is a bitset and a sparse one a sorted doc list
//! (`LRUQueryCache.cacheImpl`'s 1% rule).
//!
//! Deviations: the cache belongs to the segment (it lives in
//! [`crate::directory_reader::SegmentReader`] and goes away with it, where
//! Lucene keys one node-wide cache on the core's cache helper), so its
//! bounds are per segment ([`MAX_ENTRIES`], [`MAX_BYTES`]) rather than
//! node-wide; the usage history is per segment too, which counts the same
//! uses since a query visits each segment once; `skipCacheFactor` (don't
//! cache a clause costing ten times its conjunction's lead) applies only to
//! an `IndexOrDocValuesQuery` clause, the one kind built here with its
//! conjunction's lead cost, and the "at least half the average leaf" size
//! rule is not ported, so a clause can be cached where Lucene would have run
//! it uncached. A repeatedly bulk-scored dense term exclusion can also
//! retain its decoded mask (see [`SegmentQueryCache::dense_exclusion`]).
//! None of these changes a hit or a score.

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::{Arc, Mutex};

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{exact_next, BoxScorer, Scorer, NO_MORE_DOCS};
use crate::identity::Identity;
use crate::query::Clause;
use crate::query_cache::{CachingCost, QueryCachingPolicy, UsageTrackingPolicy};
use crate::Result;

/// Cached queries per segment (OpenSearch's node-wide
/// `indices.queries.cache.count` is 10,000; Lucene's own default 1,000).
/// [`MAX_BYTES`] is the bound that matters: 64 entries let a workload of a
/// few hundred distinct filters evict each one before its next use, where
/// OpenSearch's cache would still hold it.
pub(crate) const MAX_ENTRIES: usize = 1_000;
/// Cached bytes per segment (Lucene's node-wide default is 32 MB).
pub(crate) const MAX_BYTES: usize = 16 << 20;
/// `LRUQueryCache`'s `MinSegmentSizePredicate` floor.
pub(crate) const MIN_SEGMENT_SIZE: i32 = 10_000;
/// `LRUQueryCache`'s default `skipCacheFactor`: a clause costing more than
/// this many times the lead cost of the conjunction it is in runs uncached.
pub(crate) const SKIP_CACHE_FACTOR: f32 = 10.0;

/// `cost / skipCacheFactor > leadCost`, in Java's `float` arithmetic.
pub(crate) fn skip_cache(cost: i64, lead_cost: i64) -> bool {
    cost as f32 / SKIP_CACHE_FACTOR > lead_cost as f32
}

/// A segment's matches for one query, before deletions.
pub(crate) enum CachedSet {
    Bits { bits: FixedBitSet, cardinality: i64 },
    Docs(Vec<i32>),
}

impl Drop for CachedSet {
    /// A set's bits go back to [`crate::bit_set_pool`] for the next query's
    /// set of the same segment, whether it was built for one query or
    /// evicted from the cache.
    fn drop(&mut self) {
        if let CachedSet::Bits { bits, .. } = self {
            crate::bit_set_pool::give(std::mem::replace(bits, FixedBitSet::new(0)));
        }
    }
}

impl CachedSet {
    /// How many documents it holds: its iterator's cost.
    #[cfg_attr(not(any(test, feature = "asserting")), allow(dead_code))]
    pub(crate) fn cardinality(&self) -> i64 {
        match self {
            CachedSet::Bits { cardinality, .. } => *cardinality,
            CachedSet::Docs(docs) => docs.len() as i64,
        }
    }

    /// How many of its documents `live_docs` keeps (all, without deletions).
    pub(crate) fn live_count(&self, live_docs: Option<&FixedBitSet>) -> u64 {
        let n = match (self, live_docs) {
            (CachedSet::Bits { cardinality, .. }, None) => {
                return u64::try_from(*cardinality).unwrap_or(0);
            }
            (CachedSet::Bits { bits, .. }, Some(live)) => {
                FixedBitSet::intersection_count(bits, live)
            }
            (CachedSet::Docs(docs), None) => docs.len(),
            (CachedSet::Docs(docs), Some(live)) => {
                docs.iter().filter(|&&d| live.get_doc(d)).count()
            }
        };
        n as u64
    }

    /// Whether the set holds no document (a cached empty answer).
    fn is_empty(&self) -> bool {
        match self {
            CachedSet::Bits { cardinality, .. } => *cardinality == 0,
            CachedSet::Docs(docs) => docs.is_empty(),
        }
    }

    fn ram_bytes(&self) -> usize {
        match self {
            CachedSet::Bits { bits, .. } => bits.words().len() * 8,
            CachedSet::Docs(docs) => docs.capacity() * size_of::<i32>(),
        }
    }
}

struct Entry {
    cost: i64,
    set: Arc<CachedSet>,
    last_used: u64,
    bytes: usize,
    /// Doc-values updates leave it standing
    /// ([`crate::segment_cacheable::reads_only_core`]).
    core: bool,
}

impl Entry {
    fn charge(key: &CacheKey, set: &CachedSet) -> usize {
        // Include the key and value allocations and an allowance for the
        // hash table's bucket, control byte and spare capacity.
        const OVERHEAD: usize = size_of::<CachedSet>()
            + 4 * size_of::<usize>()
            + 2 * (size_of::<(CacheKey, Entry)>() + 1);
        set.ram_bytes()
            .saturating_add(key.text.len())
            .saturating_add(key.functions.as_ref().map_or(0, |f| f.ram_bytes()))
            .saturating_add(OVERHEAD)
    }
}

struct Inner {
    policy: UsageTrackingPolicy,
    entries: HashMap<CacheKey, Entry, BuildHasherDefault<PassThrough>>,
    bytes: usize,
    /// Whether this cache is in its node's list (once it first held a set).
    registered: bool,
    node: &'static Node,
}

impl Inner {
    fn new(node: &'static Node) -> Self {
        Inner {
            policy: UsageTrackingPolicy::default(),
            entries: HashMap::default(),
            bytes: 0,
            registered: false,
            node,
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.node.bytes.fetch_sub(self.bytes, Relaxed);
    }
}

impl Inner {
    /// Drops the least recently used entry, returning its bytes (0 when
    /// there is none).
    fn evict_oldest(&mut self) -> usize {
        let Some(oldest) = self
            .entries
            .iter()
            .min_by_key(|(_, e)| e.last_used)
            .map(|(k, _)| k.clone())
        else {
            return 0;
        };
        let Some(e) = self.entries.remove(&oldest) else {
            return 0;
        };
        if self.entries.is_empty() {
            self.entries = HashMap::default();
        } else if self.entries.capacity() > self.entries.len().saturating_mul(4) {
            self.entries.shrink_to(self.entries.len().saturating_mul(2));
        }
        let freed = e.bytes;
        self.bytes -= freed;
        self.node.bytes.fetch_sub(freed, Relaxed);
        self.node.evictions.fetch_add(1, Relaxed);
        freed
    }

    fn oldest(&self) -> Option<u64> {
        self.entries.values().map(|e| e.last_used).min()
    }
}

/// One segment's query cache. Shared by every search of the segment, hence
/// the lock; held only to look up or insert, never while a set is built.
/// Its sets also count against the node's budget ([`set_node_budget`]),
/// which evicts the least recently used sets of any segment.
pub struct SegmentQueryCache {
    query_results_disabled: std::sync::atomic::AtomicBool,
    node: &'static Node,
    inner: Arc<Mutex<Inner>>,
    columns: Mutex<Columns>,
}

impl Default for SegmentQueryCache {
    fn default() -> Self {
        Self::new(&NODE)
    }
}

use std::sync::atomic::Ordering::Relaxed;

/// Cached bytes across every segment of the process, by default (the host
/// sets its own: the plugin passes OpenSearch's `indices.queries.cache.size`).
pub const DEFAULT_NODE_BYTES: usize = 256 << 20;
/// The caches sharing one budget: every segment's, the process's one.
pub(crate) struct Node {
    /// Cached set bytes held across its segments.
    bytes: std::sync::atomic::AtomicUsize,
    /// The bound on `bytes`.
    budget: std::sync::atomic::AtomicUsize,
    /// Sets evicted, for stats.
    evictions: std::sync::atomic::AtomicU64,
    /// Every segment cache that has held a set.
    caches: Mutex<Vec<std::sync::Weak<Mutex<Inner>>>>,
}

impl Node {
    pub(crate) const fn new(budget: usize) -> Self {
        Node {
            bytes: std::sync::atomic::AtomicUsize::new(0),
            budget: std::sync::atomic::AtomicUsize::new(budget),
            evictions: std::sync::atomic::AtomicU64::new(0),
            caches: Mutex::new(Vec::new()),
        }
    }
}

static NODE: Node = Node::new(DEFAULT_NODE_BYTES);
/// One clock for every segment, so the least recently used set is found
/// across segments.
static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Sets the bytes the query caches of every segment may hold together; past
/// them the least recently used sets go, whichever segment holds them.
/// A zero budget also skips building cached scorers.
pub fn set_node_budget(bytes: usize) {
    NODE.budget.store(bytes, Relaxed);
    evict_node(&NODE);
}

/// `(bytes held, budget, sets evicted)` of the query caches, process-wide.
pub fn node_stats() -> (usize, usize, u64) {
    (
        NODE.bytes.load(Relaxed),
        NODE.budget.load(Relaxed),
        NODE.evictions.load(Relaxed),
    )
}

/// Evicts across `node`'s segments, least recently used first, until it is
/// within its budget.
fn evict_node(node: &Node) {
    let budget = node.budget.load(Relaxed);
    if node.bytes.load(Relaxed) <= budget {
        return;
    }
    let live: Vec<Arc<Mutex<Inner>>> = {
        let mut all = lock(&node.caches);
        all.retain(|w| w.strong_count() > 0);
        all.iter().filter_map(std::sync::Weak::upgrade).collect()
    };
    // Put a segment back in the order after evicting from it. Its next
    // oldest entry may still precede another segment's entry.
    let mut order: BinaryHeap<_> = live
        .iter()
        .enumerate()
        .filter_map(|(i, cache)| lock(cache).oldest().map(|tick| Reverse((tick, i))))
        .collect();
    while node.bytes.load(Relaxed) > budget {
        let Some(Reverse((tick, i))) = order.pop() else {
            break;
        };
        let mut inner = lock(&live[i]);
        if inner.oldest() == Some(tick) {
            inner.evict_oldest();
        }
        if let Some(next) = inner.oldest() {
            order.push(Reverse((next, i)));
        }
    }
}

/// A sort column decoded once for the segment: every document's value, for
/// a column a per-document read would decode (a sparse, block-encoded or
/// multi-valued one). Lucene has no such cache -- its comparators read
/// doc values per document on every search -- and none of this changes a
/// value: it is the same read, done once.
pub(crate) enum SortColumn {
    /// Raw document membership of depth-four BKD subtrees, before live docs.
    PointBlocks(Vec<u64>),
    /// Ordinals, `-1` for a document without one.
    Ords(Vec<i32>),
    /// Target documents and their leaf ordinals for a join relation.
    Join(Vec<(i32, i32)>),
    /// A field's terms read back from its postings (the `_id` field sorts as OpenSearch's
    /// uninverted fielddata does): each document's term ordinal (`-1` for none), and the
    /// terms in order, `bytes[offsets[o]..offsets[o + 1]]` being term `o`.
    Terms {
        ords: Vec<i32>,
        offsets: Vec<u32>,
        bytes: Vec<u8>,
    },
    /// Values, and which documents have one.
    Longs { values: Vec<i64>, has: FixedBitSet },
    /// Every document's values (a multi-valued `SORTED_NUMERIC` column, the
    /// geo distance sorts' points): document `d`'s are
    /// `values[starts[d]..starts[d + 1]]`.
    Multi {
        starts: Vec<usize>,
        values: Vec<i64>,
    },
    /// A collapse field as group ids (a grouped KNN search's groups): each
    /// document's, `-1` for one without a value; a keyword field's are its
    /// ordinals, a numeric field's index `values`. `groups` counts the
    /// distinct ids, the missing one included.
    Groups {
        ids: Vec<i32>,
        values: Vec<i64>,
        groups: usize,
        /// Group id `g`'s documents are `members[starts[g + 1]..starts[g + 2]]`
        /// (the missing group, `-1`, first), in document order.
        starts: Vec<u32>,
        members: Vec<i32>,
        /// A numeric field's ids, by their values ascending.
        by_value: Vec<i32>,
    },
}

impl SortColumn {
    /// A decoded keyword column's ordinal for `doc`, `-1` for none.
    //
    // SENTINEL: `-1` = "no value", as `OrdColumn::ord`'s; its callers
    // (`OrdColumn::ord`, `LeafStr::quick_compare_bottom`) map it to the missing
    // ordinal.
    #[inline]
    pub(crate) fn cached_ord(&self, doc: i32) -> Option<i32> {
        match self {
            // FBS: `ords` is a `Vec<i32>`, not a bit set; `get` bounds the index.
            SortColumn::Ords(ords) | SortColumn::Terms { ords, .. } => {
                usize::try_from(doc).ok().and_then(|i| ords.get(i)).copied()
            }
            SortColumn::Join(_) => None,
            SortColumn::PointBlocks(_)
            | SortColumn::Longs { .. }
            | SortColumn::Multi { .. }
            | SortColumn::Groups { .. } => None,
        }
    }

    pub(crate) fn ram_bytes(&self) -> usize {
        match self {
            SortColumn::PointBlocks(words) => words.capacity().saturating_mul(8),
            SortColumn::Join(v) => v.len() * 8,
            SortColumn::Ords(o) => o.len() * 4,
            SortColumn::Terms {
                ords,
                offsets,
                bytes,
            } => ords.len() * 4 + offsets.len() * 4 + bytes.len(),
            SortColumn::Longs { values, has } => values.len() * 8 + has.words().len() * 8,
            SortColumn::Multi { starts, values } => starts.len() * 8 + values.len() * 8,
            SortColumn::Groups {
                ids,
                values,
                starts,
                members,
                by_value,
                ..
            } => {
                ids.len() * 4
                    + values.len() * 8
                    + starts.len() * 4
                    + members.len() * 4
                    + by_value.len() * 4
            }
        }
    }
}

/// Sort columns: uses seen, and the columns built.
#[derive(Default)]
struct Columns {
    uses: HashMap<String, u32>,
    /// Terms columns that did not fit the budget ([`SegmentQueryCache::terms_column`]).
    too_big: std::collections::HashSet<String>,
    built: HashMap<String, Arc<SortColumn>>,
    bytes: usize,
}

/// A lock that a panicked holder left poisoned is still the data.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A sort column is decoded on its second use in a segment.
const COLUMN_MIN_USES: u32 = 2;
/// Decoded sort columns per segment.
pub(crate) const MAX_COLUMN_BYTES: usize = 32 << 20;
/// A terms column per segment ([`SegmentQueryCache::terms_column`]).
pub(crate) const MAX_TERMS_COLUMN_BYTES: usize = 256 << 20;
/// Decoded sort columns across every segment of the process: the host (a
/// JVM) cannot see this memory, so it is bounded here.
pub(crate) const MAX_TOTAL_COLUMN_BYTES: usize = 512 << 20;
/// [`MAX_TOTAL_COLUMN_BYTES`], or an eighth of the node's off-heap bound
/// when that is less ([`lucene_util::memory::process_limit`]): a small node
/// streams its sort values from the doc values instead of holding them.
fn total_column_budget() -> usize {
    match usize::try_from(lucene_util::memory::process_limit()) {
        Ok(limit) if limit > 0 => MAX_TOTAL_COLUMN_BYTES.min(limit / 8),
        _ => MAX_TOTAL_COLUMN_BYTES,
    }
}

/// Bytes of decoded sort columns held now, process-wide.
static TOTAL_COLUMN_BYTES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Drop for Columns {
    fn drop(&mut self) {
        TOTAL_COLUMN_BYTES.fetch_sub(self.bytes, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Decoded sort-column bytes held process-wide.
pub fn sort_column_bytes() -> usize {
    TOTAL_COLUMN_BYTES.load(std::sync::atomic::Ordering::Relaxed)
}

impl std::fmt::Debug for SegmentQueryCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SegmentQueryCache").finish_non_exhaustive()
    }
}

/// A clause whose matches depend on a function: its debug text names the
/// function without all the function depends on.
enum Function<'q> {
    Match(&'q crate::function::FunctionMatchQuery),
    MinScore(&'q crate::function::FunctionScoreQuery, f32),
    Covering(&'q crate::sandbox::search::covering::CoveringQuery),
    /// One whose key does not say all of it.
    Document(&'q crate::extended_query::DocumentClause),
}

impl Function<'_> {
    fn identity(&self, id: &mut Identity) {
        match self {
            Function::Match(q) => id.num(0).shared(&q.filter).values(q.source.as_ref()),
            Function::MinScore(q, min) => id.num(1).float(*min).values(q.source.as_ref()),
            Function::Covering(q) => id.num(2).longs(q.minimum_number_match.as_ref()),
            Function::Document(q) => {
                id.num(3);
                q.query.identity(id);
                id
            }
        };
    }

    /// A sample of it for the usage history, without its source's parameters.
    fn sample(&self) -> usize {
        match self {
            Function::Match(q) => Arc::as_ptr(&q.filter).cast::<()>().addr(),
            Function::MinScore(q, _) => Arc::as_ptr(&q.source).cast::<()>().addr(),
            Function::Covering(q) => Arc::as_ptr(&q.minimum_number_match).cast::<()>().addr(),
            Function::Document(q) => Arc::as_ptr(&q.query).cast::<()>().addr(),
        }
    }
}

// Visit in clause order, including negative clauses. Two Boolean queries
// can print alike even when their functions have exchanged positions.
// Return false when a policy-only walk encounters a permanently
// ineligible compound. Result keys always traverse the whole clause.
fn visit_functions(clause: &Clause, limit: usize, visit: &mut impl FnMut(Function<'_>)) -> bool {
    use crate::extended_query::ExtendedQuery;
    match clause {
        Clause::Boolean(b) => visit_boolean(b, limit, visit),
        Clause::DisjunctionMax(d) => {
            d.disjuncts.len() <= limit
                && d.disjuncts.iter().all(|c| visit_functions(c, limit, visit))
        }
        Clause::ConstantScore(c) => visit_functions(&c.inner, limit, visit),
        Clause::Boost(b) => visit_functions(&b.inner, limit, visit),
        Clause::Extended(e) => {
            match e.as_ref() {
                ExtendedQuery::FunctionMatch(q) => visit(Function::Match(q)),
                // Without a minimum its matches are the wrapped query's.
                ExtendedQuery::FunctionScore(q) => {
                    if let Some(min) = q.min_score {
                        visit(Function::MinScore(q, min));
                    }
                }
                ExtendedQuery::Covering(q) => visit(Function::Covering(q)),
                ExtendedQuery::Document(q) if !q.identity().is_empty() => {
                    visit(Function::Document(q));
                }
                _ => {}
            }
            // A join's text names its parents by their query's text.
            parents(e)
                .and_then(|p| p.source_query())
                .is_none_or(|q| visit_boolean(q, limit, visit))
                && e.children()
                    .into_iter()
                    .all(|c| visit_functions(c, limit, visit))
        }
        _ => true,
    }
}

fn visit_boolean(
    b: &crate::query::BooleanQuery,
    limit: usize,
    visit: &mut impl FnMut(Function<'_>),
) -> bool {
    let widths = [
        b.must.len(),
        b.filter.len(),
        b.should.len(),
        b.must_not.len(),
    ];
    widths.iter().sum::<usize>() <= limit
        && b.must
            .iter()
            .chain(&b.filter)
            .chain(&b.should)
            .chain(&b.must_not)
            .all(|c| visit_functions(c, limit, visit))
}

/// The parents filter of a block join.
fn parents(
    q: &crate::extended_query::ExtendedQuery,
) -> Option<&Arc<dyn crate::join::BitSetProducer>> {
    use crate::extended_query::ExtendedQuery;
    match q {
        ExtendedQuery::ToParentBlockJoin(q) => Some(&q.parents),
        ExtendedQuery::ToChildBlockJoin(q) => Some(&q.parents),
        ExtendedQuery::ParentChildrenBlockJoin(q) => Some(&q.parents),
        ExtendedQuery::ParentsChildrenBlockJoin(q) => Some(&q.parents),
        _ => None,
    }
}

/// Ineligible uses occupy a policy history slot, but a script's source
/// may serialize its entire IR. Keep predicate samples approximate and
/// separate from admission, which always uses the complete result key.
fn uncacheable_hash(clause: &Clause) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let widths = match clause {
        Clause::Boolean(b) => [
            b.must.len(),
            b.filter.len(),
            b.should.len(),
            b.must_not.len(),
        ],
        Clause::DisjunctionMax(d) => [0, 0, d.disjuncts.len(), 0],
        _ => [0; 4],
    };
    std::mem::discriminant(clause).hash(&mut h);
    widths.hash(&mut h);
    let mut found = false;
    let complete = visit_functions(
        clause,
        crate::segment_cacheable::BOOLEAN_REWRITE_TERM_COUNT_THRESHOLD,
        &mut |q| {
            q.sample().hash(&mut h);
            found = true;
        },
    );
    if found || !complete {
        return h.finish();
    }
    // Keep ordinary clauses' existing samples across eligibility changes.
    clause_key(clause).hash
}

/// A clause's cache key: its formatted text and that text's hash, taken
/// once when the key is made. Every segment's cache and the usage policy
/// take the stored hash, so a search hashes each clause once, not once a
/// segment (twice in the policy and once in the map).
#[derive(Clone, Debug)]
struct CacheKey {
    text: Arc<str>,
    hash: u64,
    functions: Option<Arc<Identity>>,
}

impl CacheKey {
    fn new(text: Arc<str>) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        CacheKey {
            text,
            hash: h.finish(),
            functions: None,
        }
    }

    fn for_clause(clause: &Clause) -> Self {
        let mut key = Self::new(format!("{clause:?}").into());
        let mut functions = Identity::default();
        visit_functions(clause, usize::MAX, &mut |f| f.identity(&mut functions));
        if !functions.is_empty() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (key.hash, &functions).hash(&mut h);
            key.hash = h.finish();
            key.functions = Some(Arc::new(functions));
        }
        key
    }
}

impl From<&str> for CacheKey {
    fn from(text: &str) -> Self {
        CacheKey::new(text.into())
    }
}

impl From<String> for CacheKey {
    fn from(text: String) -> Self {
        CacheKey::new(text.into())
    }
}

impl std::ops::Deref for CacheKey {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl PartialEq for CacheKey {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.text == other.text && self.functions == other.functions
    }
}

impl Eq for CacheKey {}

impl Hash for CacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// A hasher for keys that already carry their hash: it keeps the one
/// `u64` it is given.
#[derive(Default)]
struct PassThrough(u64);

impl Hasher for PassThrough {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        // Only `write_u64` is used; anything else folds in so the hasher
        // stays correct for any input.
        for b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*b);
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

/// Formatted clause keys a thread keeps ([`clause_key`]).
const KEY_MEMO: usize = 8;
/// Bytes of key text a thread keeps. A worker thread outlives its requests,
/// so one wide query must not stay behind on each of them.
const KEY_MEMO_BYTES: usize = 4 << 20;

thread_local! {
    /// The last clauses a thread keyed, by address, with their keys: a
    /// search asks every segment's cache about the same clauses.
    static KEYS: std::cell::RefCell<Vec<(usize, Clause, CacheKey)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `clause`'s debug text and function identities (`Query.equals` and `hashCode`
/// for the cache's map). Formatted once per clause a search asks about,
/// not once per segment: a clause at the same address and equal to one
/// keyed before takes that key. Equal clauses format alike but for a float
/// `0.0` against `-0.0`, which only boosts, tie breakers and constant
/// scores carry: none changes what an unscored clause matches.
fn clause_key(clause: &Clause) -> CacheKey {
    let addr = std::ptr::from_ref(clause).addr();
    let found = KEYS.with(|k| {
        k.borrow()
            .iter()
            .find(|(a, c, _)| *a == addr && c == clause)
            .map(|(_, _, key)| key.clone())
    });
    if let Some(key) = found {
        return key;
    }
    let key = CacheKey::for_clause(clause);
    if key.text.len() > KEY_MEMO_BYTES {
        return key;
    }
    KEYS.with(|k| {
        let mut k = k.borrow_mut();
        let mut held: usize = k.iter().map(|(_, _, key)| key.text.len()).sum();
        while k.len() >= KEY_MEMO || held.saturating_add(key.text.len()) > KEY_MEMO_BYTES {
            held -= k.remove(0).2.text.len();
        }
        k.push((addr, clause.clone(), key.clone()));
    });
    key
}

/// What the policy is asked about: the clause's identity and shape.
struct PolicyKey {
    hash: u64,
    costly: bool,
    composite: bool,
    never: bool,
}

impl Hash for PolicyKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

impl CachingCost for PolicyKey {
    fn never_cache(&self) -> bool {
        self.never
    }
    fn is_costly(&self) -> bool {
        self.costly
    }
    fn is_composite(&self) -> bool {
        self.composite
    }
}

/// `UsageTrackingQueryCachingPolicy.shouldNeverCache`, `isCostly` and its
/// compound-query rule, for the clause kinds the tree runs.
fn shape(clause: &Clause) -> (bool, bool, bool) {
    // (costly, composite, never)
    match clause {
        Clause::Term(_) | Clause::MatchAllDocs(_) | Clause::MatchNoDocs(_) => (false, false, true),
        Clause::Boolean(b) => {
            let empty = b.must.is_empty()
                && b.filter.is_empty()
                && b.should.is_empty()
                && b.must_not.is_empty();
            (false, true, empty)
        }
        Clause::DisjunctionMax(d) => (false, true, d.disjuncts.is_empty()),
        Clause::Wildcard(_)
        | Clause::Prefix(_)
        | Clause::Regexp(_)
        | Clause::Fuzzy(_)
        | Clause::TermInSet(_)
        | Clause::PointsRange(_) => (true, false, false),
        // `isCostly`: a `MultiTermQuery`, and `isPointQuery` (a class named
        // `Point*Query`).
        Clause::Extended(e) => match &**e {
            crate::extended_query::ExtendedQuery::MultiTerm(_)
            | crate::extended_query::ExtendedQuery::PointRange(_)
            | crate::extended_query::ExtendedQuery::PointInSet(_)
            | crate::extended_query::ExtendedQuery::PointInSetIncludingScore(_) => {
                (true, false, false)
            }
            _ => (false, false, false),
        },
        _ => (false, false, false),
    }
}

impl SegmentQueryCache {
    fn new(node: &'static Node) -> Self {
        Self {
            query_results_disabled: false.into(),
            node,
            inner: Arc::new(Mutex::new(Inner::new(node))),
            columns: Mutex::default(),
        }
    }

    pub(crate) fn query_results_disabled(&self) -> bool {
        self.query_results_disabled.load(Relaxed) || self.node.budget.load(Relaxed) == 0
    }

    pub(crate) fn disable_query_results(&self) {
        self.query_results_disabled.store(true, Relaxed);
    }

    pub(crate) fn empty_view(&self) -> Self {
        Self {
            query_results_disabled: self.query_results_disabled.load(Relaxed).into(),
            ..Self::new(self.node)
        }
    }

    /// The cache of the same segment after a doc-values update: the usage
    /// history and the sets that no doc value decides. Lucene keys its cache
    /// by the segment's core, which such an update keeps. The sets are
    /// shared; the maps are not, so a set the older reader still builds from
    /// its own doc values never reaches the newer one.
    pub(crate) fn after_doc_values_update(&self) -> Self {
        let next = self.empty_view();
        let mut kept: Vec<(u64, CacheKey, i64, Arc<CachedSet>)> = {
            let inner = lock(&self.inner);
            lock(&next.inner).policy = inner.policy.clone();
            inner
                .entries
                .iter()
                .filter(|(_, e)| e.core)
                .map(|(k, e)| (e.last_used, k.clone(), e.cost, Arc::clone(&e.set)))
                .collect()
        };
        kept.sort_unstable_by_key(|(used, ..)| *used);
        for (_, key, cost, set) in kept {
            next.insert_with_cost(key, set, cost, true);
        }
        next
    }

    /// The cached scorer for `clause` on a segment of `max_doc` documents:
    /// from the cache, or built by `uncached` and stored when the policy
    /// says so. `None` means run `uncached`'s scorer as is.
    pub(crate) fn scorer<'a>(
        &self,
        clause: &Clause,
        max_doc: i32,
        uncached: impl FnOnce() -> Result<Option<BoxScorer<'a>>>,
    ) -> Result<Option<CacheResult>> {
        self.scorer_if_cacheable(clause, max_doc, true, || Ok(false), uncached)
    }

    /// [`Self::scorer`] for a clause whose weight says whether it may be
    /// cached against this segment (`SegmentCacheable.isCacheable`): the use
    /// is still counted, but an uncacheable clause is neither looked up nor
    /// stored (`CachingWrapperWeight.scorerSupplier`'s short-circuit).
    ///
    /// `skip` is asked only when the clause is not cached yet and the policy
    /// would cache it: `true` runs the clause uncached this time instead
    /// (`LRUQueryCache`'s `cost / skipCacheFactor > leadCost`).
    pub(crate) fn scorer_if_cacheable<'a>(
        &self,
        clause: &Clause,
        max_doc: i32,
        cacheable: bool,
        skip: impl FnOnce() -> Result<bool>,
        uncached: impl FnOnce() -> Result<Option<BoxScorer<'a>>>,
    ) -> Result<Option<CacheResult>> {
        self.scorer_with_cost(clause, max_doc, cacheable, skip, uncached)
            .map(|answer| answer.map(|(result, _)| result))
    }

    /// Also retain the source iterator's estimate for a scored child.
    pub(super) fn scorer_with_cost<'a>(
        &self,
        clause: &Clause,
        max_doc: i32,
        cacheable: bool,
        skip: impl FnOnce() -> Result<bool>,
        uncached: impl FnOnce() -> Result<Option<BoxScorer<'a>>>,
    ) -> Result<Option<(CacheResult, i64)>> {
        self.get_or_build(clause, max_doc, cacheable, shape(clause), || {
            if skip()? {
                return Ok(None);
            }
            let Some(mut s) = uncached()? else {
                return Ok(Some((CacheResult::Empty, 0)));
            };
            let cost = s.cost();
            Ok(Some((CacheResult::Hit(collect(&mut *s, max_doc)?), cost)))
        })
    }

    /// A near-universal prohibited term has to decode almost every postings
    /// block on each bulk search. Retain its raw membership after five uses,
    /// under the same LRU and byte limits. Ordinary term searches never ask
    /// for this mask. Live documents are applied by the required scorer.
    ///
    /// `cost` is the caller's exclusion scorer's; the mask is read from a
    /// scorer `fresh` builds (`None` declines), never from the caller's,
    /// which stays where it is whatever the build does
    /// (`CachingWrapperWeight` caches from its own `in.scorer(context)`).
    pub(super) fn dense_exclusion<'a>(
        &self,
        clause: &Clause,
        max_doc: i32,
        cost: i64,
        fresh: impl FnOnce() -> Result<Option<BoxScorer<'a>>>,
    ) -> Result<Option<CacheResult>> {
        if cost.saturating_mul(8) < i64::from(max_doc) * 7 {
            return Ok(None);
        }
        self.exclusion_mask(clause, max_doc, cost, fresh)
    }

    /// Point lookups in a two-phase conjunction can pay for a mask at
    /// lower densities than a bulk exclusion that already decodes by word.
    /// See [`Self::dense_exclusion`] for `cost` and `fresh`.
    pub(super) fn exclusion_mask<'a>(
        &self,
        clause: &Clause,
        max_doc: i32,
        cost: i64,
        fresh: impl FnOnce() -> Result<Option<BoxScorer<'a>>>,
    ) -> Result<Option<CacheResult>> {
        if !matches!(clause, Clause::Term(_)) || cost.saturating_mul(4) < i64::from(max_doc) {
            return Ok(None);
        }
        let len = usize::try_from(max_doc).unwrap_or(0);
        let bytes = len.div_ceil(64).saturating_mul(8);
        if bytes > MAX_BYTES || bytes > self.node.budget.load(Relaxed) / 16 {
            return Ok(None);
        }
        self.get_or_build(clause, max_doc, true, (false, false, false), || {
            let Some(mut scorer) = fresh()? else {
                return Ok(None);
            };
            if !lucene_util::memory::try_reserve(bytes) {
                return Ok(None);
            }
            let mut words = crate::bit_set_pool::take(len)
                .unwrap_or_else(|| FixedBitSet::new(len))
                .into_words();
            let mut start = 0i32;
            for chunk in words.chunks_mut(64) {
                lucene_util::memory::checkpoint()?;
                let end = start.saturating_add(4096).min(max_doc);
                if !scorer.fill_filter_bits(start, end, chunk)? {
                    return Ok(None);
                }
                start = end;
            }
            let bits = FixedBitSet::from_words(words, len);
            let cardinality = bits.cardinality() as i64;
            Ok(Some((
                CacheResult::Hit(Arc::new(CachedSet::Bits { bits, cardinality })),
                cardinality,
            )))
        })
        .map(|answer| answer.map(|(result, _)| result))
    }

    fn get_or_build(
        &self,
        clause: &Clause,
        max_doc: i32,
        cacheable: bool,
        (costly, composite, never): (bool, bool, bool),
        build: impl FnOnce() -> Result<Option<(CacheResult, i64)>>,
    ) -> Result<Option<(CacheResult, i64)>> {
        if self.query_results_disabled() || never || max_doc < MIN_SEGMENT_SIZE {
            return Ok(None);
        }
        // CachingWrapperWeight.onUse also counts uncacheable leaves. Skip
        // memoization for ineligible predicates and wide compounds.
        let key = cacheable.then(|| clause_key(clause));
        let policy_key = PolicyKey {
            hash: key
                .as_ref()
                .map_or_else(|| uncacheable_hash(clause), |k| k.hash),
            costly,
            composite,
            never,
        };
        let (key, cache) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let now = CLOCK.fetch_add(1, Relaxed);
            inner.policy.on_use(&policy_key);
            let Some(key) = key else {
                return Ok(None);
            };
            if let Some(entry) = inner.entries.get_mut(&key) {
                entry.last_used = now;
                if entry.set.is_empty() {
                    return Ok(Some((CacheResult::Empty, entry.cost)));
                }
                return Ok(Some((CacheResult::Hit(Arc::clone(&entry.set)), entry.cost)));
            }
            (key, inner.policy.should_cache(&policy_key))
        };
        if !cache {
            return Ok(None);
        }
        let core = crate::segment_cacheable::reads_only_core(clause);
        // Build outside the lock. Concurrent inserts replace one another.
        // None declines caching, whereas an empty set is a reusable answer.
        let result = build()?;
        match &result {
            Some((CacheResult::Hit(set), cost)) => {
                self.insert_with_cost(key, Arc::clone(set), *cost, core)
            }
            Some((CacheResult::Empty, _)) => {
                self.insert_with_cost(key, Arc::new(CachedSet::Docs(Vec::new())), 0, core)
            }
            None => {}
        }
        Ok(result)
    }

    /// The sort column `key` of a segment of `max_doc` documents: cached,
    /// or built by `build` on its second use (and handed back, uncached,
    /// when it does not fit the budget). `None` means read the column per
    /// document.
    pub(crate) fn sort_column(
        &self,
        key: &str,
        max_doc: i32,
        build: &mut dyn FnMut() -> Result<SortColumn>,
    ) -> Result<Option<Arc<SortColumn>>> {
        self.sized_sort_column(key, max_doc, 0, build)
    }

    /// Skip expensive optional builders when their known footprint already
    /// exceeds a cap. A cached hit still wins. The final reservation below
    /// handles concurrent admissions while the lock is released.
    pub(crate) fn sized_sort_column(
        &self,
        key: &str,
        max_doc: i32,
        expected: usize,
        build: &mut dyn FnMut() -> Result<SortColumn>,
    ) -> Result<Option<Arc<SortColumn>>> {
        if max_doc < MIN_SEGMENT_SIZE {
            return Ok(None);
        }
        {
            let mut c = lock(&self.columns);
            if let Some(col) = c.built.get(key) {
                return Ok(Some(Arc::clone(col)));
            }
            // Join keys contain request terms. Bound admission metadata even
            // when a column never reaches its second use or exceeds the budget.
            if key.starts_with("join:")
                && (key.len() > 4096 || (c.uses.len() >= 256 && !c.uses.contains_key(key)))
            {
                return Ok(None);
            }
            let uses = c.uses.entry(key.to_string()).or_insert(0);
            *uses = uses.saturating_add(1);
            if *uses != COLUMN_MIN_USES {
                return Ok(None);
            }
            if expected > 0
                && (c.bytes.saturating_add(expected) > MAX_COLUMN_BYTES
                    || sort_column_bytes().saturating_add(expected) > total_column_budget())
            {
                return Ok(None);
            }
        }
        // Built without the lock; tried once (on the second use exactly).
        let col = Arc::new(build()?);
        let bytes = col.ram_bytes();
        let mut c = lock(&self.columns);
        // Built but over a cap: the search still uses it, uncached.
        if c.bytes.saturating_add(bytes) > MAX_COLUMN_BYTES {
            return Ok(Some(col));
        }
        // Reserve against the process-wide cap; the segment's share goes
        // back when its cache is dropped.
        let reserved = TOTAL_COLUMN_BYTES.try_update(
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
            |t| t.checked_add(bytes).filter(|&n| n <= total_column_budget()),
        );
        if reserved.is_err() {
            return Ok(Some(col));
        }
        c.bytes += bytes;
        c.built.insert(key.to_string(), Arc::clone(&col));
        Ok(Some(col))
    }

    /// A field's terms column ([`SortColumn::Terms`]), which a search cannot read per document
    /// (it takes the whole terms dictionary and its postings to build): built on first use and
    /// kept, as OpenSearch keeps the fielddata it loads. `None` when it does not fit the
    /// budget (and the same for every later call, without building it again).
    pub(crate) fn terms_column(
        &self,
        key: &str,
        build: &mut dyn FnMut() -> Result<SortColumn>,
    ) -> Result<Option<Arc<SortColumn>>> {
        {
            let c = lock(&self.columns);
            if let Some(col) = c.built.get(key) {
                return Ok(Some(Arc::clone(col)));
            }
            if c.too_big.contains(key) {
                return Ok(None);
            }
        }
        let col = Arc::new(build()?);
        let bytes = col.ram_bytes();
        let mut c = lock(&self.columns);
        if let Some(col) = c.built.get(key) {
            // Built by another search meanwhile.
            return Ok(Some(Arc::clone(col)));
        }
        let reserved = bytes <= MAX_TERMS_COLUMN_BYTES
            && TOTAL_COLUMN_BYTES
                .try_update(
                    std::sync::atomic::Ordering::Relaxed,
                    std::sync::atomic::Ordering::Relaxed,
                    |t| t.checked_add(bytes).filter(|&n| n <= total_column_budget()),
                )
                .is_ok();
        if !reserved {
            c.too_big.insert(key.to_string());
            return Ok(None);
        }
        c.bytes += bytes;
        c.built.insert(key.to_string(), Arc::clone(&col));
        Ok(Some(col))
    }

    #[cfg(test)]
    fn insert(&self, key: CacheKey, set: Arc<CachedSet>) {
        self.insert_with_cost(key, set, 0, false);
    }

    fn insert_with_cost(&self, key: CacheKey, set: Arc<CachedSet>, cost: i64, core: bool) {
        let bytes = Entry::charge(&key, &set);
        // A set the node's budget cannot hold beside a few others is not
        // kept at all (`LRUQueryCache`'s maxRamBytesUsed / 1000 rule, on the
        // node's budget).
        let node = self.node;
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if bytes > MAX_BYTES || bytes.saturating_mul(16) > node.budget.load(Relaxed) {
                return;
            }
            let now = CLOCK.fetch_add(1, Relaxed);
            inner.bytes += bytes;
            node.bytes.fetch_add(bytes, Relaxed);
            if let Some(old) = inner.entries.insert(
                key,
                Entry {
                    cost,
                    set,
                    last_used: now,
                    bytes,
                    core,
                },
            ) {
                let freed = old.bytes;
                inner.bytes -= freed;
                node.bytes.fetch_sub(freed, Relaxed);
            }
            // `LRUQueryCache.evictIfNecessary`: least recently used first.
            while inner.entries.len() > MAX_ENTRIES || inner.bytes > MAX_BYTES {
                if inner.evict_oldest() == 0 && inner.entries.is_empty() {
                    break;
                }
            }
            if !inner.registered {
                inner.registered = true;
                let mut caches = lock(&node.caches);
                if caches.len() == caches.capacity() {
                    caches.retain(|cache| cache.strong_count() != 0);
                }
                caches.push(Arc::downgrade(&self.inner));
            }
        }
        evict_node(node);
    }

    /// A cache whose sets count against `node` rather than the process's
    /// (tests).
    #[cfg(test)]
    pub(crate) fn in_node(node: &'static Node) -> Self {
        Self::new(node)
    }

    /// Cached queries and their bytes, for tests.
    #[cfg(test)]
    pub(crate) fn stats(&self) -> (usize, usize) {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (inner.entries.len(), inner.bytes)
    }
}

pub(crate) enum CacheResult {
    /// The cached set, for a [`CachedScorer`].
    Hit(Arc<CachedSet>),
    /// The clause matches nothing in this segment.
    Empty,
}

/// `LRUQueryCache.cacheImpl`: every match of `s` (exact, before deletions),
/// as a bitset when at least 1% of the segment matches, a doc list otherwise.
///
/// A scorer that already iterates a set of exactly this segment's bits (a
/// point range, a geo query) hands that set over as it is when it is dense,
/// and its documents read off the words when it is not. Otherwise the
/// matches go into a list while the scorer's cost says they are sparse, and
/// into a bit set otherwise, switching to the set once the list passes 1%.
fn collect(s: &mut dyn Scorer, max_doc: i32) -> Result<Arc<CachedSet>> {
    let len = usize::try_from(max_doc).unwrap_or(0);
    let dense = |n: i64| n.saturating_mul(100) >= i64::from(max_doc);
    if s.doc_id() == -1 {
        if let Some((set, _)) = s.constant_bits() {
            if let CachedSet::Bits { bits, cardinality } = &*set {
                if bits.len() == len {
                    if dense(*cardinality) {
                        return Ok(set);
                    }
                    let mut docs = Vec::with_capacity(usize::try_from(*cardinality).unwrap_or(0));
                    bits.for_each_set_bit(|i| docs.push(i as i32));
                    return Ok(Arc::new(CachedSet::Docs(docs)));
                }
            }
        }
    }
    let mut docs: Vec<i32> = Vec::new();
    let mut bits: Option<FixedBitSet> = None;
    let mut cardinality = 0i64;
    let into_bits = |docs: &[i32]| {
        let mut b = crate::bit_set_pool::take(len).unwrap_or_else(|| FixedBitSet::new(len));
        for &d in docs {
            // FBS: every listed id passed the `i < len` check below.
            b.set(d as usize);
        }
        b
    };
    if dense(s.cost()) {
        bits = Some(into_bits(&[]));
    }
    let mut doc = exact_next(s)?;
    while doc != NO_MORE_DOCS {
        if let Ok(i) = usize::try_from(doc) {
            if i < len {
                cardinality += 1;
                match &mut bits {
                    // FBS: `i < len`, the set's length, checked just above.
                    Some(b) => b.set(i),
                    None => {
                        docs.push(doc);
                        if dense(cardinality) {
                            bits = Some(into_bits(&docs));
                            docs = Vec::new();
                        }
                    }
                }
            }
        }
        doc = exact_next(s)?;
    }
    let Some(bits) = bits else {
        return Ok(Arc::new(CachedSet::Docs(docs)));
    };
    if dense(cardinality) {
        return Ok(Arc::new(CachedSet::Bits { bits, cardinality }));
    }
    let mut docs = Vec::with_capacity(usize::try_from(cardinality).unwrap_or(0));
    bits.for_each_set_bit(|i| docs.push(i as i32));
    crate::bit_set_pool::give(bits);
    Ok(Arc::new(CachedSet::Docs(docs)))
}

/// A cached set as a scorer: matches only, every score 0 -- or, built by
/// [`CachedScorer::constant`], every score one constant (`ConstantScoreScorer`
/// over the cached iterator, without a scorer in between).
pub(crate) struct CachedScorer {
    set: Arc<CachedSet>,
    doc: i32,
    /// `Docs`: the index of `doc`.
    at: usize,
    score: f32,
    /// `ConstantScoreScorer`'s `TOP_SCORES` mode: a threshold past the
    /// constant empties the iterator.
    top_scores: bool,
    emptied: bool,
    /// The cost the set was built with, when it is not its size: a
    /// `DocIdSetBuilder` bit set's estimate.
    cost: Option<i64>,
    /// `BitSetIterator`'s `runStart` and `runEnd`: the known run of set bits
    /// around the current document, `(-1, -1)` before any, so that
    /// [`Scorer::doc_id_run_end`] resumes its scan rather than rescanning
    /// the run on every call (Lucene 10.6, branch_10_6, #16849). A `Cell`
    /// because `docIDRunEnd` takes `&self` here.
    run: Cell<(i32, i32)>,
}

/// `BitSetIterator.MAX_RUN_END_SCAN` (Lucene 10.6, branch_10_6, #16849): the
/// most bits one `docIDRunEnd` scans past the current document, so that a
/// caller consuming only a prefix of a long run does not scan all of it.
pub(crate) const MAX_RUN_END_SCAN: i32 = 1 << 16;

impl CachedScorer {
    pub(crate) fn new(set: Arc<CachedSet>) -> Self {
        Self::constant(set, 0.0, false)
    }

    /// `ConstantScoreScorer(score, scoreMode, cachedIterator)`.
    pub(crate) fn constant(set: Arc<CachedSet>, score: f32, top_scores: bool) -> Self {
        Self {
            set,
            doc: -1,
            at: 0,
            score,
            top_scores,
            emptied: false,
            cost: None,
            run: Cell::new((-1, -1)),
        }
    }

    /// The set's cost as its builder estimated it (`BitDocIdSet(bits, cost)`).
    pub(crate) fn with_cost(mut self, cost: i64) -> Self {
        self.cost = Some(cost);
        self
    }
}

impl Scorer for CachedScorer {
    fn doc_id(&self) -> i32 {
        self.doc
    }

    fn next_doc(&mut self) -> Result<i32> {
        if let (CachedSet::Docs(docs), false) = (&*self.set, self.emptied) {
            // `at` indexes the current document once positioned: the next
            // one is the next entry.
            let next = if self.doc == -1 {
                0
            } else {
                self.at.saturating_add(1).min(docs.len())
            };
            self.at = next;
            self.doc = docs.get(next).copied().unwrap_or(NO_MORE_DOCS);
            return Ok(self.doc);
        }
        let target = self.doc.saturating_add(1);
        self.advance(target)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.emptied {
            self.doc = NO_MORE_DOCS;
            return Ok(NO_MORE_DOCS);
        }
        self.doc = match &*self.set {
            CachedSet::Bits { bits, .. } => usize::try_from(target)
                .ok()
                .and_then(|t| bits.next_set_bit(t))
                .map_or(NO_MORE_DOCS, |d| d as i32),
            CachedSet::Docs(docs) => {
                // Galloping from the current index (callers advance
                // forward): double the step until it passes `target`, then
                // binary-search the last step.
                let rest = docs.get(self.at..).unwrap_or(&[]);
                let mut lo = 0usize;
                let mut step = 1usize;
                while step < rest.len() && rest[step] < target {
                    lo = step;
                    step = step.saturating_mul(2);
                }
                let hi = step.saturating_add(1).min(rest.len());
                let skip = lo + rest[lo..hi].partition_point(|&d| d < target);
                self.at += skip;
                docs.get(self.at).copied().unwrap_or(NO_MORE_DOCS)
            }
        };
        Ok(self.doc)
    }

    fn cost(&self) -> i64 {
        if let Some(cost) = self.cost {
            return cost;
        }
        match &*self.set {
            CachedSet::Bits { cardinality, .. } => *cardinality,
            CachedSet::Docs(docs) => docs.len() as i64,
        }
    }

    fn score(&mut self) -> Result<f32> {
        Ok(self.score)
    }

    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(self.score)
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if self.top_scores && min > self.score {
            // Emptied: no later document can compete.
            self.emptied = true;
        }
        Ok(())
    }

    fn fill_filter_bits(&mut self, min: i32, end: i32, words: &mut [u64]) -> Result<bool> {
        if self.top_scores || self.score != 0.0 {
            return Ok(false);
        }
        let CachedSet::Bits { bits, .. } = &*self.set else {
            return Ok(false);
        };
        // A prior window may already have advanced past this one.
        if self.doc >= end {
            return Ok(true);
        }
        let lo = self.doc.max(min) as usize;
        let hi = (end as usize).min(bits.len());
        if lo < hi {
            // Word zero starts at the window's aligned base, even when
            // the iterator is several words ahead of the first document.
            let base = min as usize >> 6;
            let start = lo >> 6;
            let stop = hi.div_ceil(64);
            let dst = &mut words[start.saturating_sub(base)..stop.saturating_sub(base)];
            dst.copy_from_slice(&bits.words()[start..stop]);
            dst[0] &= u64::MAX << (lo & 63);
            if hi & 63 != 0 {
                *dst.last_mut().expect("nonempty bit range") &= (1u64 << (hi & 63)) - 1;
            }
        }
        self.advance(end)?;
        Ok(true)
    }

    fn constant_bits(&self) -> Option<(Arc<CachedSet>, f32)> {
        (!self.emptied && matches!(&*self.set, CachedSet::Bits { .. }))
            .then(|| (Arc::clone(&self.set), self.score))
    }

    /// A bit set answers with one bit test, moving onto `target` only when
    /// it is set.
    #[inline]
    fn advance_exact_cheap(&mut self, target: i32) -> Option<bool> {
        if self.emptied {
            return None;
        }
        match &*self.set {
            CachedSet::Bits { bits, .. } => {
                let hit = usize::try_from(target).is_ok_and(|d| d < bits.len() && bits.get(d));
                if hit {
                    self.doc = target;
                }
                Some(hit)
            }
            CachedSet::Docs(_) => None,
        }
    }

    fn contains(&self, doc: i32) -> Option<bool> {
        if self.emptied {
            return None;
        }
        match &*self.set {
            CachedSet::Bits { bits, .. } => {
                Some(usize::try_from(doc).is_ok_and(|d| d < bits.len() && bits.get(d)))
            }
            CachedSet::Docs(_) => None,
        }
    }

    /// `BitSetIterator.docIDRunEnd` (as of Lucene 10.6, branch_10_6,
    /// #16849): the run of set bits from here, resumed from the run end
    /// already known and scanned at most [`MAX_RUN_END_SCAN`] bits past the
    /// current document -- so a caller asking once per window pays for each
    /// bit once, not once per window, and may get a prefix of the run.
    fn doc_id_run_end(&self) -> i32 {
        if self.emptied {
            return self.doc.saturating_add(1);
        }
        match &*self.set {
            CachedSet::Bits { bits, .. } => {
                let doc = self.doc;
                let length = i32::try_from(bits.len()).unwrap_or(i32::MAX);
                let (mut run_start, mut run_end) = self.run.get();
                if doc < run_start || doc >= run_end {
                    run_start = doc;
                    run_end = doc.saturating_add(1);
                }
                let up_to = doc.saturating_add(length.saturating_sub(doc).min(MAX_RUN_END_SCAN));
                if run_end < up_to {
                    run_end = usize::try_from(run_end)
                        .ok()
                        .zip(usize::try_from(up_to).ok())
                        .and_then(|(from, to)| bits.next_clear_bit_in_range(from, to))
                        .map_or(up_to, |end| end as i32);
                }
                self.run.set((run_start, run_end));
                run_end
            }
            CachedSet::Docs(_) => self.doc.saturating_add(1),
        }
    }
}

#[cfg(test)]
mod tests;

#[test]
fn join_admission_bounds_one_off_terms() {
    let cache = SegmentQueryCache::default();
    for i in 0..512 {
        let key = format!("join:{i}");
        assert!(cache
            .sort_column(&key, MIN_SEGMENT_SIZE, &mut || unreachable!())
            .unwrap()
            .is_none());
    }
    assert_eq!(lock(&cache.columns).uses.len(), 256);
    assert!(cache
        .sort_column("join:0", MIN_SEGMENT_SIZE, &mut || Ok(SortColumn::Join(
            Vec::new()
        )))
        .unwrap()
        .is_some());
}

#[test]
fn oversized_mask_skips_the_builder_even_on_second_use() {
    let cache = SegmentQueryCache::default();
    for _ in 0..3 {
        assert!(cache
            .sized_sort_column(
                "bkd-blocks:2:131072",
                131072,
                MAX_COLUMN_BYTES + 1,
                &mut || panic!("over-budget bitmap must fall back to traversal")
            )
            .unwrap()
            .is_none());
    }
    assert!(lock(&cache.columns).built.is_empty());
}
