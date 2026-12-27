//! Measure the ARM64 wildcard block filter against its scalar specification.
//! Run with `cargo bench -p lucene-util --bench wildcard_literals`.

use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_literal<const N: usize>(c: &mut Criterion, tail: [u8; N]) {
    let mut group = c.benchmark_group(format!("literal{N}"));
    for (len, at, label) in [
        (15, None, "short"),
        (35, None, "miss35"),
        (128, None, "miss128"),
        (256, None, "miss256"),
        (128, Some(0), "first"),
        (128, Some(121), "late"),
    ] {
        let mut bytes: Vec<_> = b"tatertot".iter().copied().cycle().take(len).collect();
        if let Some(start) = at {
            bytes[start..][..N].copy_from_slice(&tail);
        }
        let scalar = |bytes: &[u8], tail: [u8; N]| bytes.windows(N).any(|w| w == tail);
        assert_eq!(scalar(&bytes, tail), at.is_some());
        #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
        {
            use lucene_util::simd::byte_range::contains_literal;
            assert_eq!(contains_literal(&bytes, tail), at.is_some());
            group.bench_function(label, |b| {
                b.iter(|| contains_literal(black_box(&bytes), black_box(tail)))
            });
        }
        group.bench_function(format!("{label}_scalar"), |b| {
            b.iter(|| scalar(black_box(&bytes), black_box(tail)))
        });
    }
    group.finish();
}

fn wildcard_literals(c: &mut Criterion) {
    bench_literal(c, *b"in");
    bench_literal(c, *b"tain");
}

criterion_group!(benches, wildcard_literals);
criterion_main!(benches);
