//! Fields a merge hands over as it reads them, instead of as whole columns.

use super::{
    check_ascending_docs, write_binary_tail, write_ords_entry, DenseField, DvData, FieldsWriter,
    TermsDictWriter, WriteError, DOC_VALUES_TYPE_BINARY,
};

/// Takes a BINARY field's values in ascending document order.
#[derive(Debug)]
pub struct BinaryValuesWriter<'d> {
    data: &'d mut DvData,
    docs: Vec<i32>,
    lengths: Vec<u32>,
}

impl BinaryValuesWriter<'_> {
    /// Document `doc`'s value.
    pub fn add(&mut self, doc: i32, value: &[u8]) {
        self.docs.push(doc);
        self.lengths.push(value.len() as u32);
        self.data.extend_final(value);
    }
}

impl FieldsWriter<'_> {
    /// Whether [`Self::write_binary_with`] writes values as they come: a
    /// format that encodes a BINARY field as a whole takes the column
    /// ([`DenseField::BinaryColumn`]).
    pub fn streams_binary(&self) -> bool {
        self.format.substring.is_none()
    }

    /// A BINARY field whose values `each` adds: the bytes
    /// [`Self::write_field`] writes for the same [`DenseField::BinaryColumn`], without
    /// holding them.
    // ARITH: writer-side offsets into an append-only output.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn write_binary_with<E: From<WriteError>>(
        &mut self,
        field_number: i32,
        each: impl FnOnce(&mut BinaryValuesWriter<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.check_new(field_number)?;
        debug_assert!(self.streams_binary());
        let max_doc = self.max_doc;
        self.write_entry(field_number, None, |meta, data, _| {
            meta.push(DOC_VALUES_TYPE_BINARY);
            let data_offset = data.len() as i64;
            let mut values = BinaryValuesWriter {
                data,
                docs: Vec::new(),
                lengths: Vec::new(),
            };
            each(&mut values)?;
            let BinaryValuesWriter {
                data,
                docs,
                lengths,
            } = values;
            check_ascending_docs(&docs, max_doc)?;
            write_binary_tail(meta, data, data_offset, &docs, &lengths, max_doc);
            Ok(())
        })
    }

    /// A [`DenseField::SortedOrds`] or [`DenseField::SortedSetOrds`] whose
    /// dictionary is the `size` terms `each` adds; the column's own is not
    /// read.
    pub fn write_ords_with<E: From<WriteError>>(
        &mut self,
        field: &DenseField<'_>,
        size: usize,
        each: impl FnOnce(&mut TermsDictWriter<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.check_new(field.field_number())?;
        let max_doc = self.max_doc;
        self.write_entry(field.field_number(), Some(field), |meta, data, format| {
            write_ords_entry(meta, data, field, max_doc, format.adaptive)?;
            let mut terms = TermsDictWriter::new(meta, data, size);
            each(&mut terms)?;
            terms.finish(meta)?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
