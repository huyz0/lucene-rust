//! The memory a [`ByteBuffersDirectory`] file costs while it is written and
//! published: a sized output holds the file's length once, where a growing
//! output transiently holds a grown buffer and its published copy.
//!
//! Its own test binary because it installs a counting global allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use lucene_store::{ByteBuffersDirectory, DataOutput, Directory};

/// Counts this thread's live and peak bytes while `TRACKING` is on.
struct Counting;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn track(delta: isize) {
    // `try_with`: the allocator also runs while thread locals are torn down.
    let on = TRACKING.try_with(Cell::get).unwrap_or(false);
    if !on {
        return;
    }
    let _ = LIVE.try_with(|live| {
        let now = live.get().saturating_add(delta);
        live.set(now);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
}

// SAFETY: every call forwards to `System` with the caller's own arguments;
// the counting touches only thread locals and never allocates.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        track(0isize.saturating_add_unsigned(layout.size()));
        // SAFETY: the caller's contract for `alloc` is passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        track(0isize.saturating_add_unsigned(layout.size()));
        // SAFETY: as `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        track(0isize.saturating_sub_unsigned(layout.size()));
        // SAFETY: `ptr` came from `System` with `layout`, as the caller promises.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // Counted as the new block arriving before the old one leaves: a
        // realloc that cannot grow in place holds both while it copies.
        track(0isize.saturating_add_unsigned(new_size));
        // SAFETY: the caller's contract for `realloc` is passed on unchanged.
        let moved = unsafe { System.realloc(ptr, layout, new_size) };
        track(0isize.saturating_sub_unsigned(layout.size()));
        moved
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Peak bytes this thread allocated beyond what it held at the start, while
/// `f` ran.
fn peak_of(f: impl FnOnce()) -> usize {
    LIVE.with(|l| l.set(0));
    PEAK.with(|p| p.set(0));
    TRACKING.with(|t| t.set(true));
    f();
    TRACKING.with(|t| t.set(false));
    PEAK.with(Cell::get).max(0) as usize
}

const LEN: usize = 8 << 20;
/// Bookkeeping beside the file's bytes: names, entries, one output.
const SLACK: usize = 64 << 10;

/// Writes `LEN` bytes in 1 MiB pieces, as a restore streams a blob.
fn fill(out: &mut lucene_store::FsIndexOutput) {
    let piece = vec![7u8; 1 << 20];
    for _ in 0..LEN.div_ceil(piece.len()) {
        out.write_bytes(&piece);
    }
}

#[test]
fn a_sized_file_costs_its_length_once() {
    let dir = std::sync::Arc::new(ByteBuffersDirectory::new());
    let piece_bytes = 1 << 20;
    let peak = peak_of(|| {
        // Through the `Arc`'s own `Directory` impl, as a caller holding the
        // directory behind a pointer reaches it.
        let shared: &dyn Directory = &dir;
        let mut out = shared.create_output_sized("_0.fdt", LEN as u64).unwrap();
        fill(&mut out);
        out.close().unwrap();
    });
    assert!(
        peak <= LEN.saturating_add(piece_bytes).saturating_add(SLACK),
        "a sized file of {LEN} bytes peaked at {peak} bytes"
    );
    assert_eq!(dir.file_length("_0.fdt").unwrap(), LEN as u64);
}

#[test]
fn a_growing_file_costs_more_than_twice_its_length() {
    // What the sized output is for: the unsized form grows a buffer and
    // copies it into the published bytes, both alive at once.
    let dir = ByteBuffersDirectory::new();
    let peak = peak_of(|| {
        let mut out = dir.create_output("_0.fdt").unwrap();
        fill(&mut out);
        out.close().unwrap();
    });
    assert!(
        peak >= 2 * LEN,
        "a growing file peaked at only {peak} bytes"
    );
}
