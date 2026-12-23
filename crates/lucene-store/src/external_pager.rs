//! A pager of the program's own, for files whose slices lie in memory that
//! it fills when they are touched, as [`crate::CachedBlobDirectory`]'s do in
//! this crate's.
//!
//! Readers hold plain slices, and announce what they are about to read
//! ([`crate::prefetch`], [`crate::read_ahead`]) or ask whether it is there
//! ([`crate::is_resident`], [`crate::is_prefetchable`]). With a pager
//! registered those calls ask it too, by address. Without one they cost one
//! load more.

use std::sync::OnceLock;

/// See the module documentation. Its methods are called for slices of any
/// memory, on any thread, several times a search: they must be quick to say
/// that a slice is not the pager's.
pub trait ExternalPager: Send + Sync {
    /// Whether all of `bytes` is in memory now; `None` if it is not in memory
    /// that this pager fills.
    fn resident(&self, bytes: &[u8]) -> Option<bool>;

    /// Starts reading what is missing of those of `ranges` that are in this
    /// pager's memory, most often all of one file. It need not wait for it:
    /// whoever touches a page does. What fails is found out where the pager
    /// tells it.
    fn announce(&self, ranges: &[&[u8]]);

    /// [`Self::announce`] for `ranges` (offset, length) of `file`, which lies
    /// in this pager's memory. Whether all of them were there: who asks a
    /// moment later need not again.
    fn announce_in(&self, file: &[u8], ranges: &[(usize, usize)]) -> bool {
        let of_file = |&(at, len): &(usize, usize)| file.get(at..at.checked_add(len)?);
        let slices: Vec<&[u8]> = ranges.iter().filter_map(of_file).collect();
        self.announce(&slices);
        false
    }

    /// How many bytes of a posting list a search announces at most. By
    /// default its first, and with it the page that is on.
    fn list_ahead(&self) -> usize {
        1
    }
}

static PAGER: OnceLock<Box<dyn ExternalPager>> = OnceLock::new();

/// Asks `pager` from now on, as long as the process lives. There is one:
/// `false`, and nothing changes, if there was one before.
pub fn register_external_pager(pager: Box<dyn ExternalPager>) -> bool {
    PAGER.set(pager).is_ok()
}

/// Whether `file` is in the memory of an [`ExternalPager`].
pub fn is_external(file: &[u8]) -> bool {
    // Of its first byte: the pager need not look at all of its pages.
    file.get(..1).and_then(resident).is_some()
}

/// Announces `ranges` (offset, length) of `file` to the
/// [`ExternalPager`] whose memory that is in, and returns whether all of
/// them were there. `None`, and nothing happens, for any other file: that is
/// what [`crate::prefetch`] is for.
pub fn announce_in(file: &[u8], ranges: &[(usize, usize)]) -> Option<bool> {
    let pager = PAGER.get().filter(|_| is_external(file))?;
    Some(pager.announce_in(file, ranges))
}

/// How many bytes to announce of a list in `file`: one, but for a file in an
/// [`ExternalPager`]'s memory its [`ExternalPager::list_ahead`].
pub fn list_ahead(file: &[u8]) -> usize {
    let theirs = PAGER.get().filter(|_| is_external(file));
    theirs.map_or(1, |pager| pager.list_ahead())
}

/// As [`ExternalPager::resident`] of the one registered.
#[inline]
pub(crate) fn resident(bytes: &[u8]) -> Option<bool> {
    PAGER.get().and_then(|pager| pager.resident(bytes))
}

/// As [`ExternalPager::announce`] of the one registered.
#[inline]
pub(crate) fn announce(ranges: &[&[u8]]) {
    if let Some(pager) = PAGER.get() {
        pager.announce(ranges);
    }
}
