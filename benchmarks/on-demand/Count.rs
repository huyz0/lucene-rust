//! Separate executable so allocation counting never affects latency samples.
use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[path = "Replay.rs"]
mod replay;

struct Count;
static REQUESTS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static INNER: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn record(size: usize) {
    REQUESTS.fetch_add(1, Relaxed);
    BYTES.fetch_add(size as u64, Relaxed);
}

// SAFETY: Same pointers, sizes, layouts and lifetimes as the underlying allocator.
// Accounting uses atomics only and never allocates.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { INNER.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { INNER.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { INNER.realloc(p, layout, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { INNER.dealloc(p, layout) }
    }
}

#[global_allocator]
static ALLOC: Count = Count;

fn main() {
    replay::run(
        || (REQUESTS.load(Relaxed), BYTES.load(Relaxed)),
        |(n, b), count| {
            eprintln!(
                "{} {} {}",
                count,
                REQUESTS.load(Relaxed) - n,
                BYTES.load(Relaxed) - b
            );
        },
    );
}
