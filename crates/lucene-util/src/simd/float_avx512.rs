//! AVX-512 float similarity kernels: the AVX2 kernels' layout at 16 lanes,
//! as `PanamaVectorUtilSupport` runs on a CPU whose preferred species is 512
//! bits. Each matches its `_spec` at 16 lanes bit for bit. Callers run them
//! only where `cpu::level` found AVX-512 (`super::float_lanes`).

use std::arch::x86_64::*;

/// Sixteen lanes per register.
const LANES: usize = 16;

/// `reduceLanes(ADD)` of one 16-lane register, in registers: the high 256
/// bits added onto the low (`v[j] + v[j + 8]`), then `fold8`.
#[inline(always)]
fn fold_lanes(v: __m512) -> f32 {
    // SAFETY: only reached from the `avx512f` kernels below, on a CPU
    // `cpu::level` found AVX-512 on.
    unsafe {
        let hi = _mm256_castpd_ps(_mm512_extractf64x4_pd::<1>(_mm512_castps_pd(v)));
        super::fold8_m256(_mm256_add_ps(_mm512_castps512_ps256(v), hi))
    }
}

/// `fold_groups(.., 16, 4)`: `(a0 + a1) + (a2 + a3)` lane by lane.
#[inline(always)]
fn fold4(acc: &[__m512; 4]) -> f32 {
    // SAFETY: as in `fold_lanes`.
    fold_lanes(unsafe {
        _mm512_add_ps(_mm512_add_ps(acc[0], acc[1]), _mm512_add_ps(acc[2], acc[3]))
    })
}

/// `fold_groups(.., 16, 2)`.
#[inline(always)]
fn fold2(acc: &[__m512; 2]) -> f32 {
    // SAFETY: as in `fold_lanes`.
    fold_lanes(unsafe { _mm512_add_ps(acc[0], acc[1]) })
}

/// `super::dot_f32_spec(a, b, 16)`.
///
/// # Safety
/// The CPU must have AVX-512F.
#[target_feature(enable = "avx512f")]
pub(super) unsafe fn dot_f32(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let mut acc = [_mm512_setzero_ps(); 4];
    let mut i = 0;
    while i + 4 * LANES <= n {
        for (k, slot) in acc.iter_mut().enumerate() {
            // SAFETY: the loop guard keeps `i + 16 * k + 16 <= n`, inside both slices.
            let (x, y) = unsafe {
                (
                    _mm512_loadu_ps(pa.add(i + LANES * k)),
                    _mm512_loadu_ps(pb.add(i + LANES * k)),
                )
            };
            *slot = _mm512_fmadd_ps(x, y, *slot);
        }
        i += 4 * LANES;
    }
    while i + LANES <= n {
        // SAFETY: the guard keeps `i + 16 <= n`, inside both slices.
        let (x, y) = unsafe { (_mm512_loadu_ps(pa.add(i)), _mm512_loadu_ps(pb.add(i))) };
        acc[0] = _mm512_fmadd_ps(x, y, acc[0]);
        i += LANES;
    }
    let mut sum = fold4(&acc);
    while i < n {
        sum = a[i].mul_add(b[i], sum);
        i += 1;
    }
    sum
}

/// `super::square_distance_f32_spec(a, b, 16)`.
///
/// # Safety
/// The CPU must have AVX-512F.
#[target_feature(enable = "avx512f")]
pub(super) unsafe fn square_distance_f32(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let mut acc = [_mm512_setzero_ps(); 4];
    let mut i = 0;
    while i + 4 * LANES <= n {
        for (k, slot) in acc.iter_mut().enumerate() {
            // SAFETY: the loop guard keeps `i + 16 * k + 16 <= n`, inside both slices.
            let d = unsafe {
                _mm512_sub_ps(
                    _mm512_loadu_ps(pa.add(i + LANES * k)),
                    _mm512_loadu_ps(pb.add(i + LANES * k)),
                )
            };
            *slot = _mm512_fmadd_ps(d, d, *slot);
        }
        i += 4 * LANES;
    }
    while i + LANES <= n {
        // SAFETY: the guard keeps `i + 16 <= n`, inside both slices.
        let d = unsafe { _mm512_sub_ps(_mm512_loadu_ps(pa.add(i)), _mm512_loadu_ps(pb.add(i))) };
        acc[0] = _mm512_fmadd_ps(d, d, acc[0]);
        i += LANES;
    }
    let mut sum = fold4(&acc);
    while i < n {
        let d = a[i] - b[i];
        sum = d.mul_add(d, sum);
        i += 1;
    }
    sum
}

/// The first and third sums of `super::cosine_parts_f32_spec(a, b, 16)`.
///
/// # Safety
/// The CPU must have AVX-512F.
#[target_feature(enable = "avx512f")]
pub(super) unsafe fn dot_and_norm_f32(a: &[f32], b: &[f32]) -> (f32, f32) {
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let mut s = [_mm512_setzero_ps(); 2];
    let mut n2 = [_mm512_setzero_ps(); 2];
    let mut i = 0;
    while i + 2 * LANES <= n {
        for k in 0..2 {
            // SAFETY: the guard keeps `i + 32 <= n`, inside both slices.
            let (x, y) = unsafe {
                (
                    _mm512_loadu_ps(pa.add(i + LANES * k)),
                    _mm512_loadu_ps(pb.add(i + LANES * k)),
                )
            };
            s[k] = _mm512_fmadd_ps(x, y, s[k]);
            n2[k] = _mm512_fmadd_ps(y, y, n2[k]);
        }
        i += 2 * LANES;
    }
    let mut sum = fold2(&s);
    let mut norm2 = fold2(&n2);
    while i < n {
        let (x, y) = (a[i], b[i]);
        sum = x.mul_add(y, sum);
        norm2 = y.mul_add(y, norm2);
        i += 1;
    }
    (sum, norm2)
}

/// `super::cosine_parts_f32_spec(a, b, 16)`.
///
/// # Safety
/// The CPU must have AVX-512F.
#[target_feature(enable = "avx512f")]
pub(super) unsafe fn cosine_parts_f32(a: &[f32], b: &[f32]) -> (f32, f32, f32) {
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let mut s = [_mm512_setzero_ps(); 2];
    let mut n1 = [_mm512_setzero_ps(); 2];
    let mut n2 = [_mm512_setzero_ps(); 2];
    let mut i = 0;
    while i + 2 * LANES <= n {
        for k in 0..2 {
            // SAFETY: the guard keeps `i + 32 <= n`, inside both slices.
            let (x, y) = unsafe {
                (
                    _mm512_loadu_ps(pa.add(i + LANES * k)),
                    _mm512_loadu_ps(pb.add(i + LANES * k)),
                )
            };
            s[k] = _mm512_fmadd_ps(x, y, s[k]);
            n1[k] = _mm512_fmadd_ps(x, x, n1[k]);
            n2[k] = _mm512_fmadd_ps(y, y, n2[k]);
        }
        i += 2 * LANES;
    }
    let (mut sum, mut norm1, mut norm2) = (fold2(&s), fold2(&n1), fold2(&n2));
    while i < n {
        let (x, y) = (a[i], b[i]);
        sum = x.mul_add(y, sum);
        norm1 = x.mul_add(x, norm1);
        norm2 = y.mul_add(y, norm2);
        i += 1;
    }
    (sum, norm1, norm2)
}
