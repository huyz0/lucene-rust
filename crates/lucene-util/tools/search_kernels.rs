//! Isolated x86-64 fetch and filtering experiments. Run with rustc -O.
//! No production dependency. AVX2 and scalar timings share one binary.
#![cfg(target_arch = "x86_64")]
use std::{arch::x86_64::*, hint::black_box as bb, time::Instant};

fn time(name: &str, n: u32, mut f: impl FnMut() -> usize) {
    let expected = f();
    let mut ns = Vec::new();
    for i in 0..9 {
        let t = Instant::now();
        for _ in 0..n {
            assert_eq!(bb(f()), expected);
        }
        if i > 1 {
            ns.push(t.elapsed().as_nanos() / u128::from(n));
        }
    }
    ns.sort();
    println!("{name},{},{},{},{}", ns[3], ns[0], ns[6], expected);
}

fn ranges(a: &[i32], mask: &[u8], lo: i32, hi: i32) -> usize {
    a.iter()
        .zip(mask)
        .map(|(&x, &m)| usize::from((lo <= x) & (x < hi) & (m != 0)))
        .sum()
}

// SAFETY: caller checks AVX2 and passes one 0/1 visibility byte per element.
#[target_feature(enable = "avx2")]
unsafe fn vector_range(a: &[i32], mask: &[u8], lo: i32, hi: i32) -> usize {
    assert_eq!(a.len(), mask.len());
    let mut sum = _mm256_setzero_si256();
    let mut i = 0;
    while a.len() - i >= 8 {
        // SAFETY: both slices have eight elements left. Unaligned loads.
        let (v, m) = unsafe {
            (
                _mm256_loadu_si256(a.as_ptr().add(i).cast()),
                _mm_loadl_epi64(mask.as_ptr().add(i).cast()),
            )
        };
        let keep = _mm256_andnot_si256(
            _mm256_cmpgt_epi32(_mm256_set1_epi32(lo), v),
            _mm256_cmpgt_epi32(_mm256_set1_epi32(hi), v),
        );
        sum = _mm256_add_epi32(sum, _mm256_and_si256(keep, _mm256_cvtepu8_epi32(m)));
        i += 8;
    }
    let mut lanes = [0u32; 8];
    // SAFETY: all 32 bytes belong to lanes.
    unsafe { _mm256_storeu_si256(lanes.as_mut_ptr().cast(), sum) };
    lanes.iter().sum::<u32>() as usize + ranges(&a[i..], &mask[i..], lo, hi)
}

// Flags the bytes that must be escaped in an already validated UTF-8 value.
fn special(c: u8) -> bool {
    c < 32 || c == b'"' || c == b'\\'
}
fn escape(c: u8, b: &mut Vec<u8>) {
    b.push(b'\\');
    if c < 32 {
        let hex = b"0123456789abcdef";
        b.extend_from_slice(b"u00");
        b.push(hex[(c >> 4) as usize]);
        b.push(hex[(c & 15) as usize]);
    } else {
        b.push(c)
    }
}
#[target_feature(enable = "avx2")]
unsafe fn flags(p: &[u8]) -> u32 {
    assert!(p.len() >= 32);
    // SAFETY: checked the 32 byte span. No alignment is required.
    let v = unsafe { _mm256_loadu_si256(p.as_ptr().cast()) };
    let ctl = _mm256_cmpeq_epi8(_mm256_min_epu8(v, _mm256_set1_epi8(31)), v);
    let quote = _mm256_cmpeq_epi8(v, _mm256_set1_epi8(34));
    let slash = _mm256_cmpeq_epi8(v, _mm256_set1_epi8(92));
    _mm256_movemask_epi8(_mm256_or_si256(ctl, _mm256_or_si256(quote, slash))) as u32
}
fn encode<const SIMD: bool, const WRITE: bool>(p: &[u8], b: &mut Vec<u8>) -> usize {
    b.clear();
    let mut last = 0;
    let mut n = 0;
    let mut emit = |i: usize| {
        n += 1;
        if WRITE {
            b.extend_from_slice(&p[last..i]);
            escape(p[i], b);
            last = i + 1;
        }
    };
    let mut i = 0;
    if SIMD && is_x86_feature_detected!("avx2") {
        while p.len() - i >= 32 {
            // SAFETY: CPU feature checked above.
            let mut bits = unsafe { flags(&p[i..]) };
            while bits != 0 {
                emit(i + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
            i += 32;
        }
    }
    for (k, &c) in p[i..].iter().enumerate() {
        if special(c) {
            emit(i + k)
        }
    }
    if WRITE {
        b.extend_from_slice(&p[last..]);
        bb(&*b);
        b.len()
    } else {
        n
    }
}
fn copy<const RAW: bool>(src: &[u8], dst: &mut [u8]) -> usize {
    assert_eq!(src.len(), dst.len());
    if RAW {
        // SAFETY: Rust's exclusive destination borrow prevents overlap, lengths match.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), src.len()) }
    } else {
        dst.copy_from_slice(src)
    }
    bb(&*dst);
    dst.len()
}
fn main() {
    assert!(is_x86_feature_detected!("avx2"));
    println!("case,median_ns,min_ns,max_ns,check");
    let v: Vec<i32> = (0..65539i32)
        .map(|i| i.wrapping_mul(7919) % 65536)
        .collect();
    for pct in [1, 10, 100] {
        let m: Vec<u8> = (0..v.len())
            .map(|i| u8::from((i * 53) % 100 < pct))
            .collect();
        for (lo, hi) in [(32000, 32032), (8192, 40960), (i32::MIN, i32::MAX)] {
            for k in (0..70).chain([v.len()]) {
                // SAFETY: AVX2 checked at process start, masks are 0/1.
                assert_eq!(ranges(&v[..k], &m[..k], lo, hi), unsafe {
                    vector_range(&v[..k], &m[..k], lo, hi)
                });
            }
            time(&format!("range_{pct}_{hi}_auto"), 500, || {
                ranges(bb(&v), bb(&m), bb(lo), bb(hi))
            });
            // SAFETY: AVX2 checked at process start, masks are 0/1.
            time(&format!("range_{pct}_{hi}_avx2"), 500, || unsafe {
                vector_range(bb(&v), bb(&m), bb(lo), bb(hi))
            });
        }
    }
    for (name, p) in [
        ("short", "a".repeat(13)),
        ("plain", "a".repeat(1024)),
        ("utf8", "\u{96ea}x".repeat(256)),
        ("escape", "a\"bc\\def\tghij".repeat(79)),
    ] {
        let p = p.as_bytes();
        let mut a = Vec::new();
        let mut b = Vec::new();
        for k in 0..=p.len() {
            encode::<false, true>(&p[..k], &mut a);
            encode::<true, true>(&p[..k], &mut b);
            assert_eq!(a, b);
        }
        time(&format!("{name}_scan_scalar"), 15000, || {
            encode::<false, false>(bb(p), &mut a)
        });
        time(&format!("{name}_scan_avx2"), 15000, || {
            encode::<true, false>(bb(p), &mut a)
        });
        time(&format!("{name}_escape_scalar"), 15000, || {
            encode::<false, true>(bb(p), &mut a)
        });
        time(&format!("{name}_escape_avx2"), 15000, || {
            encode::<true, true>(bb(p), &mut a)
        });
    }
    let src = vec![12u8; 32768];
    let mut dest = vec![0; 32768];
    time("copy_safe", 10000, || {
        copy::<false>(bb(&src), bb(&mut dest))
    });
    assert_eq!(src, dest);
    dest.fill(0);
    time("copy_raw", 10000, || copy::<true>(bb(&src), bb(&mut dest)));
    assert_eq!(src, dest);
}
