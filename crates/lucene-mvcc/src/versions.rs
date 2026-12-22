//! The begin and end timestamps of one part's documents, and which of them
//! a timestamp sees.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use lucene_util::fixed_bit_set::FixedBitSet;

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

#[derive(Debug, Clone, Copy)]
struct Event {
    ts: Ts,
    doc: u32,
    begins: bool,
}

#[derive(Debug, Default)]
struct Inner {
    begins: Vec<Ts>,
    /// How many of them are not `u64::MAX`.
    begun: usize,
    end_of: HashMap<u32, Ts>,
    /// The ends, in the order they were set.
    ends: Vec<(Ts, u32)>,
    /// `fields` per document.
    weights: Vec<Weight>,
    cached: Option<Cached>,
}

/// See the module documentation.
#[derive(Debug)]
pub(crate) struct Versions {
    fields: usize,
    inner: Mutex<Inner>,
}

impl Versions {
    /// An empty part whose documents carry `fields` weights each.
    pub(crate) fn new(fields: usize) -> Self {
        Versions {
            fields,
            inner: Mutex::default(),
        }
    }

    /// A panic while the lock is held is a bug in this module; the index's
    /// gate is poisoned by it, so what it left is not read.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds the next document. A `begin` of `u64::MAX` is never visible.
    pub(crate) fn push(&self, begin: Ts, weights: &[Weight]) {
        debug_assert_eq!(weights.len(), self.fields);
        let mut i = self.lock();
        i.begins.push(begin);
        i.begun = i.begun.saturating_add(usize::from(begin != Ts::MAX));
        i.weights.extend_from_slice(weights);
    }

    /// Ends `doc` at `ts`, unless it already ended.
    pub(crate) fn end(&self, doc: u32, ts: Ts) {
        let mut i = self.lock();
        if let std::collections::hash_map::Entry::Vacant(e) = i.end_of.entry(doc) {
            e.insert(ts);
            i.ends.push((ts, doc));
        }
    }

    /// `doc`'s begin and end.
    pub(crate) fn of(&self, doc: u32) -> Option<(Ts, Option<Ts>)> {
        let i = self.lock();
        let begin = *i.begins.get(usize::try_from(doc).ok()?)?;
        Some((begin, i.end_of.get(&doc).copied()))
    }

    pub(crate) fn len(&self) -> usize {
        self.lock().begins.len()
    }

    /// How many ends were set so far, for [`Self::ends_since`].
    pub(crate) fn ends_set(&self) -> usize {
        self.lock().ends.len()
    }

    /// The ends set after the first `set`, in that order.
    pub(crate) fn ends_since(&self, set: usize) -> Vec<(Ts, u32)> {
        self.lock().ends.get(set..).unwrap_or_default().to_vec()
    }

    /// How many versions no timestamp from `horizon` on sees.
    pub(crate) fn dead_at(&self, horizon: Ts) -> usize {
        let i = self.lock();
        i.end_of.values().filter(|end| **end <= horizon).count()
    }

    /// How many documents are versions, not ends of older segments' ones.
    pub(crate) fn begun(&self) -> usize {
        self.lock().begun
    }

    /// `doc`'s weights, for [`Mask::hide`].
    pub(crate) fn weights(&self, doc: usize) -> Vec<Weight> {
        weights_of(&self.lock().weights, self.fields, doc).to_vec()
    }

    /// The documents visible at `ts`.
    pub(crate) fn visible_at(&self, ts: Ts) -> Mask {
        let mut guard = self.lock();
        let inner = &mut *guard;
        match inner.cached.take() {
            Some(mut c) if c.ts <= ts => {
                c.ts = ts;
                advance(inner, self.fields, &mut c);
                let mask = c.mask.clone();
                inner.cached = Some(c);
                mask
            }
            newer => {
                let mut c = Cached {
                    ts,
                    mask: Mask {
                        bits: Arc::new(FixedBitSet::new(0)),
                        visible: 0,
                        len: 0,
                        totals: vec![Totals::default(); self.fields],
                    },
                    ends: 0,
                    pending: Vec::new(),
                };
                advance(inner, self.fields, &mut c);
                let mask = c.mask.clone();
                // An older snapshot's mask is not what the next one starts
                // from.
                inner.cached = newer.or(Some(c));
                mask
            }
        }
    }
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
    c.mask.grow(inner.begins.len());
    for (doc, &begin) in inner.begins.iter().enumerate().skip(seen) {
        let e = Event {
            ts: begin,
            doc: u32::try_from(doc).unwrap_or(u32::MAX),
            begins: true,
        };
        if begin != Ts::MAX && take(e) {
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

    #[test]
    fn a_document_that_never_begins_is_never_seen_nor_kept_pending() {
        let v = Versions::new(0);
        v.push(Ts::MAX, &[]);
        assert_eq!(v.visible_at(Ts::MAX - 1).visible, 0);
        assert!(v.lock().cached.as_ref().unwrap().pending.is_empty());
    }
}
