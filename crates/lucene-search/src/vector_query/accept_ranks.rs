//! The ordinals a dense filter accepts, by rank.

use super::*;

/// A filter passing at least one in this many of a field's vectors is
/// turned into ordinals by [`accept_ords_by_rank`] rather than a lookup per
/// document: the rank walk reads the field's whole document set once, which
/// a few lookups beat and many do not.
pub(super) const RANK_WALK_INVERSE_DENSITY: usize = 16;

/// [`super::accept_ords_from_docs`] for a filter passing many documents: the
/// field's documents as a bit set
/// ([`lucene_codecs::vectors::DocToOrdCursor::or_docs_into`]), each
/// accepted one's ordinal its rank among them -- the set bits before it --
/// a word at a time, where a lookup per document would seek the field's
/// `IndexedDISI` each time. The same set of ordinals.
pub(super) fn accept_ords_by_rank(
    cursor: &lucene_codecs::vectors::DocToOrdCursor<'_>,
    filter: &FixedBitSet,
    live: Option<&FixedBitSet>,
    last_doc: i32,
    bits: &mut FixedBitSet,
) -> Result<()> {
    let span = usize::try_from(last_doc).map_or(0, |d| (d >> 6).saturating_add(1));
    let mut field = vec![0u64; span.max(filter.words().len())];
    cursor.or_docs_into(&mut field)?;
    let ords = bits.len();
    let mut rank = 0usize;
    for (i, &has) in field.iter().enumerate() {
        if has == 0 {
            continue;
        }
        let mut accepted = has & filter.words().get(i).copied().unwrap_or(0);
        if let Some(live) = live {
            accepted &= live.words().get(i).copied().unwrap_or(0);
        }
        while accepted != 0 {
            let bit = accepted.trailing_zeros();
            let below = has & ((1u64 << bit) - 1);
            let ord = rank + below.count_ones() as usize;
            if ord < ords {
                // FBS: bounded by the check above.
                bits.set(ord);
            }
            accepted &= accepted - 1;
        }
        rank += has.count_ones() as usize;
    }
    Ok(())
}
