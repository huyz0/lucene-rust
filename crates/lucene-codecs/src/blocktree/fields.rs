//! Assembling a segment's fields into one dictionary, and finding one by name.

use super::*;

impl BlockTreeFields {
    /// A dictionary of already-opened fields, in `.tmd` order.
    pub(crate) fn from_fields(fields: Vec<(String, FieldTerms)>) -> Self {
        let mut by_name: Vec<u32> = (0u32..).take(fields.len()).collect();
        by_name.sort_unstable_by_key(|&i| fields[i as usize].0.as_str());
        BlockTreeFields { fields, by_name }
    }

    /// This dictionary with `terms` of `field` not found by an exact lookup: a reader that hides
    /// fields hides their names in `_field_names`, whose terms are the names of the fields a
    /// document has. Lookups by term see nothing of them; a walk over the field's terms still
    /// lists them, which nothing a search runs does for that field.
    #[must_use]
    pub fn without_terms(&self, field: &str, terms: std::collections::HashSet<Vec<u8>>) -> Self {
        let terms = Arc::new(terms);
        let mut out = self.clone();
        for (name, f) in &mut out.fields {
            if name == field {
                f.hidden_terms = Some(Arc::clone(&terms));
            }
        }
        out
    }

    /// This dictionary without the fields `hidden` names: what a reader that hides them sees
    /// (`Terms` for such a field is `null`). The other fields are shared, not re-read.
    #[must_use]
    pub fn without(&self, hidden: &std::collections::HashSet<String>) -> Self {
        let shown = self.fields.iter().filter(|(n, _)| !hidden.contains(n));
        Self::from_fields(shown.cloned().collect())
    }

    /// `PerFieldPostingsFormat.FieldsReader`: one dictionary over the
    /// dictionaries of every postings format a segment's fields were routed
    /// to (one `.tim`/`.tip`/`.tmd` per format and suffix), each group's
    /// fields decoding their postings at `base` -- where that group's
    /// `.doc`/`.pos`/`.pay` begin in the buffers the caller concatenated.
    /// A field named by two groups is corrupt ([`Error::DuplicateField`]).
    pub fn combine(groups: Vec<(BlockTreeFields, [u64; 3])>) -> Result<Self> {
        let mut fields: Vec<(String, FieldTerms)> = Vec::new();
        let mut names = std::collections::HashSet::new();
        for (group, base) in groups {
            for (name, mut terms) in group.fields {
                if !names.insert(name.clone()) {
                    return Err(Error::DuplicateField(name));
                }
                terms.postings_base = base;
                fields.push((name, terms));
            }
        }
        Ok(Self::from_fields(fields))
    }

    /// Where `name` is in `fields`.
    pub(super) fn position(&self, name: &str) -> Option<usize> {
        let name_of = |i: &u32| self.fields[*i as usize].0.as_str();
        let at = self.by_name.binary_search_by_key(&name, name_of).ok()?;
        self.by_name.get(at).map(|&i| i as usize)
    }
}
