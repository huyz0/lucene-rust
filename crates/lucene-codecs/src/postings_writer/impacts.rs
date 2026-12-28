//! `CompetitiveImpactAccumulator`: the `(freq, norm)` frontier of a block.

/// Port of `org.apache.lucene.codecs.CompetitiveImpactAccumulator`: the set
/// of `(freq, norm)` pairs from a block (or a level-1 span) of documents that
/// can possibly produce a competitive score.
///
/// The set is the **Pareto frontier** of the block's `(freq, norm)` pairs
/// under "higher freq scores higher, higher norm scores lower": an entry is
/// kept only if no other entry has both a higher-or-equal freq and a
/// lower-or-equal norm. `get_competitive_freq_norm_pairs` returns it ordered
/// by strictly increasing freq *and* strictly increasing (unsigned) norm,
/// which is the invariant both `super::write_impacts` and
/// `crate::postings::decode_impacts` rely on.
///
/// Why the frontier and not just `(maxFreq, minNorm)`: the pair
/// `(maxFreq, minNorm)` need not occur in any single document. Emitting it
/// would still be *sound* (it out-scores every real document), but it is
/// looser than what Lucene writes, and the point of this type is to make the
/// bound tight enough to prune with.
///
/// Structure follows Java's exactly: a 256-entry `max_freqs` table for norms
/// in `-128..=127` (every norm the default similarity produces, since
/// `Lucene90NormsConsumer` writes those as a single byte), plus a sorted
/// overflow list for anything wider. The overflow list is a sorted `Vec`
/// rather than Java's `TreeSet` because it holds at most a handful of
/// entries in the only case that reaches it -- a segment whose `.nvd` stores
/// more than one byte per norm -- and a `Vec` keeps the ordering invariant
/// visible at the one place that maintains it.
#[derive(Debug, Clone)]
pub(crate) struct CompetitiveImpactAccumulator {
    /// `maxFreqs[Byte.toUnsignedInt((byte) norm)]`: the highest freq seen for
    /// each byte-valued norm. Index `i` stands for norm `i as u8 as i8`.
    max_freqs: [i32; 256],
    /// `otherFreqNormPairs`, kept sorted by Java's comparator: increasing
    /// freq, and for equal freqs *decreasing* unsigned norm.
    other: Vec<Impact>,
}

/// One competitive `(freq, norm)` pair -- Java's
/// `org.apache.lucene.codecs.Impact`.
///
/// The read side's [`crate::postings::Impact`] *is* that type, so this is a
/// local name for it rather than a second definition: the write side has to
/// produce exactly what `decode_impacts` reads back, and two structs would be
/// two chances to disagree.
pub(super) type Impact = crate::postings::Impact;

impl Default for CompetitiveImpactAccumulator {
    fn default() -> Self {
        Self {
            max_freqs: [0i32; 256],
            other: Vec::new(),
        }
    }
}

/// The most bytes a level-1 entry's impacts take: its lengths are signed
/// 16-bit numbers, and the `.pos`/`.pay` pointers (two vlongs and two vints
/// at most) follow the impacts inside them.
const MAX_LEVEL1_IMPACT_BYTES: usize = i16::MAX as usize - 64;

/// Writes a level-1 entry's impacts and returns how many. Impacts past what
/// the entry can hold, which only norms wider than a byte reach (Lucene
/// writes a length its reader cannot use), are joined in pairs: the higher
/// frequency with the lower norm bounds every score either one does.
pub(super) fn write_level1(mut impacts: Vec<Impact>, out: &mut Vec<u8>) -> usize {
    super::write_impacts(&impacts, out);
    while out.len() > MAX_LEVEL1_IMPACT_BYTES {
        impacts = impacts
            .chunks(2)
            .filter_map(|pair| {
                Some(Impact {
                    freq: pair.last()?.freq,
                    norm: pair.first()?.norm,
                })
            })
            .collect();
        out.clear();
        super::write_impacts(&impacts, out);
    }
    impacts.len()
}

impl CompetitiveImpactAccumulator {
    /// `CompetitiveImpactAccumulator.clear()`.
    pub(crate) fn clear(&mut self) {
        self.max_freqs = [0i32; 256];
        self.other.clear();
    }

    /// `CompetitiveImpactAccumulator.addAll(acc)`: the frontier of the union.
    pub(crate) fn add_all(&mut self, acc: &CompetitiveImpactAccumulator) {
        for (mine, &theirs) in self.max_freqs.iter_mut().zip(acc.max_freqs.iter()) {
            *mine = (*mine).max(theirs);
        }
        for &entry in &acc.other {
            Self::add_to_set(entry, &mut self.other);
        }
    }

    /// `CompetitiveImpactAccumulator.add(int freq, long norm)`.
    pub(crate) fn add(&mut self, freq: i32, norm: i64) {
        if (i64::from(i8::MIN)..=i64::from(i8::MAX)).contains(&norm) {
            let index = (norm as i8) as u8 as usize;
            self.max_freqs[index] = self.max_freqs[index].max(freq);
        } else {
            let entry = Impact { freq, norm };
            let mut other = std::mem::take(&mut self.other);
            Self::add_to_set(entry, &mut other);
            self.other = other;
        }
    }

    /// Java's `getCompetitiveFreqNormPairs()`.
    pub(crate) fn get_competitive_freq_norm_pairs(&self) -> Vec<Impact> {
        let mut impacts: Vec<Impact> = Vec::new();
        let mut max_freq_for_lower_norms = 0i32;
        for (i, &max_freq) in self.max_freqs.iter().enumerate() {
            if max_freq > max_freq_for_lower_norms {
                impacts.push(Impact {
                    freq: max_freq,
                    norm: i64::from(i as u8 as i8),
                });
                max_freq_for_lower_norms = max_freq;
            }
        }
        if self.other.is_empty() {
            // Common case: every norm is a byte.
            return impacts;
        }
        let mut merged = self.other.clone();
        for impact in impacts {
            Self::add_to_set(impact, &mut merged);
        }
        merged
    }

    /// Java's private `add(Impact, TreeSet<Impact>)`: insert unless something
    /// already dominates `new_entry`, then drop everything `new_entry`
    /// dominates.
    ///
    /// `set` is kept in the order Java's comparator defines -- increasing
    /// freq, ties broken by *decreasing* unsigned norm -- so `ceiling` is a
    /// binary search and `headSet(newEntry, false).descendingIterator()` is a
    /// backwards walk from the insertion point.
    fn add_to_set(new_entry: Impact, set: &mut Vec<Impact>) {
        let key = |i: &Impact| (i.freq, std::cmp::Reverse(i.norm as u64));
        let at = set.partition_point(|i| key(i) < key(&new_entry));
        match set.get(at) {
            // `ceiling` found an entry with at least this freq and a norm at
            // least as competitive: nothing to do.
            Some(next) if (next.norm as u64) <= (new_entry.norm as u64) => return,
            _ => set.insert(at, new_entry),
        }
        // `headSet(newEntry, false).descendingIterator()`: walk back over the
        // strictly-lesser entries, dropping the ones this entry dominates and
        // stopping at the first that is not comparable.
        let mut i = at;
        while i > 0 {
            // ARITH: guarded by `i > 0`.
            #[allow(clippy::arithmetic_side_effects)]
            let prev = i - 1;
            if (set[prev].norm as u64) >= (new_entry.norm as u64) {
                set.remove(prev);
                i = prev;
            } else {
                break;
            }
        }
    }
}
