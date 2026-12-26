//! The term walk behind a wildcard pattern: the prefix scan, the lockstep
//! automaton walk for a pattern with no literal prefix, or the term n-gram
//! index when the pattern forces literal text.

use super::*;

/// [`FieldTerms::intersect_states`]'s walk for `pattern`.
pub(super) fn open<'a>(
    field: &'a FieldTerms,
    pattern: &'a WildcardPattern,
) -> WildcardIntersect<'a> {
    let dfa = pattern.to_dfa_cached();
    // No literal prefix (`*foo`): nothing to seek to, so the term-by-term
    // scan would feed every dictionary term through the automaton. The
    // lockstep block walk (`IntersectTermsEnum`) steps each block's shared
    // prefix once for all its entries instead.
    if pattern.literal_prefix().is_empty() {
        // Text every match must contain: the term n-gram index (built once
        // the field keeps being asked such queries) names the few terms
        // holding it, where the walk would visit the whole dictionary.
        let keys = pattern.required_grams();
        if !keys.is_empty() {
            if let Some(index) = field.ngram_index_for_wide_query() {
                let limit = index.num_terms() / NGRAM_MAX_CANDIDATE_SHARE;
                if let Some(candidates) = index.candidates(&keys, limit) {
                    return WildcardIntersect::Ngram {
                        field,
                        index,
                        candidates: candidates.into_iter(),
                        pattern,
                    };
                }
            }
        }
        if let Some(d) = &dfa {
            let compiled = Arc::new(CompiledDfa::new(ByteDfa::clone(d)));
            return WildcardIntersect::Walk(DfaIntersect::new(field, compiled), pattern);
        }
    }
    // A bare prefix: the scan's prefix bound is the whole test.
    let dfa = if pattern.is_bare_prefix() { None } else { dfa };
    WildcardIntersect::Scan(Intersect::new(
        field,
        DfaFiltered::new(PrefixMatcher::new(pattern), dfa),
        pattern.literal_prefix(),
    ))
}

/// [`FieldTerms::intersect_states`]'s walk: the lockstep automaton walk for a
/// pattern with no literal prefix, the matcher-driven scan otherwise. The
/// walk's automaton may accept a superset (`?` next to multi-byte characters),
/// so each term is confirmed by the exact pattern.
pub(super) enum WildcardIntersect<'a> {
    Walk(DfaIntersect<'a, Arc<CompiledDfa>>, &'a WildcardPattern),
    Scan(Intersect<'a, DfaFiltered<PrefixMatcher<'a>>>),
    Ngram {
        field: &'a FieldTerms,
        index: Arc<crate::term_ngram::TermNgramIndex>,
        candidates: std::vec::IntoIter<u32>,
        pattern: &'a WildcardPattern,
    },
}

impl Iterator for WildcardIntersect<'_> {
    type Item = Result<(Vec<u8>, SeekedTerm)>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            WildcardIntersect::Walk(w, pattern) => loop {
                match w.next()? {
                    Ok((term, state)) => {
                        if pattern.matches(&term) {
                            return Some(Ok((term, state)));
                        }
                    }
                    Err(e) => return Some(Err(e)),
                }
            },
            WildcardIntersect::Scan(w) => w.next(),
            WildcardIntersect::Ngram {
                field,
                index,
                candidates,
                pattern,
            } => {
                for ord in candidates.by_ref() {
                    let term = index.term(ord);
                    if !pattern.matches(term) {
                        continue;
                    }
                    return match field.seek_term_state(term) {
                        Ok(Some(seeked)) => Some(Ok((term.to_vec(), seeked))),
                        Ok(None) => Some(Err(Error::Store(lucene_store::Error::Corrupted(
                            "term from the n-gram index is missing from its dictionary".into(),
                        )))),
                        Err(e) => Some(Err(e)),
                    };
                }
                None
            }
        }
    }
}

/// A wildcard pattern's matcher behind its literal-prefix scan. A bare
/// prefix (`foo*`) matches every term the scan reaches whose bytes the
/// pattern accepts (any for `PrefixQuery`, UTF-8 for `WildcardQuery`).
pub(super) struct PrefixMatcher<'a> {
    pattern: &'a WildcardPattern,
    any_suffix: bool,
}
impl<'a> PrefixMatcher<'a> {
    fn new(pattern: &'a WildcardPattern) -> Self {
        Self {
            pattern,
            any_suffix: pattern.is_bare_prefix(),
        }
    }
}
impl TermMatcher for PrefixMatcher<'_> {
    fn matches(&mut self, term: &[u8]) -> bool {
        if self.any_suffix {
            self.pattern.accepts_bytes(term)
        } else {
            self.pattern.matches(term)
        }
    }
}
