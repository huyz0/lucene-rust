//! The schema, and the documents and changes a caller hands over.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use lucene_codecs::field_infos::{
    DocValuesType, FieldInfo, FieldInfos, IndexOptions, VectorEncoding,
};
use lucene_codecs::points::{MAX_INDEX_DIMS, MAX_NUM_BYTES};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::concurrent_writer::VersionBuffer;
use lucene_index::index_writer::{
    DocumentVector, IndexWriter, InvertedField, InvertedTerms, VectorValue,
};
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_search::points_query::pack_i64;
use lucene_store::ByteBuffersDirectory;
use lucene_util::small_float;

use crate::{Error, Result};

/// The prefix of the fields this crate adds to a sealed segment.
pub(crate) const RESERVED: &str = "_mvcc_";

/// The fields of an index: indexed terms, points, vectors, doc values, or
/// several of them.
#[derive(Debug, Clone)]
pub struct Schema {
    fields: FieldInfos,
    /// An empty buffer for these fields, which every buffer is made from.
    storage: Arc<VersionBuffer>,
}

impl Schema {
    /// `fields` numbered from `0` in order.
    ///
    /// # Errors
    /// [`Error::InvalidSchema`] for a wrong number, a repeated or reserved
    /// name, and what a buffer does not hold: term vectors,
    /// offsets, payloads, and points with dimensions not indexed, which no
    /// range could be asked of.
    pub fn new(fields: Vec<FieldInfo>) -> Result<Self> {
        let mut names = HashSet::new();
        for (i, f) in fields.iter().enumerate() {
            let refuse = |why: &str| Err(Error::InvalidSchema(format!("field {}: {why}", f.name)));
            if usize::try_from(f.number) != Ok(i) {
                return refuse("not numbered by its position");
            }
            if f.name.starts_with(RESERVED) {
                return refuse("a reserved name");
            }
            if !names.insert(f.name.as_str()) {
                return refuse("a repeated name");
            }
            if f.store_term_vectors
                || f.store_payloads
                || f.index_options == IndexOptions::DocsAndFreqsAndPositionsAndOffsets
            {
                return refuse(
                    "only terms, frequencies, positions, points, vectors and doc values are \
                     supported",
                );
            }
            let points = (
                f.point_dimension_count,
                f.point_index_dimension_count,
                f.point_num_bytes,
            );
            let shaped = (1..=MAX_INDEX_DIMS).contains(&points.0)
                && points.1 == points.0
                && (1..=MAX_NUM_BYTES).contains(&points.2);
            if points != (0, 0, 0) && !shaped {
                return refuse("points of no shape Lucene has, or not all dimensions indexed");
            }
            if f.index_options == IndexOptions::None
                && f.vector_dimension <= 0
                && f.point_dimension_count == 0
                && f.doc_values_type == DocValuesType::None
            {
                return refuse("no terms, points, vector or doc values");
            }
        }
        let storage = storage(&fields).map_err(|e| Error::InvalidSchema(e.to_string()))?;
        let fields = FieldInfos::new(fields).map_err(|e| Error::InvalidSchema(e.to_string()))?;
        Ok(Schema {
            fields,
            storage: Arc::new(storage),
        })
    }

    /// An empty buffer for documents of this schema.
    pub(crate) fn new_storage(&self) -> VersionBuffer {
        self.storage.new_empty()
    }

    /// The fields, by number.
    pub fn fields(&self) -> &[FieldInfo] {
        &self.fields.fields
    }

    pub(crate) fn infos(&self) -> &FieldInfos {
        &self.fields
    }

    pub(crate) fn field(&self, name: &str) -> Option<&FieldInfo> {
        self.fields().iter().find(|f| f.name == name)
    }

    pub(crate) fn number(&self, name: &str) -> Option<usize> {
        self.fields().iter().position(|f| f.name == name)
    }

    /// Refuses a document the buffer or a later seal would fail on.
    pub(crate) fn check(&self, doc: &Document) -> Result<()> {
        let refuse =
            |field: &str, why: &str| Err(Error::InvalidDocument(format!("field {field}: {why}")));
        let mut seen = HashSet::new();
        let mut hashes: Vec<u64> = Vec::new();
        for f in &doc.inverted {
            let Some(info) = usize::try_from(f.field_number)
                .ok()
                .and_then(|n| self.fields().get(n))
                .filter(|i| i.index_options != IndexOptions::None)
            else {
                return refuse(&f.field_number.to_string(), "not an indexed field");
            };
            if !seen.insert(f.field_number) {
                return refuse(&info.name, "given twice");
            }
            if f.norm.is_some() == info.omit_norms {
                return refuse(&info.name, "a norm where the field has none, or none given");
            }
            let positions = has_positions(info);
            // Two equal terms have equal hashes, which are at hand.
            hashes.clear();
            hashes.extend_from_slice(f.terms.hashes());
            hashes.sort_unstable();
            if hashes.windows(2).any(|w| w[0] == w[1]) {
                let mut terms = HashSet::with_capacity(f.terms.len());
                if !f.terms.iter().all(|t| terms.insert(t.term)) {
                    return refuse(&info.name, "a term given twice");
                }
            }
            let mut length = 0i32;
            for t in f.terms.iter() {
                if t.term.len() > MAX_TERM_BYTES {
                    return refuse(&info.name, "a term too long");
                }
                if t.freq < 1 || (info.index_options == IndexOptions::Docs && t.freq != 1) {
                    return refuse(&info.name, "a frequency out of range");
                }
                // `FieldInvertState.length` is an `int`.
                match length.checked_add(t.freq) {
                    Some(l) => length = l,
                    None => return refuse(&info.name, "too many tokens"),
                }
                let expected = if positions {
                    usize::try_from(t.freq)
                } else {
                    Ok(0)
                };
                if Ok(t.positions.len()) != expected
                    || t.positions.first().is_some_and(|&p| p < 0)
                    || t.positions.windows(2).any(|w| w[0] > w[1])
                {
                    return refuse(&info.name, "positions that do not match the frequency");
                }
                if !t.offsets.is_empty() || !t.payloads.is_empty() {
                    return refuse(&info.name, "offsets or payloads");
                }
            }
        }
        for p in &doc.points {
            let Some(info) = usize::try_from(p.field_number)
                .ok()
                .and_then(|n| self.fields().get(n))
                .filter(|i| i.point_dimension_count > 0)
            else {
                return refuse(&p.field_number.to_string(), "not a points field");
            };
            let bytes = info
                .point_dimension_count
                .saturating_mul(info.point_num_bytes);
            let fits = |v: &FieldValue| matches!(v, FieldValue::Binary(b) if i32::try_from(b.len()) == Ok(bytes));
            if !fits(&p.value) {
                return refuse(&info.name, "a point of another shape");
            }
        }
        self.check_doc_values(&doc.doc_values)?;
        let mut seen = HashSet::new();
        for v in &doc.vectors {
            let name = &v.field_name;
            let Some(info) = self
                .number(name)
                .and_then(|n| self.fields().get(n))
                .filter(|i| i.vector_dimension > 0)
            else {
                return refuse(name, "not a vector field");
            };
            if !seen.insert(name.as_str()) {
                return refuse(name, "given twice");
            }
            let (encoding, len) = match &v.value {
                VectorValue::Float32(f) => {
                    if f.iter().any(|x| !x.is_finite()) {
                        return refuse(name, "a value that is not finite");
                    }
                    (VectorEncoding::Float32, f.len())
                }
                VectorValue::Byte(b) => (VectorEncoding::Byte, b.len()),
            };
            if encoding != info.vector_encoding || i32::try_from(len) != Ok(info.vector_dimension) {
                return refuse(name, "a vector of another encoding or dimension");
            }
        }
        Ok(())
    }
}

impl Schema {
    fn check_doc_values(&self, values: &[StoredField]) -> Result<()> {
        let refuse =
            |field: &str, why: &str| Err(Error::InvalidDocument(format!("field {field}: {why}")));
        for (i, v) in values.iter().enumerate() {
            let info = usize::try_from(v.field_number).ok();
            let Some(info) = info.and_then(|n| self.fields().get(n)) else {
                return refuse(&v.field_number.to_string(), "not a field");
            };
            let (single, taken) = match (info.doc_values_type, &v.value) {
                (DocValuesType::Numeric, FieldValue::Long(_)) => (true, true),
                (DocValuesType::SortedNumeric, FieldValue::Long(_)) => (false, true),
                (DocValuesType::Binary | DocValuesType::Sorted, FieldValue::Binary(b)) => {
                    (true, b.len() <= MAX_TERM_BYTES)
                }
                (DocValuesType::SortedSet, FieldValue::Binary(b)) => {
                    (false, b.len() <= MAX_TERM_BYTES)
                }
                _ => (false, false),
            };
            if !taken {
                return refuse(&info.name, "a doc value of another type, or too long");
            }
            let mut before = values.iter().take(i);
            if single && before.any(|b| b.field_number == v.field_number) {
                return refuse(&info.name, "several doc values where it has one");
            }
        }
        Ok(())
    }
}

/// The storage takes its schema from a writer, which writes nothing.
fn storage(fields: &[FieldInfo]) -> lucene_index::index_writer::Result<VersionBuffer> {
    let nowhere = ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&nowhere, Vec::new(), "Lucene104", LATEST)?;
    writer.enable_explicit_documents()?;
    for f in fields {
        writer.register_field(f.clone())?;
    }
    VersionBuffer::new(&writer)
}

/// `IndexWriter.MAX_TERM_LENGTH`.
pub(crate) const MAX_TERM_BYTES: usize = 32_766;

/// Whether `info`'s postings hold positions.
pub(crate) fn has_positions(info: &FieldInfo) -> bool {
    info.index_options == IndexOptions::DocsAndFreqsAndPositions
}

/// A document already analysed: the caller tokenises, so it can use its own
/// analyzers. [`Document::with_text`] and [`Document::with_keyword`] build
/// the usual shapes.
#[derive(Debug, Clone, Default)]
pub struct Document {
    pub inverted: Vec<InvertedField>,
    /// `FieldValue::Binary` of a point's packed bytes; several of one field
    /// for a document with several values.
    pub points: Vec<StoredField>,
    pub vectors: Vec<DocumentVector>,
    /// What [`crate::Snapshot::columns`] reads: `FieldValue::Long` for
    /// `NUMERIC` and `SORTED_NUMERIC`, `FieldValue::Binary` for the others;
    /// several of one `SORTED_NUMERIC` or `SORTED_SET` field. At most 32,766
    /// bytes each.
    pub doc_values: Vec<StoredField>,
}

impl Document {
    /// Adds a text field indexed with positions (its schema's
    /// `DocsAndFreqsAndPositions`, norms kept) from its tokens in order.
    #[must_use]
    pub fn with_text<T: AsRef<[u8]>>(mut self, field_number: i32, tokens: &[T]) -> Self {
        let mut by_term: BTreeMap<&[u8], Vec<i32>> = BTreeMap::new();
        for (p, t) in tokens.iter().enumerate() {
            by_term
                .entry(t.as_ref())
                .or_default()
                .push(i32::try_from(p).unwrap_or(i32::MAX));
        }
        let bytes = by_term
            .keys()
            .map(|t| t.len())
            .fold(0, usize::saturating_add);
        let mut terms = InvertedTerms::with_capacity(by_term.len(), bytes, tokens.len());
        for (t, positions) in &by_term {
            let freq = i32::try_from(positions.len()).unwrap_or(i32::MAX);
            terms.push::<&[u8]>(t, freq, positions, &[], &[]);
        }
        let length = u32::try_from(tokens.len()).unwrap_or(u32::MAX);
        self.inverted.push(InvertedField {
            field_number,
            terms,
            // `Similarity.computeNorm`: a Java `byte`, widened.
            norm: Some(i64::from(small_float::int_to_byte4(length).cast_signed())),
        });
        self
    }

    /// Adds an exact-match field (its schema's `Docs`, norms omitted).
    #[must_use]
    pub fn with_keyword(mut self, field_number: i32, value: &[u8]) -> Self {
        let mut terms = InvertedTerms::with_capacity(1, value.len(), 1);
        terms.push::<&[u8]>(value, 1, &[], &[], &[]);
        self.inverted.push(InvertedField {
            field_number,
            terms,
            norm: None,
        });
        self
    }

    /// Adds a number to a field of one-dimensional points of 8 bytes
    /// (`LongPoint`): what `PointsRangeQuery` finds.
    #[must_use]
    pub fn with_long(mut self, field_number: i32, value: i64) -> Self {
        self.points.push(StoredField {
            field_number,
            value: FieldValue::Binary(pack_i64(value).to_vec()),
        });
        self
    }

    /// Adds a number to a field of `NUMERIC` or `SORTED_NUMERIC` doc values.
    #[must_use]
    pub fn with_number(mut self, field_number: i32, value: i64) -> Self {
        self.doc_values.push(StoredField {
            field_number,
            value: FieldValue::Long(value),
        });
        self
    }

    /// Adds bytes to a field of `BINARY`, `SORTED` or `SORTED_SET` doc
    /// values.
    #[must_use]
    pub fn with_bytes(mut self, field_number: i32, value: &[u8]) -> Self {
        self.doc_values.push(StoredField {
            field_number,
            value: FieldValue::Binary(value.to_vec()),
        });
        self
    }

    /// Adds a float vector.
    #[must_use]
    pub fn with_vector(mut self, field: &str, vector: Vec<f32>) -> Self {
        self.vectors.push(DocumentVector::float32(field, vector));
        self
    }
}

/// One key's change in a commit.
#[derive(Debug, Clone)]
pub struct Change {
    /// The caller's row key, at most 32,766 bytes.
    pub key: Vec<u8>,
    /// The key's new document, or `None` to delete it.
    pub doc: Option<Document>,
}

impl Change {
    /// Inserts `key` or replaces its document.
    pub fn upsert(key: impl Into<Vec<u8>>, doc: Document) -> Self {
        Change {
            key: key.into(),
            doc: Some(doc),
        }
    }

    /// Deletes `key`; nothing happens when it has no document.
    pub fn delete(key: impl Into<Vec<u8>>) -> Self {
        Change {
            key: key.into(),
            doc: None,
        }
    }
}

/// Checks a batch whole, before any of it is applied.
pub(crate) fn check_batch(schema: &Schema, changes: &[Change]) -> Result<()> {
    let mut keys = HashSet::with_capacity(changes.len());
    for c in changes {
        if c.key.len() > MAX_TERM_BYTES {
            return Err(Error::InvalidDocument("a key too long".into()));
        }
        if !keys.insert(c.key.as_slice()) {
            return Err(Error::DuplicateKey);
        }
        if let Some(doc) = &c.doc {
            schema.check(doc)?;
        }
    }
    Ok(())
}
