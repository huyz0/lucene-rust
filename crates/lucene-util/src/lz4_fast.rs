//! The common-sequence loop of an LZ4 block decoder, with one bounds check
//! per sequence instead of one per copy.
//!
//! Most sequences in stored fields and term suffixes are a few literals
//! followed by a match of up to 64 bytes at a distance of 16 or more.
//! [`decode_common`] decodes such sequences while the input and output have
//! room for their widest moves, and stops *before* the first sequence that
//! is anything else: a long literal run, a longer or closer match, a corrupt
//! offset, or a sequence near either end. The caller's checked loop decodes
//! that one (and reports any error) exactly as it would have from the
//! start, then may call again.
//!
//! The literals move as one 16-byte block and the match as two 16- or
//! 32-byte blocks, so a sequence may write up to 45 bytes past its end;
//! those bytes are inside `dest[..dest_end]`, where the rest of the block
//! overwrites them before anyone can read them. A sequence it does not take
//! may have had its literal block written already, which the caller's
//! decode of that sequence rewrites the same.

/// The input a common sequence may read: its token and 16 literal bytes,
/// then (after at most 14 literals) a 2-byte offset and a 1-byte match length
/// extension.
const IN_MARGIN: usize = 18;
/// The output a sequence with a short match may write: up to 14 literals,
/// then up to 18 match bytes moved as two 16-byte blocks.
const OUT_MARGIN: usize = 46;
/// The output a sequence with a longer match may write: up to 14 literals,
/// then up to 64 match bytes moved as two 32-byte blocks.
const OUT_MARGIN_LONG: usize = 78;

/// Decodes common LZ4 sequences (see the module docs) from `src[s..]` into
/// `dest[d..dest_end]`, match sources reaching back as far as `dest[0]`, and
/// returns the input and output positions of the first sequence it left to
/// the caller: `(s, d)` itself when that is the first.
///
/// Returns `(s, d)` unchanged unless `s <= src.len()` and
/// `d <= dest_end <= dest.len()`.
// ARITH: `s + IN_MARGIN <= src.len()` and `d + OUT_MARGIN <= dest_end` are
// checked before each sequence (`d + OUT_MARGIN_LONG` before a longer
// match), and a sequence advances `s` by at most 18 and `d` by at most
// 14 + 64, so no sum wraps; `dm - dec` follows `dec <=
// dm`.
#[allow(clippy::arithmetic_side_effects)]
pub fn decode_common(
    src: &[u8],
    mut s: usize,
    dest: &mut [u8],
    mut d: usize,
    dest_end: usize,
) -> (usize, usize) {
    if s > src.len() || d > dest_end || dest_end > dest.len() {
        return (s, d);
    }
    let src_len = src.len();
    let sp = src.as_ptr();
    let dp = dest.as_mut_ptr();
    while s + IN_MARGIN <= src_len && d + OUT_MARGIN <= dest_end {
        // SAFETY: `s < src_len`.
        let token = unsafe { *sp.add(s) } as usize;
        if token >= 0xF0 {
            // 15 or more literals.
            break;
        }
        let lit = token >> 4;
        // SAFETY: `s + 17 <= src_len` and `d + 16 <= dest_end <= dest.len()`;
        // `src` and `dest` do not overlap.
        unsafe { copy::<16>(sp.add(s + 1), dp.add(d)) };
        let ts = s + 1 + lit;
        let dm = d + lit;
        // SAFETY: `ts + 3 <= s + 18 <= src_len`.
        let (dec, ext) = unsafe {
            (
                u16::from_le_bytes([*sp.add(ts), *sp.add(ts + 1)]) as usize,
                *sp.add(ts + 2) as usize,
            )
        };
        let short = token & 0x0F != 0x0F;
        if dec > dm
            || !(short && dec >= 16
                || !short && dec >= 32 && ext <= 64 - 19 && d + OUT_MARGIN_LONG <= dest_end)
        {
            break;
        }
        // SAFETY: `dec <= dm`, so `from` is in `dest`. Each move ends at or
        // before `dm + 32 <= d + 46` (a short match) or `dm + 64 <= d + 78`
        // (a longer one), both checked against `dest_end`, and moves `w <= dec` bytes,
        // so the bytes it reads were final before it began: two moves repeat
        // the `dec`-byte period exactly as a byte-at-a-time copy would.
        unsafe {
            let (from, to) = (dp.add(dm - dec), dp.add(dm));
            if short {
                copy::<16>(from, to);
                copy::<16>(from.add(16), to.add(16));
                s = ts + 2;
                d = dm + (token & 0x0F) + 4;
            } else {
                copy::<32>(from, to);
                copy::<32>(from.add(32), to.add(32));
                s = ts + 3;
                d = dm + 19 + ext;
            }
        }
    }
    (s, d)
}

/// `N` bytes from `from` to `to`, read whole before any is written.
///
/// # Safety
/// Both ranges must be valid for `N` bytes.
#[inline(always)]
unsafe fn copy<const N: usize>(from: *const u8, to: *mut u8) {
    // SAFETY: the caller's contract.
    unsafe {
        to.cast::<[u8; N]>()
            .write_unaligned(from.cast::<[u8; N]>().read_unaligned())
    }
}

#[cfg(test)]
mod tests;
