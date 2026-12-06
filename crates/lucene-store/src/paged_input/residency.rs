//! Scoped admission for reads that must stay local after prefetch.

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use super::{prefetch_on, File, Pager};
use crate::directory::pages_resident;
use crate::Result;

#[derive(Default)]
pub(super) struct Holds {
    files: BTreeMap<usize, Hold>,
    bytes: u64,
}

struct Hold {
    references: usize,
    bytes: u64,
}

impl Holds {
    pub(super) fn contains(&self, base: usize) -> bool {
        self.files.contains_key(&base)
    }

    /// Room for at least one ordinary fault while wider searches hold pages.
    pub(super) fn required_resident_bytes(&self, largest_page: u64) -> u64 {
        if self.bytes == 0 {
            0
        } else {
            self.bytes.saturating_add(largest_page)
        }
    }

    fn acquire(&mut self, files: &[Arc<File>], budget: u64, largest_page: u64) -> Result<()> {
        let need = files
            .iter()
            .filter(|file| !self.contains(file.base))
            .fold(self.bytes, |bytes, file| bytes.saturating_add(charge(file)));
        if need.saturating_add(largest_page) > budget {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "pager hold needs {need} bytes plus {} bytes for faults within a {budget}-byte resident budget",
                    largest_page
                ),
            )
            .into());
        }
        for file in files {
            let hold = self.files.entry(file.base).or_insert_with(|| Hold {
                references: 0,
                bytes: charge(file),
            });
            hold.references = hold.references.saturating_add(1);
        }
        self.bytes = need;
        Ok(())
    }

    fn release(&mut self, files: &[Arc<File>]) {
        for file in files {
            if let std::collections::btree_map::Entry::Occupied(mut entry) =
                self.files.entry(file.base)
            {
                let hold = entry.get_mut();
                hold.references = hold.references.saturating_sub(1);
                if hold.references == 0 {
                    self.bytes = self.bytes.saturating_sub(entry.remove().bytes);
                }
            }
        }
    }
}

fn charge(file: &File) -> u64 {
    (file.pages as u64).saturating_mul(file.page as u64)
}

/// Keeps prefetched pages resident until it drops. Reservations for
/// overlapping requests share the charge for each underlying mapping.
#[must_use]
pub struct PrefetchHold {
    files: Vec<Arc<File>>,
}

impl Drop for PrefetchHold {
    fn drop(&mut self) {
        if let Some(file) = self.files.first() {
            let pager = file.pager;
            pager
                .holds
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .release(&self.files);
            pager.evict();
        }
    }
}

/// Prefetches and holds each of the demand-filled ranges until the
/// returned guard drops. A hold charges the whole underlying file to
/// keep admission conservative while other callers use the same mapping.
///
/// # Errors
///
/// The hold exceeds the resident budget, a range could not be prefetched,
/// or a concurrent fill left a requested range nonresident. Budget refusal
/// occurs before fetching any bytes.
pub fn prefetch_pinned(ranges: &[&[u8]]) -> Result<PrefetchHold> {
    let Some(pager) = Pager::started() else {
        return Ok(PrefetchHold { files: Vec::new() });
    };
    prefetch_pinned_on(pager, ranges)
}

pub(super) fn prefetch_pinned_on(pager: &Pager, ranges: &[&[u8]]) -> Result<PrefetchHold> {
    let ranges: Vec<_> = ranges
        .iter()
        .copied()
        .filter(|bytes| !bytes.is_empty())
        .collect();
    let mut files = Vec::new();
    {
        let registered = pager.files.read().unwrap_or_else(PoisonError::into_inner);
        for bytes in &ranges {
            let address = bytes.as_ptr() as usize;
            if let Some(file) = registered
                .range(..=address)
                .next_back()
                .and_then(|(_, file)| file.upgrade())
                .filter(|file| address.saturating_sub(file.base) < file.len)
            {
                files.push(file);
            }
        }
    }
    files.sort_unstable_by_key(|file| file.base);
    files.dedup_by_key(|file| file.base);
    if files.is_empty() {
        return Ok(PrefetchHold { files });
    }
    pager
        .holds
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .acquire(&files, pager.budget(), pager.largest_page())?;
    let hold = PrefetchHold { files };
    prefetch_on(pager, &ranges)?;

    for bytes in ranges {
        let address = bytes.as_ptr() as usize;
        let at = hold.files.partition_point(|file| file.base <= address);
        if let Some(file) = at.checked_sub(1).and_then(|i| hold.files.get(i)) {
            let offset = address.saturating_sub(file.base);
            if offset < file.len {
                check_range(file, bytes, offset)?;
            }
        }
    }
    Ok(hold)
}

fn check_range(file: &Arc<File>, bytes: &[u8], offset: usize) -> Result<()> {
    let bytes = &bytes[..bytes.len().min(file.len.saturating_sub(offset))];
    let first = offset.checked_div(file.page).unwrap_or(0);
    let last = offset
        .saturating_add(bytes.len().saturating_sub(1))
        .checked_div(file.page)
        .unwrap_or(0);
    let readable = || {
        file.unreadable[first..=last]
            .iter()
            .all(|page| !page.load(Ordering::Acquire))
    };
    let unavailable = || {
        io::Error::new(
            io::ErrorKind::WouldBlock,
            "a requested pager range could not be made resident",
        )
    };

    // A read failure is recorded before its replacement page is copied.
    // Check presence first, then check for failures before returning.
    let local = pages_resident(bytes);
    file.check()?;
    if !readable() {
        return Err(unavailable().into());
    }
    if local {
        return Ok(());
    }

    // A concurrent install can leave the logical bit set after an older
    // eviction physically dropped the page. The hold has drained those
    // evictions. Refill only the missing ranges still marked live so
    // installing them preserves the existing reservation.
    let mut repair = Vec::new();
    for page in first..=last {
        let start = page.saturating_mul(file.page);
        let lo = start.saturating_sub(offset);
        let hi = start
            .saturating_add(file.page)
            .saturating_sub(offset)
            .min(bytes.len());
        if !pages_resident(&bytes[lo..hi]) {
            if !file.live[page].load(Ordering::Acquire)
                || file.inflight[page].load(Ordering::Acquire)
            {
                return Err(unavailable().into());
            }
            repair.push(page as u64);
        }
    }
    file.fill(&repair)?;
    let local = pages_resident(bytes);
    file.check()?;
    if !local || !readable() {
        return Err(unavailable().into());
    }
    Ok(())
}
