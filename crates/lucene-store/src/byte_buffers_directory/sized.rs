//! A [`ByteBuffersDirectory`](super::ByteBuffersDirectory) file whose length
//! is known before it is written: one allocation of that length, filled in
//! place and published as it is. [`SizedFile`] hands the allocation out
//! whole, for a caller that fills it in pieces; [`SizedSink`] fills it in
//! order, behind an output.

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::index_output::OutputSink;

/// Hands a file's bytes to its directory.
pub(super) type PublishShared = Box<dyn FnOnce(Arc<[u8]>) + Send>;

/// A file of a known length, listed in its directory and unreadable until
/// [`SizedFile::publish`]: what
/// [`Directory::create_sized_file`](crate::Directory::create_sized_file)
/// returns. Its bytes start zeroed and are written in place through
/// [`SizedFile::bytes_mut`], in any order and from any number of threads
/// (split the slice). Dropped unpublished, the file stays listed and
/// unreadable, as a file whose output failed does, until it is deleted.
pub struct SizedFile {
    name: String,
    bytes: Arc<[u8]>,
    publish: Option<PublishShared>,
}

impl std::fmt::Debug for SizedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SizedFile({}, {} bytes)", self.name, self.bytes.len())
    }
}

impl SizedFile {
    /// The file `name` of exactly `len` zero bytes.
    pub(super) fn new(name: &str, len: usize, publish: PublishShared) -> Self {
        Self {
            name: name.to_string(),
            bytes: zeroed(len),
            publish: Some(publish),
        }
    }

    /// The file's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file's bytes, to be written in place. The allocation is never
    /// shared before it is published, so this is always the whole file.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        self.name_and_bytes_mut().1
    }

    /// The file's name, and its bytes to be written in place: both at once,
    /// for a caller that hands out pieces of the bytes under the name.
    pub fn name_and_bytes_mut(&mut self) -> (&str, &mut [u8]) {
        let bytes = Arc::get_mut(&mut self.bytes).unwrap_or_default();
        (&self.name, bytes)
    }

    /// Makes the file readable with its bytes as they are; returns its
    /// length.
    pub fn publish(mut self) -> u64 {
        let bytes = std::mem::replace(&mut self.bytes, Arc::from([]));
        let len = bytes.len() as u64;
        if let Some(publish) = self.publish.take() {
            publish(bytes);
        }
        len
    }
}

/// Fills a [`SizedFile`] in order from `at` on; publishes it only when every
/// byte of it was written.
pub(super) struct SizedSink {
    file: SizedFile,
    at: usize,
}

impl SizedSink {
    /// A sink filling `file`.
    pub(super) fn new(file: SizedFile) -> Self {
        Self { file, at: 0 }
    }

    fn mismatch(&self, written: usize) -> std::io::Error {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "{}: {written} bytes written to a file sized {} bytes",
                self.file.name,
                self.file.bytes.len()
            ),
        )
    }
}

/// The allocation size `len` as one this process can make: refused far past
/// any memory, short of where an allocation of it would panic.
pub(super) fn sized(name: &str, len: u64) -> Result<usize> {
    const MOST: u64 = 0x4000_0000_0000_0000;
    usize::try_from(len)
        .ok()
        .filter(|_| len <= MOST)
        .ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{name}: {len} bytes do not fit in memory"),
            ))
        })
}

/// One allocation of `len` zero bytes, asked of the allocator as zeroed
/// memory: a large one is fresh pages the kernel already zeroed, so no pass
/// writes zeros over the bytes about to be written.
fn zeroed(len: usize) -> Arc<[u8]> {
    let zeroed = Arc::<[u8]>::new_zeroed_slice(len);
    // SAFETY: `new_zeroed_slice` returns memory whose every byte is zero,
    // and zero is a valid `u8`.
    #[allow(unsafe_code)]
    unsafe {
        zeroed.assume_init()
    }
}

impl OutputSink for SizedSink {
    fn write_all(&mut self, b: &[u8]) -> std::io::Result<()> {
        let len = self.file.bytes.len();
        let end = self.at.checked_add(b.len()).filter(|&e| e <= len);
        let Some(end) = end else {
            return Err(self.mismatch(self.at.saturating_add(b.len())));
        };
        let at = self.at;
        let Some(dst) = self.file.bytes_mut().get_mut(at..end) else {
            // The bytes are never shared before publish; were they, the
            // write would be lost, so it fails rather than publish zeros.
            return Err(std::io::Error::other("a sized file's bytes are shared"));
        };
        dst.copy_from_slice(b);
        self.at = end;
        Ok(())
    }

    fn finish(self: Box<Self>) -> std::io::Result<()> {
        if self.at != self.file.bytes.len() {
            return Err(self.mismatch(self.at));
        }
        self.file.publish();
        Ok(())
    }
}
