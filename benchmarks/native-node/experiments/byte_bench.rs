//! Standalone benchmark. Compile from the checkout root with rustc -O -Ctarget-cpu=x86-64-v3.
#[path = "../../../crates/lucene-util/src/simd/byte_range.rs"]
mod byte_range;
use std::{hint::black_box, time::Instant};

fn main() {
    let bytes: Vec<_> = (0..1024).map(|i| (i * 7919) as u8).collect();
    let docs: Vec<_> = (0..1024).collect();
    println!("bytes,hi,operation,ns");
    for len in [17, 32, 128, 511, 1024] {
        for hi in [2, 127, 253] {
            let run = |op: usize| {
                let b = black_box(&bytes[..len]);
                let ids = black_box(&docs[..len]);
                let high = black_box(hi);
                let mut total = 0usize;
                let mut emit = |id: i32| {
                    if id % 7 != 0 {
                        total += id as usize;
                    }
                };
                match op {
                    0 => return b.iter().filter(|&&v| 1 <= v && v <= high).count(),
                    1 => return byte_range::count(b, 1, high),
                    2 => {
                        for (&id, &v) in ids.iter().zip(b) {
                            if 1 <= v && v <= high {
                                emit(id);
                            }
                        }
                    }
                    _ => byte_range::visit(ids, b, 1, high, false, emit),
                }
                total
            };
            assert_eq!(run(0), run(1));
            assert_eq!(run(2), run(3));
            for rep in 0..5 {
                for i in 0..4 {
                    let op = (rep + i) % 4;
                    let t = Instant::now();
                    for _ in 0..50000 {
                        black_box(run(op));
                    }
                    let ns = t.elapsed().as_nanos() as f64 / 50000.0;
                    println!("{len},{hi},{op},{ns:.2}");
                }
            }
        }
    }
}
