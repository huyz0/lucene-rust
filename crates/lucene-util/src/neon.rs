//! aarch64 NEON twins of the integer kernels that have an x86 AVX2/AVX-512
//! form in [`crate::simd`], [`crate::vector_util`], [`crate::popcount`] and
//! [`crate::hit_compact`].
//!
//! Every function here returns exactly what its scalar specification
//! returns: integer sums do not depend on order, the comparisons are the
//! same, and `fcvtl` widens a half float as exactly as F16C does. The
//! callers' tests run the kernel and the specification on the same inputs
//! and demand equality.
//!
//! The build's aarch64 baseline is Neoverse N1 on Linux and apple-m1 on
//! macOS (`.cargo/config.toml`), so `dotprod` is always present and nothing
//! here needs a run-time check. Each kernel still names the features it uses
//! in `#[target_feature]`, which is what makes the intrinsics callable.
//!
//! SVE is not used: on Graviton 3 SVE runs on two 256-bit pipes and NEON on
//! four 128-bit ones, and Graviton 4 and Axion have 128-bit SVE, so a NEON
//! loop already issues as many lanes per cycle. SVE would pay only through an
//! instruction NEON lacks (`compact`, `histcnt`), and its intrinsics are not
//! stable in Rust.

use std::arch::aarch64::*;

/// Which of the four byte kernels [`byte_kernel`] runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ByteOp {
    /// `sum(a[i] * b[i])`, signed bytes.
    DotI8,
    /// `sum(a[i] * b[i])`, unsigned bytes.
    DotU8,
    /// `sum((a[i] - b[i])^2)`, signed bytes.
    SquareI8,
    /// `sum((a[i] - b[i])^2)`, unsigned bytes.
    SquareU8,
}

/// One 16-byte step of [`byte_kernel`]: `sdot`/`udot` add each group of four
/// byte products into a 32-bit lane. A square distance is `|a - b|^2`, and
/// `|a - b|` (`sabd`/`uabd`) fits an unsigned byte for both signednesses,
/// so it is one `udot` of the difference with itself: four products of at
/// most `255^2` sum below `2^32`.
#[inline]
#[target_feature(enable = "neon,dotprod")]
unsafe fn byte_step<const OP: u8>(acc: uint32x4_t, x: uint8x16_t, y: uint8x16_t) -> uint32x4_t {
    match OP {
        0 => vreinterpretq_u32_s32(vdotq_s32(
            vreinterpretq_s32_u32(acc),
            vreinterpretq_s8_u8(x),
            vreinterpretq_s8_u8(y),
        )),
        1 => vdotq_u32(acc, x, y),
        2 => {
            let d = vreinterpretq_u8_s8(vabdq_s8(vreinterpretq_s8_u8(x), vreinterpretq_s8_u8(y)));
            vdotq_u32(acc, d, d)
        }
        _ => {
            let d = vabdq_u8(x, y);
            vdotq_u32(acc, d, d)
        }
    }
}

/// `op` over the first `min(a.len(), b.len())` bytes, except a tail of
/// fewer than 16 that the caller finishes with the scalar specification;
/// returns the wrapped sum and how many bytes it covered.
///
/// Four accumulators over 64-byte steps keep four `sdot`s in flight (two
/// vector pipes on N1, four on V1/V2), then 16-byte steps. Lane sums wrap
/// in 32 bits, as the specifications' `wrapping_add` does.
///
/// # Safety
///
/// `neon` and `dotprod` must be available (the aarch64 build baseline).
#[target_feature(enable = "neon,dotprod")]
pub(crate) unsafe fn byte_kernel(op: ByteOp, a: &[u8], b: &[u8]) -> (i32, usize) {
    // SAFETY: the caller enabled the same features; the kernels bound their
    // own reads.
    unsafe {
        match op {
            ByteOp::DotI8 => byte_kernel_op::<0>(a, b),
            ByteOp::DotU8 => byte_kernel_op::<1>(a, b),
            ByteOp::SquareI8 => byte_kernel_op::<2>(a, b),
            ByteOp::SquareU8 => byte_kernel_op::<3>(a, b),
        }
    }
}

#[target_feature(enable = "neon,dotprod")]
unsafe fn byte_kernel_op<const OP: u8>(a: &[u8], b: &[u8]) -> (i32, usize) {
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let zero = vdupq_n_u32(0);
    let (mut s0, mut s1, mut s2, mut s3) = (zero, zero, zero, zero);
    let mut i = 0;
    // SAFETY: every load each reads 16 bytes at `i + 16k` with
    // `i + 16k + 16 <= n <= a.len(), b.len()` by the loop guards.
    unsafe {
        while i + 64 <= n {
            s0 = byte_step::<OP>(s0, vld1q_u8(pa.add(i)), vld1q_u8(pb.add(i)));
            s1 = byte_step::<OP>(s1, vld1q_u8(pa.add(i + 16)), vld1q_u8(pb.add(i + 16)));
            s2 = byte_step::<OP>(s2, vld1q_u8(pa.add(i + 32)), vld1q_u8(pb.add(i + 32)));
            s3 = byte_step::<OP>(s3, vld1q_u8(pa.add(i + 48)), vld1q_u8(pb.add(i + 48)));
            i += 64;
        }
        while i + 16 <= n {
            s0 = byte_step::<OP>(s0, vld1q_u8(pa.add(i)), vld1q_u8(pb.add(i)));
            i += 16;
        }
    }
    let s = vaddq_u32(vaddq_u32(s0, s1), vaddq_u32(s2, s3));
    (vaddvq_u32(s) as i32, i)
}

/// `int4DotProductSinglePacked`'s sum over whole 16-byte steps of
/// `lo`/`hi`/`packed` (all the same length): the low nibble of a packed byte
/// multiplies `hi`, the high nibble `lo`. Nibbles are 0..=15, so they are
/// valid signed bytes and both products are one `sdot` each. Returns the sum
/// and the bytes covered.
///
/// # Safety
///
/// As [`byte_kernel`].
#[target_feature(enable = "neon,dotprod")]
pub(crate) unsafe fn int4_single_packed(lo: &[u8], hi: &[u8], packed: &[u8]) -> (i32, usize) {
    let n = packed.len().min(lo.len()).min(hi.len());
    let mask = vdupq_n_u8(0x0f);
    let (mut acc0, mut acc1) = (vdupq_n_s32(0), vdupq_n_s32(0));
    let mut i = 0;
    while i + 16 <= n {
        // SAFETY: `i + 16 <= n`, and all three slices hold at least `n` bytes.
        let (p, l, h) = unsafe {
            (
                vld1q_u8(packed.as_ptr().add(i)),
                vld1q_s8(lo.as_ptr().add(i).cast()),
                vld1q_s8(hi.as_ptr().add(i).cast()),
            )
        };
        let low = vreinterpretq_s8_u8(vandq_u8(p, mask));
        let high = vreinterpretq_s8_u8(vshrq_n_u8::<4>(p));
        acc0 = vdotq_s32(acc0, low, h);
        acc1 = vdotq_s32(acc1, high, l);
        i += 16;
    }
    (vaddvq_s32(vaddq_s32(acc0, acc1)), i)
}

/// Four consecutive registers from `p`, as separate `ld1`s (or `ldp`s),
/// never the four-register `ld1`: on Neoverse N1 and V1 that form issues
/// for several cycles where two `ldp q` issue in one or two.
///
/// # Safety
///
/// `p` must point at eight readable `u64`s.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn load8(p: *const u64) -> uint64x2x4_t {
    // SAFETY: the caller's contract.
    unsafe {
        uint64x2x4_t(
            vld1q_u64(p),
            vld1q_u64(p.add(2)),
            vld1q_u64(p.add(4)),
            vld1q_u64(p.add(6)),
        )
    }
}

/// How the two words of a pair combine in [`popcount_zip`].
#[derive(Clone, Copy)]
pub(crate) enum PopOp {
    And,
    Or,
    AndNot,
}

/// 64-byte steps a 16-bit lane of [`popcount_zip`]'s accumulator takes
/// before it is folded: each step adds at most `2 * 32` to a lane, so 512
/// steps stay below `2^16`.
const POP_FLUSH: usize = 512;

/// Set bits of `op(a[i], b[i])` (or of `a[i]` alone when `b` is `None`)
/// over whole 8-word steps; returns the count and the words covered.
///
/// `cnt` counts bits per byte; four of them (at most 32 per byte) are added
/// bytewise and then pairwise into 16-bit lanes (`uadalp`), which are
/// folded into the total every [`POP_FLUSH`] steps. That is about 12
/// instructions per 8 words, against `fmov`/`cnt`/`addv`/`fmov` per word
/// for `u64::count_ones`.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline), and `b`, when given,
/// must be at least as long as `a`.
#[target_feature(enable = "neon")]
pub(crate) unsafe fn popcount_zip(a: &[u64], b: Option<&[u64]>, op: PopOp) -> (usize, usize) {
    // SAFETY: the caller's contract, passed on; each mode is its own loop so
    // the combining step is fixed at compile time.
    unsafe {
        match (b, op) {
            (None, _) => pop_kernel::<0>(a, a),
            (Some(b), PopOp::And) => pop_kernel::<1>(a, b),
            (Some(b), PopOp::Or) => pop_kernel::<2>(a, b),
            (Some(b), PopOp::AndNot) => pop_kernel::<3>(a, b),
        }
    }
}

/// [`popcount_zip`] for one combining step: `MODE` 0 counts `a` alone, 1 to
/// 3 count `a & b`, `a | b` and `a & !b`.
#[target_feature(enable = "neon")]
unsafe fn pop_kernel<const MODE: u8>(a: &[u64], b: &[u64]) -> (usize, usize) {
    let n = a.len() / 8 * 8;
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let combine = |x: uint64x2_t, y: uint64x2_t| match MODE {
        1 => vandq_u64(x, y),
        2 => vorrq_u64(x, y),
        3 => vbicq_u64(x, y),
        _ => x,
    };
    // Eight words counted into 16-bit lanes: `cnt` per byte, three bytewise
    // adds (at most 32 a byte), then `uadalp`.
    let step = |acc: uint16x8_t, i: usize| {
        // SAFETY: the loops below pass `i + 8 <= n <= a.len()`, and
        // `<= b.len()` by the caller's contract when `MODE != 0` (`b` is not
        // read otherwise).
        let x = unsafe { load8(pa.add(i)) };
        let x = if MODE == 0 {
            x
        } else {
            // SAFETY: as above.
            let y = unsafe { load8(pb.add(i)) };
            uint64x2x4_t(
                combine(x.0, y.0),
                combine(x.1, y.1),
                combine(x.2, y.2),
                combine(x.3, y.3),
            )
        };
        let c = vaddq_u8(
            vaddq_u8(
                vcntq_u8(vreinterpretq_u8_u64(x.0)),
                vcntq_u8(vreinterpretq_u8_u64(x.1)),
            ),
            vaddq_u8(
                vcntq_u8(vreinterpretq_u8_u64(x.2)),
                vcntq_u8(vreinterpretq_u8_u64(x.3)),
            ),
        );
        vpadalq_u8(acc, c)
    };
    let mut total = 0usize;
    let mut i = 0;
    while i < n {
        // Two accumulators, so consecutive `uadalp`s (4-cycle latency on N1)
        // do not wait on each other; each takes at most `POP_FLUSH` steps.
        let end = n.min(i + 16 * POP_FLUSH);
        let (mut acc0, mut acc1) = (vdupq_n_u16(0), vdupq_n_u16(0));
        while i + 16 <= end {
            acc0 = step(acc0, i);
            acc1 = step(acc1, i + 8);
            i += 16;
        }
        if i < end {
            acc0 = step(acc0, i);
            i += 8;
        }
        total += vaddlvq_u16(acc0) as usize + vaddlvq_u16(acc1) as usize;
    }
    (total, n)
}

/// [`crate::simd::prefix_sum_256`]: an inclusive scan of four lanes by two
/// shifted adds (`ext` against zero), plus the running total broadcast from
/// the previous step's last lane. All adds wrap, as the specification's do.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline).
#[target_feature(enable = "neon")]
pub(crate) unsafe fn prefix_sum_256(base: i32, deltas: &[u32; 256], out: &mut [i32; 256]) {
    let zero = vdupq_n_u32(0);
    let scan = |x: uint32x4_t| {
        let x = vaddq_u32(x, vextq_u32::<3>(zero, x));
        vaddq_u32(x, vextq_u32::<2>(zero, x))
    };
    let mut carry = base as u32;
    let (src, dst) = (deltas.as_ptr(), out.as_mut_ptr() as *mut u32);
    // Eight lanes per step. The running total is kept in a general register
    // and moved on by the step's own sum (`addv`, off the chain), so the only
    // dependency from one step to the next is one scalar add: the vector
    // work of consecutive steps overlaps. Carried through a vector lane
    // instead (add, then broadcast the last lane) the chain is several
    // cycles a step and `llvm-mca` puts it at 1.0 cycle a lane on N1, V1 and
    // V2, no faster than the scalar loop.
    for step in 0..32 {
        // SAFETY: `step < 32`, so the eight lanes at `8 * step` lie inside
        // both 256-lane arrays.
        let (x0, x1) = unsafe {
            (
                vld1q_u32(src.add(8 * step)),
                vld1q_u32(src.add(8 * step + 4)),
            )
        };
        let total = vaddvq_u32(vaddq_u32(x0, x1));
        let (x0, x1) = (scan(x0), scan(x1));
        let x1 = vaddq_u32(x1, vdupq_laneq_u32::<3>(x0));
        let c = vdupq_n_u32(carry);
        // SAFETY: as for the loads.
        unsafe {
            vst1q_u32(dst.add(8 * step), vaddq_u32(x0, c));
            vst1q_u32(dst.add(8 * step + 4), vaddq_u32(x1, c));
        }
        carry = carry.wrapping_add(total);
    }
}

/// How many of `buf`'s elements are `< target`, over whole 16-element steps:
/// a true compare is all ones (`-1`), so subtracting it counts one per lane.
/// Returns the count and the elements covered. The caller keeps `buf`
/// shorter than `2^31`, so no 32-bit lane can wrap.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline).
#[target_feature(enable = "neon")]
pub(crate) unsafe fn count_less_than(buf: &[i32], target: i32) -> (usize, usize) {
    let n = buf.len() / 16 * 16;
    let bound = vdupq_n_s32(target);
    let p = buf.as_ptr();
    let zero = vdupq_n_u32(0);
    let (mut a0, mut a1, mut a2, mut a3) = (zero, zero, zero, zero);
    let mut i = 0;
    while i < n {
        // SAFETY: `i + 16 <= n <= buf.len()`.
        let x = unsafe {
            int32x4x4_t(
                vld1q_s32(p.add(i)),
                vld1q_s32(p.add(i + 4)),
                vld1q_s32(p.add(i + 8)),
                vld1q_s32(p.add(i + 12)),
            )
        };
        a0 = vsubq_u32(a0, vcltq_s32(x.0, bound));
        a1 = vsubq_u32(a1, vcltq_s32(x.1, bound));
        a2 = vsubq_u32(a2, vcltq_s32(x.2, bound));
        a3 = vsubq_u32(a3, vcltq_s32(x.3, bound));
        i += 16;
    }
    let s = vaddq_u32(vaddq_u32(a0, a1), vaddq_u32(a2, a3));
    (vaddvq_u32(s) as usize, n)
}

/// One byte per lane of eight `i32`s, `0xff` where `chunk[j] >= target`:
/// two compares narrowed to 16 bits, then to 8 by a shift-right-narrow. As
/// a `u64`, lane `j` is byte `j` (little-endian).
#[inline]
#[target_feature(enable = "neon")]
unsafe fn geq_bytes8(p: *const i32, bound: int32x4_t) -> u64 {
    // SAFETY: the caller guarantees eight readable `i32`s at `p`.
    let (x0, x1) = unsafe { (vld1q_s32(p), vld1q_s32(p.add(4))) };
    let m = vcombine_u16(
        vmovn_u32(vcgeq_s32(x0, bound)),
        vmovn_u32(vcgeq_s32(x1, bound)),
    );
    vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(m)))
}

/// [`crate::simd::find_next_geq`] over whole 8-element steps: the index of
/// the first element `>= target`, or `None` when the steps hold none (the
/// caller scans the tail from `buf.len() / 8 * 8`).
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline).
#[target_feature(enable = "neon")]
pub(crate) unsafe fn find_next_geq(buf: &[i32], target: i32) -> Option<usize> {
    let bound = vdupq_n_s32(target);
    let p = buf.as_ptr();
    let mut i = 0;
    while i + 8 <= buf.len() {
        // SAFETY: `i + 8 <= buf.len()`.
        let m = unsafe { geq_bytes8(p.add(i), bound) };
        if m != 0 {
            return Some(i + (m.trailing_zeros() / 8) as usize);
        }
        i += 8;
    }
    None
}

/// [`crate::simd::geq_mask8`]: bit `j` set when `chunk[j] >= target`. The
/// compares are masked with each lane's bit and summed across lanes.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline).
#[target_feature(enable = "neon")]
pub(crate) unsafe fn geq_mask8(chunk: &[i32; 8], target: i32) -> u32 {
    const LO: [u32; 4] = [1, 2, 4, 8];
    const HI: [u32; 4] = [16, 32, 64, 128];
    let bound = vdupq_n_s32(target);
    // SAFETY: the array holds eight `i32`s; the constants four `u32`s each.
    unsafe {
        let x0 = vld1q_s32(chunk.as_ptr());
        let x1 = vld1q_s32(chunk.as_ptr().add(4));
        let m = vorrq_u32(
            vandq_u32(vcgeq_s32(x0, bound), vld1q_u32(LO.as_ptr())),
            vandq_u32(vcgeq_s32(x1, bound), vld1q_u32(HI.as_ptr())),
        );
        vaddvq_u32(m)
    }
}

/// [`crate::simd::f16_le_to_f32`] over whole 8-value steps: `fcvtl`/`fcvtl2`
/// widen four halves each, exactly (subnormals and infinities included; a
/// NaN keeps its payload, shifted up, with the quiet bit set, as F16C
/// does). Returns the values converted.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline), and the target little
/// endian (aarch64 Linux and macOS are).
#[target_feature(enable = "neon,fp16")]
pub(crate) unsafe fn f16_le_to_f32(bytes: &[u8], out: &mut [f32]) -> usize {
    let n = out.len().min(bytes.len() / 2) / 8 * 8;
    let (src, dst) = (bytes.as_ptr() as *const u16, out.as_mut_ptr());
    let mut i = 0;
    while i < n {
        // SAFETY: `i + 8 <= n`: the 16 bytes at `2i` lie inside `bytes` and
        // the eight floats at `i` inside `out`; the loads are unaligned
        // (`ld1` of 16-bit lanes needs only byte alignment on aarch64 Linux
        // and macOS, where unaligned access is architectural).
        unsafe {
            let h = vreinterpretq_f16_u16(vld1q_u16(src.add(i)));
            vst1q_f32(dst.add(i), vcvt_f32_f16(vget_low_f16(h)));
            vst1q_f32(dst.add(i + 4), vcvt_high_f32_f16(h));
        }
        i += 8;
    }
    n
}

/// For each 4-bit keep mask, the `tbl` indices that move the kept `i32`
/// lanes of a 16-byte register to its front, in order (the rest read index
/// 0xff, which `tbl` turns into zero).
const KEEP_I32: [[u8; 16]; 16] = keep_table::<4, 16>();

/// The same for four `f64` lanes held in two registers (32 bytes).
const KEEP_F64: [[u8; 32]; 16] = keep_table::<8, 32>();

const fn keep_table<const LANE: usize, const BYTES: usize>() -> [[u8; BYTES]; 16] {
    let mut t = [[0xffu8; BYTES]; 16];
    let mut m = 0;
    while m < 16 {
        let mut out = 0;
        let mut lane = 0;
        while lane < 4 {
            if m >> lane & 1 == 1 {
                let mut b = 0;
                while b < LANE {
                    t[m][out * LANE + b] = (lane * LANE + b) as u8;
                    b += 1;
                }
                out += 1;
            }
            lane += 1;
        }
        m += 1;
    }
    t
}

/// Four `(doc, score)` pairs, with `scores` as two `f64x2`: the pairs whose
/// score is `>= min` (IEEE, false for NaN) moved to the front, and how many.
/// NEON has no compress instruction; a 4-bit mask of the two compares picks
/// a `tbl` permutation from [`KEEP_I32`]/[`KEEP_F64`] instead.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn keep4(
    docs: uint8x16_t,
    s0: float64x2_t,
    s1: float64x2_t,
    min: float64x2_t,
) -> (uint8x16_t, uint8x16x2_t, usize) {
    const BITS: [u32; 4] = [1, 2, 4, 8];
    let ge = vcombine_u32(vmovn_u64(vcgeq_f64(s0, min)), vmovn_u64(vcgeq_f64(s1, min)));
    // SAFETY: `BITS` holds four `u32`s.
    let m = vaddvq_u32(vandq_u32(ge, unsafe { vld1q_u32(BITS.as_ptr()) })) as usize;
    let scores = uint8x16x2_t(vreinterpretq_u8_f64(s0), vreinterpretq_u8_f64(s1));
    // SAFETY: `m < 16` indexes both tables; each row is 16 or 32 bytes.
    let (ti, tf) = unsafe {
        (
            vld1q_u8(KEEP_I32[m].as_ptr()),
            uint8x16x2_t(
                vld1q_u8(KEEP_F64[m].as_ptr()),
                vld1q_u8(KEEP_F64[m].as_ptr().add(16)),
            ),
        )
    };
    (
        vqtbl1q_u8(docs, ti),
        uint8x16x2_t(vqtbl2q_u8(scores, tf.0), vqtbl2q_u8(scores, tf.1)),
        m.count_ones() as usize,
    )
}

/// [`crate::hit_compact::compact_by_score`] from `start` on, four pairs at a
/// time: a chunk is loaded whole before its kept pairs are stored at
/// `n <= i`, so the four-lane stores (ending at or before `i + 4`) only ever
/// overwrite this chunk or pairs already consumed. The tail is the
/// specification's loop.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline), and `start` at most
/// `min(docs.len(), scores.len())`.
#[target_feature(enable = "neon")]
pub(crate) unsafe fn compact_from(
    docs: &mut [i32],
    scores: &mut [f64],
    start: usize,
    min: f64,
) -> usize {
    let len = docs.len().min(scores.len());
    let (pd, ps) = (docs.as_mut_ptr(), scores.as_mut_ptr());
    let vmin = vdupq_n_f64(min);
    let (mut n, mut i) = (start, start);
    while i + 4 <= len {
        // SAFETY: `i + 4 <= len` bounds the loads in both slices; `n <= i`,
        // so the stores end at or before `i + 4`.
        unsafe {
            let d = vld1q_u8(pd.add(i).cast());
            let (s0, s1) = (vld1q_f64(ps.add(i)), vld1q_f64(ps.add(i + 2)));
            let (kd, ks, k) = keep4(d, s0, s1, vmin);
            vst1q_u8(pd.add(n).cast(), kd);
            vst1q_u8(ps.add(n).cast(), ks.0);
            vst1q_u8(ps.add(n + 2).cast(), ks.1);
            n += k;
        }
        i += 4;
    }
    while i < len {
        let (d, s) = (docs[i], scores[i]);
        let at = n.min(i);
        docs[at] = d;
        scores[at] = s;
        n = at + usize::from(s >= min);
        i += 1;
    }
    n
}

/// [`crate::hit_compact::copy_by_score`]'s copy, four pairs at a time: the
/// scores widened with `fcvtl` (exact, as `f64::from`), compared, and the
/// kept pairs stored at `n <= i`, so every four-lane store ends at or before
/// `i + 4 <= len`.
///
/// # Safety
///
/// `neon` must be available (the aarch64 baseline).
#[target_feature(enable = "neon")]
pub(crate) unsafe fn copy_by_score(
    src_docs: &[i32],
    src_scores: &[f32],
    min: f64,
    docs: &mut [i32],
    scores: &mut [f64],
) -> usize {
    let len = src_docs
        .len()
        .min(src_scores.len())
        .min(docs.len())
        .min(scores.len());
    let (sd, ss) = (src_docs.as_ptr(), src_scores.as_ptr());
    let (od, os) = (docs.as_mut_ptr(), scores.as_mut_ptr());
    let vmin = vdupq_n_f64(min);
    let (mut n, mut i) = (0, 0);
    while i + 4 <= len {
        // SAFETY: `i + 4 <= len` bounds the loads in all four slices;
        // `n <= i`, so the stores end at or before `i + 4 <= len`.
        unsafe {
            let d = vld1q_u8(sd.add(i).cast());
            let f = vld1q_f32(ss.add(i));
            let (s0, s1) = (vcvt_f64_f32(vget_low_f32(f)), vcvt_high_f64_f32(f));
            let (kd, ks, k) = keep4(d, s0, s1, vmin);
            vst1q_u8(od.add(n).cast(), kd);
            vst1q_u8(os.add(n).cast(), ks.0);
            vst1q_u8(os.add(n + 2).cast(), ks.1);
            n += k;
        }
        i += 4;
    }
    while i < len {
        let s = f64::from(src_scores[i]);
        let at = n.min(i);
        docs[at] = src_docs[i];
        scores[at] = s;
        n = at + usize::from(s >= min);
        i += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    //! Each dispatching entry point (which runs the kernels above on
    //! aarch64) against its scalar specification, on every length from 0
    //! across a few steps and on extreme values, so a wrong tail split or a
    //! lane overflow shows up.
    use crate::{simd, vector_util as vu};

    fn bytes(n: usize, seed: &mut u64) -> Vec<u8> {
        (0..n)
            .map(|_| {
                *seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (*seed >> 56) as u8
            })
            .collect()
    }

    #[test]
    fn byte_kernels_match_their_specifications() {
        let mut seed = 7;
        for n in (0..200).chain([255, 256, 257, 768, 1023, 4096]) {
            let (a, b) = (bytes(n, &mut seed), bytes(n, &mut seed));
            let ext = [vec![0x80u8; n], vec![0x7f; n], vec![0xff; n], vec![0; n]];
            for (x, y) in [
                (&a, &b),
                (&ext[0], &ext[1]),
                (&ext[0], &ext[0]),
                (&ext[2], &ext[3]),
            ] {
                assert_eq!(
                    vu::dot_product_i8(x, y),
                    vu::dot_product_i8_scalar(x, y),
                    "{n}"
                );
                assert_eq!(
                    vu::uint8_dot_product(x, y),
                    vu::uint8_dot_product_scalar(x, y)
                );
                assert_eq!(
                    vu::square_distance_i8(x, y),
                    vu::square_distance_i8_scalar(x, y)
                );
                assert_eq!(
                    vu::uint8_square_distance(x, y),
                    vu::uint8_square_distance_scalar(x, y)
                );
                assert_eq!(vu::cosine_sums_i8(x, y), vu::cosine_sums_i8_scalar(x, y));
            }
            let packed = bytes(n.div_ceil(2), &mut seed);
            let unpacked: Vec<u8> = bytes(2 * packed.len(), &mut seed);
            let k = packed.len();
            assert_eq!(
                vu::int4_dot_product_single_packed(&unpacked, &packed),
                vu::int4_single_packed_scalar(&unpacked[..k], &unpacked[k..], &packed)
            );
        }
    }

    #[test]
    fn popcounts_and_or_match_word_by_word() {
        let mut seed = 11;
        // 8 * POP_FLUSH words and past it, so the 16-bit fold is exercised
        // with every lane near its limit (all ones).
        for n in (0..70).chain([4095, 4096, 4097, 9000]) {
            let to_words = |v: Vec<u8>| -> Vec<u64> {
                v.as_chunks::<8>()
                    .0
                    .iter()
                    .map(|c| u64::from_le_bytes(*c))
                    .collect()
            };
            let a = to_words(bytes(8 * n, &mut seed));
            let b = to_words(bytes(8 * n, &mut seed));
            let ones = vec![u64::MAX; n];
            for (x, y) in [(&a, &b), (&ones, &ones)] {
                let want = |f: fn(u64, u64) -> u64| -> usize {
                    x.iter()
                        .zip(y.iter())
                        .map(|(&p, &q)| f(p, q).count_ones() as usize)
                        .sum()
                };
                assert_eq!(super::super::popcount::words(x), want(|p, _| p), "{n}");
                use crate::popcount::Op;
                assert_eq!(crate::popcount::zip(x, y, Op::And), want(|p, q| p & q));
                assert_eq!(crate::popcount::zip(x, y, Op::Or), want(|p, q| p | q));
                assert_eq!(crate::popcount::zip(x, y, Op::AndNot), want(|p, q| p & !q));
                let mut d = x.clone();
                simd::or_words(&mut d, y);
                let e: Vec<u64> = x.iter().zip(y.iter()).map(|(p, q)| p | q).collect();
                assert_eq!(d, e);
            }
        }
    }

    #[test]
    fn scans_match_their_specifications() {
        let mut seed = 3;
        let deltas: [u32; 256] =
            std::array::from_fn(|_| u32::from_le_bytes(bytes(4, &mut seed).try_into().unwrap()));
        for base in [0, -5, i32::MAX, i32::MIN] {
            let (mut got, mut want) = ([0i32; 256], [0i32; 256]);
            simd::prefix_sum_256(base, &deltas, &mut got);
            simd::prefix_sum_256_scalar(base, &deltas, &mut want);
            assert_eq!(got, want);
        }
        for n in 0..90 {
            let mut v = i32::MIN;
            let buf: Vec<i32> = bytes(n, &mut seed)
                .iter()
                .map(|&d| {
                    v = v.saturating_add(i32::from(d) * 1000);
                    v
                })
                .collect();
            let mut targets = vec![i32::MIN, i32::MAX, 0, -1];
            targets.extend(
                buf.iter()
                    .flat_map(|&x| [x, x.saturating_add(1), x.saturating_sub(1)]),
            );
            for t in targets {
                assert_eq!(
                    simd::find_next_geq(&buf, t),
                    simd::find_next_geq_scalar(&buf, t)
                );
                assert_eq!(
                    simd::count_less_than(&buf, t),
                    simd::count_less_than_scalar(&buf, t)
                );
                assert_eq!(
                    simd::find_next_geq_v1(&buf, t),
                    simd::find_next_geq_scalar(&buf, t)
                );
                if n >= 8 {
                    let c: &[i32; 8] = buf[..8].try_into().unwrap();
                    assert_eq!(simd::geq_mask8(c, t), simd::geq_mask8_scalar(c, t));
                }
            }
        }
    }

    #[test]
    fn every_half_float_widens_bit_for_bit() {
        let all: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
        for skew in [0, 2, 6] {
            let src = &all[skew..];
            let mut got = vec![0f32; src.len() / 2];
            let mut want = got.clone();
            simd::f16_le_to_f32(src, &mut got);
            simd::f16_le_to_f32_scalar(src, &mut want);
            let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got), bits(&want));
        }
    }
}
