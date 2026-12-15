//! Compare registry contention on the real memory scopes without the JVM or HTTP.
#[path = "../../../../crates/lucene-ffi/src/memory/scopes.rs"]
mod scopes;

use lucene_util::memory;

use memory::Scope;
use scopes::Registry;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Barrier;
use std::time::Instant;

fn trial<const N: usize>(threads: usize) -> f64 {
    let registry = Registry::<N>::new();
    let tokens = AtomicI64::new(0);
    let gate = Barrier::new(threads + 1);
    let count = 131_072;
    let elapsed = std::thread::scope(|workers| {
        for _ in 0..threads {
            workers.spawn(|| {
                gate.wait();
                for _ in 0..count / threads {
                    let token = tokens.fetch_add(1, Ordering::Relaxed);
                    let scope = Scope::new("accelerated_search", 0, None);
                    registry.register(token, &scope);
                    let entered = memory::enter(scope);
                    if token & 63 == 0 {
                        let found = registry.lookup(token).unwrap();
                        assert!(std::sync::Arc::ptr_eq(&found, entered.scope()));
                    }
                    drop(entered);
                    registry.remove(token);
                }
                gate.wait();
            });
        }
        gate.wait();
        let start = Instant::now();
        gate.wait();
        start.elapsed()
    });
    assert_eq!(tokens.into_inner(), count as i64);
    elapsed.as_nanos() as f64 / count as f64
}

fn main() {
    println!("threads,round,one_lock_ns,striped_ns");
    for threads in [1, 8, 32, 64] {
        for round in 0..8 {
            let (one, striped) = if round % 2 == 0 {
                (trial::<1>(threads), trial::<32>(threads))
            } else {
                let striped = trial::<32>(threads);
                (trial::<1>(threads), striped)
            };
            if round > 0 {
                println!("{threads},{round},{one:.2},{striped:.2}");
            }
        }
    }
}
