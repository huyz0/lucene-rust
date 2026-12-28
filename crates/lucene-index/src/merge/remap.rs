//! Rewriting SORTED_NUMERIC values as a merge copies them.

use super::{Error, MergeSortKeySpec, Result};

/// `OrdinalMappingLeafReader`'s view of a merge source (lucene-facet's
/// `TaxonomyMergeUtils`): in each of `fields`, every SORTED_NUMERIC value
/// `v` becomes `map[v]`, and each document's values are sorted again.
/// Java wraps the source readers; this port's merge reads segments, not
/// readers, so the rewrite rides along as a merge option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortedNumericRemap {
    /// The fields whose values are rewritten.
    pub fields: Vec<String>,
    /// `map[old] = new`.
    pub map: Vec<i32>,
}

impl SortedNumericRemap {
    /// Rewrites one document's values in place and sorts them.
    pub(super) fn apply(&self, values: &mut [i64]) -> Result<()> {
        for v in values.iter_mut() {
            let mapped = usize::try_from(*v)
                .ok()
                .and_then(|i| self.map.get(i))
                .ok_or_else(|| {
                    Error::InvalidRemap(format!(
                        "value {v} is outside the map of {} ordinals",
                        self.map.len()
                    ))
                })?;
            *v = i64::from(*mapped);
        }
        values.sort_unstable();
        Ok(())
    }

    /// Refuses a remap of a key of `sort`: the merge orders the documents by
    /// the keys before any value is rewritten.
    pub(super) fn check_index_sort(&self, sort: &[MergeSortKeySpec<'_>]) -> Result<()> {
        match sort.iter().find(|k| self.fields.contains(&k.sort.field)) {
            Some(key) => Err(Error::InvalidRemap(format!(
                "cannot remap {:?}, a field of the index sort",
                key.sort.field
            ))),
            None => Ok(()),
        }
    }
}
