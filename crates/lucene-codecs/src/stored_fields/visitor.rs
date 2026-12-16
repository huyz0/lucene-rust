//! The stored-fields visitor API: `StoredFieldVisitor` and `DocumentStoredFieldVisitor`.

use super::{Document, FieldValue, Result, StoredField};

/// What a [`StoredFieldVisitor`] wants done with the field it was just asked
/// about -- port of `StoredFieldVisitor.Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitStatus {
    /// `Status.YES`: decode the value and call the matching `*_field` method.
    Yes,
    /// `Status.NO`: skip the value's bytes without decoding it.
    No,
    /// `Status.STOP`: stop reading this document entirely; every remaining
    /// field is left undecoded.
    Stop,
}

/// Port of `org.apache.lucene.index.StoredFieldVisitor`: the pull-free half
/// of stored-field retrieval, where the reader hands the caller one field at
/// a time and the caller decides -- *before the value is decoded* -- whether
/// it wants it, does not want it, or is done.
///
/// [`StoredFieldsReader::document`](super::StoredFieldsReader::document) materialises every field of a document
/// into an owned [`Document`], so retrieving one field of a wide document
/// costs a `String`/`Vec` for every other field too. Java never pays that:
/// `Lucene90CompressingStoredFieldsReader.document(docID, visitor)` asks
/// `needsField` first and calls `skipField` (which only advances the cursor)
/// for a `NO`, so an unwanted field costs its length vint and nothing else.
///
/// Every value method has a no-op default, exactly as Java's abstract class
/// does -- a visitor that only wants strings overrides `string_field` and
/// leaves the rest. `needs_field` has no default, because a visitor that does
/// not answer it has not said what it is for.
///
/// **Fields are identified by number, not by `FieldInfo`.** This reader
/// decodes `.fdt` alone and has never been handed a `FieldInfos` (see
/// [`open`](super::open)'s signature); the field *number* is what the wire format
/// actually carries, and a caller that wants names already has the `.fnm`
/// mapping that [`crate::field_infos`] produced.
pub trait StoredFieldVisitor {
    /// `StoredFieldVisitor.needsField(FieldInfo)`.
    fn needs_field(&mut self, field_number: i32) -> Result<VisitStatus>;

    /// `StoredFieldVisitor.stringField(FieldInfo, String)`. Borrowed, not
    /// owned: a visitor that only measures or matches the value never
    /// allocates it.
    fn string_field(&mut self, _field_number: i32, _value: &str) -> Result<()> {
        Ok(())
    }

    /// `StoredFieldVisitor.binaryField(FieldInfo, byte[])`.
    fn binary_field(&mut self, _field_number: i32, _value: &[u8]) -> Result<()> {
        Ok(())
    }

    /// `StoredFieldVisitor.intField(FieldInfo, int)`.
    fn int_field(&mut self, _field_number: i32, _value: i32) -> Result<()> {
        Ok(())
    }

    /// `StoredFieldVisitor.longField(FieldInfo, long)`.
    fn long_field(&mut self, _field_number: i32, _value: i64) -> Result<()> {
        Ok(())
    }

    /// `StoredFieldVisitor.floatField(FieldInfo, float)`.
    fn float_field(&mut self, _field_number: i32, _value: f32) -> Result<()> {
        Ok(())
    }

    /// `StoredFieldVisitor.doubleField(FieldInfo, double)`.
    fn double_field(&mut self, _field_number: i32, _value: f64) -> Result<()> {
        Ok(())
    }

    /// Called once before the first field with the document's serialized
    /// length and stored-field count, so a visitor that copies the values
    /// out can size its buffer once. Rust-only: Java's visitor has no such
    /// hook (it grows its `byte[]`s instead).
    fn document_size(&mut self, _serialized_len: usize, _num_stored_fields: i64) {}

    /// A `STRING`/`BYTE_ARR` value at least this long that the visitor said
    /// [`VisitStatus::Yes`] to is not decoded: [`Self::deferred_field`] is
    /// told its length instead, and the visitor reads it later if it turns
    /// out to be wanted. Rust-only; the default defers nothing.
    fn defer_values_from(&self) -> usize {
        usize::MAX
    }

    /// A value [`Self::defer_values_from`] left undecoded: its field, whether
    /// it is a string, and its length in bytes.
    fn deferred_field(&mut self, _field_number: i32, _string: bool, _length: usize) -> Result<()> {
        Ok(())
    }
}

/// Port of `DocumentStoredFieldVisitor`: collects the fields it is asked for
/// into a [`Document`], skipping every other field's bytes.
///
/// [`DocumentVisitor::all`] accepts everything and is exactly what
/// [`parse_document`](super::parse_document) runs; [`DocumentVisitor::for_fields`] accepts only the
/// listed field numbers, which is the one-field-of-a-wide-document case.
#[derive(Debug, Clone, Default)]
pub struct DocumentVisitor {
    /// `None` == accept every field (Java's no-argument constructor).
    wanted: Option<Vec<i32>>,
    pub(super) doc: Document,
}

impl DocumentVisitor {
    /// `new DocumentStoredFieldVisitor()`: takes every field.
    pub fn all() -> Self {
        Self {
            wanted: None,
            doc: Document::default(),
        }
    }

    /// `new DocumentStoredFieldVisitor(Set<String> fieldsToLoad)`, by field
    /// number: takes only these fields and skips the rest.
    pub fn for_fields(field_numbers: &[i32]) -> Self {
        Self {
            wanted: Some(field_numbers.to_vec()),
            doc: Document::default(),
        }
    }

    /// `DocumentStoredFieldVisitor.getDocument()`.
    pub fn into_document(self) -> Document {
        self.doc
    }

    /// The fields collected so far, without consuming the visitor.
    pub fn document(&self) -> &Document {
        &self.doc
    }

    fn push(&mut self, field_number: i32, value: FieldValue) {
        self.doc.fields.push(StoredField {
            field_number,
            value,
        });
    }
}

impl StoredFieldVisitor for DocumentVisitor {
    fn needs_field(&mut self, field_number: i32) -> Result<VisitStatus> {
        // Java's `DocumentStoredFieldVisitor` answers NO, never STOP, even
        // once it has everything it asked for: the fields of a document are
        // in no particular order, so a wanted field can still follow an
        // unwanted one.
        Ok(match &self.wanted {
            None => VisitStatus::Yes,
            Some(w) if w.contains(&field_number) => VisitStatus::Yes,
            Some(_) => VisitStatus::No,
        })
    }

    fn string_field(&mut self, field_number: i32, value: &str) -> Result<()> {
        self.push(field_number, FieldValue::String(value.to_string()));
        Ok(())
    }

    fn binary_field(&mut self, field_number: i32, value: &[u8]) -> Result<()> {
        self.push(field_number, FieldValue::Binary(value.to_vec()));
        Ok(())
    }

    fn int_field(&mut self, field_number: i32, value: i32) -> Result<()> {
        self.push(field_number, FieldValue::Int(value));
        Ok(())
    }

    fn long_field(&mut self, field_number: i32, value: i64) -> Result<()> {
        self.push(field_number, FieldValue::Long(value));
        Ok(())
    }

    fn float_field(&mut self, field_number: i32, value: f32) -> Result<()> {
        self.push(field_number, FieldValue::Float(value));
        Ok(())
    }

    fn double_field(&mut self, field_number: i32, value: f64) -> Result<()> {
        self.push(field_number, FieldValue::Double(value));
        Ok(())
    }
}
