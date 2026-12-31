//! lucene-store: Directory/IndexInput abstractions.

// Unit tests call `unsafe` entry points with pointers they own; the contract
// is stated once on each function, not repeated at every call.
#![cfg_attr(test, allow(clippy::undocumented_unsafe_blocks))]

pub mod alignment;
pub mod blob_directory;
pub mod byte_buffers_directory;
pub mod cached_blob_directory;
pub mod codec_util;
#[cfg(any(test, feature = "test-util"))]
pub mod crashing_directory;
pub mod data_input;
pub mod data_output;
pub mod directory;
pub mod error;
mod external_pager;
mod fetch_budget;
pub mod file_switch_directory;
pub mod fs_lock_factory;
pub mod index_output;
pub mod lock;
pub mod lock_wrappers;
pub mod nrt_caching_directory;
pub mod open_bundle;
pub mod page_cache;
mod page_disk;
pub mod paged_fs_directory;
#[cfg(target_os = "linux")]
pub mod paged_input;
pub mod rate_limiter;
pub mod read_advice;
pub mod read_failures;
pub mod staged_ranges;
pub mod store_registry;

pub use blob_directory::{BlobDirectory, BlobStore, InMemoryBlobStore};
pub use byte_buffers_directory::{zeroed_bytes, ByteBuffersDirectory};
pub use cached_blob_directory::{is_versioned_key, CachedBlobDirectory};
pub use data_input::{DataInput, SliceInput};
pub use data_output::{DataOutput, VecDataOutput};
pub use directory::{
    BaseDirectory, DeferredLocalInput, Directory, EstimatedWrites, ExternalBytes, FsDirectory,
    Input, MmapDirectory,
};
pub use error::{Error, Result};
pub use external_pager::{
    announce_in, is_external, list_ahead, register_external_pager, ExternalPager,
};
pub use file_switch_directory::FileSwitchDirectory;
pub use fs_lock_factory::{FsLockFactory, NativeFsLockFactory, SimpleFsLockFactory};
pub use index_output::{FsIndexOutput, IndexOutput, OutputSink};
pub use lock::{Lock, LockFactory, NoLockFactory, SingleInstanceLockFactory, VerifyingLockFactory};
pub use lock_wrappers::{LockValidatingDirectoryWrapper, SleepingLockWrapper};
pub use nrt_caching_directory::NrtCachingDirectory;
pub use page_cache::{
    demand_paging_available, PageCache, PageCacheConfig, PageCacheStats, PageCodec, PageDecoder,
    StoreProfile, UnitLayout,
};
pub use paged_fs_directory::{whole_file_bytes, PagedFsConfig, PagedFsDirectory};
pub use rate_limiter::{RateLimitedIndexOutput, RateLimiter, SimpleRateLimiter};
pub use store_registry::{
    register_store_type, register_store_wrapper, StoreProvider, StoreSettings, StoreSpec,
    StoreWrapper,
};

/// `IndexInput.prefetch` for readers that hold plain byte slices: announces
/// that each of `ranges` is about to be read, so the pages of a file read
/// by range ([`CachedBlobDirectory`]) are fetched together, in parallel,
/// instead of one round trip per page fault. Returns the first fetch error,
/// which a fault could only abort on. Slices of any other memory are left
/// alone, at the cost of one map lookup.
pub fn prefetch(ranges: &[&[u8]]) -> Result<()> {
    external_pager::announce(ranges);
    #[cfg(target_os = "linux")]
    return paged_input::prefetch(ranges);
    #[cfg(not(target_os = "linux"))]
    {
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use paged_input::PrefetchHold;

/// [`prefetch`], and keeps what it read in memory until the hold is dropped.
/// An [`ExternalPager`] keeps what it
/// likes.
#[cfg(target_os = "linux")]
pub fn prefetch_pinned(ranges: &[&[u8]]) -> Result<PrefetchHold> {
    external_pager::announce(ranges);
    paged_input::prefetch_pinned(ranges)
}

/// A no-op residency guard on platforms without demand-filled mappings.
#[cfg(not(target_os = "linux"))]
#[must_use]
pub struct PrefetchHold;

/// Returns a no-op hold on platforms without demand-filled mappings.
#[cfg(not(target_os = "linux"))]
pub fn prefetch_pinned(ranges: &[&[u8]]) -> Result<PrefetchHold> {
    external_pager::announce(ranges);
    Ok(PrefetchHold)
}

/// Starts reading `bytes` in ahead of a scan through them. A file read by
/// range fetches its pages as [`prefetch`] does; a mapped file is advised
/// `MADV_WILLNEED`, which reads the range in even where the mapping was
/// advised random access ([`Input::advise_random`]), so a sequential scan
/// keeps large reads. A hint only: heap memory and other platforms ignore
/// it.
pub fn read_ahead(bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if external_pager::resident(bytes).is_some() {
        external_pager::announce(&[bytes]);
        return;
    }
    #[cfg(target_os = "linux")]
    if paged_input::is_paged(bytes) {
        let _ = paged_input::prefetch(&[bytes]);
        return;
    }
    directory::advise_will_need(bytes);
}

/// Whether the first and last bytes of `bytes` are in memory now: always,
/// unless `bytes` lies in a demand-filled file whose pages holding them are
/// not resident ([`crate::paged_input`]).
pub fn is_resident(bytes: &[u8]) -> bool {
    if let Some(resident) = external_pager::resident(bytes) {
        return resident;
    }
    #[cfg(target_os = "linux")]
    return paged_input::is_resident(bytes);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = bytes;
        true
    }
}

/// Whether `bytes` lies in a file read by range that is not wholly in
/// memory now, whose reads a [`prefetch`] can batch. Readers ask before
/// doing extra work to find what to prefetch: a file whose every page is
/// resident reads like memory, and the work would be wasted.
pub fn is_prefetchable(bytes: &[u8]) -> bool {
    if let Some(resident) = external_pager::resident(bytes) {
        return !resident;
    }
    #[cfg(target_os = "linux")]
    return paged_input::may_fetch(bytes);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = bytes;
        false
    }
}
