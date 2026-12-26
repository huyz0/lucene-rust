//! The sink of a [`ByteBuffersDirectory`](super::ByteBuffersDirectory) file
//! whose length is known before it is written: one allocation of that
//! length, filled in place and published as it is.

use std::sync::Arc;

use crate::index_output::OutputSink;

/// Hands a closed file's bytes to its directory.
pub(super) type PublishShared = Box<dyn FnOnce(Arc<[u8]>) + Send>;

/// Writes into `bytes` from `at` on; publishes only when every byte of it
/// was written.
pub(super) struct SizedSink {
    name: String,
    bytes: Arc<[u8]>,
    at: usize,
    publish: Option<PublishShared>,
}

impl SizedSink {
    /// A sink for the file `name` of exactly `len` bytes.
    pub(super) fn new(name: &str, len: usize, publish: PublishShared) -> Self {
        Self {
            name: name.to_string(),
            bytes: zeroed(len),
            at: 0,
            publish: Some(publish),
        }
    }

    fn mismatch(&self, written: usize) -> std::io::Error {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "{}: {written} bytes written to a file sized {} bytes",
                self.name,
                self.bytes.len()
            ),
        )
    }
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
        let end = self
            .at
            .checked_add(b.len())
            .filter(|&e| e <= self.bytes.len());
        let Some(end) = end else {
            return Err(self.mismatch(self.at.saturating_add(b.len())));
        };
        let Some(bytes) = Arc::get_mut(&mut self.bytes) else {
            // Never shared before it is published.
            return Err(std::io::Error::other("a sized file's bytes are shared"));
        };
        bytes[self.at..end].copy_from_slice(b);
        self.at = end;
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> std::io::Result<()> {
        if self.at != self.bytes.len() {
            return Err(self.mismatch(self.at));
        }
        if let Some(publish) = self.publish.take() {
            publish(std::mem::replace(&mut self.bytes, Arc::from([])));
        }
        Ok(())
    }
}
