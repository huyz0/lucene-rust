//! A segment no document of which can enter the queue, told from its
//! doc-values metadata before any document is read: each key's best value in
//! the segment against the queue's bottom. Lucene walks such a segment through
//! its first key's competitive iterator and rejects every document it yields;
//! a sort whose first key ties the bottom across segments (a keyword with few
//! values, then a number) walks every such document only to lose on the
//! second key.

use lucene_codecs::doc_values::NumericEntry;

use super::{Column, Leaf, LeafKey, LeafNumeric, LeafStr, OrdColumn, TopField};
use crate::collector::TotalHitsRelation;

/// The smallest and largest value a numeric column can hold, read from its
/// metadata alone: the table's ends, or `min + gcd * (2^bits - 1)` above
/// `min`. `None` for a column without values, and when unknown (values in
/// blocks of their own widths, adaptive blocks, or a bound past `i64`).
pub fn numeric_bounds(e: &NumericEntry) -> Option<(i64, i64)> {
    if e.num_values == 0 {
        return None;
    }
    if let Some(table) = &e.table {
        return Some((*table.iter().min()?, *table.iter().max()?));
    }
    if e.block_shift.is_some() || e.adaptive.is_some() || e.bits_per_value > 62 {
        return None;
    }
    // ARITH: `bits_per_value <= 62`, so the shift and the subtraction fit.
    #[allow(clippy::arithmetic_side_effects)]
    let steps = (1i64 << e.bits_per_value) - 1;
    let max = e.gcd.max(1).checked_mul(steps)?.checked_add(e.min_value)?;
    Some((e.min_value, max))
}

impl Leaf<'_> {
    /// Whether no document of this segment can beat the queue's bottom, so
    /// the segment is skipped unread. Only once the queue is full and the
    /// count is already a lower bound (`GREATER_THAN_OR_EQUAL_TO`): a skipped
    /// segment's matches go uncounted, as a competitive iterator's skipped
    /// documents do.
    ///
    /// Key by key, the best a document of the segment can do against the
    /// bottom (the largest `compareBottom` times the direction, over every
    /// value the segment can hold): worse for every document ends it (no
    /// document can win); no better for any but a tie for some moves on to
    /// the next key; better for some, or a key whose range is not known,
    /// keeps the segment.
    pub(super) fn cannot_compete(&self, tf: &TopField) -> bool {
        #[cfg(test)]
        if tests::DISABLED.with(std::cell::Cell::get) {
            return false;
        }
        if !tf.queue_full || tf.exhaustive || tf.relation != TotalHitsRelation::GreaterThanOrEqualTo
        {
            return false;
        }
        for (key, comp) in self.keys.iter().zip(&tf.comps) {
            let range = match key {
                LeafKey::Str(k) => str_range(k),
                LeafKey::Numeric(n) => numeric_range(n, comp.bottom),
                _ => None,
            };
            // `compareBottom` times the direction: its largest is the
            // largest comparison ascending, minus the smallest descending.
            let best = range.map(|(lo, hi)| if comp.mul < 0 { -lo } else { hi });
            match best {
                Some(b) if b < 0 => {
                    #[cfg(test)]
                    tests::SKIPPED.with(|c| c.set(c.get() + 1));
                    return true;
                }
                Some(0) => continue,
                _ => return false,
            }
        }
        false
    }
}

/// The smallest and largest sign of `compareBottom` a keyword key can give in
/// this segment: over its first and last ordinals, and the missing ordinal
/// when some document has no value. `compareBottom` is monotone in the
/// ordinal, so the ends bound it.
fn str_range(k: &LeafStr<'_>) -> Option<(i32, i32)> {
    let (count, dense) = match &k.column {
        OrdColumn::Single(r) => (k.dict.as_ref()?.size(), r.entry().is_dense()),
        _ => return None,
    };
    let ends = if count > 0 {
        let last = i32::try_from(count.checked_sub(1)?).ok()?;
        [Some(0), Some(last)]
    } else {
        [None, None]
    };
    let missing = (!dense).then_some(k.missing_ord);
    sign_range(
        ends.into_iter()
            .chain([missing])
            .flatten()
            .map(|o| k.vs_bottom(o)),
    )
}

/// The same for a numeric key: its column's bounds, and the missing value
/// when some document has none.
fn numeric_range(n: &LeafNumeric<'_>, bottom: i64) -> Option<(i32, i32)> {
    let e = match &n.column {
        Column::Single(r) => r.entry(),
        _ => return None,
    };
    let ends = match numeric_bounds(e) {
        // The key reads the low 32 bits of an int: monotone only within them.
        Some((lo, hi)) if n.int && (i32::try_from(lo).is_err() || i32::try_from(hi).is_err()) => {
            return None
        }
        Some((lo, hi)) => [Some(lo), Some(hi)],
        None if e.num_values == 0 => [None, None],
        None => return None,
    };
    let missing = (!e.is_dense()).then_some(n.missing);
    sign_range(
        ends.into_iter()
            .chain([missing])
            .flatten()
            .map(|v| super::cmp(bottom, v)),
    )
}

/// The smallest and largest sign among `comparisons`; `None` for none.
fn sign_range(comparisons: impl Iterator<Item = i32>) -> Option<(i32, i32)> {
    comparisons.fold(None, |acc, c| {
        let c = c.signum();
        Some(acc.map_or((c, c), |(lo, hi): (i32, i32)| (lo.min(c), hi.max(c))))
    })
}

#[cfg(test)]
pub(super) mod tests {
    thread_local! {
        /// Turns the segment skip off, so a test can compare.
        pub(crate) static DISABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        /// Segments skipped on this thread.
        pub(crate) static SKIPPED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
}
