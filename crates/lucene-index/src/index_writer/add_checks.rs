//! What an add or an update refuses before anything is buffered: a block a
//! sorted index cannot flush, positions `IndexingChain.PerField.invert` would
//! refuse, and doc values too long for a dictionary.

use super::{Document, Error, FieldInfo, FieldValue, IndexingConfig, Result};
use crate::buffered_updates::DocValuesUpdate;
use crate::document::check_dictionary_value;
use crate::segment_info;
use lucene_codecs::field_infos::DocValuesType;

impl IndexingConfig {
    /// `DocumentsWriterPerThread.updateDocuments`' refusal: a block of `docs`
    /// documents cannot be added to a writer with an index sort and no
    /// parent field. Every entry point that adds a block checks this before
    /// it reserves or buffers anything (`check-port-invariants.py`'s
    /// block-guard rule).
    pub(crate) fn check_block(&self, docs: usize) -> Result<()> {
        if docs > 1 && self.index_sort.is_some() && self.parent_field.is_none() {
            return Err(Error::BlocksWithIndexSortNeedParentField);
        }
        Ok(())
    }

    /// `IndexingChain.PerField.invert`'s position guards for `doc`'s postings
    /// fields: a position past [`crate::indexing_chain::MAX_POSITION`], or one
    /// that overflowed `int`, refuses the document with Java's message, before
    /// anything is buffered. Inversion runs at flush here, so the positions
    /// are counted now, and only when the field's bytes, values and gaps
    /// could reach the limit at all: every token, and every hole a token
    /// leaves, takes at least one byte of its value.
    fn check_positions(&self, doc: &Document) -> Result<()> {
        use crate::indexing_chain::MAX_POSITION;
        let gap = i64::from(self.position_increment_gap);
        for config in &self.postings_fields {
            let values = || {
                doc.fields
                    .iter()
                    .filter(|f| f.field_number == config.field_number)
                    .filter_map(|f| f.value.as_text())
            };
            let bound = values().fold(0i64, |sum, text| {
                let len = i64::try_from(text.len()).unwrap_or(i64::MAX);
                sum.saturating_add(len.saturating_add(1).saturating_add(gap.max(0)))
            });
            if bound <= i64::from(MAX_POSITION) {
                continue;
            }
            let analyzer = self.analyzer();
            let mut position = -1i64;
            let mut refused = None;
            for text in values() {
                let (final_inc, _) = analyzer.for_each_token(text, |_, _, _, inc| {
                    position = position.saturating_add(i64::from(inc));
                    if refused.is_none() && position > i64::from(MAX_POSITION) {
                        refused = Some(position);
                    }
                });
                if let Some(at) = refused {
                    let name = &config.name;
                    let message = if at > i64::from(i32::MAX) {
                        format!("position overflowed Integer.MAX_VALUE for field '{name}'")
                    } else {
                        format!(
                            "position {at} is too large for field '{name}': max allowed \
                             position is {MAX_POSITION}"
                        )
                    };
                    return Err(Error::Document(crate::document::illegal(message)));
                }
                position = position
                    .saturating_add(i64::from(final_inc))
                    .saturating_add(gap);
            }
        }
        Ok(())
    }

    /// The values [`Self::doc_values_fields`]' columns take from `doc`:
    /// [`check_dictionary_value`]'s limit.
    fn check_doc_values(&self, doc: &Document) -> Result<()> {
        for config in &self.doc_values_fields {
            if !matches!(
                config.doc_values_type,
                DocValuesType::Sorted | DocValuesType::SortedSet
            ) {
                continue;
            }
            for f in &doc.fields {
                if f.field_number != config.field_number {
                    continue;
                }
                let len = match &f.value {
                    FieldValue::Binary(b) => b.len(),
                    FieldValue::String(s) => s.len(),
                    FieldValue::Shared(s) => s.len(),
                    _ => 0,
                };
                check_dictionary_value(&config.name, config.doc_values_type, len)?;
            }
        }
        Ok(())
    }

    /// Refuses a writer whose segments hold more than stored fields.
    pub(crate) fn check_stored_only(&self) -> Result<()> {
        let stored_only = !self.explicit
            && self.index_sort.is_none()
            && self.postings_fields.is_empty()
            && self.doc_values_fields.is_empty()
            && self.points_fields.is_empty()
            && self.vector_fields.is_empty()
            && self.term_vector_fields.is_empty()
            && self.custom_freq_postings_field.is_none();
        if stored_only {
            Ok(())
        } else {
            Err(Error::StoredOnlyUpdate)
        }
    }

    /// What an add checks of `doc` before anything is buffered.
    pub(crate) fn check_document(&self, doc: &Document) -> Result<()> {
        self.check_positions(doc)?;
        self.check_doc_values(doc)
    }

    /// Java's `globalFieldNumberMap.verifyOrCreateDvOnlyField(field, dvType,
    /// …)`, against this port's fixed field list: the field must exist and its
    /// declared `DocValuesType` must match the update's kind. Java can *create*
    /// the field; this port cannot (the field list is fixed at
    /// [`crate::index_writer::IndexWriter::open`], see the module doc), so an
    /// unknown field is an error rather than an implicit schema change.
    pub(crate) fn verify_doc_values_update_field(&self, update: &DocValuesUpdate) -> Result<()> {
        let Some(info) = self.field_by_name(update.field()) else {
            return Err(Error::UnknownDocValuesUpdateField(
                update.field().to_string(),
            ));
        };
        let ok = match update {
            DocValuesUpdate::Numeric { .. } => info.doc_values_type == DocValuesType::Numeric,
            DocValuesUpdate::Binary { .. } => info.doc_values_type == DocValuesType::Binary,
        };
        if !ok {
            return Err(Error::WrongDocValuesUpdateType {
                field: update.field().to_string(),
                declared: format!("{:?}", info.doc_values_type),
            });
        }
        doc_values_only(info)?;
        self.verify_not_index_sort_field(update.field())
    }

    /// `IndexWriter.updateNumericDocValue`/`updateBinaryDocValue`/
    /// `buildDocValuesUpdate`: `if (config.getIndexSortFields().contains(field))
    /// throw new IllegalArgumentException("cannot update docvalues field
    /// involved in the index sort, ...")`. The segment's *physical* order is
    /// defined by this column, and a doc-values update rewrites the column
    /// without moving any document, so the segment would keep claiming a sort
    /// it no longer satisfies -- silently, since nothing re-checks the order
    /// after an update.
    pub(crate) fn verify_not_index_sort_field(&self, field: &str) -> Result<()> {
        if let Some(sort) = &self.index_sort {
            if sort.iter().any(|sf| sf.field == field) {
                return Err(Error::DocValuesUpdateOnIndexSortField {
                    field: field.to_string(),
                    sort: segment_info::describe_index_sort(Some(sort)),
                });
            }
        }
        Ok(())
    }
}

/// That `field` holds nothing but doc values: an update rewrites those
/// alone, and its points, postings or vectors would keep the old value. Java
/// refuses a field with a skip index too; this writer rewrites that with the
/// column.
pub(super) fn doc_values_only(field: &FieldInfo) -> Result<()> {
    let also = if field.point_dimension_count != 0 {
        "is also indexed with points"
    } else if field.index_options != lucene_codecs::field_infos::IndexOptions::None {
        "is also indexed with postings"
    } else if field.vector_dimension != 0 {
        "is also indexed with vectors"
    } else {
        return Ok(());
    };
    Err(Error::NotDocValuesOnlyField {
        field: field.name.clone(),
        also,
    })
}

#[cfg(test)]
mod tests;
