//! The ends a merge writes beside its segment: a merged document keeps the
//! doc values it was sealed with, and most versions end after that.
//!
//! One file: a codec header; the ended documents, ascending, each as its
//! distance from the one before and its end; the ends of older segments'
//! versions, by key; a checksum, which the commit names, so another merge's
//! file is not taken for this one's.

use lucene_store::codec_util;
use lucene_store::data_input::{DataInput, SliceInput};
use lucene_store::data_output::DataOutput;
use lucene_store::directory::Directory;

use super::corrupt;
use crate::{Error, Result, Ts};

const FILE: &str = "mvcc.ends";
const CODEC: &str = "LuceneMvccEnds";
const VERSION: i32 = 0;

/// See the module documentation.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Ends {
    /// The segment's own documents, ascending.
    pub(crate) of_docs: Vec<(u32, Ts)>,
    /// Versions in older segments, in the order they ended for each key.
    pub(crate) elsewhere: Vec<(Vec<u8>, Ts)>,
}

fn length(n: usize) -> Result<i64> {
    i64::try_from(n).map_err(|_| Error::Full)
}

impl Ends {
    /// Writes and syncs the file, and returns its checksum.
    pub(crate) fn write(&self, dir: &dyn Directory) -> Result<u64> {
        let mut out: Vec<u8> = Vec::new();
        codec_util::write_header(&mut out, CODEC, VERSION);
        out.write_vlong(length(self.of_docs.len())?);
        let mut last = 0;
        for &(doc, end) in &self.of_docs {
            out.write_vlong(i64::from(doc.saturating_sub(last)));
            out.write_bytes(&end.to_le_bytes());
            last = doc;
        }
        out.write_vlong(length(self.elsewhere.len())?);
        for (key, end) in &self.elsewhere {
            out.write_vlong(length(key.len())?);
            out.write_bytes(key);
            out.write_bytes(&end.to_le_bytes());
        }
        codec_util::write_footer(&mut out);
        let failed = |e| Error::Writer(lucene_index::index_writer::Error::from(e));
        let mut file = dir.create_output(FILE).map_err(failed)?;
        file.write_bytes(&out);
        file.close().map_err(failed)?;
        dir.sync(&[FILE.into()]).map_err(failed)?;
        codec_util::retrieve_checksum(&out).map_err(corrupt)
    }

    /// Reads the file the commit in `dir` named by `checksum`.
    pub(crate) fn read(dir: &dyn Directory, checksum: u64) -> Result<Self> {
        let bytes = dir.open(FILE).map_err(corrupt)?;
        let read = |bytes: &[u8]| -> lucene_store::Result<Option<Self>> {
            let mut input = SliceInput::new(bytes);
            codec_util::check_header(&mut input, CODEC, VERSION, VERSION)?;
            let mut ends = Ends::default();
            let mut doc = 0u32;
            for _ in 0..input.read_vlong()? {
                let step = u32::try_from(input.read_vlong()?).unwrap_or(u32::MAX);
                doc = doc.saturating_add(step);
                ends.of_docs.push((doc, timestamp(&mut input)?));
            }
            for _ in 0..input.read_vlong()? {
                let len = usize::try_from(input.read_vlong()?).unwrap_or(usize::MAX);
                if len > bytes.len() {
                    return Ok(None);
                }
                let mut key = vec![0; len];
                input.read_bytes(&mut key)?;
                ends.elsewhere.push((key, timestamp(&mut input)?));
            }
            let found = codec_util::check_footer(&mut input, bytes.len())?;
            Ok((found == checksum).then_some(ends))
        };
        read(&bytes)
            .map_err(corrupt)?
            .ok_or_else(|| corrupt("not the ends its commit names"))
    }
}

fn timestamp(input: &mut SliceInput<'_>) -> lucene_store::Result<Ts> {
    let mut bytes = [0; 8];
    input.read_bytes(&mut bytes)?;
    Ok(Ts::from_le_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

    #[test]
    fn what_was_written_is_read_and_nothing_else() {
        let ends = Ends {
            of_docs: vec![(0, 7), (3, u64::MAX - 1), (400, 1)],
            elsewhere: vec![(b"a".to_vec(), 5), (Vec::new(), 6), (b"a".to_vec(), 9)],
        };
        let dir = ByteBuffersDirectory::new();
        let checksum = ends.write(&dir).unwrap();
        assert_eq!(Ends::read(&dir, checksum).unwrap(), ends);
        // Another merge's file.
        let e = Ends::read(&dir, checksum ^ 1).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
        // Any byte changed, or the end missing.
        let bytes = dir.open(FILE).unwrap().to_vec();
        let holding = |bytes: &[u8]| {
            let dir = ByteBuffersDirectory::new();
            let mut file = dir.create_output(FILE).unwrap();
            file.write_bytes(bytes);
            file.close().unwrap();
            dir
        };
        for i in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[i] ^= 0x10;
            for dir in [holding(&changed), holding(&bytes[..i])] {
                let e = Ends::read(&dir, checksum).err();
                assert!(matches!(e, Some(Error::Corrupt(_))), "byte {i}: {e:?}");
            }
        }
        let e = Ends::read(&ByteBuffersDirectory::new(), checksum).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    }
}
