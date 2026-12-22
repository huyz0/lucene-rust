//! What a seal or merge writes beside its segment: what it was made of, and
//! the ends of versions, which come after their documents are written.
//!
//! One file, small beside the segment, and all an index reads of a segment's
//! timestamps to open it. A codec header, the fields of [`Record`] in their
//! order, and a checksum. The commit names the checksum, so another
//! segment's file is not taken for this one's.

use lucene_store::codec_util::{self, ID_LENGTH};
use lucene_store::data_input::{DataInput, SliceInput};
use lucene_store::data_output::DataOutput;
use lucene_store::directory::Directory;

use super::corrupt;
use super::keys::{KeyRange, Keys};
use crate::{Error, Result, Ts};

const FILE: &str = "mvcc.versions";
const CODEC: &str = "LuceneMvccVersions";
const VERSION: i32 = 1;

/// A sealed directory's identity: its commit's.
pub(crate) type Id = [u8; ID_LENGTH];

/// What a segment's documents were taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A buffer, by the digest of its keys and begins.
    Buffer(u64),
    /// Another segment, merged into this one.
    Segment(Id),
}

/// One source, whose documents follow those of the sources before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) origin: Origin,
    /// How many documents it has.
    pub(crate) docs: u32,
    /// Those left out, ascending.
    pub(crate) dropped: Vec<u32>,
}

impl Source {
    /// How many documents it gave the segment.
    pub(crate) fn kept(&self) -> u32 {
        let dropped = u32::try_from(self.dropped.len()).unwrap_or(u32::MAX);
        self.docs.saturating_sub(dropped)
    }

    /// Where document `doc` is among those it gave.
    pub(crate) fn place(&self, doc: u32) -> Option<u32> {
        let before = self.dropped.binary_search(&doc).err()?;
        doc.checked_sub(u32::try_from(before).ok()?)
    }
}

/// The end of a version in an older segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Elsewhere {
    pub(crate) key: Vec<u8>,
    pub(crate) end: Ts,
    /// The segment and document it was in when this was written: a merge
    /// may have moved it since.
    pub(crate) at: (Id, u32),
}

/// See the module documentation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Record {
    /// Versions that ended at or below it are left out.
    pub(crate) horizon: Ts,
    /// No version begins after it.
    pub(crate) newest: Ts,
    /// The caller's log position the newest source ends at.
    pub(crate) position: Option<u64>,
    pub(crate) sources: Vec<Source>,
    /// For a merge, the segments after its sources when it began: the ends
    /// they hold for its versions are in `ends`.
    pub(crate) known: Vec<Id>,
    /// The segment's own documents that ended, ascending.
    pub(crate) ends: Vec<(u32, Ts)>,
    pub(crate) elsewhere: Vec<Elsewhere>,
    /// Changes to keys an index still being built did not know: the first to a
    /// key ends the version the rows it is built from have.
    pub(crate) unplaced: Vec<(Vec<u8>, Ts)>,
    /// The keys of the index that wrote it: a merge left the others out.
    pub(crate) range: Option<KeyRange>,
    /// Of the segment's documents.
    pub(crate) keys: Keys,
}

fn write_length(out: &mut Vec<u8>, n: usize) -> Result<()> {
    out.write_vlong(i64::try_from(n).map_err(|_| Error::Full)?);
    Ok(())
}

fn write_bytes(out: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    write_length(out, bytes.len())?;
    out.write_bytes(bytes);
    Ok(())
}

/// Ascending numbers, each as its distance from the one before.
struct Ascending(u32);

impl Ascending {
    fn write(&mut self, out: &mut Vec<u8>, n: u32) {
        out.write_vlong(i64::from(n.saturating_sub(self.0)));
        self.0 = n;
    }

    fn read(&mut self, input: &mut SliceInput<'_>) -> lucene_store::Result<u32> {
        let step = u32::try_from(input.read_vlong()?).unwrap_or(u32::MAX);
        self.0 = self.0.saturating_add(step);
        Ok(self.0)
    }
}

impl Record {
    /// How many documents the segment has.
    pub(crate) fn versions(&self) -> Result<u32> {
        let mut kept = self.sources.iter().map(Source::kept);
        kept.try_fold(0u32, u32::checked_add).ok_or(Error::Full)
    }

    fn encode(&self) -> Result<Vec<u8>> {
        let mut out: Vec<u8> = Vec::new();
        codec_util::write_header(&mut out, CODEC, VERSION);
        out.write_bytes(&self.horizon.to_le_bytes());
        out.write_bytes(&self.newest.to_le_bytes());
        out.write_byte(u8::from(self.position.is_some()));
        out.write_bytes(&self.position.unwrap_or(0).to_le_bytes());
        write_length(&mut out, self.sources.len())?;
        for source in &self.sources {
            match source.origin {
                Origin::Buffer(digest) => {
                    out.write_byte(0);
                    out.write_bytes(&digest.to_le_bytes());
                }
                Origin::Segment(id) => {
                    out.write_byte(1);
                    out.write_bytes(&id);
                }
            }
            out.write_vlong(i64::from(source.docs));
            write_length(&mut out, source.dropped.len())?;
            let mut docs = Ascending(0);
            for &doc in &source.dropped {
                docs.write(&mut out, doc);
            }
        }
        write_length(&mut out, self.known.len())?;
        for id in &self.known {
            out.write_bytes(id);
        }
        write_length(&mut out, self.ends.len())?;
        let mut docs = Ascending(0);
        for &(doc, end) in &self.ends {
            docs.write(&mut out, doc);
            out.write_bytes(&end.to_le_bytes());
        }
        // Most are in a few segments: each names one of a list.
        let mut segments: Vec<Id> = self.elsewhere.iter().map(|e| e.at.0).collect();
        segments.sort_unstable();
        segments.dedup();
        write_length(&mut out, segments.len())?;
        for id in &segments {
            out.write_bytes(id);
        }
        write_length(&mut out, self.elsewhere.len())?;
        for e in &self.elsewhere {
            write_length(&mut out, segments.partition_point(|id| *id < e.at.0))?;
            out.write_vlong(i64::from(e.at.1));
            write_bytes(&mut out, &e.key)?;
            out.write_bytes(&e.end.to_le_bytes());
        }
        write_length(&mut out, self.unplaced.len())?;
        for (key, end) in &self.unplaced {
            write_bytes(&mut out, key)?;
            out.write_bytes(&end.to_le_bytes());
        }
        // `0` without a range, `1` for one without an end.
        out.write_byte(match &self.range {
            None => 0,
            Some(KeyRange { to: None, .. }) => 1,
            Some(_) => 2,
        });
        if let Some(r) = &self.range {
            write_bytes(&mut out, &r.from)?;
            if let Some(to) = &r.to {
                write_bytes(&mut out, to)?;
            }
        }
        out.write_byte(u8::from(self.keys.bounds.is_some()));
        for bound in self.keys.bounds.iter().flat_map(|(a, b)| [a, b]) {
            write_bytes(&mut out, bound)?;
        }
        write_length(&mut out, self.keys.blocks.len())?;
        for word in self.keys.blocks.as_flattened() {
            out.write_bytes(&word.to_le_bytes());
        }
        codec_util::write_footer(&mut out);
        Ok(out)
    }

    /// Writes and syncs the file, and returns its checksum.
    pub(crate) fn write(&self, dir: &dyn Directory) -> Result<u64> {
        let bytes = self.encode()?;
        let failed = |e| Error::Writer(lucene_index::index_writer::Error::from(e));
        let mut file = dir.create_output(FILE).map_err(failed)?;
        file.write_bytes(&bytes);
        file.close().map_err(failed)?;
        dir.sync(&[FILE.into()]).map_err(failed)?;
        codec_util::retrieve_checksum(&bytes).map_err(corrupt)
    }

    /// Reads the file the commit in `dir` named by `checksum`.
    pub(crate) fn read(dir: &dyn Directory, checksum: u64) -> Result<Self> {
        let bytes = dir.open(FILE).map_err(corrupt)?;
        // Checked first, so no length below is a damaged one.
        let body = bytes.len().saturating_sub(codec_util::FOOTER_LENGTH);
        if codec_util::check_whole_file_footer(&bytes, body).map_err(corrupt)? != checksum {
            return Err(corrupt("not the versions its commit names"));
        }
        let mut input = SliceInput::new(&bytes);
        codec_util::check_header(&mut input, CODEC, VERSION, VERSION).map_err(corrupt)?;
        Self::decode(&mut input)
            .map_err(corrupt)?
            .ok_or_else(|| corrupt("versions of no known kind"))
    }

    fn decode(input: &mut SliceInput<'_>) -> lucene_store::Result<Option<Self>> {
        let mut record = Record {
            horizon: long(input)?,
            newest: long(input)?,
            ..Record::default()
        };
        let positioned = input.read_byte()? == 1;
        let position = long(input)?;
        record.position = positioned.then_some(position);
        for _ in 0..input.read_vlong()? {
            let origin = match input.read_byte()? {
                0 => Origin::Buffer(long(input)?),
                1 => Origin::Segment(id(input)?),
                _ => return Ok(None),
            };
            let docs = number(input)?;
            let mut dropped = Vec::new();
            let mut at = Ascending(0);
            for _ in 0..input.read_vlong()? {
                dropped.push(at.read(input)?);
            }
            record.sources.push(Source {
                origin,
                docs,
                dropped,
            });
        }
        for _ in 0..input.read_vlong()? {
            record.known.push(id(input)?);
        }
        let mut at = Ascending(0);
        for _ in 0..input.read_vlong()? {
            record.ends.push((at.read(input)?, long(input)?));
        }
        let mut segments = Vec::new();
        for _ in 0..input.read_vlong()? {
            segments.push(id(input)?);
        }
        for _ in 0..input.read_vlong()? {
            let segment = usize::try_from(input.read_vlong()?).unwrap_or(usize::MAX);
            let Some(&segment) = segments.get(segment) else {
                return Ok(None);
            };
            let doc = number(input)?;
            record.elsewhere.push(Elsewhere {
                key: bytes(input)?,
                end: long(input)?,
                at: (segment, doc),
            });
        }
        for _ in 0..input.read_vlong()? {
            record.unplaced.push((bytes(input)?, long(input)?));
        }
        let ranged = input.read_byte()?;
        if ranged > 0 {
            record.range = Some(KeyRange {
                from: bytes(input)?,
                to: (ranged == 2).then(|| bytes(input)).transpose()?,
            });
        }
        if input.read_byte()? == 1 {
            record.keys.bounds = Some((bytes(input)?, bytes(input)?));
        }
        for _ in 0..input.read_vlong()? {
            let mut block = [0; 8];
            for word in &mut block {
                let mut bytes = [0; 4];
                input.read_bytes(&mut bytes)?;
                *word = u32::from_le_bytes(bytes);
            }
            record.keys.blocks.push(block);
        }
        Ok(Some(record))
    }
}

fn long(input: &mut SliceInput<'_>) -> lucene_store::Result<u64> {
    let mut bytes = [0; 8];
    input.read_bytes(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

fn bytes(input: &mut SliceInput<'_>) -> lucene_store::Result<Vec<u8>> {
    let mut bytes = vec![0; input.read_length("key")?];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

fn id(input: &mut SliceInput<'_>) -> lucene_store::Result<Id> {
    let mut id = [0; ID_LENGTH];
    input.read_bytes(&mut id)?;
    Ok(id)
}

/// One written from a `u32`.
fn number(input: &mut SliceInput<'_>) -> lucene_store::Result<u32> {
    Ok(u32::try_from(input.read_vlong()?).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

    fn record() -> Record {
        let source = |origin, docs, dropped| Source {
            origin,
            docs,
            dropped,
        };
        let elsewhere = |key: &str, end, segment, doc| Elsewhere {
            key: key.as_bytes().to_vec(),
            end,
            at: ([segment; ID_LENGTH], doc),
        };
        Record {
            horizon: 7,
            newest: u64::MAX - 1,
            position: Some(0),
            sources: vec![
                source(Origin::Segment([4; ID_LENGTH]), 5, vec![0, 3, 4]),
                source(Origin::Buffer(u64::MAX), 400, vec![]),
            ],
            known: vec![[1; ID_LENGTH], [2; ID_LENGTH]],
            ends: vec![(0, 7), (3, u64::MAX - 1), (400, 1)],
            elsewhere: vec![
                elsewhere("a", 5, 9, 1),
                elsewhere("", 6, 8, 0),
                elsewhere("a", 9, 9, u32::MAX),
            ],
            range: Some(KeyRange {
                from: b"a".to_vec(),
                to: Some(b"zz\0".to_vec()),
            }),
            unplaced: vec![(b"b".to_vec(), 5), (Vec::new(), u64::MAX - 1)],
            keys: {
                let mut keys = Keys::new(60);
                keys.add(b"a");
                keys.add(b"zz");
                keys
            },
        }
    }

    fn holding(bytes: &[u8]) -> ByteBuffersDirectory {
        let dir = ByteBuffersDirectory::new();
        let mut file = dir.create_output(FILE).unwrap();
        file.write_bytes(bytes);
        file.close().unwrap();
        dir
    }

    #[test]
    fn what_was_written_is_read_and_nothing_else() {
        for record in [record(), Record::default()] {
            let dir = ByteBuffersDirectory::new();
            let checksum = record.write(&dir).unwrap();
            assert_eq!(Record::read(&dir, checksum).unwrap(), record);
            // Another segment's file.
            let e = Record::read(&dir, checksum ^ 1).err();
            assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
            // Any byte changed, or the end missing.
            let bytes = dir.open(FILE).unwrap().to_vec();
            for i in 0..bytes.len() {
                let mut changed = bytes.clone();
                changed[i] ^= 0x10;
                for dir in [holding(&changed), holding(&bytes[..i])] {
                    let e = Record::read(&dir, checksum).err();
                    assert!(matches!(e, Some(Error::Corrupt(_))), "byte {i}: {e:?}");
                }
            }
        }
        let e = Record::read(&ByteBuffersDirectory::new(), 0).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    }

    /// With a checksum that is right, from a writer that is not.
    #[test]
    fn values_no_writer_writes_are_refused() {
        let mut out: Vec<u8> = Vec::new();
        codec_util::write_header(&mut out, CODEC, VERSION);
        let header = out.len();
        out = record().encode().unwrap();
        let first_origin = header + 25 + 1;
        assert_eq!(out[first_origin], 1);
        out[first_origin] = 2;
        out.truncate(out.len() - 16);
        codec_util::write_footer(&mut out);
        let checksum = codec_util::retrieve_checksum(&out).unwrap();
        let e = Record::read(&holding(&out), checksum).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
        let mut few = record();
        few.elsewhere.truncate(1);
        few.unplaced.clear();
        few.range = None;
        few.keys = Keys::default();
        few.ends.clear();
        let mut out = few.encode().unwrap();
        // The one entry's segment, of a list of one: footer 16, end 8, key 1
        // and its length 1, document 1. After it no change to an unknown key,
        // no range and no keys.
        let at = out.len() - 16 - 4 - 8 - 1 - 1 - 1 - 1;
        assert_eq!(out[at], 0);
        out[at] = 1;
        out.truncate(out.len() - 16);
        codec_util::write_footer(&mut out);
        let checksum = codec_util::retrieve_checksum(&out).unwrap();
        let e = Record::read(&holding(&out), checksum).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    }

    #[test]
    fn a_source_places_the_documents_it_gave() {
        let source = &record().sources[0];
        let places: Vec<_> = (0..5).map(|doc| source.place(doc)).collect();
        assert_eq!(places, [None, Some(0), Some(1), None, None]);
        assert_eq!(source.kept(), 2);
        assert_eq!(record().versions().unwrap(), 402);
    }
}
