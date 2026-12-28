//! The doc-values columns a check opens, each once however many fields read it.

use super::*;

/// A base, generation or resolved overlay column for [`check_doc_values`].
pub(super) struct DocValuesColumn {
    pub(super) meta: doc_values::DocValuesMeta,
    pub(super) dvd: lucene_store::directory::Input,
    pub(super) dvs: Option<lucene_store::directory::Input>,
    pub(super) suffix: String,
}

/// Which column a field is read from: its update generation (`-1`: the
/// base) and its `PerFieldDocValuesFormat` component (`Lucene90_1`), empty
/// for a field whose `.fnm` entry carries no format attributes.
fn column_key(fi: &field_infos::FieldInfo) -> (i64, String) {
    (
        fi.doc_values_gen,
        crate::field_updates::field_per_field_component(fi).unwrap_or_default(),
    )
}

/// The column each of `fields` is read from, numbered by its first field, and
/// whether any field of each column declares a skip index.
pub(super) fn column_groups(fields: &[&field_infos::FieldInfo]) -> (Vec<usize>, Vec<bool>) {
    let mut groups: std::collections::HashMap<(i64, String), usize> =
        std::collections::HashMap::new();
    let mut wants_dvs: Vec<bool> = Vec::new();
    let field_groups: Vec<usize> = fields
        .iter()
        .map(|fi| {
            let at = *groups.entry(column_key(fi)).or_insert(wants_dvs.len());
            if at == wants_dvs.len() {
                wants_dvs.push(false);
            }
            wants_dvs[at] |=
                fi.doc_values_skip_index_type != field_infos::DocValuesSkipIndexType::None;
            at
        })
        .collect();
    (field_groups, wants_dvs)
}

/// Opened base columns by [`column_key`].
pub(super) type BaseColumns = std::collections::HashMap<
    (i64, String),
    (doc_values::DocValuesMeta, lucene_store::directory::Input),
>;

/// [`open_base_column`] through a per-check cache, so several fields of one
/// format instance open and parse its `.dvm` once.
pub(super) fn cached_base_column<'c>(
    columns: &'c mut BaseColumns,
    dir: &dyn Directory,
    commit: &SegmentCommitInfo,
    si: &SegmentInfo,
    field_infos: &FieldInfos,
    fi: &field_infos::FieldInfo,
) -> Result<(&'c doc_values::DocValuesMeta, &'c [u8]), String> {
    use std::collections::hash_map::Entry;
    let key = (
        -1,
        crate::field_updates::field_per_field_component(fi).unwrap_or_default(),
    );
    let (meta, dvd) = match columns.entry(key) {
        Entry::Occupied(open) => open.into_mut(),
        Entry::Vacant(slot) => slot.insert(
            open_base_column(dir, commit, si, field_infos, fi)
                .ok_or_else(|| "the segment has no doc-values files".to_string())??,
        ),
    };
    Ok((meta, &dvd[..]))
}
