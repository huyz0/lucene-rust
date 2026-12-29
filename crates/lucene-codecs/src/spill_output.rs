//! The file a format appends its largest part to while it is still being
//! encoded.

use lucene_store::index_output::FsIndexOutput;
use lucene_store::{codec_util, DataOutput};

/// How many finished bytes are gathered before they go to the file.
const SPILL_BYTES: usize = 1 << 16;

/// Bytes on their way to one file: with an output ([`Self::stream_to`])
/// finished bytes go there and leave memory, without one every byte stays
/// here. [`Self::len`] is the offset in the file either way.
#[derive(Debug, Default)]
pub struct SpillOutput {
    /// The bytes after the first `spilled`.
    pub(crate) buf: Vec<u8>,
    spilled: usize,
    out: Option<FsIndexOutput>,
    /// Bytes may still be taken back ([`Self::truncate`]), so none are
    /// written out.
    held: bool,
}

impl From<Vec<u8>> for SpillOutput {
    fn from(buf: Vec<u8>) -> Self {
        Self {
            buf,
            ..Self::default()
        }
    }
}

impl SpillOutput {
    /// Writes the bytes to `out` as they are finished.
    pub fn stream_to(&mut self, out: FsIndexOutput) {
        self.out = Some(out);
    }

    /// Whether the bytes go to an output.
    pub fn streams(&self) -> bool {
        self.out.is_some()
    }

    /// The bytes that are here: all of them, without an output.
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// The same, by value.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// How many bytes are in the output and no longer here.
    pub(crate) fn spilled(&self) -> usize {
        self.spilled
    }

    pub fn len(&self) -> usize {
        self.spilled.saturating_add(self.buf.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Takes back every byte from `len` on. The caller held them
    /// ([`Self::hold`]) since before it wrote the first.
    pub(crate) fn truncate(&mut self, len: usize) {
        debug_assert!(len >= self.spilled, "bytes taken back after they left");
        self.buf.truncate(len.saturating_sub(self.spilled));
    }

    /// Keeps bytes in memory while `on`.
    pub(crate) fn hold(&mut self, on: bool) {
        self.held = on;
        self.settle();
    }

    /// Every byte so far is final: writes them out once there are enough.
    pub(crate) fn settle(&mut self) {
        if self.buf.len() >= SPILL_BYTES {
            self.spill();
        }
    }

    fn spill(&mut self) {
        if let Some(out) = self.out.as_mut().filter(|_| !self.held) {
            out.write_bytes(&self.buf);
            self.spilled = self.spilled.saturating_add(self.buf.len());
            self.buf.clear();
        }
    }

    /// Appends bytes that are final.
    pub(crate) fn extend_final(&mut self, bytes: &[u8]) {
        if self.held || self.out.is_none() || bytes.len() < SPILL_BYTES {
            self.buf.extend_from_slice(bytes);
            return self.settle();
        }
        self.spill();
        if let Some(out) = self.out.as_mut() {
            out.write_bytes(bytes);
            self.spilled = self.spilled.saturating_add(bytes.len());
        }
    }

    pub(crate) fn extend_from_slice(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Writes the footer. The bytes, when there is no output; else none and
    /// the output, complete and to be closed.
    pub(crate) fn finish(mut self) -> (Vec<u8>, Option<FsIndexOutput>) {
        self.held = false;
        self.spill();
        match self.out.as_mut() {
            Some(out) => codec_util::write_footer_to(out),
            None => codec_util::write_footer(&mut self.buf),
        }
        (self.buf, self.out)
    }
}

impl DataOutput for SpillOutput {
    fn write_byte(&mut self, b: u8) {
        self.buf.push(b);
    }

    fn write_bytes(&mut self, b: &[u8]) {
        self.extend_from_slice(b);
    }
}

#[cfg(test)]
mod tests {
    use lucene_store::{ByteBuffersDirectory, Directory};

    use super::*;

    /// Offsets run on across a spill, held bytes can be taken back, and the
    /// output ends with the same footer as the bytes in memory.
    #[test]
    fn offsets_and_bytes_are_the_same_with_and_without_an_output() {
        let dir = ByteBuffersDirectory::new();
        let mut kept = SpillOutput::default();
        assert!(kept.is_empty() && !kept.streams());
        let mut streamed = SpillOutput::from(Vec::new());
        streamed.stream_to(dir.create_output("f").unwrap());
        assert!(streamed.streams());
        for out in [&mut kept, &mut streamed] {
            out.write_byte(7);
            out.extend_final(&vec![1; SPILL_BYTES]);
            assert_eq!(out.len(), SPILL_BYTES + 1);
            out.hold(true);
            let from = out.len();
            out.write_bytes(&vec![2; 2 * SPILL_BYTES]);
            out.settle();
            out.extend_final(&vec![3; SPILL_BYTES]);
            out.truncate(from);
            out.hold(false);
            out.write_bytes(&[4; 10]);
            assert_eq!(out.len(), SPILL_BYTES + 11);
        }
        assert_eq!(kept.spilled(), 0);
        assert_eq!(kept.bytes().len(), SPILL_BYTES + 11);
        assert_eq!(streamed.spilled(), SPILL_BYTES + 1);
        assert_eq!(streamed.bytes(), [4; 10]);

        let (bytes, none) = kept.finish();
        assert!(none.is_none());
        let (empty, out) = streamed.finish();
        assert!(empty.is_empty());
        out.expect("the output comes back").close().unwrap();
        assert_eq!(bytes[..], dir.open("f").unwrap()[..]);
    }
}
