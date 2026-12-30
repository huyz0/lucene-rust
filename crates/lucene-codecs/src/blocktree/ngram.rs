//! The term n-gram index a field builds for its wide "contains" queries
//! ([`crate::term_ngram`]): when one is worth building, under which memory
//! bound, and the walk that answers a regexp from it.

use super::*;

/// Dictionary-wide regexp walks a field serves before it builds its term
/// n-gram index: a one-off query never pays for the build, a field that keeps
/// being asked "contains" questions does, once.
pub(super) const NGRAM_BUILD_AFTER: u32 = 2;

/// The n-gram path is taken only when its candidates are at most this
/// fraction (`1 / n`) of the dictionary; past that, verifying candidates one
/// by one (each a dictionary lookup) costs more than walking.
pub(super) const NGRAM_MAX_CANDIDATE_SHARE: usize = 8;

/// Fields with more terms than this never build an n-gram index. A built
/// index holds about 66 bytes a term (measured on random 12-20 byte keyword
/// terms, where few grams repeat), so about 130 MB at the cap, for one field
/// of one segment.
pub(super) const NGRAM_MAX_TERMS: i64 = 2_000_000;

/// What building a field's n-gram index allocates at its peak, per term:
/// the finished index (about 66 bytes a term) plus the per-gram lists its
/// postings are copied out of, about as much again. Asked of the request's
/// memory bound before the build starts.
pub(super) const NGRAM_BUILD_BYTES_PER_TERM: usize = 128;

impl FieldTerms {
    /// The field's n-gram index, if one is built or this query is the one
    /// that makes it worth building ([`NGRAM_BUILD_AFTER`]); `None`
    /// otherwise, for a field too large or unreadable to index, while
    /// another query builds it (this one walks instead of waiting), and when
    /// the request may not grow by the build's peak
    /// ([`lucene_util::memory::try_reserve`]: the request breaker and the
    /// process bound). A built index stays counted in
    /// [`crate::term_ngram::held_bytes`], which the host charges to its
    /// `fielddata` breaker until the segment closes.
    pub(super) fn ngram_index_for_wide_query(
        &self,
    ) -> Option<Arc<crate::term_ngram::TermNgramIndex>> {
        use std::sync::atomic::Ordering;
        if let Some(built) = self.ngram.get() {
            return built.clone();
        }
        let seen = self.wide_walks.fetch_add(1, Ordering::Relaxed);
        if seen < NGRAM_BUILD_AFTER || self.num_terms > NGRAM_MAX_TERMS {
            return None;
        }
        if self.ngram_building.swap(true, Ordering::Acquire) {
            return None;
        }
        /// Lets the next query try again however this build ends.
        struct Building<'a>(&'a std::sync::atomic::AtomicBool);
        impl Drop for Building<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _building = Building(&self.ngram_building);
        let peak = usize::try_from(self.num_terms)
            .unwrap_or(usize::MAX)
            .saturating_mul(NGRAM_BUILD_BYTES_PER_TERM);
        if !lucene_util::memory::try_reserve(peak) {
            return None;
        }
        // Streamed: each term goes straight from the dictionary into the
        // builder, with no intermediate copy of the dictionary.
        let built = (|| {
            let mut e = self.iter();
            let mut b = crate::term_ngram::TermNgramBuilder::default();
            loop {
                match e.try_next_term() {
                    Ok(Some(t)) => b.push(t)?,
                    Ok(None) => break,
                    Err(_) => return None,
                }
            }
            b.finish().map(Arc::new)
        })();
        // Only the builder sets it, under `ngram_building`.
        let _ = self.ngram.set(built);
        self.ngram.get().cloned().flatten()
    }
}

/// [`FieldTerms::regexp_intersect_states`] answered from the term n-gram
/// index: the terms containing every gram the pattern forces, in dictionary
/// order, each confirmed by the automaton and then looked up for its state.
pub(super) struct NgramIntersect<'a> {
    pub(super) field: &'a FieldTerms,
    pub(super) index: Arc<crate::term_ngram::TermNgramIndex>,
    pub(super) candidates: std::vec::IntoIter<u32>,
    pub(super) compiled: Arc<CompiledDfa>,
}

impl Iterator for NgramIntersect<'_> {
    type Item = Result<(Vec<u8>, SeekedTerm)>;

    fn next(&mut self) -> Option<Self::Item> {
        for ord in self.candidates.by_ref() {
            let term = self.index.term(ord);
            if !self.compiled.dfa.run(term) {
                continue;
            }
            return match self.field.seek_term_state(term) {
                Ok(Some(seeked)) => Some(Ok((term.to_vec(), seeked))),
                // The index was built from this dictionary, so the term is
                // there; a miss can only be corruption.
                Ok(None) => Some(Err(Error::Store(lucene_store::Error::Corrupted(
                    "term from the n-gram index is missing from its dictionary".into(),
                )))),
                Err(e) => Some(Err(e)),
            };
        }
        None
    }
}
