//! Byte ranges of files a writer pushed ahead of any read, served to a
//! page fetch instead of a store request.
//!
//! A range is kept under the file's name and its stored length, so a name
//! reused for other content (a different length) is never served stale
//! bytes. A fetch is served only when one kept range covers all of it; a
//! partly covered fetch goes to the store. The total kept is bounded: the
//! oldest file's ranges go first when a new range does not fit.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::lock::lock_ignoring_poison;

/// The bytes kept by default across all files: 16 MiB.
pub const DEFAULT_STAGED_BYTES: u64 = 16 << 20;

#[derive(Default)]
struct File {
    stored_len: u64,
    /// Sorted by offset, none overlapping or touching.
    ranges: Vec<(u64, Vec<u8>)>,
}

#[derive(Default)]
struct Inner {
    files: HashMap<String, File>,
    /// File names, oldest first.
    order: VecDeque<String>,
    bytes: u64,
}

/// Pushed ranges of files, bounded in bytes. See the module docs.
pub struct StagedRanges {
    inner: Mutex<Inner>,
    budget: u64,
}

impl StagedRanges {
    /// A map keeping at most `budget` bytes.
    #[must_use]
    pub fn new(budget: u64) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            budget,
        }
    }

    /// Keeps `bytes` as the file `name`'s bytes from `offset`, the file being
    /// `stored_len` long. False, and nothing kept, when the range runs past
    /// the file, is empty, or is larger than the whole budget.
    pub fn stage(&self, name: &str, stored_len: u64, offset: u64, bytes: &[u8]) -> bool {
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if len == 0 || len > self.budget || offset.checked_add(len).is_none_or(|e| e > stored_len) {
            return false;
        }
        let mut inner = lock_ignoring_poison(&self.inner);
        // A file of another length is another file: its ranges go.
        if inner
            .files
            .get(name)
            .is_some_and(|f| f.stored_len != stored_len)
        {
            drop_file(&mut inner, name);
        }
        while inner.bytes.saturating_add(len) > self.budget {
            let Some(oldest) = inner.order.front().cloned() else {
                return false;
            };
            drop_file(&mut inner, &oldest);
        }
        if !inner.files.contains_key(name) {
            inner.order.push_back(name.to_owned());
            inner.files.insert(
                name.to_owned(),
                File {
                    stored_len,
                    ranges: Vec::new(),
                },
            );
        }
        let before = file_bytes(&inner.files[name]);
        let file = inner.files.get_mut(name).expect("inserted above");
        insert(&mut file.ranges, offset, bytes);
        let after = file_bytes(file);
        inner.bytes = inner.bytes.saturating_sub(before).saturating_add(after);
        true
    }

    /// Copies the file's bytes from `offset` into `out` and gives true when
    /// one kept range covers all of them and the file is `stored_len` long;
    /// otherwise copies nothing.
    pub fn read(&self, name: &str, stored_len: u64, offset: u64, out: &mut [u8]) -> bool {
        let inner = lock_ignoring_poison(&self.inner);
        let Some(file) = inner.files.get(name).filter(|f| f.stored_len == stored_len) else {
            return false;
        };
        let end = offset.saturating_add(u64::try_from(out.len()).unwrap_or(u64::MAX));
        for (start, data) in &file.ranges {
            let stop = start.saturating_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
            if *start <= offset && end <= stop {
                let from = usize::try_from(offset.saturating_sub(*start)).unwrap_or(usize::MAX);
                if let Some(src) = data.get(from..from.saturating_add(out.len())) {
                    out.copy_from_slice(src);
                    return true;
                }
            }
        }
        false
    }

    /// Whether one kept range covers `len` bytes of the file from `offset`.
    pub fn covers(&self, name: &str, stored_len: u64, offset: u64, len: usize) -> bool {
        let mut out = vec![0u8; len];
        self.read(name, stored_len, offset, &mut out)
    }

    /// Drops everything kept for `name`.
    pub fn forget(&self, name: &str) {
        drop_file(&mut lock_ignoring_poison(&self.inner), name);
    }

    /// The bytes kept now.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        lock_ignoring_poison(&self.inner).bytes
    }
}

fn file_bytes(file: &File) -> u64 {
    file.ranges
        .iter()
        .map(|(_, d)| u64::try_from(d.len()).unwrap_or(u64::MAX))
        .fold(0, u64::saturating_add)
}

fn drop_file(inner: &mut Inner, name: &str) {
    if let Some(file) = inner.files.remove(name) {
        inner.bytes = inner.bytes.saturating_sub(file_bytes(&file));
        inner.order.retain(|n| n != name);
    }
}

/// Adds `bytes` at `offset`, merging with every range it overlaps or touches
/// (the new bytes win where they overlap).
fn insert(ranges: &mut Vec<(u64, Vec<u8>)>, offset: u64, bytes: &[u8]) {
    let end = offset.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    let mut start = offset;
    let mut merged_end = end;
    let mut kept = Vec::with_capacity(ranges.len().saturating_add(1));
    let mut touching = Vec::new();
    for (s, d) in ranges.drain(..) {
        let e = s.saturating_add(u64::try_from(d.len()).unwrap_or(u64::MAX));
        if e < offset || s > end {
            kept.push((s, d));
        } else {
            start = start.min(s);
            merged_end = merged_end.max(e);
            touching.push((s, d));
        }
    }
    let total = usize::try_from(merged_end.saturating_sub(start)).unwrap_or(0);
    let mut data = vec![0u8; total];
    for (s, d) in &touching {
        let at = usize::try_from(s.saturating_sub(start)).unwrap_or(0);
        data[at..at.saturating_add(d.len())].copy_from_slice(d);
    }
    let at = usize::try_from(offset.saturating_sub(start)).unwrap_or(0);
    data[at..at.saturating_add(bytes.len())].copy_from_slice(bytes);
    kept.push((start, data));
    kept.sort_by_key(|(s, _)| *s);
    *ranges = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &StagedRanges, name: &str, len: u64, offset: u64, n: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; n];
        s.read(name, len, offset, &mut out).then_some(out)
    }

    #[test]
    fn a_fully_covered_read_is_served_and_a_partly_covered_one_is_not() {
        let s = StagedRanges::new(1 << 20);
        assert!(s.stage("f", 100, 10, &[7; 20]));
        assert_eq!(read(&s, "f", 100, 15, 10), Some(vec![7; 10]));
        assert_eq!(read(&s, "f", 100, 5, 10), None, "starts before the range");
        assert_eq!(read(&s, "f", 100, 25, 10), None, "runs past the range");
        assert_eq!(read(&s, "g", 100, 15, 10), None, "another file");
    }

    #[test]
    fn a_file_of_another_length_is_not_served_stale_bytes() {
        let s = StagedRanges::new(1 << 20);
        assert!(s.stage("f", 100, 0, &[1; 50]));
        assert_eq!(read(&s, "f", 99, 0, 10), None);
        assert!(s.stage("f", 99, 0, &[2; 50]));
        assert_eq!(
            read(&s, "f", 100, 0, 10),
            None,
            "the old length's ranges went"
        );
        assert_eq!(read(&s, "f", 99, 0, 10), Some(vec![2; 10]));
    }

    #[test]
    fn touching_ranges_merge_so_a_read_across_them_is_served() {
        let s = StagedRanges::new(1 << 20);
        assert!(s.stage("f", 100, 0, &[1; 10]));
        assert!(s.stage("f", 100, 10, &[2; 10]));
        let got = read(&s, "f", 100, 5, 10).expect("served");
        assert_eq!(&got[..5], &[1; 5]);
        assert_eq!(&got[5..], &[2; 5]);
        assert_eq!(s.bytes(), 20, "merged, not doubled");
    }

    #[test]
    fn a_range_that_cannot_belong_to_the_file_is_refused() {
        let s = StagedRanges::new(100);
        assert!(!s.stage("f", 100, 95, &[1; 10]), "runs past the end");
        assert!(!s.stage("f", 100, 0, &[]), "empty");
        assert!(!s.stage("f", 1000, 0, &[1; 101]), "larger than the budget");
        assert_eq!(s.bytes(), 0);
    }

    #[test]
    fn the_oldest_file_goes_first_when_the_budget_is_full() {
        let s = StagedRanges::new(100);
        assert!(s.stage("a", 1000, 0, &[1; 60]));
        assert!(s.stage("b", 1000, 0, &[2; 30]));
        assert!(s.stage("c", 1000, 0, &[3; 30]));
        assert!(s.bytes() <= 100);
        assert_eq!(read(&s, "a", 1000, 0, 10), None, "oldest went");
        assert_eq!(read(&s, "b", 1000, 0, 10), Some(vec![2; 10]));
        assert_eq!(read(&s, "c", 1000, 0, 10), Some(vec![3; 10]));
    }

    #[test]
    fn forgetting_a_file_frees_its_bytes() {
        let s = StagedRanges::new(100);
        assert!(s.stage("a", 1000, 0, &[1; 60]));
        s.forget("a");
        assert_eq!(s.bytes(), 0);
        assert_eq!(read(&s, "a", 1000, 0, 10), None);
    }
}
