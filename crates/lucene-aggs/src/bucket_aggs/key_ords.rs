//! Bucket-ordinal tables for the keyed bucket aggregations: the date grid, the key cache, the key-to-ordinal map and which top-level `terms` look keys up densely, growable slots, and a top-level histogram's keys a window at a time.

use super::*;

/// The bucket of each date of a rounding whose buckets all have one width
/// (a fixed interval, or a second, minute, hour, day or week in a fixed
/// zone), found without rounding it: the date's position on the grid is one
/// multiplication by the width's reciprocal, and a direct-mapped table of
/// recent positions gives the bucket. Dates in any order cost the same,
/// where [`DateRounding::bucket`] and the key map cost a division and a
/// probe for each date outside the last one's bucket.
pub(super) struct DateGrid {
    /// A bucket start well before the first date seen: positions count from here.
    pub(super) anchor: i64,
    pub(super) width: i64,
    /// `ceil(2^128 / width)`: `d / width` is the top 64 bits of the 192-bit
    /// product `d * recip`, for every `d`.
    pub(super) recip: u128,
    /// The position held by each slot (`u64::MAX`: none) and its bucket.
    pub(super) tags: Vec<u64>,
    pub(super) ords: Vec<u32>,
}

/// Grid positions below the first date's, so earlier dates still have one.
pub(super) const GRID_HEADROOM: i64 = 1 << 20;
pub(super) const GRID_SLOTS: usize = 4096;

impl DateGrid {
    /// The grid of `rounding`, through the bucket of `v`; `None` for a
    /// rounding whose buckets differ in width.
    pub(super) fn new(rounding: &DateRounding, v: i64) -> Option<Box<Self>> {
        if rounding.region.is_some() {
            return None;
        }
        match rounding.kind {
            RoundingKind::Interval(_)
            | RoundingKind::Unit(
                DateUnit::Week
                | DateUnit::Day
                | DateUnit::Hour
                | DateUnit::Minute
                | DateUnit::Second,
            ) => {}
            RoundingKind::Unit(_) => return None,
        }
        let (from, to) = rounding.bucket(v)?;
        let width = to.checked_sub(from)?;
        if width < 2 {
            return None;
        }
        let anchor = from.checked_sub(width.checked_mul(GRID_HEADROOM)?)?;
        let recip = u128::MAX / u128::from(width as u64) + 1;
        Some(Box::new(DateGrid {
            anchor,
            width,
            recip,
            tags: vec![u64::MAX; GRID_SLOTS],
            ords: vec![0; GRID_SLOTS],
        }))
    }

    /// The position of `v`, `None` for a date before the grid's anchor.
    #[inline(always)]
    pub(super) fn position(&self, v: i64) -> Option<u64> {
        if v < self.anchor {
            return None;
        }
        let d = u128::from(v.wrapping_sub(self.anchor) as u64);
        let (hi, lo) = ((self.recip >> 64), self.recip & u128::from(u64::MAX));
        Some(((d * hi + ((d * lo) >> 64)) >> 64) as u64)
    }

    /// The first value of position `p`'s bucket.
    #[inline(always)]
    pub(super) fn start(&self, p: u64) -> i64 {
        self.anchor
            .wrapping_add((p as i64).wrapping_mul(self.width))
    }

    #[inline(always)]
    pub(super) fn find(&self, p: u64) -> Option<u32> {
        let at = p as usize & (GRID_SLOTS - 1);
        (self.tags.get(at) == Some(&p)).then(|| self.ords.get(at).copied().unwrap_or(0))
    }

    #[inline(always)]
    pub(super) fn put(&mut self, p: u64, ord: u32) {
        let at = p as usize & (GRID_SLOTS - 1);
        if let (Some(t), Some(o)) = (self.tags.get_mut(at), self.ords.get_mut(at)) {
            *t = p;
            *o = ord;
        }
    }
}

/// A direct-mapped cache in front of [`keyed_ord`]'s map: the bucket of
/// each of the last `(owning, key)`s placed, one per slot, allocated at
/// first use. A bucket aggregation over few keys (a histogram's) then finds
/// its bucket without hashing into the map; one over many keys, which
/// misses more often than not, turns the cache off.
#[derive(Default)]
pub(super) struct KeyCache {
    pub(super) slots: Vec<(u32, i64, u32)>,
    pub(super) lookups: u32,
    pub(super) misses: u32,
    pub(super) off: bool,
    /// Owner 0's bucket of each small key, by its index below
    /// [`SMALL_KEYS`] (`u32::MAX` until placed): [`small_key_ord`]'s table,
    /// allocated at its first use (16 KB, as `slots`).
    pub(super) small: Vec<u32>,
}

/// Small keys [`small_key_ord`] places without hashing: a code, a count,
/// a status, a few thousand histogram buckets.
pub(super) const SMALL_KEYS: usize = 4096;
/// The bits of `SMALL_KEYS as f64`.
#[allow(clippy::cast_precision_loss)]
pub(super) const SMALL_KEYS_F64_BITS: u64 = (SMALL_KEYS as f64).to_bits();

/// The bucket of `key` under `owning`: a key of owner 0 whose `index` is
/// below [`SMALL_KEYS`] is found by that index in a table, with neither a
/// hash nor a compare; any other through [`keyed_ord_cached`] when `CACHED`,
/// else [`keyed_ord`]. `index` is a function of the key, the same for the
/// same key and different for different ones.
#[inline(always)]
pub(super) fn small_key_ord<const CACHED: bool>(
    cache: &mut KeyCache,
    ords: &mut KeyOrds,
    keys: &mut Vec<(u32, i64)>,
    owning: u32,
    index: u64,
    key: i64,
) -> u32 {
    if owning == 0 && index < SMALL_KEYS as u64 {
        if let Some(&s) = cache.small.get(index as usize) {
            if s != u32::MAX {
                return s;
            }
        }
    }
    small_key_miss::<CACHED>(cache, ords, keys, owning, index, key)
}

/// [`small_key_ord`] for a key not in its table yet: placed in the map, and
/// in the table when small (allocated at its first use).
#[cold]
#[inline(never)]
pub(super) fn small_key_miss<const CACHED: bool>(
    cache: &mut KeyCache,
    ords: &mut KeyOrds,
    keys: &mut Vec<(u32, i64)>,
    owning: u32,
    index: u64,
    key: i64,
) -> u32 {
    if owning == 0 && index < SMALL_KEYS as u64 {
        if cache.small.is_empty() {
            cache.small = vec![u32::MAX; SMALL_KEYS];
        }
        if let Some(s) = cache.small.get_mut(index as usize) {
            *s = keyed_ord(ords, keys, 0, key);
            return *s;
        }
    }
    if CACHED {
        keyed_ord_cached(cache, ords, keys, owning, key)
    } else {
        keyed_ord(ords, keys, owning, key)
    }
}

pub(super) const KEY_CACHE_SLOTS: usize = 1024;
/// Lookups before [`KeyCache`] judges its hit rate.
pub(super) const KEY_CACHE_TRIAL: u32 = 8192;

/// [`keyed_ord`] through `cache`: the same bucket, new or not.
#[inline]
pub(super) fn keyed_ord_cached(
    cache: &mut KeyCache,
    ords: &mut KeyOrds,
    keys: &mut Vec<(u32, i64)>,
    owning: u32,
    key: i64,
) -> u32 {
    if cache.off {
        return keyed_ord(ords, keys, owning, key);
    }
    if cache.slots.is_empty() {
        cache.slots = vec![(u32::MAX, 0, u32::MAX); KEY_CACHE_SLOTS];
    }
    let mixed = (key as u64 ^ (u64::from(owning) << 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let at = (mixed >> 54) as usize & (KEY_CACHE_SLOTS - 1);
    let Some(slot) = cache.slots.get_mut(at) else {
        return keyed_ord(ords, keys, owning, key);
    };
    cache.lookups += 1;
    let ord = if slot.0 == owning && slot.1 == key && slot.2 != u32::MAX {
        slot.2
    } else {
        let ord = keyed_ord(ords, keys, owning, key);
        *slot = (owning, key, ord);
        cache.misses += 1;
        ord
    };
    if cache.lookups >= KEY_CACHE_TRIAL {
        // More than one miss in eight: the map alone is cheaper.
        cache.off = cache.misses.saturating_mul(8) > cache.lookups;
        cache.lookups = 0;
        cache.misses = 0;
    }
    ord
}

/// `LongKeyedBucketOrds.add`: the bucket of `(owning, key)`, new or not.
#[inline]
pub(super) fn keyed_ord(
    ords: &mut KeyOrds,
    keys: &mut Vec<(u32, i64)>,
    owning: u32,
    key: i64,
) -> u32 {
    ords.ord(keys, owning, key)
}

/// `LongKeyedBucketOrds`' hash table: open addressing over `(owning, key)`
/// and its bucket ordinal (the caller's `keys` lists the keys in ordinal
/// order). A slot holds its key, so a probe reads one slot and nothing else.
#[derive(Default)]
pub(super) struct KeyOrds {
    /// A power of two long (at least [`KeyOrds::MIN_SLOTS`]), at most five
    /// eighths full: short probe runs, whose branches predict well. A free
    /// slot's ordinal is [`KeyOrds::EMPTY`].
    pub(super) slots: Vec<KeySlot>,
    /// Owner 0's bucket of each key in `0..dense.len()` ([`KeyOrds::EMPTY`]
    /// until it has one), when [`KeyOrds::densify`] chose it: a top-level
    /// keyword `terms` whose global ordinals the matches will mostly reach
    /// keeps 4 bytes an ordinal instead of a slot per bucket. Every other
    /// key lives in `slots`.
    pub(super) dense: Vec<u32>,
    /// The keys in `slots`.
    pub(super) hashed: usize,
    /// The most keys this table adds (`0`: no bound): a nested bucket
    /// aggregation's, so that the keys of every owner together stay within
    /// the request's bucket limit however many documents one window holds.
    pub(super) cap: usize,
    /// A key was refused for `cap`: the pass stops at its next check.
    pub(super) over: bool,
}

#[derive(Clone, Copy)]
pub(super) struct KeySlot {
    pub(super) key: i64,
    pub(super) owning: u32,
    pub(super) ord: u32,
}

impl KeyOrds {
    const EMPTY: u32 = u32::MAX;
    const MIN_SLOTS: usize = 256;
    const FREE: KeySlot = KeySlot {
        key: 0,
        owning: 0,
        ord: Self::EMPTY,
    };

    /// Fibonacci hashing of the key and its owner, the slot from the high
    /// bits (well spread for strided keys such as rounded dates).
    #[inline]
    pub(super) fn slot_of(owning: u32, key: i64, shift: u32) -> usize {
        let h =
            ((key as u64) ^ u64::from(owning).rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (h >> shift) as usize
    }

    /// Tables from this many slots (1 MiB) no longer sit in the cache.
    pub(super) const PREFETCH_SLOTS: usize = 1 << 16;
    /// Documents ahead whose slot a lookup requests early.
    pub(super) const PREFETCH_AHEAD: usize = 12;

    /// Starts loading the slot `(owning, key)` hashes to.
    #[inline(always)]
    pub(super) fn prefetch(&self, owning: u32, key: i64) {
        if !self.slots.is_empty() {
            let at = Self::slot_of(owning, key, Self::shift(self.slots.len()));
            lucene_util::simd::prefetch(&self.slots, at);
        }
    }

    /// The shift [`KeyOrds::slot_of`] takes for a table of `len` slots.
    #[inline]
    pub(super) fn shift(len: usize) -> u32 {
        64 - len.trailing_zeros()
    }

    /// Whether owner 0's keys `0..keys` should be looked up in a dense array
    /// rather than the table: a lookup is 2-3x cheaper and holds 4 bytes a
    /// key rather than 16 a slot (at most five eighths full), which pays
    /// once the matches reach about one key in eight; past that the table, sized by
    /// the buckets made, holds less.
    pub(super) fn dense_pays(keys: usize, matches: u64) -> bool {
        keys > 0 && (keys as u64) <= matches.saturating_mul(8)
    }

    /// Looks up owner 0's keys `0..keys` in a dense array from now on, when
    /// the request's memory allows it; before any bucket is made.
    pub(super) fn densify(&mut self, keys: usize) {
        if self.hashed > 0 || !self.dense.is_empty() {
            return;
        }
        let bytes = keys.saturating_mul(std::mem::size_of::<u32>());
        // Only a faster lookup: a request that may not grow by it keeps the
        // table rather than stopping.
        if lucene_util::memory::try_reserve(bytes) {
            self.dense = vec![Self::EMPTY; keys];
        }
    }

    /// The bucket of `(owning, key)`, appended to `keys` when new. Past
    /// `cap` keys a new key is not added (the dense table of a top-level keyword `terms` is unbounded, as its field's ordinals are): the table is marked `over`, the
    /// last bucket answers, and the pass stops at its next check, so the
    /// state never holds more than `cap` keys.
    #[inline]
    pub(super) fn ord(&mut self, keys: &mut Vec<(u32, i64)>, owning: u32, key: i64) -> u32 {
        if owning == 0 {
            if let Some(d) = usize::try_from(key)
                .ok()
                .and_then(|k| self.dense.get_mut(k))
            {
                if *d == Self::EMPTY {
                    *d = keys.len() as u32;
                    keys.push((0, key));
                }
                return *d;
            }
        }
        // ARITH: at most `u32::MAX - 1` buckets (an ordinal is a `u32`).
        #[allow(clippy::arithmetic_side_effects)]
        if (self.hashed + 1) * 8 > self.slots.len() * 5 {
            self.grow(keys);
        }
        let mask = self.slots.len() - 1;
        let mut i = Self::slot_of(owning, key, Self::shift(self.slots.len()));
        // FBS: `i <= mask`, below the table's power-of-two length, and a free
        // slot is always reached (the table is at most five eighths full).
        while let Some(slot) = self.slots.get_mut(i) {
            if slot.ord == Self::EMPTY {
                if self.cap != 0 && keys.len() >= self.cap {
                    self.over = true;
                    return keys.len().saturating_sub(1) as u32;
                }
                let ord = keys.len() as u32;
                *slot = KeySlot { key, owning, ord };
                keys.push((owning, key));
                // ARITH: below `keys.len()`.
                #[allow(clippy::arithmetic_side_effects)]
                {
                    self.hashed += 1;
                }
                return ord;
            }
            if slot.key == key && slot.owning == owning {
                return slot.ord;
            }
            // ARITH: wraps within the table.
            #[allow(clippy::arithmetic_side_effects)]
            {
                i = (i + 1) & mask;
            }
        }
        // Not reached: a table without its slot is placed again, larger.
        self.grow(keys);
        self.ord(keys, owning, key)
    }

    /// Doubles the table, its slots placed again from `keys` (the old table
    /// freed first).
    #[cold]
    pub(super) fn grow(&mut self, keys: &[(u32, i64)]) {
        let len = self.slots.len().saturating_mul(2).max(Self::MIN_SLOTS);
        self.slots = Vec::new();
        self.slots = vec![Self::FREE; len];
        let mask = len - 1;
        let shift = Self::shift(len);
        let dense = self.dense.len();
        for (ord, &(owning, key)) in keys.iter().enumerate() {
            if owning == 0 && usize::try_from(key).is_ok_and(|k| k < dense) {
                continue;
            }
            let mut i = Self::slot_of(owning, key, shift);
            // FBS: `i <= mask`; the table has room for every key.
            while self.slots.get(i).is_some_and(|s| s.ord != Self::EMPTY) {
                // ARITH: wraps within the table.
                #[allow(clippy::arithmetic_side_effects)]
                {
                    i = (i + 1) & mask;
                }
            }
            if let Some(slot) = self.slots.get_mut(i) {
                *slot = KeySlot {
                    key,
                    owning,
                    ord: ord as u32,
                };
            }
        }
    }
}

/// The double of a sortable long ([`numeric_terms_key`] of a double).
#[inline]
pub(super) fn sortable_double(k: i64) -> f64 {
    f64::from_bits((k ^ ((k >> 63) & i64::MAX)) as u64)
}

/// The bucket key of a numeric `terms` value: a long as it is; a double or
/// float as `NumericUtils.doubleToSortableLong` of its double, as
/// `FieldData.toSortableLongBits` hands `NumericTermsAggregator` its values.
#[inline(always)]
pub(super) fn numeric_terms_key(kind: ValueKind, v: i64) -> i64 {
    match kind {
        ValueKind::Long => v,
        k => {
            let bits = java_double_bits(metric_aggs::to_double(k, v));
            bits ^ ((bits >> 63) & i64::MAX)
        }
    }
}

/// A day no bucket has been seen for yet.
pub(super) const NO_DAY: u32 = u32::MAX - 1;
/// Most days a [`CalendarDays`] table spans (about 180 years).
pub(super) const CALENDAR_DAYS: i64 = 1 << 16;

/// The bucket ordinal of each local day, for a rounding whose buckets start at local midnight
/// (a calendar month, quarter or year, in a fixed zone and offset): days are filled a whole
/// bucket at a time as buckets are first seen.
#[derive(Default)]
pub(super) struct CalendarDays {
    /// The day of `table[0]`, counted from the epoch in local time.
    pub(super) base: i64,
    pub(super) table: Vec<u32>,
}

impl CalendarDays {
    const DAY: i64 = 86_400_000;

    /// The ordinal held for `v`'s day, `shift` being the zone's offset from UTC less the
    /// rounding's offset.
    #[inline(always)]
    pub(super) fn get(&self, v: i64, shift: i64) -> Option<(u32, i64)> {
        let local = v.checked_add(shift)?;
        let day = local.div_euclid(Self::DAY);
        let at = day.wrapping_sub(self.base) as u64;
        let o = *self.table.get(usize::try_from(at).ok()?)?;
        (o != NO_DAY).then_some((o, day))
    }

    /// Records that every day of the bucket `from..to` (UTC) has ordinal `ord`.
    pub(super) fn put(&mut self, from: i64, to: i64, shift: i64, ord: u32) {
        let (Some(a), Some(b)) = (from.checked_add(shift), to.checked_add(shift)) else {
            return;
        };
        let (first, end) = (a.div_euclid(Self::DAY), b.div_euclid(Self::DAY));
        if end <= first || end - first > 400 {
            return;
        }
        if self.table.is_empty() {
            self.base = first;
        }
        let lo = first.min(self.base);
        let hi = end.max(self.base.saturating_add(self.table.len() as i64));
        if hi - lo > CALENDAR_DAYS {
            return;
        }
        if lo < self.base {
            let mut grown = vec![NO_DAY; (self.base - lo) as usize];
            grown.append(&mut self.table);
            self.table = grown;
            self.base = lo;
        }
        self.table.resize((hi - self.base) as usize, NO_DAY);
        for d in first..end {
            if let Some(slot) = self.table.get_mut((d - self.base) as usize) {
                *slot = ord;
            }
        }
    }
}

/// A keyword `cardinality` over a segment every document of which matches, none deleted: each term
/// of the dictionary has a document, so every ordinal is set without reading a document
/// (OpenSearch counts the terms dictionary in that case).
pub(super) fn keyword_cardinality_all_ords(
    n: &AggNode,
    s: &mut State,
    l: &mut Leaf<'_>,
) -> Result<()> {
    if let (
        AggNode::Cardinality {
            kind: CardinalityKind::Keyword,
            ..
        },
        State::OrdBits(bits),
        Col::Ords(_, map),
    ) = (n, &mut *s, &l.col)
    {
        if !l.done && !map.is_empty() {
            let words = slot(bits, 0);
            for &g in map.iter() {
                let Ok(g) = usize::try_from(g) else {
                    return Err(lucene_search::Error::TermsAggType(format!(
                        "negative global ordinal {g}"
                    )));
                };
                *slot(words, g >> 6) |= 1 << (g & 63);
            }
            l.done = true;
        }
    }
    Ok(())
}

/// A slot of `v`, grown with `fill` to hold it.
pub(super) fn slot_or<T: Clone>(v: &mut Vec<T>, i: usize, fill: T) -> &mut T {
    if v.len() <= i {
        v.resize(i + 1, fill);
    }
    &mut v[i]
}

/// A slot of `v`, grown to hold it.
#[inline(always)]
pub(super) fn slot<T: Default>(v: &mut Vec<T>, i: usize) -> &mut T {
    if v.len() <= i {
        grow_to(v, i);
    }
    &mut v[i]
}

/// [`slot`]'s growth, out of its callers' loops.
#[cold]
#[inline(never)]
pub(super) fn grow_to<T: Default>(v: &mut Vec<T>, i: usize) {
    v.resize_with(i + 1, T::default);
}

// A `histogram` over a whole window read ahead with one owning bucket (a
// top-level `histogram`): every key worked out first in a loop of
// arithmetic and compares alone, which the compiler vectorizes, then the
// counts. `collect_window`'s per-document closure computed each key and
// placed it in one dependent chain.

/// Keys computed per pass: a stack buffer of indexes.
const HISTOGRAM_CHUNK: usize = 256;
/// A document whose key is outside the hard bounds, or negative infinity:
/// not collected.
const KEY_SKIP: u32 = u32::MAX;
/// A document whose key is not a small one: placed through the map.
const KEY_BIG: u32 = u32::MAX - 1;

/// Top-level keyword `terms` states whose matches will reach about one
/// global ordinal in eight or more look their buckets up by ordinal
/// ([`KeyOrds::densify`]); a top-level node's buckets all have owner 0.
pub(super) fn densify_top_terms(
    nodes: &[AggNode],
    states: &mut [State],
    globals: &Globals<'_>,
    matches: u64,
) {
    for (node, state) in nodes.iter().zip(states) {
        let (AggNode::Terms { field, .. }, State::Keyed { ords, .. }) = (node, state) else {
            continue;
        };
        let Some(global) = globals.ords.get(field) else {
            continue;
        };
        let keys = global.value_count();
        if KeyOrds::dense_pays(keys, matches) {
            ords.densify(keys);
        }
    }
}

/// Top-level long `terms` states whose values, by the column metadata of
/// every segment of the slice, lie in `0..keys`, with `keys` at most
/// [`NUMERIC_DENSE_KEYS`] and the matches reaching about one key in eight or
/// more, look their buckets up by value
/// ([`KeyOrds::densify`]). A value outside the range (a `missing` one, say)
/// still finds its bucket in the table.
pub(super) fn densify_top_numeric_terms<'r>(
    nodes: &[AggNode],
    states: &mut [State],
    readers: impl Iterator<Item = &'r SegmentReader> + Clone,
    matches: u64,
) {
    for (node, state) in nodes.iter().zip(states) {
        let (
            AggNode::NumericTerms {
                field,
                kind: ValueKind::Long,
                script: None,
                ..
            },
            State::Keyed { ords, .. },
        ) = (node, state)
        else {
            continue;
        };
        let max =
            readers.clone().try_fold(None::<i64>, |max, r| {
                match metric_aggs::value_bounds(r, field)? {
                    None => Some(max),
                    Some((lo, hi)) => (lo >= 0).then(|| Some(max.map_or(hi, |m| m.max(hi)))),
                }
            });
        let Some(keys) = max
            .flatten()
            .and_then(|max| usize::try_from(max).ok()?.checked_add(1))
        else {
            continue;
        };
        // `keys` is the largest value, not the distinct ones: a few values
        // spread wide would leave the array mostly empty, so it is held to
        // `NUMERIC_DENSE_KEYS` as well.
        if keys <= NUMERIC_DENSE_KEYS && KeyOrds::dense_pays(keys, matches) {
            ords.densify(keys);
        }
    }
}

/// The most keys a long `terms`' dense array holds (4 MiB): past it the
/// table, sized by the buckets made, is the safer bet.
pub(super) const NUMERIC_DENSE_KEYS: usize = 1 << 20;

#[cfg(test)]
thread_local! {
    /// Tests: windows this path collected.
    pub(super) static HISTOGRAM_WINDOW_RUNS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The histogram's parameters.
pub(super) struct HistogramWindow<'a> {
    pub(super) interval: f64,
    pub(super) offset: f64,
    pub(super) hard_bounds: &'a (Option<f64>, Option<f64>),
}

/// Where the window's documents go.
pub(super) struct HistogramOut<'a> {
    pub(super) cache: &'a mut KeyCache,
    pub(super) ords: &'a mut KeyOrds,
    pub(super) keys: &'a mut Vec<(u32, i64)>,
    pub(super) counts: &'a mut Vec<u64>,
    /// With sub-aggregations, the (document, bucket) pairs, sized to the
    /// window; `None` without.
    pub(super) win: Option<(&'a mut [i32], &'a mut [u32])>,
}

/// Collects `vals[i]`, document `docs[i]`'s value, under owner 0 exactly as
/// `collect_window`'s per-document `histogram` loop does; how many pairs it
/// wrote to `out.win`.
#[inline(always)]
pub(super) fn histogram_whole_window(
    h: &HistogramWindow<'_>,
    to_double: impl Fn(i64) -> f64 + Copy,
    vals: &[i64],
    docs: &[i32],
    out: &mut HistogramOut<'_>,
) -> usize {
    #[cfg(test)]
    HISTOGRAM_WINDOW_RUNS.with(|r| r.set(r.get() + 1));
    let mut idx = [0u32; HISTOGRAM_CHUNK];
    let mut kept = 0usize;
    let mut at = 0usize;
    for chunk in vals.chunks(HISTOGRAM_CHUNK) {
        let idx = &mut idx[..chunk.len()];
        for (slot, &v) in idx.iter_mut().zip(chunk) {
            *slot = index_of(h, to_double(v));
        }
        for (j, &ix) in idx.iter().enumerate() {
            let i = at + j;
            let ord = match ix {
                KEY_SKIP => continue,
                KEY_BIG => {
                    let key = key_of(h, to_double(vals[i]));
                    small_key_ord::<true>(
                        out.cache,
                        out.ords,
                        out.keys,
                        0,
                        u64::MAX,
                        java_double_bits(key),
                    )
                }
                small => match out.cache.small.get(small as usize) {
                    Some(&s) if s != u32::MAX => s,
                    _ => small_key_ord::<true>(
                        out.cache,
                        out.ords,
                        out.keys,
                        0,
                        u64::from(small),
                        java_double_bits(f64::from(small)),
                    ),
                },
            };
            *slot(out.counts, ord as usize) += 1;
            if let Some((win_docs, win_ords)) = &mut out.win {
                if let (Some(d), Some(w)) = (win_docs.get_mut(kept), win_ords.get_mut(kept)) {
                    *d = docs.get(i).copied().unwrap_or(0);
                    *w = ord;
                    kept += 1;
                }
            }
        }
        at += chunk.len();
    }
    kept
}

/// `Math.floor((value - offset) / interval)`.
#[inline(always)]
fn key_of(h: &HistogramWindow<'_>, value: f64) -> f64 {
    ((value - h.offset) / h.interval).floor()
}

/// The key's index for the table of small keys, [`KEY_BIG`] for any other key,
/// or [`KEY_SKIP`] when the document is not collected: the per-document loop's
/// tests, branch-free.
#[inline(always)]
fn index_of(h: &HistogramWindow<'_>, value: f64) -> u32 {
    let key = key_of(h, value);
    let bound = key * h.interval;
    let contained = key != f64::NEG_INFINITY
        && !h.hard_bounds.1.is_some_and(|max| bound > max)
        && !h.hard_bounds.0.is_some_and(|min| bound < min);
    // A whole key from +0.0 up is its own small index (the bits of a
    // non-negative double order as its value; -0.0 and NaN have larger ones).
    let small = key.to_bits() < SMALL_KEYS_F64_BITS;
    // In range the conversion is exact; out of it the value is not used.
    let index = key as i32 as u32;
    if !contained {
        KEY_SKIP
    } else if small {
        index
    } else {
        KEY_BIG
    }
}

#[cfg(test)]
mod histogram_window_tests {
    use super::*;

    #[test]
    fn a_key_s_index_is_small_big_or_skipped_as_the_document_loop_decides() {
        let open = (None, None);
        let h = HistogramWindow {
            interval: 1.0,
            offset: 0.0,
            hard_bounds: &open,
        };
        assert_eq!(index_of(&h, 0.0), 0);
        assert_eq!(index_of(&h, 0.5), 0);
        assert_eq!(index_of(&h, 4095.9), 4095);
        assert_eq!(index_of(&h, 4096.0), KEY_BIG);
        assert_eq!(index_of(&h, -0.5), KEY_BIG);
        // -0.0 is a key of its own, not 0's slot.
        assert_eq!(index_of(&h, -0.0), KEY_BIG);
        assert_eq!(index_of(&h, f64::NAN), KEY_BIG);
        assert_eq!(index_of(&h, f64::INFINITY), KEY_BIG);
        assert_eq!(index_of(&h, f64::NEG_INFINITY), KEY_SKIP);
        assert_eq!(index_of(&h, 1e300), KEY_BIG);
        let bounded = (Some(2.0), Some(10.0));
        let h = HistogramWindow {
            interval: 2.0,
            offset: 1.0,
            hard_bounds: &bounded,
        };
        // Keys of 0 (bound 0) and 5 (bound 10) at the edges.
        assert_eq!(index_of(&h, 2.0), KEY_SKIP);
        assert_eq!(index_of(&h, 3.0), 1);
        assert_eq!(index_of(&h, 11.0), 5);
        assert_eq!(index_of(&h, 13.0), KEY_SKIP);
        assert_eq!(index_of(&h, f64::NAN), KEY_BIG);
    }
}
