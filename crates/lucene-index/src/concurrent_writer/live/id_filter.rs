//! Which `_id` terms a buffer may hold, readable without the buffer's lock.
//!
//! [`ConcurrentIndexWriter::live_id`](crate::concurrent_writer::ConcurrentIndexWriter::live_id) looks an ID up in every buffer. A slot's
//! buffer is locked by the thread adding to it for the length of each add, so
//! reading every slot under its lock made each lookup wait for every other
//! writer. Each slot instead keeps a Bloom filter of the IDs added to it, as
//! Lucene's `BloomFilteringPostingsFormat` keeps a `FuzzySet` per segment so
//! that a primary-key lookup skips segments that cannot hold the key: a slot,
//! or a flushing buffer, whose filter rules the ID out is not read.
//!
//! A filter answers "maybe" for every ID it was given (no false negatives)
//! and for under one in a thousand others. Each ID's bits lie in one 64-byte
//! line (a blocked Bloom filter), so a test costs one cache miss per filter.
//! A buffer's first filter is sized for as many IDs as the slot's last
//! buffer held, as `BloomFilteringPostingsFormat` sizes a segment's set from
//! its document count, so a lookup usually tests one filter per buffer. It
//! is a chain: when the newest filter reaches [`BITS_PER_ID`] bits per ID
//! it holds, a filter twice its size is started in front of it, so a
//! buffer of any size keeps that rate.
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use lucene_util::string_helper::murmurhash3_x64_128_default;

use crate::index_writer::pending_postings::PendingPostings;
use crate::index_writer::{ExplicitDocument, IndexingConfig};

/// The least first filter's size in bits: 64 KiB, 21k IDs.
const FIRST_BITS: usize = 1 << 19;
/// The greatest first filter's size in bits: 16 MiB, 5.6M IDs; a buffer
/// past that grows a chain.
const MAX_FIRST_BITS: usize = 1 << 27;
/// Bits per ID before a filter is full: with [`PROBES`] probes in a
/// 512-bit line, a full filter answers "maybe" for under 0.1% of absent IDs.
/// A false "maybe" reads the buffer, which may wait for its writer.
const BITS_PER_ID: usize = 24;
/// Bits set and tested per ID, each picked by 9 bits of the second hash.
const PROBES: u64 = 7;
/// Bits per line: a 64-byte cache line.
const LINE_BITS: u64 = 512;

/// An ID's two 64-bit hashes: the first picks the line, the second the bits
/// in it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IdHash(u64, u64);

impl IdHash {
    /// `StringHelper.murmurhash3_x64_128`, as `FuzzySet` hashes its terms.
    pub(crate) fn of(id: &[u8]) -> Self {
        let [a, b] = murmurhash3_x64_128_default(id);
        Self(a as u64, b as u64)
    }
}

/// One Bloom filter of the chain, the newest first.
#[derive(Debug)]
pub(crate) struct IdFilter {
    words: Box<[AtomicU64]>,
    /// Lines minus one (lines are a power of two).
    lines: u64,
    added: AtomicUsize,
    /// Set when documents were added without their IDs: every ID may be held.
    unknown: AtomicBool,
    older: Option<Arc<IdFilter>>,
}

impl IdFilter {
    fn with_bits(bits: usize, older: Option<Arc<IdFilter>>) -> Self {
        Self {
            words: (0..bits / 64).map(|_| AtomicU64::new(0)).collect(),
            lines: (bits as u64 / LINE_BITS).wrapping_sub(1),
            added: AtomicUsize::new(0),
            unknown: AtomicBool::new(false),
            older,
        }
    }

    fn bits(&self) -> usize {
        self.words.len().saturating_mul(64)
    }

    fn full(&self) -> bool {
        self.added.load(Ordering::Relaxed) >= self.bits() / BITS_PER_ID
    }

    /// The `i`th probe's bit.
    fn bit(&self, h: IdHash, i: u64) -> u64 {
        (h.0 & self.lines)
            .wrapping_mul(LINE_BITS)
            .wrapping_add((h.1 >> i.wrapping_mul(9)) & (LINE_BITS - 1))
    }

    /// Sets `h`'s bits. Only the thread holding the filter's slot inserts
    /// (see [`record`]), so each word is read and written back rather than
    /// changed with a locked instruction per bit.
    fn insert(&self, h: IdHash) {
        let mut masks = [0u64; (LINE_BITS / 64) as usize];
        for i in 0..PROBES {
            let bit = self.bit(h, i) & (LINE_BITS - 1);
            masks[(bit >> 6) as usize] |= 1 << (bit & 63);
        }
        let first = ((h.0 & self.lines).wrapping_mul(LINE_BITS) >> 6) as usize;
        let line = self
            .words
            .get(first..first.saturating_add(masks.len()))
            .unwrap_or_default();
        for (word, mask) in line.iter().zip(masks) {
            if mask != 0 {
                // Release pairs with `holds`' acquire; the engine's per-ID
                // lock also orders an add before a later lookup of the same ID.
                word.store(word.load(Ordering::Relaxed) | mask, Ordering::Release);
            }
        }
        self.added
            .store(self.added.load(Ordering::Relaxed).saturating_add(1), Ordering::Relaxed);
    }

    fn holds(&self, h: IdHash) -> bool {
        (0..PROBES).all(|i| {
            let bit = self.bit(h, i);
            self.words[(bit >> 6) as usize].load(Ordering::Acquire) & (1 << (bit & 63)) != 0
        })
    }

    /// Whether the buffer may hold `h`'s ID: true for every ID added, and for
    /// any ID once documents were added without theirs.
    pub(crate) fn may_hold(&self, h: IdHash) -> bool {
        let mut at = Some(self);
        while let Some(f) = at {
            if f.unknown.load(Ordering::Acquire) || f.holds(h) {
                return true;
            }
            at = f.older.as_deref();
        }
        false
    }

    /// How many IDs the chain was given.
    pub(crate) fn ids(&self) -> usize {
        let mut n = 0usize;
        let mut at = Some(self);
        while let Some(f) = at {
            n = n.saturating_add(f.added.load(Ordering::Relaxed));
            at = f.older.as_deref();
        }
        n
    }

    /// The chain's heap.
    pub(crate) fn ram_bytes(&self) -> usize {
        let mut bytes = 0usize;
        let mut at = Some(self);
        while let Some(f) = at {
            bytes = bytes.saturating_add(f.bits() / 8);
            at = f.older.as_deref();
        }
        bytes
    }
}

/// The IDs of the documents one add brings to a buffer.
#[derive(Debug)]
pub(crate) enum AddedIds {
    Known(Vec<IdHash>),
    /// Not read from the documents: the buffer may hold any ID from now on.
    Unknown,
}

/// The `_id` terms one add brings, hashed before the slot is taken:
/// `Unknown` when live search is off (no lookup reads the filter) or the
/// field has no number yet. `adopt` holds the add's postings when they were
/// inverted beforehand (the documents' own terms are empty then).
pub(crate) fn added_ids(
    live: bool,
    cfg: &IndexingConfig,
    docs: &[ExplicitDocument],
    adopt: Option<&PendingPostings>,
) -> AddedIds {
    let (true, Some(id)) = (live, cfg.field_by_name("_id")) else {
        return AddedIds::Unknown;
    };
    AddedIds::Known(match adopt {
        Some(pool) => pool.field_terms(id.number).map(IdHash::of).collect(),
        None => docs
            .iter()
            .flat_map(|d| &d.fields.inverted)
            .filter(|f| f.field_number == id.number)
            .flat_map(|f| f.terms.iter())
            .map(|t| IdHash::of(t.term))
            .collect(),
    })
}

/// A slot's chain, `None` while the slot's buffer is empty.
pub(crate) type IdCell = RwLock<Option<Arc<IdFilter>>>;

pub(crate) fn read_lock(cell: &IdCell) -> RwLockReadGuard<'_, Option<Arc<IdFilter>>> {
    cell.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn write_lock(cell: &IdCell) -> RwLockWriteGuard<'_, Option<Arc<IdFilter>>> {
    cell.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The first filter's size for a buffer expected to hold `expected` IDs.
fn first_bits(expected: usize) -> usize {
    expected
        .saturating_mul(BITS_PER_ID)
        .checked_next_power_of_two()
        .unwrap_or(MAX_FIRST_BITS)
        .clamp(FIRST_BITS, MAX_FIRST_BITS)
}

/// Records `ids` in a slot's chain, starting a larger filter in front when
/// the newest is full; an empty slot's first filter is sized for `expected`
/// IDs. Returns the bytes the chain grew by. The slot's lock
/// is held by the caller, so the chain changes only here and in the flush;
/// bits are set under the cell's read lock, which lookups share.
pub(crate) fn record(cell: &IdCell, ids: &AddedIds, expected: usize) -> usize {
    let mut grown = 0usize;
    let hashes = match ids {
        AddedIds::Known(hashes) => hashes.as_slice(),
        AddedIds::Unknown => {
            let mut chain = write_lock(cell);
            let head = chain.get_or_insert_with(|| {
                let bits = first_bits(expected);
                grown = bits / 8;
                Arc::new(IdFilter::with_bits(bits, None))
            });
            head.unknown.store(true, Ordering::Release);
            return grown;
        }
    };
    for &h in hashes {
        if let Some(head) = read_lock(cell).as_ref().filter(|f| !f.full()) {
            head.insert(h);
            continue;
        }
        let mut chain = write_lock(cell);
        let older = chain.take();
        let bits = older
            .as_ref()
            .map_or_else(|| first_bits(expected), |f| f.bits().saturating_mul(2));
        grown = grown.saturating_add(bits / 8);
        let head = chain.insert(Arc::new(IdFilter::with_bits(bits, older)));
        head.insert(h);
    }
    grown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_every_added_id_across_growth() {
        let chain = IdCell::default();
        let ids: Vec<Vec<u8>> = (0..200_000u32).map(|i| i.to_le_bytes().to_vec()).collect();
        let mut grown = 0;
        for batch in ids.chunks(7) {
            grown += record(
                &chain,
                &AddedIds::Known(batch.iter().map(|id| IdHash::of(id)).collect()),
                0,
            );
        }
        let f = read_lock(&chain).clone().expect("recorded");
        assert_eq!(grown, f.ram_bytes());
        assert!(f.older.is_some(), "200k IDs outgrow the first filter");
        for id in &ids {
            assert!(f.may_hold(IdHash::of(id)));
        }
        let absent = (200_000..300_000u32)
            .filter(|i| f.may_hold(IdHash::of(&i.to_le_bytes())))
            .count();
        // Every filter of the chain may answer falsely.
        assert!(absent < 300, "{absent} false positives of 100000");
    }

    #[test]
    fn a_buffer_sized_from_the_last_needs_one_filter() {
        let chain = IdCell::default();
        let ids: Vec<IdHash> = (0..200_000u32)
            .map(|i| IdHash::of(&i.to_le_bytes()))
            .collect();
        let grown = record(&chain, &AddedIds::Known(ids.clone()), ids.len());
        let f = read_lock(&chain).clone().expect("recorded");
        assert!(f.older.is_none(), "one filter holds the expected IDs");
        assert_eq!(grown, f.ram_bytes());
        assert_eq!(f.ids(), ids.len());
        assert!(ids.iter().all(|&h| f.may_hold(h)));
        assert_eq!(first_bits(0), FIRST_BITS);
        assert_eq!(first_bits(usize::MAX), MAX_FIRST_BITS);
    }

    #[test]
    fn unknown_ids_make_every_id_possible() {
        let chain = IdCell::default();
        record(&chain, &AddedIds::Known(vec![IdHash::of(b"a")]), 0);
        let f = read_lock(&chain).clone().expect("recorded");
        assert!(!f.may_hold(IdHash::of(b"b")));
        record(&chain, &AddedIds::Unknown, 0);
        assert!(f.may_hold(IdHash::of(b"b")));
    }
}
