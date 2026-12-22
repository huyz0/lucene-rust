//! A buffered run's doc values, encoded a field at a time.

use lucene_codecs::field_infos::DocValuesType;

use super::{DocValuesFieldConfig, Error, IndexingConfig, Result, ID_LENGTH};

/// A run of buffered documents' doc values, kept as columns and encoded a
/// field at a time when a reader first reads that field.
pub struct LazyDocValues {
    cfg: std::sync::Arc<IndexingConfig>,
    columns: Vec<(i32, crate::concurrent_writer::DocValuesRun)>,
    max_doc: i32,
    /// The fields to give a skip index; `None` for those whose schema has
    /// one.
    skip_indexes: Option<Vec<i32>>,
}

/// One field's doc values as a `.dvm`/`.dvd` pair of their own.
#[derive(Debug)]
pub struct EncodedDocValues {
    pub dvm: Vec<u8>,
    pub dvd: Vec<u8>,
    /// The `.dvs`: the field's skip index, when its schema has one.
    pub dvs: Vec<u8>,
    /// The `.dvp` of a version-3 pair (Lucene 10.6), `None` before.
    pub dvp: Option<Vec<u8>>,
    /// The pair's codec suffix (`Lucene90_0`), for parsing the `.dvm`.
    pub segment_suffix: String,
}

impl LazyDocValues {
    /// Whether `columns` hold every doc-values field of `present` in its
    /// own type, so that each encodes from its column as a written segment
    /// would hold it; and the writer's codec checks no doc values (a check
    /// would fail a read).
    pub(crate) fn covers(
        cfg: &IndexingConfig,
        columns: &[(i32, crate::concurrent_writer::DocValuesRun)],
        present: &[i32],
    ) -> bool {
        cfg.codec.is_none()
            && cfg
                .fields
                .iter()
                .filter(|f| present.contains(&f.number) && f.doc_values_type != DocValuesType::None)
                .all(|f| {
                    columns
                        .iter()
                        .any(|(n, c)| *n == f.number && c.doc_values_type() == f.doc_values_type)
                })
    }

    pub(crate) fn new(
        cfg: std::sync::Arc<IndexingConfig>,
        columns: Vec<(i32, crate::concurrent_writer::DocValuesRun)>,
        max_doc: i32,
    ) -> Self {
        Self {
            cfg,
            columns,
            max_doc,
            skip_indexes: None,
        }
    }

    /// With a skip index for `fields` alone, whatever the schema says: for a
    /// reader whose `FieldInfo`s say so.
    pub(crate) fn with_skip_indexes(mut self, fields: Vec<i32>) -> Self {
        self.skip_indexes = Some(fields);
        self
    }

    /// Keyword field `field_number`'s values as they arrived, read in
    /// place; `None` for a field of another type or without a column.
    pub fn keyword_run(
        &self,
        field_number: i32,
    ) -> Option<crate::concurrent_writer::KeywordRun<'_>> {
        self.columns
            .iter()
            .find(|(n, _)| *n == field_number)
            .and_then(|(_, r)| r.keyword())
    }

    /// The fields with a column.
    pub fn fields(&self) -> impl Iterator<Item = i32> + '_ {
        self.columns.iter().map(|(n, _)| *n)
    }

    /// Field `field_number`'s doc values as a segment `segment_id` would
    /// hold them, `None` when no document has it.
    pub fn encode(
        &self,
        field_number: i32,
        segment_id: &[u8; ID_LENGTH],
    ) -> Result<Option<EncodedDocValues>> {
        let Some(info) = self.cfg.fields.iter().find(|f| f.number == field_number) else {
            return Ok(None);
        };
        let config = DocValuesFieldConfig {
            name: info.name.clone(),
            field_number,
            doc_values_type: info.doc_values_type,
            skip_index: match &self.skip_indexes {
                Some(fields) => fields.contains(&field_number),
                None => {
                    info.doc_values_skip_index_type
                        != lucene_codecs::field_infos::DocValuesSkipIndexType::None
                }
            },
        };
        let Some((_, run)) = self.columns.iter().find(|(n, _)| *n == field_number) else {
            return Ok(None);
        };
        let column = run.build().ok_or_else(|| {
            Error::LiveSearch(format!(
                "field {field_number}'s buffered doc values do not match their documents"
            ))
        })?;
        let Some(groups) = self.cfg.build_prebuilt_doc_values_groups(
            &[(field_number, column)],
            self.max_doc,
            std::slice::from_ref(&config),
            &[info.name.as_str()],
            segment_id,
            false,
        ) else {
            return Ok(None);
        };
        Ok(groups?.into_iter().next().map(|g| EncodedDocValues {
            segment_suffix: format!("{}_{}", g.format_name, g.suffix),
            dvm: g.dvm,
            dvd: g.dvd,
            dvs: g.dvs,
            dvp: g.dvp,
        }))
    }
}
