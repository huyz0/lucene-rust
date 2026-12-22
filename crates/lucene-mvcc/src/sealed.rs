//! One immutable Lucene segment of versions, and how it is written and read
//! back.
//!
//! Beside the schema's fields each document, a version, has `_mvcc_key` (a
//! term, and binary doc values) and `_mvcc_begin`. A file beside the segment
//! holds what else an index needs to open it, ends included ([`record`]).

pub(crate) mod record;

use std::sync::Arc;

use lucene_codecs::doc_values::{self, NumericReader};
use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::index_writer::{
    ExplicitDocument, IndexWriter, InvertedField, InvertedTerms, DISABLE_AUTO_FLUSH_MB,
};
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_index::segment_infos;
use lucene_search::directory_reader::{DirectoryReader, SegmentReader};
use lucene_search::query::TermQuery;
use lucene_search::Collector;
use lucene_store::directory::Directory;

use crate::buffer::Buffer;
use crate::document::Schema;
use crate::versions::{Mask, Versions};
use crate::{Error, Result, Ts};
use record::{Id, Record};

const KEY: &str = "_mvcc_key";
const BEGIN: &str = "_mvcc_begin";
/// The commit user data holding the schema's description, and the checksum
/// of the [`record`]'s file.
const SCHEMA: &str = "mvcc_schema";
const RECORD: &str = "mvcc_versions";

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
            format!(
                "{:?} {:?} {} {} {:?} {:?}{points};",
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

/// The two reserved fields' numbers, after the schema's.
#[derive(Debug, Clone, Copy)]
struct Reserved {
    key: i32,
    begin: i32,
}

impl Reserved {
    fn of(schema: &Schema) -> Result<Self> {
        let n = i32::try_from(schema.fields().len())
            .ok()
            .filter(|n| *n < i32::MAX - 2)
            .ok_or_else(|| Error::InvalidSchema("too many fields".into()))?;
        Ok(Reserved {
            key: n,
            begin: n.saturating_add(1),
        })
    }

    fn infos(self) -> [FieldInfo; 2] {
        let values = |name, number, of| {
            FieldInfo::new(name, number).with_doc_values(of, DocValuesSkipIndexType::None, -1)
        };
        [
            values(KEY, self.key, DocValuesType::Binary)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
            values(BEGIN, self.begin, DocValuesType::Numeric),
        ]
    }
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
    let reserved = Reserved::of(schema)?.infos();
    for info in schema.fields().iter().cloned().chain(reserved) {
        writer.register_field(info)?;
    }
    configure(&mut writer)?;
    Ok(writer)
}

/// Commits what `writer` holds, with `record` beside it: on disk before the
/// commit that needs it.
fn commit(
    writer: &mut IndexWriter<'_>,
    schema: &Schema,
    dir: &dyn Directory,
    record: &Record,
) -> Result<()> {
    let checksum = record.write(dir)?;
    writer.set_live_commit_data(vec![
        (SCHEMA.into(), describe(schema)),
        (RECORD.into(), checksum.to_string()),
    ]);
    writer.commit()?;
    Ok(())
}

/// Writes the documents of `sources` that `keep(source, doc)` accepts to
/// `dir` as one segment, in their order. `record` is asked for once they are
/// there.
pub(crate) fn merge(
    schema: &Schema,
    sources: &[&dyn Directory],
    keep: &dyn Fn(usize, u32) -> bool,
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
    commit(&mut writer, schema, dir, &record()?)
}

/// Writes `buffer` to `dir`, without the documents `dropped`, ascending,
/// names. With nothing left, the commit has no segment. `record` is asked
/// for once the documents are written.
pub(crate) fn write(
    schema: &Schema,
    buffer: &Buffer,
    dropped: &[u32],
    dir: &dyn Directory,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
    record: impl FnOnce() -> Result<Record>,
) -> Result<()> {
    let reserved = Reserved::of(schema)?;
    let mut writer = writer(schema, dir, configure)?;
    let len = u32::try_from(buffer.versions.len()).map_err(|_| Error::Full)?;
    let window = len.div_ceil(WINDOWS).max(SMALLEST_WINDOW);
    let mut start = 0;
    while start < len {
        let end = start.saturating_add(window).min(len);
        let (mut explicit, mut vectors) = (Vec::new(), Vec::new());
        let keep = |doc| dropped.binary_search(&doc).is_err();
        for kept in buffer.documents(start..end, keep)? {
            let Some((begin, _)) = buffer.versions.of(kept.doc) else {
                continue; // the buffer has every document below its length
            };
            let mut term = InvertedTerms::with_capacity(1, kept.key.len(), 0);
            term.push::<&[u8]>(&kept.key, 1, &[], &[], &[]);
            let mut fields = kept.fields;
            fields.inverted.push(InvertedField {
                field_number: reserved.key,
                terms: term,
                norm: None,
            });
            fields.doc_values = vec![
                StoredField {
                    field_number: reserved.key,
                    value: FieldValue::Binary(kept.key),
                },
                // Lucene's doc values are signed.
                StoredField {
                    field_number: reserved.begin,
                    value: FieldValue::Long(begin.cast_signed()),
                },
            ];
            explicit.push(ExplicitDocument {
                stored: Vec::new(),
                fields,
            });
            vectors.push(kept.vectors);
        }
        if !explicit.is_empty() {
            writer.add_explicit_documents_with_vectors(None, explicit, vectors)?;
        }
        start = end;
    }
    commit(&mut writer, schema, dir, &record()?)
}

/// A buffer is written in this many parts at most, each at least this many
/// documents, so few of them are held twice: each part goes through every
/// term of the buffer.
const WINDOWS: u32 = 8;
const SMALLEST_WINDOW: u32 = 16_384;

/// A sealed directory's segment, open for searching. Without documents when
/// the seal or merge had nothing to keep.
pub(crate) struct Sealed {
    pub(crate) id: Id,
    pub(crate) reader: DirectoryReader,
    pub(crate) versions: Versions,
    /// The caller's log position its newest source ends at.
    pub(crate) position: Option<u64>,
    reserved: Reserved,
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
    let infos = segment_infos::read_latest(dir).map_err(corrupt)?;
    let recorded = |key: &str| {
        let mut data = infos.user_data.iter();
        data.find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    };
    let checksum = recorded(RECORD)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| corrupt("no versions in its commit"))?;
    if recorded(SCHEMA) != Some(&describe(schema)) {
        return Err(corrupt("written with another schema"));
    }
    Ok((infos.id, Record::read(dir, checksum)?))
}

/// Opens what [`write()`] or [`merge()`] left in `dir`. The documents'
/// timestamps are not read: the record has what is needed of them.
pub(crate) fn open(schema: &Schema, dir: &dyn Directory) -> Result<Opened> {
    let (id, record) = read(schema, dir)?;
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
    let versions = Versions::stored(len, record.newest);
    for &(doc, end) in &record.ends {
        versions.end(doc, end);
    }
    let sealed = Arc::new(Sealed {
        id,
        versions,
        position: record.position,
        reserved: Reserved::of(schema)?,
        reader,
    });
    Ok(Opened { sealed, record })
}

fn key_of(segment: &SegmentReader, field: i32, doc: i32) -> Result<Vec<u8>> {
    segment
        .doc_values_for_field(field)
        .and_then(|(meta, data)| Some((meta.binary_entry(field)?, data)))
        .map(|(entry, data)| doc_values::binary_value(data, entry, doc))
        .transpose()
        .map_err(corrupt)?
        .flatten()
        .map(<[u8]>::to_vec)
        .ok_or_else(|| corrupt("a document without a key"))
}

/// A cursor over the begins of a segment's documents.
pub(crate) struct Begins<'a>(NumericReader<'a>);

impl Begins<'_> {
    pub(crate) fn of(&mut self, doc: u32) -> Result<Ts> {
        let doc = i32::try_from(doc).map_err(corrupt)?;
        let begin = self.0.value(doc).map_err(corrupt)?;
        begin
            .map(i64::cast_unsigned)
            .ok_or_else(|| corrupt("a document without a timestamp"))
    }
}

struct Docs(Vec<u32>);

impl Collector for Docs {
    fn collect(&mut self, doc_id: i32) {
        self.0.extend(u32::try_from(doc_id));
    }
}

impl Sealed {
    /// The one segment ([`open`] checked it).
    fn segment(&self) -> Result<&SegmentReader> {
        self.reader
            .segment_readers()
            .first()
            .ok_or_else(|| corrupt("no segment"))
    }

    /// Reads when documents begin.
    pub(crate) fn begins(&self) -> Result<Begins<'_>> {
        let field = self.reserved.begin;
        let values = self.segment()?.doc_values_for_field(field);
        values
            .and_then(|(meta, data)| Some(NumericReader::new(data, meta.numeric_entry(field)?)))
            .map(Begins)
            .ok_or_else(|| corrupt("no timestamps"))
    }

    /// The documents `ts` sees.
    pub(crate) fn visible_at(&self, ts: Ts) -> Result<Mask> {
        self.versions.stored_at(ts, |ts| {
            let mut begins = self.begins()?;
            let mut later = Vec::new();
            for doc in 0..u32::try_from(self.versions.len()).unwrap_or(u32::MAX) {
                let begin = begins.of(doc)?;
                if begin > ts {
                    later.push((doc, begin));
                }
            }
            Ok(later)
        })
    }

    pub(crate) fn key(&self, doc: i32) -> Result<Vec<u8>> {
        key_of(self.segment()?, self.reserved.key, doc)
    }

    /// The documents that are versions of `key`, in commit order.
    pub(crate) fn find(&self, key: &[u8]) -> Result<Vec<u32>> {
        let mut docs = Docs(Vec::new());
        let query = TermQuery::new(KEY, key.to_vec());
        let opened = self.reader.open_segments()?;
        for s in opened.as_open_segments() {
            lucene_search::search_term_query(s.fields, s.doc_in, None, &query, &mut docs)?;
        }
        Ok(docs.0)
    }
}
