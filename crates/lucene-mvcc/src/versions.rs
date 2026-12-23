//! The begin and end timestamps of one part's documents, and which of them
//! a timestamp sees.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::{held, held_by_map};
use crate::Ts;

/// What one document adds to one field's collection statistics: nothing when
/// it lacks the field.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Weight {
    pub(crate) total_term_freq: u32,
    pub(crate) doc_freq: u32,
}

/// A field's collection statistics over the visible documents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Totals {
    pub(crate) sum_total_term_freq: i64,
    pub(crate) sum_doc_freq: i64,
    pub(crate) doc_count: i64,
}

impl Totals {
    pub(crate) fn add(&mut self, other: Totals) {
        self.sum_total_term_freq = self
            .sum_total_term_freq
            .saturating_add(other.sum_total_term_freq);
        self.sum_doc_freq = self.sum_doc_freq.saturating_add(other.sum_doc_freq);
        self.doc_count = self.doc_count.saturating_add(other.doc_count);
    }

    fn weigh(&mut self, w: Weight, sign: i64) {
        self.add(Totals {
            sum_total_term_freq: i64::from(w.total_term_freq).saturating_mul(sign),
            sum_doc_freq: i64::from(w.doc_freq).saturating_mul(sign),
            doc_count: i64::from(w.doc_freq > 0).saturating_mul(sign),
        });
    }
}

/// The documents one timestamp sees.
#[derive(Debug, Clone)]
pub(crate) struct Mask {
    /// At least `len` bits; none set from `len` on.
    pub(crate) bits: Arc<FixedBitSet>,
    pub(crate) visible: usize,
    /// How many documents the part had.
    pub(crate) len: usize,
    /// By field; empty for a part without weights.
    pub(crate) totals: Vec<Totals>,
}

impl Mask {
    fn show(&mut self, doc: usize, weights: &[Weight]) {
        if doc < self.bits.len() && !self.bits.get(doc) {
            Arc::make_mut(&mut self.bits).set(doc);
            self.visible = self.visible.saturating_add(1);
            for (t, w) in self.totals.iter_mut().zip(weights) {
                t.weigh(*w, 1);
            }
        }
    }

    /// Takes `doc` out; `weights` are its fields'.
    pub(crate) fn hide(&mut self, doc: usize, weights: &[Weight]) {
        if self.sees(doc) {
            Arc::make_mut(&mut self.bits).clear(doc);
            self.visible = self.visible.saturating_sub(1);
            for (t, w) in self.totals.iter_mut().zip(weights) {
                t.weigh(*w, -1);
            }
        }
    }

    pub(crate) fn sees(&self, doc: usize) -> bool {
        doc < self.bits.len() && self.bits.get(doc)
    }

    /// Whether every document is visible, so a search needs no mask.
    pub(crate) fn sees_all(&self) -> bool {
        self.visible == self.len
    }

    /// `len` documents, all visible but `hidden`, without weights.
    fn all(len: usize, hidden: Option<&FixedBitSet>) -> Self {
        let mut bits = FixedBitSet::new(len);
        bits.set_range(0, len);
        if let Some(hidden) = hidden {
            bits.and_not(hidden);
        }
        Mask {
            visible: bits.cardinality(),
            bits: Arc::new(bits),
            len,
            totals: Vec::new(),
        }
    }

    /// Makes room for `len` documents, and as many again so that growing one
    /// at a time copies each bit a bounded number of times.
    fn grow(&mut self, len: usize) {
        self.len = len;
        if len > self.bits.len() {
            let room = len.saturating_mul(2).max(1024).next_multiple_of(64);
            let mut words = self.bits.words().to_vec();
            words.resize(room >> 6, 0);
            self.bits = Arc::new(FixedBitSet::from_words(words, room));
        }
    }
}

/// The newest mask handed out, kept to derive the next from: snapshots move
/// forward, so each costs the changes since the last, and a copy of the bits
/// (128 KiB per million documents) when the last is still held. One at an
/// older timestamp is worked out from the start.
#[derive(Debug)]
struct Cached {
    ts: Ts,
    mask: Mask,
    /// How much of `ends` it reflects.
    ends: usize,
    /// Begins and ends seen but later than `ts`.
    pending: Vec<Event>,
}

impl Cached {
    fn new(mask: Mask) -> Self {
        Cached {
            ts: 0,
            mask,
            ends: 0,
            pending: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Event {
    ts: Ts,
    doc: u32,
    begins: bool,
}

#[derive(Debug, Default)]
struct Inner {
    begins: Vec<Ts>,
    /// The latest of each [`BLOCK`] of `begins`.
    latest_begins: Vec<Ts>,
    end_of: HashMap<u32, Ts>,
    /// The ends, in the order they were set.
    ends: Vec<(Ts, u32)>,
    /// The latest of each [`BLOCK`] of `ends`.
    latest_ends: Vec<Ts>,
    /// `fields` per document.
    weights: Vec<Weight>,
    cached: Option<Cached>,
}

/// How many begins or ends [`Versions::changed`] looks at or skips at once.
const BLOCK: usize = 1024;

/// Counts `ts`, the last of `len`, in its block's latest.
fn raise(latest: &mut Vec<Ts>, len: usize, ts: Ts) {
    latest.resize(len.div_ceil(BLOCK), 0);
    if let Some(last) = latest.last_mut() {
        *last = ts.max(*last);
    }
}

/// See the module documentation.
#[derive(Debug)]
pub(crate) struct Versions {
    fields: usize,
    /// For a sealed segment, which keeps the begins in its files: how many
    /// documents it has, and a timestamp none of them begins after.
    stored: Option<(usize, Ts)>,
    /// Documents no timestamp sees: their keys are another index's.
    hidden: Option<FixedBitSet>,
    inner: Mutex<Inner>,
}

impl Versions {
    /// An empty part whose documents carry `fields` weights each.
    pub(crate) fn new(fields: usize) -> Self {
        Versions {
            fields,
            stored: None,
            hidden: None,
            inner: Mutex::default(),
        }
    }

    /// The `len` documents of a sealed segment, none beginning after
    /// `newest`. Their begins stay in its files, and [`Self::stored_at`]
    /// asks for those a snapshot needs. `hidden` ones no timestamp sees.
    pub(crate) fn stored(len: usize, newest: Ts, hidden: Option<FixedBitSet>) -> Self {
        Versions {
            fields: 0,
            stored: Some((len, newest)),
            hidden,
            inner: Mutex::default(),
        }
    }

    /// A panic while the lock is held is a bug in this module; the index's
    /// gate is poisoned by it, so what it left is not read.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds the next document.
    pub(crate) fn push(&self, begin: Ts, weights: &[Weight]) {
        debug_assert_eq!(weights.len(), self.fields);
        let mut i = self.lock();
        i.begins.push(begin);
        let len = i.begins.len();
        raise(&mut i.latest_begins, len, begin);
        i.weights.extend_from_slice(weights);
    }

    /// Ends `doc` at `ts`, unless it already ended.
    pub(crate) fn end(&self, doc: u32, ts: Ts) {
        let mut i = self.lock();
        if let std::collections::hash_map::Entry::Vacant(e) = i.end_of.entry(doc) {
            e.insert(ts);
            i.ends.push((ts, doc));
            let len = i.ends.len();
            raise(&mut i.latest_ends, len, ts);
        }
    }

    /// The heap of the begins, ends and weights: not that of the mask kept
    /// from the last search.
    pub(crate) fn bytes(&self) -> usize {
        let i = self.lock();
        [
            held::<Ts>(i.begins.capacity()),
            held::<Ts>(i.latest_begins.capacity()),
            held_by_map::<u32, Ts>(i.end_of.capacity()),
            held::<(Ts, u32)>(i.ends.capacity()),
            held::<Ts>(i.latest_ends.capacity()),
            held::<Weight>(i.weights.capacity()),
        ]
        .into_iter()
        .fold(0, usize::saturating_add)
    }

    /// For a sealed segment, a timestamp no document begins after.
    pub(crate) fn newest(&self) -> Ts {
        self.stored.map_or(Ts::MAX, |(_, newest)| newest)
    }

    /// Whether a document may begin at `ts` or later.
    pub(crate) fn may_begin_from(&self, ts: Ts) -> bool {
        self.newest() >= ts
    }

    /// When `doc` ended.
    pub(crate) fn end_of(&self, doc: u32) -> Option<Ts> {
        self.lock().end_of.get(&doc).copied()
    }

    /// Every document that ended and when, by document.
    pub(crate) fn ended(&self) -> Vec<(u32, Ts)> {
        let mut ended: Vec<_> = self.lock().ends.iter().map(|&(t, d)| (d, t)).collect();
        ended.sort_unstable();
        ended
    }

    /// `doc`'s begin and end; `None` for a sealed segment's.
    pub(crate) fn of(&self, doc: u32) -> Option<(Ts, Option<Ts>)> {
        let i = self.lock();
        let begin = *i.begins.get(usize::try_from(doc).ok()?)?;
        Some((begin, i.end_of.get(&doc).copied()))
    }

    /// When each document begins; of none for a sealed segment.
    pub(crate) fn begins(&self) -> Vec<Ts> {
        self.lock().begins.clone()
    }

    pub(crate) fn len(&self) -> usize {
        self.stored
            .map_or_else(|| self.lock().begins.len(), |(len, _)| len)
    }

    /// How many ends were set so far, for [`Self::ends_since`].
    pub(crate) fn ends_set(&self) -> usize {
        self.lock().ends.len()
    }

    /// The ends set after the first `set`, in that order.
    pub(crate) fn ends_since(&self, set: usize) -> Vec<(Ts, u32)> {
        self.lock().ends.get(set..).unwrap_or_default().to_vec()
    }

    /// Whether no timestamp sees `doc`, whatever its begin and end.
    pub(crate) fn hides(&self, doc: u32) -> bool {
        let doc = usize::try_from(doc).unwrap_or(usize::MAX);
        let hidden = self.hidden.as_ref();
        hidden.is_some_and(|h| doc < h.len() && h.get(doc))
    }

    /// How many versions no timestamp from `horizon` on sees.
    pub(crate) fn dead_at(&self, horizon: Ts) -> usize {
        let i = self.lock();
        let ended = i.end_of.iter();
        let ended = ended.filter(|(doc, end)| **end <= horizon && !self.hides(**doc));
        let hidden = self.hidden.as_ref().map_or(0, FixedBitSet::cardinality);
        ended.count().saturating_add(hidden)
    }

    /// Those versions, ascending.
    pub(crate) fn dead(&self, horizon: Ts) -> Vec<u32> {
        let mut dead: Vec<u32> = {
            let i = self.lock();
            let ended = i.ends.iter().filter(|(end, _)| *end <= horizon);
            ended.map(|&(_, doc)| doc).collect()
        };
        if self.hidden.is_some() {
            let len = u32::try_from(self.len()).unwrap_or(u32::MAX);
            dead.extend((0..len).filter(|doc| self.hides(*doc)));
        }
        dead.sort_unstable();
        dead.dedup();
        dead
    }

    /// The first `len` documents that began or ended after `from` and by
    /// `until`, and when, the later of the two; for a sealed segment, whose
    /// begins are not here, that ended.
    pub(crate) fn changed(&self, from: Ts, until: Ts, len: usize) -> HashMap<u32, Ts> {
        let within = |ts: Ts| from < ts && ts <= until;
        let mut changed = HashMap::new();
        // A block at a time, as commits take the lock too, and only those
        // with something after `from`: the last few, for a new snapshot.
        for block in 0..len.div_ceil(BLOCK) {
            let i = self.lock();
            if i.latest_begins.get(block).is_none_or(|ts| *ts <= from) {
                continue;
            }
            let start = block.saturating_mul(BLOCK);
            let begins = i.begins.iter().enumerate().take(len);
            for (doc, &begin) in begins.skip(start).take(BLOCK) {
                if within(begin) {
                    changed.insert(u32::try_from(doc).unwrap_or(u32::MAX), begin);
                }
            }
        }
        for block in 0..self.ends_set().div_ceil(BLOCK) {
            let i = self.lock();
            if i.latest_ends.get(block).is_none_or(|ts| *ts <= from) {
                continue;
            }
            let start = block.saturating_mul(BLOCK);
            for &(end, doc) in i.ends.iter().skip(start).take(BLOCK) {
                let here = usize::try_from(doc).is_ok_and(|doc| doc < len);
                if within(end) && here && !self.hides(doc) {
                    changed.insert(doc, end);
                }
            }
        }
        changed
    }

    /// `doc`'s weights, for [`Mask::hide`].
    pub(crate) fn weights(&self, doc: usize) -> Vec<Weight> {
        weights_of(&self.lock().weights, self.fields, doc).to_vec()
    }

    /// The documents visible at `ts`.
    pub(crate) fn visible_at(&self, ts: Ts) -> Mask {
        let empty = Mask {
            bits: Arc::new(FixedBitSet::new(0)),
            visible: 0,
            len: 0,
            totals: vec![Totals::default(); self.fields],
        };
        let mut inner = self.lock();
        let from = from_cache(&mut inner, ts);
        self.derive(&mut inner, ts, from.unwrap_or_else(|| Cached::new(empty)))
    }

    /// [`Self::visible_at`] of a sealed segment. `later(ts)` reads which
    /// documents begin after `ts`, and when: only for a snapshot older than
    /// the segment's newest version, the first time or going back.
    pub(crate) fn stored_at(
        &self,
        ts: Ts,
        later: impl Fn(Ts) -> crate::Result<Vec<(u32, Ts)>>,
    ) -> crate::Result<Mask> {
        // Read without the lock, which commits take.
        let mut read: Option<Vec<(u32, Ts)>> = None;
        loop {
            let mut inner = self.lock();
            let from = match (from_cache(&mut inner, ts), read.take()) {
                (Some(cached), _) => cached,
                (None, None) if self.may_begin_from(ts.saturating_add(1)) => {
                    drop(inner);
                    read = Some(later(ts)?);
                    continue;
                }
                (None, late) => {
                    let mut cached = Cached::new(Mask::all(self.len(), self.hidden.as_ref()));
                    for (doc, ts) in late.unwrap_or_default() {
                        let at = usize::try_from(doc).unwrap_or(usize::MAX);
                        cached.mask.hide(at, &[]);
                        let begins = true;
                        cached.pending.push(Event { ts, doc, begins });
                    }
                    cached
                }
            };
            return Ok(self.derive(&mut inner, ts, from));
        }
    }

    /// Brings `from` to `ts`, and keeps it unless a newer one is kept.
    fn derive(&self, inner: &mut Inner, ts: Ts, mut from: Cached) -> Mask {
        from.ts = ts;
        advance(inner, self.fields, &mut from);
        let mask = from.mask.clone();
        // An older snapshot's mask is not what the next one starts from.
        inner.cached.get_or_insert(from);
        mask
    }
}

/// The kept mask, taken out, unless it is of a later timestamp.
fn from_cache(inner: &mut Inner, ts: Ts) -> Option<Cached> {
    inner.cached.take_if(|c| c.ts <= ts)
}

fn weights_of(weights: &[Weight], fields: usize, doc: usize) -> &[Weight] {
    let from = doc.saturating_mul(fields);
    weights
        .get(from..from.saturating_add(fields))
        .unwrap_or_default()
}

/// Brings `c.mask` to `c.ts`: the documents and ends it has not seen, and
/// the pending ones the timestamp has reached.
fn advance(inner: &Inner, fields: usize, c: &mut Cached) {
    let ts = c.ts;
    let mut begun: Vec<u32> = Vec::new();
    let mut ended: Vec<u32> = Vec::new();
    let mut take = |e: Event| {
        if e.ts <= ts {
            if e.begins {
                begun.push(e.doc);
            } else {
                ended.push(e.doc);
            }
        }
        e.ts > ts
    };
    c.pending.retain(|e| take(*e));
    let seen = c.mask.len;
    c.mask.grow(seen.max(inner.begins.len()));
    for (doc, &begin) in inner.begins.iter().enumerate().skip(seen) {
        let e = Event {
            ts: begin,
            doc: u32::try_from(doc).unwrap_or(u32::MAX),
            begins: true,
        };
        if take(e) {
            c.pending.push(e);
        }
    }
    for &(end, doc) in inner.ends.iter().skip(c.ends) {
        let e = Event {
            ts: end,
            doc,
            begins: false,
        };
        if take(e) {
            c.pending.push(e);
        }
    }
    c.ends = inner.ends.len();
    // Begins first: a document may begin and end in one step.
    for doc in begun {
        let doc = usize::try_from(doc).unwrap_or(usize::MAX);
        c.mask.show(doc, weights_of(&inner.weights, fields, doc));
    }
    for doc in ended {
        let doc = usize::try_from(doc).unwrap_or(usize::MAX);
        c.mask.hide(doc, weights_of(&inner.weights, fields, doc));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weight(n: u32) -> Weight {
        Weight {
            total_term_freq: n,
            doc_freq: 1,
        }
    }

    fn docs(m: &Mask) -> Vec<usize> {
        (0..m.len).filter(|&d| m.sees(d)).collect()
    }

    /// Every mask equals the definition, whatever order timestamps are read
    /// in and however many documents arrived since the last read.
    #[test]
    fn masks_equal_the_definition() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let v = Versions::new(1);
        let mut model: Vec<(Ts, Option<Ts>)> = Vec::new();
        for step in 0..3_000u64 {
            let now = step * 4;
            // Begins out of order within a small window, as commits to
            // different keys may arrive.
            let begin = now + next(8) + 1;
            v.push(begin, &[weight(begin as u32)]);
            model.push((begin, None));
            if next(2) == 0 {
                let d = next(model.len() as u64) as usize;
                if model[d].1.is_none() {
                    let end = model[d].0.max(now) + 1 + next(8);
                    model[d].1 = Some(end);
                    v.end(d as u32, end);
                    v.end(d as u32, end + 100); // ignored: already ended
                }
            }
            if next(4) == 0 {
                let ts = if next(8) == 0 { next(now + 1) } else { now };
                let m = v.visible_at(ts);
                let want: Vec<usize> = (0..model.len())
                    .filter(|&d| model[d].0 <= ts && model[d].1.is_none_or(|e| ts < e))
                    .collect();
                assert_eq!(docs(&m), want, "at {ts} in step {step}");
                assert_eq!(m.visible, want.len());
                let sum: i64 = want.iter().map(|&d| model[d].0 as i64).sum();
                assert_eq!(
                    m.totals,
                    [Totals {
                        sum_total_term_freq: sum,
                        sum_doc_freq: want.len() as i64,
                        doc_count: want.len() as i64
                    }]
                );
            }
        }
        for (d, want) in model.iter().enumerate() {
            assert_eq!(v.of(d as u32), Some(*want));
        }
        for _ in 0..200 {
            let from = next(12_100);
            let until = from + next(300);
            let len = next(3_001) as usize;
            let within = |ts: &Ts| from < *ts && *ts <= until;
            let want: HashMap<u32, Ts> = (0u32..)
                .zip(&model[..len])
                .filter_map(|(d, (begin, end))| {
                    let latest = end.filter(within).or(Some(*begin).filter(within))?;
                    Some((d, latest))
                })
                .collect();
            assert_eq!(v.changed(from, until, len), want);
        }
        assert_eq!(v.of(9_999), None);
    }

    #[test]
    fn a_mask_handed_out_does_not_change() {
        let v = Versions::new(0);
        v.push(1, &[]);
        v.push(2, &[]);
        let old = v.visible_at(2);
        assert!(old.sees_all());
        v.end(0, 3);
        v.push(3, &[]);
        assert_eq!(docs(&v.visible_at(3)), [1, 2]);
        assert_eq!(docs(&old), [0, 1]);
    }

    /// A sealed segment's masks equal a buffer's with the same versions, and
    /// its begins are read only for snapshots older than the newest.
    #[test]
    fn stored_begins_make_the_same_masks() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        for _ in 0..50 {
            let begins: Vec<Ts> = (0..200).map(|_| 1 + next(100)).collect();
            let buffer = Versions::new(0);
            begins.iter().for_each(|&b| buffer.push(b, &[]));
            let sealed = Versions::stored(begins.len(), 100, None);
            let reads = std::cell::Cell::new(0);
            for _ in 0..60 {
                if next(2) == 0 {
                    let doc = next(200);
                    let end = begins[doc as usize] + 1 + next(60);
                    buffer.end(doc as u32, end);
                    sealed.end(doc as u32, end);
                }
                let ts = 1 + next(160);
                let newest = sealed.lock().cached.as_ref().map(|c| c.ts);
                let before = reads.get();
                let got = sealed
                    .stored_at(ts, |ts| {
                        reads.set(reads.get() + 1);
                        let docs = (0u32..).zip(begins.iter().copied());
                        Ok(docs.filter(|(_, b)| *b > ts).collect())
                    })
                    .unwrap();
                let want = buffer.visible_at(ts);
                assert_eq!((docs(&got), got.visible), (docs(&want), want.visible));
                let read = ts < 100 && newest.is_none_or(|n| n > ts);
                assert_eq!(reads.get() - before, i32::from(read), "at {ts}");
            }
            let failed = Versions::stored(3, 9, None).stored_at(8, |_| Err(crate::Error::Full));
            assert!(failed.is_err());
        }
    }
}
