//! The cache's key: the clause itself, as `LRUQueryCache` keys on the
//! `Query`. Two keys are equal when their clauses are (`Query.equals`, here
//! `PartialEq`), and the hash is taken once per key, as `hashCode` is cached
//! by the queries that hold many terms.
//!
//! The hash spreads keys across buckets and is what the usage policy counts
//! (`UsageTrackingQueryCachingPolicy` counts `hashCode`s), so different
//! queries should hash differently; equal clauses hash alike. A hash that
//! leaves a parameter out costs comparisons and shares a usage count, never
//! a wrong hit: what decides a hit is the clause's `PartialEq`, so a
//! parameter a new query type adds is compared as soon as `PartialEq`
//! compares it.
//!
//! As `LRUQueryCache` holds the `Query`, an entry holds its clause and
//! what the clause holds (sources, predicates and their captures, a join's
//! parent filter) until the entry is evicted. It is charged what its hash
//! read, at least [`QUERY_DEFAULT_RAM_BYTES_USED`].

use std::borrow::Borrow;
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use lucene_util::fx_hash::avalanche::FxHasher;

use crate::extended_query::ExtendedQuery;
use crate::query::Clause;

/// `RamUsageEstimator.QUERY_DEFAULT_RAM_BYTES_USED`: what a key is charged
/// when its clause holds less than this.
pub(super) const QUERY_DEFAULT_RAM_BYTES_USED: usize = 1024;

/// Clauses a thread keeps keyed ([`clause_key`]).
pub(super) const KEY_MEMO: usize = 8;
/// Clause bytes a thread keeps keyed. A worker thread outlives its
/// requests, so one wide query must not stay behind on each of them.
pub(super) const KEY_MEMO_BYTES: usize = 4 << 20;

/// An owned key: what a cache entry holds.
#[derive(Clone)]
pub(super) struct CacheKey {
    pub(super) clause: Arc<Clause>,
    pub(super) hash: u64,
    /// The bytes the hash read: the clause's terms, names and numbers.
    pub(super) bytes: usize,
}

impl CacheKey {
    #[cfg(test)]
    pub(super) fn new(clause: Clause) -> Self {
        let (hash, bytes) = hash_clause(&clause);
        Self {
            clause: Arc::new(clause),
            hash,
            bytes,
        }
    }

    /// `LRUQueryCache.getRamBytesUsed(query)`: an `Accountable` query's own
    /// size, otherwise [`QUERY_DEFAULT_RAM_BYTES_USED`].
    pub(super) fn ram_bytes(&self) -> usize {
        self.bytes
            .saturating_add(size_of::<Clause>())
            .max(QUERY_DEFAULT_RAM_BYTES_USED)
    }
}

impl std::fmt::Debug for CacheKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#018x} {:?}", self.hash, self.clause)
    }
}

/// A key the map is asked about: an owned [`CacheKey`] or a clause the
/// caller still owns, so a lookup copies nothing.
pub(super) trait Key {
    fn key_hash(&self) -> u64;
    fn key_clause(&self) -> &Clause;
}

impl Key for CacheKey {
    fn key_hash(&self) -> u64 {
        self.hash
    }
    fn key_clause(&self) -> &Clause {
        &self.clause
    }
}

impl<'a> Borrow<dyn Key + 'a> for CacheKey {
    fn borrow(&self) -> &(dyn Key + 'a) {
        self
    }
}

impl PartialEq for dyn Key + '_ {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (self.key_clause(), other.key_clause());
        self.key_hash() == other.key_hash() && (std::ptr::eq(a, b) || a == b)
    }
}

impl Eq for dyn Key + '_ {}

/// The map keeps the stored hash as it is ([`super::PassThrough`]).
impl Hash for dyn Key + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.key_hash());
    }
}

impl PartialEq for CacheKey {
    fn eq(&self, other: &Self) -> bool {
        (self as &dyn Key) == (other as &dyn Key)
    }
}

impl Eq for CacheKey {}

impl Hash for CacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self as &dyn Key).hash(state);
    }
}

/// A clause's key for one lookup: kept by the thread, or borrowed when the
/// clause is too wide to keep.
pub(super) enum ClauseKey<'c> {
    Kept(CacheKey),
    Borrowed {
        clause: &'c Clause,
        hash: u64,
        bytes: usize,
    },
}

impl Key for ClauseKey<'_> {
    fn key_hash(&self) -> u64 {
        match self {
            ClauseKey::Kept(k) => k.hash,
            ClauseKey::Borrowed { hash, .. } => *hash,
        }
    }
    fn key_clause(&self) -> &Clause {
        match self {
            ClauseKey::Kept(k) => &k.clause,
            ClauseKey::Borrowed { clause, .. } => clause,
        }
    }
}

impl ClauseKey<'_> {
    pub(super) fn hash(&self) -> u64 {
        self.key_hash()
    }

    pub(super) fn as_key(&self) -> &(dyn Key + '_) {
        self
    }

    /// The key an entry holds: a borrowed clause is copied only now, when
    /// the cache keeps a result for it.
    pub(super) fn into_owned(self) -> CacheKey {
        match self {
            ClauseKey::Kept(k) => k,
            ClauseKey::Borrowed {
                clause,
                hash,
                bytes,
            } => CacheKey {
                clause: Arc::new(clause.clone()),
                hash,
                bytes,
            },
        }
    }
}

thread_local! {
    /// The last clauses a thread keyed, by address: a search asks every
    /// segment's cache about the same clauses, which then share one copy and
    /// are hashed once.
    pub(super) static KEYS: RefCell<Vec<(usize, CacheKey)>> = const { RefCell::new(Vec::new()) };
}

/// `clause`'s key. A clause at the same address and equal to one keyed
/// before takes that key, so each segment's lookup neither hashes nor
/// copies it again. A clause past [`KEY_MEMO_BYTES`] is hashed per lookup
/// and copied only into an entry.
pub(super) fn clause_key(clause: &Clause) -> ClauseKey<'_> {
    let addr = std::ptr::from_ref(clause).addr();
    let found = KEYS.with(|k| {
        k.borrow()
            .iter()
            .find(|(a, key)| *a == addr && *key.clause == *clause)
            .map(|(_, key)| key.clone())
    });
    if let Some(key) = found {
        return ClauseKey::Kept(key);
    }
    let (hash, bytes) = hash_clause(clause);
    if bytes > KEY_MEMO_BYTES {
        return ClauseKey::Borrowed {
            clause,
            hash,
            bytes,
        };
    }
    let key = CacheKey {
        clause: Arc::new(clause.clone()),
        hash,
        bytes,
    };
    KEYS.with(|k| {
        let mut k = k.borrow_mut();
        let mut held: usize = k.iter().map(|(_, key)| key.bytes).sum();
        while k.len() >= KEY_MEMO || held.saturating_add(bytes) > KEY_MEMO_BYTES {
            held -= k.remove(0).1.bytes;
        }
        k.push((addr, key.clone()));
    });
    ClauseKey::Kept(key)
}

/// After a hit on `stored`, an equal key in another entry: the thread's
/// key for `clause` becomes `stored`'s, so the next segment holding the
/// same entry finds it by address instead of comparing the clauses again
/// (`LRUQueryCache.uniqueQueries`: one query instance for every segment).
pub(super) fn adopt(clause: &Clause, ours: &CacheKey, stored: &CacheKey) {
    if Arc::ptr_eq(&ours.clause, &stored.clause) {
        return;
    }
    let addr = std::ptr::from_ref(clause).addr();
    KEYS.with(|k| {
        if let Some(slot) = k
            .borrow_mut()
            .iter_mut()
            .find(|(a, key)| *a == addr && Arc::ptr_eq(&key.clause, &ours.clause))
        {
            slot.1 = stored.clone();
        }
    });
}

/// A hasher that counts the bytes it is given.
#[derive(Default)]
struct Counting {
    inner: FxHasher,
    bytes: usize,
}

impl Hasher for Counting {
    fn finish(&self) -> u64 {
        self.inner.finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        self.bytes = self.bytes.saturating_add(bytes.len());
        self.inner.write(bytes);
    }
}

/// `clause.hashCode()` and the bytes it read.
pub(super) fn hash_clause(clause: &Clause) -> (u64, usize) {
    let mut h = Counting::default();
    walk(clause, &mut h);
    (h.finish(), h.bytes)
}

/// A float that `PartialEq` compares with `==`: `0.0` and `-0.0` are equal,
/// so they hash alike.
fn float(f: f32, h: &mut Counting) {
    if f == 0.0 { 0 } else { f.to_bits() }.hash(h);
}

fn walk(clause: &Clause, h: &mut Counting) {
    std::mem::discriminant(clause).hash(h);
    match clause {
        Clause::Term(q) => q.hash(h),
        Clause::Phrase(q) => q.hash(h),
        Clause::Boolean(b) => {
            b.minimum_should_match.hash(h);
            for list in [&b.must, &b.filter, &b.should, &b.must_not] {
                list.len().hash(h);
                for c in list {
                    walk(c, h);
                }
            }
        }
        Clause::DisjunctionMax(d) => {
            float(d.tie_breaker, h);
            d.disjuncts.len().hash(h);
            for c in &d.disjuncts {
                walk(c, h);
            }
        }
        Clause::ConstantScore(q) => {
            float(q.score, h);
            walk(&q.inner, h);
        }
        Clause::Boost(q) => {
            float(q.boost, h);
            walk(&q.inner, h);
        }
        Clause::Wildcard(q) => q.hash(h),
        Clause::Prefix(q) => q.hash(h),
        Clause::Fuzzy(q) => q.hash(h),
        Clause::Regexp(q) => q.hash(h),
        Clause::Span(q) => q.hash(h),
        Clause::PointsRange(q) => q.hash(h),
        Clause::MatchAllDocs(q) => q.hash(h),
        Clause::MatchNoDocs(q) => q.hash(h),
        Clause::TermInSet(q) => q.hash(h),
        Clause::MultiPhrase(q) => q.hash(h),
        Clause::Exists(q) => q.hash(h),
        Clause::Extended(e) => extended(e, h),
    }
}

/// The kind, the parameters of the kinds that carry many values or whose
/// queries differ only in a function, and the children. Other parameters
/// are left to `PartialEq`. The usage policy counts uses by this hash
/// (`UsageTrackingQueryCachingPolicy` by `hashCode`), so two queries that
/// differ only in their function must not share it.
fn extended(e: &ExtendedQuery, h: &mut Counting) {
    use crate::identity::Identity;
    std::mem::discriminant(e).hash(h);
    match e {
        ExtendedQuery::NumericDocValuesRange(q) => q.hash(h),
        ExtendedQuery::PointRange(q) => q.hash(h),
        ExtendedQuery::PointInSet(q) => q.hash(h),
        ExtendedQuery::MultiPhrasePrefix(q) => q.hash(h),
        ExtendedQuery::Document(q) => {
            q.key.hash(h);
            q.identity().hash(h);
        }
        ExtendedQuery::Function(q) => Identity::of_function(q.source.as_ref()).hash(h),
        ExtendedQuery::FunctionRange(q) => {
            Identity::of_function(q.source.as_ref()).hash(h);
            (&q.lower_val, &q.upper_val, q.include_lower, q.include_upper).hash(h);
        }
        ExtendedQuery::FunctionMatch(q) => {
            Arc::as_ptr(&q.filter).cast::<()>().addr().hash(h);
            Identity::of_values(q.source.as_ref()).hash(h);
        }
        ExtendedQuery::FunctionScore(q) => Identity::of_values(q.source.as_ref()).hash(h),
        // A multiset: its queries hash in any order.
        ExtendedQuery::Covering(q) => {
            Identity::of_longs(q.minimum_number_match.as_ref()).hash(h);
            let mut sum = 0u64;
            for c in &q.queries {
                let mut one = Counting::default();
                walk(c, &mut one);
                sum = sum.wrapping_add(one.finish());
                h.bytes = h.bytes.saturating_add(one.bytes);
            }
            sum.hash(h);
            return;
        }
        // The rest: the start of their printed form, which spreads the
        // queries of one kind over the usage history and the map. Equal
        // clauses print alike (or only miss), and at most
        // `PRINTED_PREFIX_BYTES` are printed, so a wide clause costs no more.
        _ => printed_prefix(e, h),
    }
    for c in e.children() {
        walk(c, h);
    }
}

/// Bytes of a clause's printed form [`printed_prefix`] hashes.
const PRINTED_PREFIX_BYTES: usize = 4096;

/// The first [`PRINTED_PREFIX_BYTES`] of `e`'s `Debug` form into the hash:
/// the writer refuses more, which ends the formatting there.
fn printed_prefix(e: &ExtendedQuery, h: &mut Counting) {
    struct Prefix<'h> {
        h: &'h mut Counting,
        left: usize,
    }
    impl std::fmt::Write for Prefix<'_> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let take = s.len().min(self.left);
            self.h.write(s.as_bytes().get(..take).unwrap_or_default());
            self.left = self.left.saturating_sub(take);
            if take < s.len() {
                return Err(std::fmt::Error);
            }
            Ok(())
        }
    }
    let mut w = Prefix {
        h,
        left: PRINTED_PREFIX_BYTES,
    };
    // A refused write is the prefix's end, not a failure.
    let _ = std::fmt::write(&mut w, format_args!("{e:?}"));
}
