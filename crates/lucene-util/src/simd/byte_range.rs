//! Byte predicates for one-dimensional BKD leaves and dictionary suffixes.

/// Bit i is set when byte i lies in the inclusive range. Reversed bounds match nothing.
#[inline]
pub fn mask(block: &[u8; 32], lo: u8, hi: u8) -> u32 {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        use std::arch::x86_64::*;
        // SAFETY: AVX2 is a compile-time requirement here. The array contains
        // exactly 32 readable bytes. loadu has no alignment requirement.
        unsafe {
            let x = _mm256_loadu_si256(block.as_ptr().cast());
            let lower = _mm256_subs_epu8(_mm256_set1_epi8(lo as i8), x);
            let upper = _mm256_subs_epu8(x, _mm256_set1_epi8(hi as i8));
            let outside = _mm256_or_si256(lower, upper);
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(outside, _mm256_setzero_si256())) as u32
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    block.iter().enumerate().fold(0, |bits, (i, &v)| {
        bits | (u32::from(lo <= v && v <= hi) << i)
    })
}

/// Search for a short literal at any byte offset. Each NEON lane tracks
/// one candidate start across all the shifted loads. Only existence matters,
/// so reduce the lanes once instead of extracting a bit mask per byte.
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
#[inline]
pub fn contains_literal<const N: usize>(bytes: &[u8], literal: [u8; N]) -> bool {
    use std::arch::aarch64::*;

    // A hit at the first byte needs only one narrow comparison. This
    // also handles the empty literal before constructing any windows.
    if bytes.starts_with(&literal) {
        return true;
    }
    let Some(last) = bytes.len().checked_sub(N.saturating_add(15)) else {
        return bytes.windows(N).skip(1).any(|window| window == literal);
    };
    let mut start = 0;
    loop {
        // SAFETY: NEON is enabled. start <= len - (N + 15) and
        // offset < N leave at least 16 readable bytes. vld1q_u8
        // accepts unaligned input.
        unsafe {
            let mut matches = vdupq_n_u8(u8::MAX);
            for (offset, &byte) in literal.iter().enumerate() {
                let lanes = vld1q_u8(bytes.as_ptr().add(start + offset));
                matches = vandq_u8(matches, vceqq_u8(lanes, vdupq_n_u8(byte)));
            }
            if vmaxvq_u8(matches) != 0 {
                return true;
            }
        }
        if start == last {
            return false;
        }
        // Overlap the last complete window to keep every load in bounds.
        start = start.saturating_add(16).min(last);
    }
}

/// Count matching suffixes, including any short tail.
#[inline]
pub fn count(bytes: &[u8], lo: u8, hi: u8) -> usize {
    let (blocks, tail) = bytes.as_chunks::<32>();
    let full: usize = blocks
        .iter()
        .map(|block| mask(block, lo, hi).count_ones() as usize)
        .sum();
    full + tail.iter().filter(|&&v| lo <= v && v <= hi).count()
}

/// Visit matching doc IDs in input order, preserving duplicates and the live-doc check at the caller.
#[inline(always)]
pub fn visit(docs: &[i32], bytes: &[u8], lo: u8, hi: u8, inverse: bool, mut emit: impl FnMut(i32)) {
    // Iterating mask bits costs more than a straight scan for broad bounds.
    // Estimate density from the predicate width, without sampling doc IDs.
    let width = (i16::from(hi) - i16::from(lo) + 1).max(0);
    let selected = if inverse { 256 - width } else { width };
    if selected > 64 || !cfg!(all(target_arch = "x86_64", target_feature = "avx2")) {
        let n = docs.len().min(bytes.len());
        for i in 0..n {
            let (id, v) = (docs[i], bytes[i]);
            if (lo <= v && v <= hi) != inverse {
                emit(id);
            }
        }
        return;
    }
    let len = docs.len().min(bytes.len());
    let (ids, rest) = docs[..len].as_chunks::<32>();
    let (blocks, tail) = bytes[..len].as_chunks::<32>();
    for (group, block) in ids.iter().zip(blocks) {
        let mut bits = mask(block, lo, hi);
        if inverse {
            bits = !bits;
        }
        while bits != 0 {
            emit(group[bits.trailing_zeros() as usize]);
            bits &= bits - 1;
        }
    }
    for (&id, &v) in rest.iter().zip(tail) {
        if (lo <= v && v <= hi) != inverse {
            emit(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unaligned_blocks_and_partial_tails_match_scalar() {
        let data: Vec<u8> = (0..=255u8).map(|v| v.wrapping_mul(97)).collect();
        let ids: Vec<i32> = (0..256).map(|i| i / 2).collect();
        for (lo, hi) in [(0, 255), (255, 0), (0, 0), (255, 255), (1, 254), (100, 175)] {
            for n in 0..256 {
                let bytes = &data[1..=n];
                let matches = |v: u8| lo <= v && v <= hi;
                assert_eq!(
                    count(bytes, lo, hi),
                    bytes.iter().filter(|&&v| matches(v)).count()
                );
                for inv in [false, true] {
                    let mut got = Vec::new();
                    visit(&ids, bytes, lo, hi, inv, |id| got.push(id));
                    let want: Vec<_> = ids
                        .iter()
                        .zip(bytes)
                        .filter_map(|(&id, &v)| (matches(v) != inv).then_some(id))
                        .collect();
                    assert_eq!(got, want);
                }
            }
        }
    }
}
