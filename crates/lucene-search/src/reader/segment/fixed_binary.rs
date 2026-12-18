//! Locally backed scoring over a fixed-width binary column.

use std::sync::Arc;

use lucene_codecs::doc_values::BinaryEntry;
use lucene_codecs::indexed_disi::DisiCursor;
use lucene_store::Input;

use super::*;

/// Fixed-width values and their document index, backed locally for scoring.
#[derive(Debug)]
pub struct LocalFixedBinaryColumn {
    values: Input,
    sparse: Option<Input>,
    width: usize,
    max_doc: i32,
    dense_rank_power: u8,
    jumps: i16,
}

impl LocalFixedBinaryColumn {
    fn open(entry: &BinaryEntry, data: &Arc<Input>, max_doc: i32) -> Result<Self> {
        let (offset, len) = bounds(entry.data_offset, entry.data_length)?;
        let width = usize::try_from(entry.max_length).map_err(|_| invalid_column())?;
        let count = usize::try_from(entry.num_docs_with_field).map_err(|_| invalid_column())?;
        if width.checked_mul(count) != Some(len) {
            return Err(invalid_column());
        }
        if entry.docs_with_field_offset < 0
            && (!entry.is_dense() || entry.num_docs_with_field != max_doc)
        {
            return Err(invalid_column());
        }
        let sparse = if entry.docs_with_field_offset >= 0 {
            let (start, len) = bounds(entry.docs_with_field_offset, entry.docs_with_field_length)?;
            let source = if entry.disi.is_separate() {
                entry.disi.separate_input().ok_or_else(invalid_column)?
            } else {
                data
            };
            Some(Input::local_slice(source, start, len)?)
        } else {
            None
        };
        let values = Input::local_slice(data, offset, len)?;
        Ok(Self {
            values,
            sparse,
            width,
            max_doc,
            dense_rank_power: entry.dense_rank_power,
            jumps: entry.jump_table_entry_count,
        })
    }

    /// A cursor that can score documents while this column holds its inputs.
    pub fn cursor(&self) -> LocalFixedBinaryCursor<'_> {
        LocalFixedBinaryCursor {
            column: self,
            documents: self
                .sparse
                .as_deref()
                .map(|bytes| DisiCursor::new(bytes, self.dense_rank_power, self.jumps)),
            value: &[],
        }
    }
}

fn bounds(offset: i64, length: i64) -> Result<(usize, usize)> {
    Ok((
        usize::try_from(offset).map_err(|_| invalid_column())?,
        usize::try_from(length).map_err(|_| invalid_column())?,
    ))
}

fn invalid_column() -> Error {
    Error::IllegalState("invalid fixed-width binary doc-values span".into())
}

/// A cursor over exact document ids in a local binary column.
pub struct LocalFixedBinaryCursor<'a> {
    column: &'a LocalFixedBinaryColumn,
    documents: Option<DisiCursor<'a>>,
    value: &'a [u8],
}

impl LocalFixedBinaryCursor<'_> {
    /// Positions the cursor on `doc` and returns whether it has a value.
    ///
    /// # Errors
    ///
    /// A malformed sparse document index or an invalid value span.
    pub fn advance_exact(&mut self, doc: i32) -> Result<bool> {
        self.value = &[];
        if !(0..self.column.max_doc).contains(&doc) {
            return Ok(false);
        }
        let ordinal = match &mut self.documents {
            Some(documents) => {
                if doc < documents.doc_id() {
                    documents.reset();
                }
                documents.advance_exact(doc)?
            }
            None => usize::try_from(doc).ok(),
        };
        let Some(ordinal) = ordinal else {
            return Ok(false);
        };
        let start = ordinal
            .checked_mul(self.column.width)
            .ok_or_else(invalid_column)?;
        let end = start
            .checked_add(self.column.width)
            .ok_or_else(invalid_column)?;
        self.value = self
            .column
            .values
            .get(start..end)
            .ok_or_else(invalid_column)?;
        Ok(true)
    }

    /// The current value, empty when the last document had none.
    pub fn binary_value(&self) -> &[u8] {
        self.value
    }
}

impl SegmentReader {
    /// Prepares a physical fixed-width binary column for local scoring.
    /// Virtual columns can be read through ordinary binary doc values.
    ///
    /// # Errors
    ///
    /// The fixed-width field is masked or compressed, its metadata is
    /// inconsistent, or the local input tier cannot stage it.
    pub fn local_fixed_binary_column(&self, field: &str) -> Result<Option<LocalFixedBinaryColumn>> {
        let Some(info) = self.field_infos().field_by_name(field) else {
            return Ok(None);
        };
        let Some((_, input)) = self.physical_doc_values_input_for_field(info.number) else {
            return Ok(None);
        };
        let Some(entry) = self
            .doc_values_for_field(info.number)
            .and_then(|(meta, _)| meta.binary_entry(info.number))
        else {
            return Ok(None);
        };
        if entry.is_empty_field() {
            return Ok(None);
        }
        if entry.mask.is_some() || entry.substring.is_some() || !entry.is_fixed_length() {
            return Err(Error::IllegalState(
                "local fixed-width access requires unmasked, plain binary doc values".into(),
            ));
        }
        LocalFixedBinaryColumn::open(entry, input, self.max_doc).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_codecs::doc_values::{parse_meta, write_single_dense_binary_field};
    use lucene_codecs::field_infos::{DocValuesType, FieldInfo, FieldInfos};

    #[test]
    fn invalid_dense_lengths_or_doc_counts_are_rejected_before_staging() {
        let id = [5; 16];
        let values = vec![vec![1, 2], vec![3, 4]];
        let (meta, data, _) = write_single_dense_binary_field(0, &values, 2, &id, "").unwrap();
        let mut field = FieldInfo::new("v", 0);
        field.doc_values_type = DocValuesType::Binary;
        let infos = FieldInfos::new(vec![field]).unwrap();
        let (_, parsed) = parse_meta(&meta, &id, "", &infos).unwrap();
        let entry = parsed.binary_entry(0).unwrap();
        let input = Arc::new(Input::Owned(data));
        let mut short = entry.clone();
        short.data_length = 3;
        let mut negative = entry.clone();
        negative.data_offset = -1;
        for (invalid, max_doc) in [(&short, 2), (&negative, 2), (entry, 3)] {
            assert!(
                matches!(LocalFixedBinaryColumn::open(invalid,&input,max_doc),Err(Error::IllegalState(message)) if message.contains("binary doc-values span"))
            );
        }
        let column = LocalFixedBinaryColumn::open(entry, &input, 2).unwrap();
        let mut cursor = column.cursor();
        for outside in [-1, 2, i32::MAX] {
            assert!(cursor.advance_exact(1).unwrap());
            assert_eq!(cursor.binary_value(), [3, 4]);
            assert!(!cursor.advance_exact(outside).unwrap());
            assert!(cursor.binary_value().is_empty());
        }
    }
}
