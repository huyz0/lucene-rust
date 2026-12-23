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

    /// Starts reading what is missing of `bytes`, if it is in this pager's
    /// memory. It need not wait for it: whoever touches a page does. What
    /// fails is found out where the pager tells it.
    fn announce(&self, bytes: &[u8]);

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

/// How many bytes to announce of a list in `file`: one, but for a file in an
/// [`ExternalPager`]'s memory its [`ExternalPager::list_ahead`].
pub fn list_ahead(file: &[u8]) -> usize {
    let theirs = PAGER.get().filter(|pager| pager.resident(file).is_some());
    theirs.map_or(1, |pager| pager.list_ahead())
}

/// As [`ExternalPager::resident`] of the one registered.
#[inline]
pub(crate) fn resident(bytes: &[u8]) -> Option<bool> {
    PAGER.get().and_then(|pager| pager.resident(bytes))
}

/// As [`ExternalPager::announce`] of the one registered, for each of
/// `ranges`.
#[inline]
pub(crate) fn announce(ranges: &[&[u8]]) {
    if let Some(pager) = PAGER.get() {
        ranges.iter().for_each(|range| pager.announce(range));
    }
}
