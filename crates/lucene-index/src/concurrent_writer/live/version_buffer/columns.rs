//! A version buffer's doc values as columns, made when a reader asks for
//! them: they are kept once, with the documents.

use lucene_codecs::field_infos::DocValuesSkipIndexType;

use super::*;
use crate::index_writer::{LazyDocValues, LeanParts};

impl VersionBuffer {
    /// The doc values of documents `docs` in each of the fields `fields`,
    /// the documents numbered from `docs.start`: a segment of nothing else,
    /// without the fields none of them has. A field of numbers gets
    /// a skip index where one helps, whatever its schema says.
    ///
    /// The values are copied, not encoded yet: that needs no buffer.
    ///
    /// # Errors
    /// For documents the buffer does not hold, a field without doc values or
    /// given twice, and for buffered data that does not decode.
    pub fn columns(&self, docs: Range<i32>, fields: &[i32]) -> Result<(LeanParts, LazyDocValues)> {
        let refuse = |why: &str| Err(explicit_error(why.to_string()));
        if self.cfg.codec.is_some() {
            return refuse("a caller's codec does not encode buffered columns");
        }
        let (Ok(from), Ok(to)) = (usize::try_from(docs.start), usize::try_from(docs.end)) else {
            return refuse("a negative document");
        };
        if from > to || docs.end > self.len() {
            return refuse("documents not in the version buffer");
        }
        let max_doc = docs.end.saturating_sub(docs.start);
        let mut runs: Vec<(i32, DocValuesRun)> = Vec::with_capacity(fields.len());
        for &number in fields {
            let info = self.cfg.field_by_number(number);
            let run = info.and_then(|f| DocValuesRun::empty(f.doc_values_type, max_doc));
            let Some(run) = run.filter(|_| runs.iter().all(|(n, _)| *n != number)) else {
                return refuse("not a doc-values field, or given twice");
            };
            runs.push((number, run));
        }
        self.explicit
            .for_each_doc_value(from, to, |doc, field, value| {
                let Some((_, run)) = runs.iter_mut().find(|(n, _)| *n == field) else {
                    return Ok(());
                };
                if run.add(i32::try_from(doc).unwrap_or(i32::MAX), &value) {
                    return Ok(());
                }
                Err(explicit_error(
                    "a doc value of another type, or too many bytes of them",
                ))
            })?;
        for (_, run) in &mut runs {
            run.finish();
        }
        runs.retain(|(_, run)| !run.is_empty());
        // Nothing but doc values: a reader misses nothing its fields name.
        let clustered = runs.iter().filter(|(_, run)| run.is_clustered());
        let clustered: Vec<i32> = clustered.map(|(n, _)| *n).collect();
        let infos = runs.iter().filter_map(|(n, _)| {
            let f = self.cfg.field_by_number(*n)?;
            let info = FieldInfo::new(f.name.clone(), *n);
            let skip_index = match clustered.contains(n) {
                true => DocValuesSkipIndexType::Range,
                false => DocValuesSkipIndexType::None,
            };
            Some(info.with_doc_values(f.doc_values_type, skip_index, -1))
        });
        let parts = LeanParts {
            field_infos: infos.collect(),
            max_doc,
            norms: None,
            points: None,
            segment_id: lucene_util::string_helper::random_id(),
        };
        let values =
            LazyDocValues::new(Arc::clone(&self.cfg), runs, max_doc).with_skip_indexes(clustered);
        Ok((parts, values))
    }
}
