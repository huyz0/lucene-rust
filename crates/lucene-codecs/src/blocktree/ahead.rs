//! Terms a query is about to seek again, and what the first seek found:
//! Lucene's `TermStates`, built once per query and handed to its scorers,
//! here kept on the thread's lookup state between the query's prefetch and
//! its own seek. The seek takes the entry, so what a query left is gone
//! once it has read it; at most [`TERMS`] entries outlive a query that
//! announced terms it then did not seek.

use super::{FieldTerms, Result, SeekedTerm, SegmentTermsEnum};

/// How many terms a thread's state remembers of a field: those of most
/// queries. A longer query seeks its terms again.
const TERMS: usize = 8;

/// The longest term remembered, which bounds what a field holds.
const LONGEST: usize = 64;

/// What [`FieldTerms::seek_ahead`] found, for the one lookup after it. Empty
/// (no allocation, one length check a lookup) where nobody looks ahead or
/// every entry was taken.
#[derive(Debug, Default)]
pub(super) struct Ahead {
    found: Vec<(Vec<u8>, Option<SeekedTerm>)>,
    /// The entry that goes next.
    next: usize,
}

impl Ahead {
    #[inline]
    fn get(&self, term: &[u8]) -> Option<Option<SeekedTerm>> {
        let of_term = |(t, _): &&(Vec<u8>, _)| t.as_slice() == term;
        self.found.iter().find(of_term).map(|(_, found)| *found)
    }

    /// The entry for `term`, removed: a query's seek reads what its prefetch
    /// found once. The last one taken frees the list.
    #[inline]
    pub(super) fn take(&mut self, term: &[u8]) -> Option<Option<SeekedTerm>> {
        if self.found.is_empty() {
            return None;
        }
        let at = self.found.iter().position(|(t, _)| t.as_slice() == term)?;
        let (_, found) = self.found.swap_remove(at);
        if self.found.is_empty() {
            self.found = Vec::new();
            self.next = 0;
        }
        Some(found)
    }

    #[cfg(test)]
    pub(super) fn capacity(&self) -> usize {
        self.found.capacity()
    }

    #[cfg(test)]
    pub(super) fn terms(&self) -> impl Iterator<Item = &[u8]> {
        self.found.iter().map(|(term, _)| term.as_slice())
    }

    fn put(&mut self, term: &[u8], found: Option<SeekedTerm>) {
        if term.len() > LONGEST || self.get(term).is_some() {
            return;
        }
        if self.found.len() < TERMS {
            self.found.push((term.to_vec(), found));
        } else if let Some((old, was)) = self.found.get_mut(self.next) {
            old.clear();
            old.extend_from_slice(term);
            *was = found;
            self.next = self.next.wrapping_add(1) % TERMS;
        }
    }
}

impl SegmentTermsEnum<'_> {
    /// `seekExact(term)` then `termState()`, unless it was found ahead.
    pub(super) fn state_of(&mut self, term: &[u8]) -> Result<Option<SeekedTerm>> {
        if let Some(found) = self.st.ahead.take(term) {
            return Ok(found);
        }
        if !self.seek_exact(term)? {
            return Ok(None);
        }
        let (stats, meta) = self.stats_and_meta()?;
        Ok(Some(SeekedTerm { stats, meta }))
    }
}

impl FieldTerms {
    /// [`Self::seek_term_state`] for a term that the same thread is about to
    /// seek again, as a query does that first announces what it will read
    /// ([`lucene_store::prefetch`]): the later seek is answered from memory.
    /// Only for a terms file whose reads cannot fail, as what is found is
    /// kept.
    pub fn seek_ahead(&self, term: &[u8]) -> Result<Option<SeekedTerm>> {
        if self.term_hidden(term) {
            return Ok(None);
        }
        self.with_scratch(|ste| {
            let found = ste.state_of(term)?;
            ste.st.ahead.put(term, found);
            Ok(found)
        })
    }
}
