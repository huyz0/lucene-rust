//! One immutable Lucene segment of versions, and how it is written and read
//! back.
//!
//! It has the schema's fields only. The key of each document, a version, and
//! when it begins are in a file beside it ([`rows`]), and what else an index
//! needs to open it, ends included, in another ([`record`]).

pub(crate) mod keys;
pub(crate) mod record;
pub(crate) mod rows;

use std::sync::Arc;

use lucene_codecs::field_infos::DocValuesType;
use lucene_index::index_writer::{IndexWriter, DISABLE_AUTO_FLUSH_MB};
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_index::segment_infos;
use lucene_search::directory_reader::{DirectoryReader, SegmentReader};
use lucene_store::directory::Directory;
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::Buffer;
use crate::document::Schema;
use crate::versions::{Mask, Versions};
use crate::{Error, Result, Ts};
use keys::{KeyRange, Keys};
use record::{Id, Record};
use rows::{Each, Rows};

/// The commit user data holding the schema's description, and the checksums
/// of the [`record`]'s file and of the [`rows`]'.
const SCHEMA: &str = "mvcc_schema";
const RECORD: &str = "mvcc_versions";
const ROWS: &str = "mvcc_keys";

/// What must match for a segment to be searched with `schema`.
fn describe(schema: &Schema) -> String {
    schema
        .fields()
        .iter()
        .map(|f| {
            let points = match f.point_dimension_count {
                0 => String::new(),
                n => format!(" {n} {}", f.point_num_bytes),
            };
            // As with points, fields without them are described as before.
            let values = match f.doc_values_type {
                DocValuesType::None => String::new(),
                of => format!(" {of:?} {:?}", f.doc_values_skip_index_type),
            };
            format!(
                "{:?} {:?} {} {} {:?} {:?}{points}{values};",
                f.name,
                f.index_options,
                f.omit_norms,
                f.vector_dimension,
                f.vector_encoding,
                f.vector_similarity_function,
            )
        })
        .collect()
}

/// A writer whose documents make one segment, their ids the order they are
/// added in.
fn writer<'d>(
    schema: &Schema,
    dir: &'d dyn Directory,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
) -> Result<IndexWriter<'d>> {
    let mut writer = IndexWriter::open(dir, Vec::new(), "Lucene104", LATEST)?;
    writer.set_max_buffered_docs(i32::MAX)?;
    writer.set_ram_buffer_size_mb(DISABLE_AUTO_FLUSH_MB)?;
    writer.set_merge_policy(None);
    writer.enable_explicit_documents()?;
    for info in schema.fields() {
        writer.register_field(info.clone())?;
    }
    configure(&mut writer)?;
    // The files beside the segment name documents by their place.
    if writer.index_sort().is_some() {
        return Err(Error::InvalidSchema("an index sort".into()));
    }
    writer.set_pluggable_merge_policy(None);
    writer.set_full_flush_merge_policy(None);
    Ok(writer)
}

/// Commits what `writer` holds, the documents of `each`, with their keys and
/// `record` beside it: on disk before the commit that needs them.
fn commit(
    writer: &mut IndexWriter<'_>,
    schema: &Schema,
    dir: &dyn Directory,
    each: Each<'_>,
    mut record: Record,
) -> Result<()> {
    let docs = usize::try_from(record.versions()?).map_err(|_| Error::Full)?;
    let rows;
    (rows, record.keys) = rows::write(dir, docs, each)?;
    let checksum = record.write(dir)?;
    writer.set_live_commit_data(vec![
        (SCHEMA.into(), describe(schema)),
        (RECORD.into(), checksum.to_string()),
        (ROWS.into(), rows.to_string()),
    ]);
    writer.commit()?;
    Ok(())
}

/// Writes the documents of `sources` that `keep(source, doc)` accepts to
/// `dir` as one segment, in their order, in which `each` has them too.
/// `record` is asked for once they are there, and gets its keys here.
pub(crate) fn merge(
    schema: &Schema,
    sources: &[&dyn Directory],
    keep: &dyn Fn(usize, u32) -> bool,
    each: Each<'_>,
    dir: &dyn Directory,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
    record: impl FnOnce() -> Result<Record>,
) -> Result<()> {
    let mut writer = writer(schema, dir, configure)?;
    if !sources.is_empty() {
        writer.add_indexes_filtered(sources, &|source, _, doc| {
            u32::try_from(doc).is_ok_and(|doc| keep(source, doc))
        })?;
    }
    commit(&mut writer, schema, dir, each, record()?)
}

/// Writes `buffer` to `dir`, without the documents `dropped`, ascending,
/// names. With nothing left, the commit has no segment. `record` is asked
/// for once the documents are written, and gets its keys here.
pub(crate) fn write(
    schema: &Schema,
    buffer: &Buffer,
    dropped: &[u32],
    dir: &dyn Directory,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
    record: impl FnOnce() -> Result<Record>,
) -> Result<()> {
    let mut writer = writer(schema, dir, configure)?;
    let keep = |doc| dropped.binary_search(&doc).is_err();
    buffer.write(keep, |storage, documents| {
        writer.write_buffered(storage, documents)
    })?;
    let begins = buffer.versions.begins();
    let each = |row: &mut dyn FnMut(&[u8], Ts) -> Result<()>| buffer.rows(&begins, keep, row);
    let each: Each<'_> = &each;
    commit(&mut writer, schema, dir, each, record()?)
}

/// A sealed directory's segment, open for searching. Without documents when
/// the seal or merge had nothing to keep.
pub(crate) struct Sealed {
    pub(crate) id: Id,
    pub(crate) reader: Arc<DirectoryReader>,
    /// Shared by all that read this segment, from whatever directory.
    pub(crate) versions: Arc<Versions>,
    /// The caller's log position its newest source ends at.
    pub(crate) position: Option<u64>,
    /// Of the keys of its documents.
    filter: Arc<Keys>,
    rows: Arc<Rows>,
}

/// What a sealed directory held.
pub(crate) struct Opened {
    pub(crate) sealed: Arc<Sealed>,
    pub(crate) record: Record,
}

pub(crate) fn corrupt(e: impl std::fmt::Display) -> Error {
    Error::Corrupt(e.to_string())
}

/// The identity and the record of what [`write()`] or [`merge()`] left in
/// `dir`.
pub(crate) fn read(schema: &Schema, dir: &dyn Directory) -> Result<(Id, Record)> {
    let (id, record, _) = read_all(schema, dir)?;
    Ok((id, record))
}

/// With the checksum of the file with the keys.
fn read_all(schema: &Schema, dir: &dyn Directory) -> Result<(Id, Record, u64)> {
    let infos = segment_infos::read_latest(dir).map_err(corrupt)?;
    let recorded = |key: &str| {
        let mut data = infos.user_data.iter();
        data.find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    };
    let checksum = |of: &str| {
        let number = recorded(of).and_then(|v| v.parse().ok());
        number.ok_or_else(|| corrupt("no versions in its commit"))
    };
    let (record, rows) = (checksum(RECORD)?, checksum(ROWS)?);
    if recorded(SCHEMA) != Some(&describe(schema)) {
        return Err(corrupt("written with another schema"));
    }
    Ok((infos.id, Record::read(dir, record)?, rows))
}

/// Opens what [`write()`] or [`merge()`] left in `dir`. The documents'
/// timestamps are not read: the record has what is needed of them. Nor are
/// their keys, unless some may be outside `range`: those are not seen.
pub(crate) fn open(
    schema: &Schema,
    dir: &dyn Directory,
    range: Option<&KeyRange>,
) -> Result<Opened> {
    let (id, mut record, rows) = read_all(schema, dir)?;
    let reader = DirectoryReader::open(dir)?;
    let documents = match reader.segment_readers() {
        [] => 0,
        [one] => one.max_doc,
        _ => return Err(corrupt("not one segment")),
    };
    let len = record.versions()?;
    if u32::try_from(documents) != Ok(len) {
        return Err(corrupt("not as many documents as versions"));
    }
    let len = usize::try_from(len).map_err(|_| Error::Full)?;
    let rows = Rows::open(dir, rows)?;
    if rows.len() != len {
        return Err(corrupt("not as many keys as versions"));
    }
    let hidden = match range.filter(|range| !record.keys.all_in(range)) {
        Some(range) => {
            let mut hidden = FixedBitSet::new(len);
            for (at, doc) in (0..len).zip(0u32..) {
                if !range.contains(rows.key(doc)?) {
                    // FBS: `at < len`, the bits it was made with.
                    hidden.set(at);
                }
            }
            Some(hidden)
        }
        None => None,
    };
    let versions = Versions::stored(len, record.newest, hidden);
    for &(doc, end) in &record.ends {
        versions.end(doc, end);
    }
    let sealed = Arc::new(Sealed {
        id,
        versions: Arc::new(versions),
        position: record.position,
        filter: Arc::new(std::mem::take(&mut record.keys)),
        rows: Arc::new(rows),
        reader: Arc::new(reader),
    });
    Ok(Opened { sealed, record })
}

impl Sealed {
    /// This reading of a segment, with the ends that `other`, of the same
    /// one, has and gets.
    pub(crate) fn with_versions_of(&self, other: &Sealed) -> Self {
        Sealed {
            versions: Arc::clone(&other.versions),
            reader: Arc::clone(&self.reader),
            filter: Arc::clone(&self.filter),
            rows: Arc::clone(&self.rows),
            ..*self
        }
    }

    /// The one segment ([`open`] checked it).
    pub(crate) fn segment(&self) -> Result<&SegmentReader> {
        self.reader
            .segment_readers()
            .first()
            .ok_or_else(|| corrupt("no segment"))
    }

    /// When `doc` begins.
    pub(crate) fn begin(&self, doc: u32) -> Result<Ts> {
        self.rows.begin(doc)
    }

    /// The documents `ts` sees.
    pub(crate) fn visible_at(&self, ts: Ts) -> Result<Mask> {
        self.versions.stored_at(ts, |ts| self.later(ts))
    }

    /// Which documents begin after `ts`, and when.
    pub(crate) fn later(&self, ts: Ts) -> Result<Vec<(u32, Ts)>> {
        let mut later = Vec::new();
        if self.versions.newest() <= ts {
            return Ok(later);
        }
        for doc in 0..u32::try_from(self.versions.len()).unwrap_or(u32::MAX) {
            let begin = self.begin(doc)?;
            if begin > ts && !self.versions.hides(doc) {
                later.push((doc, begin));
            }
        }
        Ok(later)
    }

    pub(crate) fn key(&self, doc: u32) -> Result<&[u8]> {
        self.rows.key(doc)
    }

    /// The documents that are versions of `key`, in commit order.
    pub(crate) fn find(&self, key: &[u8]) -> Result<Vec<u32>> {
        if !self.filter.may_hold(key) {
            return Ok(Vec::new());
        }
        self.rows.find(key)
    }
}
