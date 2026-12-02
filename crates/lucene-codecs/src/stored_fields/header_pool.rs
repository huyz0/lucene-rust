//! The two arrays of a stored-fields chunk header, kept per thread between
//! reads: a search reads one document a hit, each from a chunk whose header
//! holds a field count and an offset for every one of its (up to 4,096)
//! documents, so allocating both arrays each time costs about 14 KB a hit.

use std::cell::RefCell;

use super::ChunkHeader;

/// Arrays a thread keeps: a chunk header holds two.
const KEPT: usize = 4;

/// The longest array worth keeping (a `Mode::HighData` chunk has at most
/// 4,096 documents); a longer one, from a test codec, is dropped.
const KEPT_LEN: usize = 8192;

thread_local! {
    static POOL: RefCell<Vec<Vec<i64>>> = const { RefCell::new(Vec::new()) };
}

/// An empty array with room for `capacity` values, from the pool when it
/// holds one.
pub(super) fn take(capacity: usize) -> Vec<i64> {
    let mut v = POOL
        .with(|pool| pool.borrow_mut().pop())
        .unwrap_or_default();
    v.clear();
    v.reserve(capacity);
    v
}

fn give(v: Vec<i64>) {
    if v.capacity() == 0 || v.capacity() > KEPT_LEN {
        return;
    }
    // A pool torn down with its thread just drops the array.
    let _ = POOL.try_with(|pool| {
        let mut pool = pool.borrow_mut();
        if pool.len() < KEPT {
            pool.push(v);
        }
    });
}

impl Drop for ChunkHeader {
    fn drop(&mut self) {
        give(std::mem::take(&mut self.num_stored_fields));
        give(std::mem::take(&mut self.offsets));
    }
}
