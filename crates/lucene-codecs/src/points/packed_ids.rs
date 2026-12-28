//! Packed BKD leaf IDs. Crossing leaves need point order, but bitmap
//! visitors can consume fully included cells directly in storage order.
use super::{
    floor_to_multiple_of_16, le_u32, require_bytes, take_bytes, IntersectVisitor, Result, BPV_21,
    DELTA_BPV_16,
};
use lucene_store::data_input::{DataInput, SliceInput};

/// A fully accepted leaf's ids, decoded into `buf` and handed to `visitor`
/// whole: a visitor writing bits takes the slice in one tight loop rather
/// than a call per id interleaved with the decode. `false` when the leaf's
/// layout is not a packed one ([`read_packed_ids`]).
pub(super) fn visit_packed_leaf<V: IntersectVisitor>(
    input: &mut SliceInput,
    count: usize,
    buf: &mut Vec<i32>,
    visitor: &mut V,
) -> Result<bool> {
    let packed = read_packed_ids(input, count, buf)?;
    if packed {
        visitor.visit_many(buf);
    }
    Ok(packed)
}

/// A fully accepted leaf's ids into `out` (cleared first), in no particular
/// order: within a packed pair or triple the order differs from the point
/// order, so never use this for crossing cells. The whole payload is checked
/// before the first id is written, and each layout is decoded by
/// straight-line loops a vector unit can run. `false` (nothing read) for a
/// layout other than delta-16 and 21-bit packed.
pub(super) fn read_packed_ids(
    input: &mut SliceInput,
    count: usize,
    out: &mut Vec<i32>,
) -> Result<bool> {
    out.clear();
    match input.as_slice().first().map(|b| *b as i8) {
        Some(DELTA_BPV_16) => {
            input.skip(1)?;
            let (base, bytes) = delta16_bytes(input, count)?;
            out.extend(
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&w| base.wrapping_add(i32::from(u16::from_le_bytes(w)))),
            );
        }
        Some(BPV_21) => {
            input.skip(1)?;
            let (third, words, prefix) = bpv21_layout(count);
            let packed = take_bytes(input, words.saturating_mul(4), "BPV_21 doc id words")?;
            let tail = count.saturating_sub(prefix);
            let triples = take_bytes(input, (tail / 3).saturating_mul(8), "BPV_21 triples")?;
            let singles = take_bytes(input, (tail % 3).saturating_mul(3), "BPV_21 singles")?;
            let (a, b) = packed.split_at(third.saturating_mul(4));
            let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
            out.reserve(count);
            out.extend(a.iter().map(|&x| (u32::from_le_bytes(x) >> 11) as i32));
            out.extend(b.iter().map(|&y| (u32::from_le_bytes(y) >> 11) as i32));
            out.extend(
                a.iter()
                    .zip(b)
                    .map(|(&x, &y)| bpv21_low(u32::from_le_bytes(x), u32::from_le_bytes(y))),
            );
            for &bytes in triples.as_chunks::<8>().0 {
                let word = u64::from_le_bytes(bytes);
                out.extend([
                    (word & 0x1fffff) as i32,
                    ((word >> 21) & 0x1fffff) as i32,
                    (word >> 42) as i32,
                ]);
            }
            for &[a, b, c] in singles.as_chunks::<3>().0 {
                out.push(i32::from_le_bytes([a, b, c, 0]));
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn delta16_bytes<'a>(input: &mut SliceInput<'a>, count: usize) -> Result<(i32, &'a [u8])> {
    let base = input.read_vint()?;
    let bytes = take_bytes(input, count.saturating_mul(2), "delta-16 doc ids")?;
    Ok((base, bytes))
}

pub(super) fn read_delta_bpv16(
    input: &mut SliceInput,
    count: usize,
    out: &mut Vec<i32>,
) -> Result<()> {
    let (base, bytes) = delta16_bytes(input, count)?;
    out.resize(count, 0);
    let (high, low) = out.split_at_mut(count >> 1);
    #[expect(
        clippy::chunks_exact_to_as_chunks,
        reason = "Keep the iterator and its remainder together."
    )]
    let mut chunks = bytes.chunks_exact(4);
    for ((hi, lo), pair) in high.iter_mut().zip(low.iter_mut()).zip(&mut chunks) {
        let word = le_u32(pair);
        *hi = base.wrapping_add((word >> 16) as i32);
        *lo = base.wrapping_add((word & 0xffff) as i32);
    }
    if let ([a, b], Some(last)) = (chunks.remainder(), low.last_mut()) {
        *last = base.wrapping_add(i32::from(u16::from_le_bytes([*a, *b])));
    }
    Ok(())
}

#[inline]
fn bpv21_low(x: u32, y: u32) -> i32 {
    ((x & 0x7ff) | ((y & 0x7ff) << 11)) as i32
}

fn bpv21_layout(count: usize) -> (usize, usize, usize) {
    // ARITH: `one_third <= count / 3` (rounding *down* to a multiple of 16),
    // so `num_ints <= 2 * (count / 3) < count` and `tail_start <= count`;
    // `count <= maxPointsInLeafNode <= i32::MAX - 16` by `read_leaf_count`, so
    // no product here comes near `usize`'s ceiling.
    #[allow(clippy::arithmetic_side_effects)]
    {
        let one_third = floor_to_multiple_of_16(count / 3);
        (one_third, one_third * 2, one_third * 3)
    }
}

pub(super) fn read_bpv21(input: &mut SliceInput, count: usize, out: &mut Vec<i32>) -> Result<()> {
    let (one_third, num_ints, tail_start) = bpv21_layout(count);
    // The `num_ints` scratch words are read verbatim, and each of the
    // remaining `count - tail_start` ids costs at least one further byte -- a
    // true lower bound, so a well-formed block is never rejected. It is enough
    // to bound `count` itself by the bytes left, since `num_ints * 4` alone is
    // already ~2.6 bytes per id.
    //
    // ARITH: `tail_start = 3 * one_third <= 3 * (count / 3) <= count`, so the
    // subtraction cannot underflow; the two saturating operations cannot.
    #[allow(clippy::arithmetic_side_effects)]
    let needed = num_ints
        .saturating_mul(4)
        .saturating_add(count - tail_start);
    require_bytes(input, needed, "BPV_21 doc ids")?;
    // The packed words go straight into `out[..num_ints]` (one bulk copy,
    // no scratch array), the ids they carry in their low bits are assembled
    // into `out[num_ints..tail_start]` from them, and only then are the words
    // shifted down in place to the ids in their high bits.
    let words = take_bytes(input, num_ints.saturating_mul(4), "BPV_21 doc id words")?;
    // Straight from the words, each pass a plain map the compiler unrolls
    // and vectorises: their high 21 bits are the first `num_ints` ids, and
    // the low 11 bits of word `i` and of word `i + one_third` make id
    // `num_ints + i`.
    out.resize(count, 0);
    let (high, low) = out.split_at_mut(num_ints);
    for (slot, w) in high.iter_mut().zip(words.as_chunks::<4>().0) {
        *slot = (le_u32(w) >> 11) as i32;
    }
    let (first, second) = words.split_at(one_third.saturating_mul(4));
    for ((slot, a), b) in low
        .iter_mut()
        .zip(first.as_chunks::<4>().0)
        .zip(second.as_chunks::<4>().0)
    {
        *slot = bpv21_low(le_u32(a), le_u32(b));
    }

    let mut i = tail_start;
    // ARITH: the loop only runs while `i + 2 < count`, so `i + 2` indexes
    // `out` in range and `i += 3` lands at most on `count + 2`, far below
    // `usize::MAX` for a `count` bounded by `i32::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    while i + 2 < count {
        let l = input.read_i64()?;
        out[i] = (l & 0x1FFFFF) as i32;
        out[i + 1] = ((l >> 21) & 0x1FFFFF) as i32;
        // Java is `(int) (l >>> 42)`, an *unsigned* shift: the top field is
        // 22 bits wide and zero-extended. A signed `>>` here would turn a
        // corrupt block's negative word into a negative doc id instead of the
        // in-range one Java produces.
        out[i + 2] = ((l as u64) >> 42) as i32;
        i += 3;
    }
    // ARITH: `i < count <= i32::MAX` bounds the increment.
    #[allow(clippy::arithmetic_side_effects)]
    while i < count {
        let lo = i32::from(input.read_u16()?);
        let hi = i32::from(input.read_byte()?);
        // `hi` is a byte, so `hi << 16` is at most 0x00FF_0000.
        out[i] = lo | (hi << 16);
        i += 1;
    }
    Ok(())
}
