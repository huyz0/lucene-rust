//! Operation-local installed norms output and returned-error cleanup.

use crate::created_outputs::CreatedOutputs;
use lucene_codecs::field_infos::FieldInfo;
use lucene_codecs::norms::{self, NormsColumn, NormsField};
use lucene_codecs::norms_writer::{self, NormsWriteState, NormsWriterFactory};
#[cfg(test)]
use lucene_store::Directory;

/// Writes `columns`, by field number, through the installed consumer before publication.
/// Only files successfully created by this operation are removed on error.
pub(crate) fn write_installed(
    factory: &dyn NormsWriterFactory,
    state: NormsWriteState<'_>,
    field_infos: &[FieldInfo],
    columns: &[(i32, NormsColumn)],
) -> norms::Result<Vec<String>> {
    let outputs = CreatedOutputs::new(state.directory);
    let result = norms_writer::with_writer(
        factory,
        NormsWriteState {
            directory: &outputs,
            ..state
        },
        |writer| {
            for &(number, ref column) in columns {
                let field = field_infos
                    .iter()
                    .find(|field| field.number == number)
                    .ok_or(norms::Error::UnknownFieldNumber(number))?;
                // The installed consumer's shapes, one field at a time.
                if usize::try_from(state.max_doc).is_ok_and(|m| m == column.len()) {
                    let values: Vec<i64> = column.values().collect();
                    writer.add_norms_field(field, NormsField::Dense(number, &values))?;
                } else {
                    let pairs: Vec<(i32, i64)> = column.pairs().collect();
                    writer.add_norms_field(field, NormsField::Sparse(number, &pairs))?;
                }
            }
            Ok::<_, norms::Error>(())
        },
    );
    if let Err(error) = result {
        for name in outputs.files().iter() {
            let _ = state.directory.delete_file(name);
        }
        return Err(error);
    }
    let files = outputs.files().iter().cloned().collect();
    Ok(files)
}

#[cfg(test)]
mod tests;
