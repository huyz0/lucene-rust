//! One immutable Lucene segment of versions, and how it is written and read
//! back.
//!
//! Beside the schema's fields each document has `_mvcc_key` (a term, and
//! binary doc values), `_mvcc_begin` and, if it had ended, `_mvcc_end`. The
//! documents after them, with a key and an end but no term and no begin, say
//! that the key's version in an older segment ended. A merge writes both
//! kinds of end to a file beside the segment instead ([`ends`]).

pub(crate) mod ends;

use std::collections::HashMap;
use std::sync::Arc;

use lucene_codecs::doc_values;
use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::index_writer::{
    ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerms,
    DISABLE_AUTO_FLUSH_MB,
};
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_index::segment_infos;
use lucene_search::directory_reader::{DirectoryReader, SegmentReader};
use lucene_search::query::TermQuery;
use lucene_search::Collector;
use lucene_store::codec_util::ID_LENGTH;
use lucene_store::directory::Directory;

use crate::buffer::Buffer;
use crate::document::Schema;
use crate::versions::Versions;
use crate::{Error, Result, Ts};

const KEY: &str = "_mvcc_key";
const BEGIN: &str = "_mvcc_begin";
const END: &str = "_mvcc_end";
/// The commit user data holding the horizon, and the schema's description.
const HORIZON: &str = "mvcc_horizon";
const SCHEMA: &str = "mvcc_schema";
/// The checksum of the [`ends`] file, when there is one.
const ENDS: &str = "mvcc_ends";

/// What must match for a segment to be searched with `schema`.
fn describe(schema: &Schema) -> String {
    schema
        .fields()
        .iter()
        .map(|f| {
            format!(
                "{:?} {:?} {} {} {:?} {:?};",
                f.name,
                f.index_options,
                f.omit_norms,
                f.vector_dimension,
                f.vector_encoding,
                f.vector_similarity_function
            )
        })
        .collect()
}

/// The three reserved fields' numbers, after the schema's.
#[derive(Debug, Clone, Copy)]
struct Reserved {
    key: i32,
    begin: i32,
    end: i32,
}

impl Reserved {
    fn of(schema: &Schema) -> Result<Self> {
        let n = i32::try_from(schema.fields().len())
            .ok()
            .filter(|n| *n < i32::MAX - 3)
            .ok_or_else(|| Error::InvalidSchema("too many fields".into()))?;
        Ok(Reserved {
            key: n,
            begin: n.saturating_add(1),
            end: n.saturating_add(2),
        })
    }

    fn infos(self) -> [FieldInfo; 3] {
        let values = |name, number, of| {
            FieldInfo::new(name, number).with_doc_values(of, DocValuesSkipIndexType::None, -1)
        };
        [
            values(KEY, self.key, DocValuesType::Binary)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
            values(BEGIN, self.begin, DocValuesType::Numeric),
            values(END, self.end, DocValuesType::Numeric),
        ]
    }
}

/// Timestamps are written as Lucene's signed 64-bit doc values.
fn long(field_number: i32, ts: Ts) -> StoredField {
    StoredField {
        field_number,
        value: FieldValue::Long(ts.cast_signed()),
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

fn commit_data(schema: &Schema, horizon: Ts, ends: Option<u64>) -> Vec<(String, String)> {
    let mut data = vec![
        (HORIZON.into(), horizon.to_string()),
        (SCHEMA.into(), describe(schema)),
    ];
    data.extend(ends.map(|checksum| (ENDS.into(), checksum.to_string())));
    data
}

/// Writes the documents of `sources` that `keep(source, doc)` accepts to
/// `dir` as one segment, in their order, with the ends of `ends`.
pub(crate) fn merge(
    schema: &Schema,
    sources: &[&dyn Directory],
    keep: &dyn Fn(usize, u32) -> bool,
    ends: &ends::Ends,
    dir: &dyn Directory,
    horizon: Ts,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
) -> Result<()> {
    let mut writer = writer(schema, dir, configure)?;
    if !sources.is_empty() {
        writer.add_indexes_filtered(sources, &|source, _, doc| {
            u32::try_from(doc).is_ok_and(|doc| keep(source, doc))
        })?;
    }
    // On disk before the commit that needs it.
    let checksum = ends.write(dir)?;
    writer.set_live_commit_data(commit_data(schema, horizon, Some(checksum)));
    writer.commit()?;
    Ok(())
}

/// What [`write()`] put in the directory.
pub(crate) struct Written {
    /// The buffer's documents, in the segment's order.
    pub(crate) docs: Vec<u32>,
    /// How many ends of older segments' versions follow them.
    pub(crate) ends: usize,
}

/// Writes `buffer` to `dir`, without the versions that ended at or below
/// `horizon`. With nothing left, the commit has no segment, only the horizon.
pub(crate) fn write(
    schema: &Schema,
    buffer: &Buffer,
    dir: &dyn Directory,
    horizon: Ts,
    configure: impl FnOnce(&mut IndexWriter<'_>) -> lucene_index::index_writer::Result<()>,
) -> Result<Written> {
    let reserved = Reserved::of(schema)?;
    let mut writer = writer(schema, dir, configure)?;
    writer.set_live_commit_data(commit_data(schema, horizon, None));
    let mut docs = Vec::new();
    let len = u32::try_from(buffer.versions.len()).map_err(|_| Error::Full)?;
    let window = len.div_ceil(WINDOWS).max(SMALLEST_WINDOW);
    let mut start = 0;
    while start < len {
        let end = start.saturating_add(window).min(len);
        // One read of its end for a version, which a commit may set now.
        let versions: HashMap<u32, (Ts, Option<Ts>)> = (start..end)
            .filter_map(|doc| Some((doc, buffer.versions.of(doc)?)))
            .filter(|(_, (_, end))| end.is_none_or(|e| e > horizon))
            .collect();
        let (mut explicit, mut vectors) = (Vec::new(), Vec::new());
        for kept in buffer.documents(start..end, |doc| versions.contains_key(&doc))? {
            let Some(&(begin, end)) = versions.get(&kept.doc) else {
                continue;
            };
            let mut term = InvertedTerms::with_capacity(1, kept.key.len(), 0);
            term.push::<&[u8]>(&kept.key, 1, &[], &[], &[]);
            let mut fields = kept.fields;
            fields.inverted.push(InvertedField {
                field_number: reserved.key,
                terms: term,
                norm: None,
            });
            fields.doc_values = vec![key_value(reserved, &kept.key), long(reserved.begin, begin)];
            fields.doc_values.extend(end.map(|e| long(reserved.end, e)));
            explicit.push(ExplicitDocument {
                stored: Vec::new(),
                fields,
            });
            vectors.push(kept.vectors);
            docs.push(kept.doc);
        }
        if !explicit.is_empty() {
            writer.add_explicit_documents_with_vectors(None, explicit, vectors)?;
        }
        start = end;
    }
    let ended = buffer.ended_elsewhere();
    let explicit: Vec<ExplicitDocument> = ended
        .iter()
        .map(|(key, ts)| ExplicitDocument {
            stored: Vec::new(),
            fields: ExplicitFields {
                doc_values: vec![key_value(reserved, key), long(reserved.end, *ts)],
                ..ExplicitFields::default()
            },
        })
        .collect();
    if !explicit.is_empty() {
        writer.add_explicit_documents(explicit)?;
    }
    writer.commit()?;
    Ok(Written {
        docs,
        ends: ended.len(),
    })
}

/// A buffer is written in this many parts at most, each at least this many
/// documents, so few of them are held twice: each part goes through every
/// term of the buffer.
const WINDOWS: u32 = 8;
const SMALLEST_WINDOW: u32 = 16_384;

fn key_value(reserved: Reserved, key: &[u8]) -> StoredField {
    StoredField {
        field_number: reserved.key,
        value: FieldValue::Binary(key.to_vec()),
    }
}

/// A sealed directory's segment, open for searching. Without documents when
/// the seal or merge had nothing to keep.
pub(crate) struct Sealed {
    /// The directory's commit's.
    pub(crate) id: [u8; ID_LENGTH],
    pub(crate) reader: DirectoryReader,
    pub(crate) versions: Versions,
    reserved: Reserved,
}

/// What a sealed directory held.
pub(crate) struct Opened {
    pub(crate) sealed: Arc<Sealed>,
    /// Ends of versions in older segments.
    pub(crate) ended_elsewhere: Vec<(Vec<u8>, Ts)>,
    pub(crate) horizon: Ts,
}

pub(crate) fn corrupt(e: impl std::fmt::Display) -> Error {
    Error::Corrupt(e.to_string())
}

/// Opens what [`write()`] left in `dir`.
pub(crate) fn open(schema: &Schema, dir: &dyn Directory) -> Result<Opened> {
    let reserved = Reserved::of(schema)?;
    let infos = segment_infos::read_latest(dir).map_err(corrupt)?;
    let recorded = |key: &str| {
        let mut data = infos.user_data.iter();
        data.find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    };
    let horizon = recorded(HORIZON)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| corrupt("no horizon in its commit"))?;
    if recorded(SCHEMA) != Some(&describe(schema)) {
        return Err(corrupt("written with another schema"));
    }
    let checksum = recorded(ENDS).map(|v| v.parse().map_err(corrupt));
    let reader = DirectoryReader::open(dir)?;
    let versions = Versions::new(0);
    let mut ended_elsewhere = Vec::new();
    let segment = match reader.segment_readers() {
        [] => None,
        [one] => Some(one),
        _ => return Err(corrupt("not one segment")),
    };
    for (segment, doc, id) in segment.iter().flat_map(|s| {
        (0..s.max_doc)
            .zip(0u32..)
            .map(move |(doc, id)| (s, doc, id))
    }) {
        let end = ts_value(segment, reserved.end, doc)?;
        match ts_value(segment, reserved.begin, doc)? {
            Some(begin) => {
                versions.push(begin, &[]);
                if let Some(end) = end {
                    versions.end(id, end);
                }
            }
            None => {
                versions.push(Ts::MAX, &[]);
                let end = end.ok_or_else(|| corrupt("a document without timestamps"))?;
                ended_elsewhere.push((key_of(segment, reserved.key, doc)?, end));
            }
        }
    }
    if let Some(checksum) = checksum.transpose()? {
        let ends = ends::Ends::read(dir, checksum)?;
        for (doc, end) in ends.of_docs {
            versions.end(doc, end);
        }
        ended_elsewhere.extend(ends.elsewhere);
    }
    Ok(Opened {
        sealed: Arc::new(Sealed {
            id: infos.id,
            versions,
            reserved,
            reader,
        }),
        ended_elsewhere,
        horizon,
    })
}

fn ts_value(segment: &SegmentReader, field: i32, doc: i32) -> Result<Option<Ts>> {
    let Some((meta, data)) = segment.doc_values_for_field(field) else {
        return Ok(None);
    };
    let Some(entry) = meta.numeric_entry(field) else {
        return Ok(None);
    };
    Ok(doc_values::numeric_value(data, entry, doc)
        .map_err(corrupt)?
        .map(i64::cast_unsigned))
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

    /// The ends of older segments' versions that `dir`, this one's
    /// directory, holds, in the order they were written.
    pub(crate) fn ended_elsewhere(&self, dir: &dyn Directory) -> Result<Vec<(Vec<u8>, Ts)>> {
        let mut out = Vec::new();
        for segment in self.reader.segment_readers() {
            for doc in 0..segment.max_doc {
                if ts_value(segment, self.reserved.begin, doc)?.is_none() {
                    let end = ts_value(segment, self.reserved.end, doc)?;
                    let end = end.ok_or_else(|| corrupt("a document without timestamps"))?;
                    out.push((key_of(segment, self.reserved.key, doc)?, end));
                }
            }
        }
        let infos = segment_infos::read_latest(dir).map_err(corrupt)?;
        if let Some((_, v)) = infos.user_data.iter().find(|(k, _)| k == ENDS) {
            out.extend(ends::Ends::read(dir, v.parse().map_err(corrupt)?)?.elsewhere);
        }
        Ok(out)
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
