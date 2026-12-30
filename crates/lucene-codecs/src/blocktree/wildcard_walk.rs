//! The term walks behind wildcard and regexp patterns: every term for a
//! pattern that accepts everything, a scan of the prefix range for `foo*`,
//! the term n-gram index when the pattern has no literal start but forces
//! some text, and the lockstep automaton walk otherwise; and the enum
//! behind [`FieldTerms::compiled_terms`].

use super::*;

/// [`FieldTerms::intersect_states`]'s walk for `pattern`.
pub(super) fn open<'a>(
    field: &'a FieldTerms,
    pattern: &'a WildcardPattern,
) -> WildcardIntersect<'a> {
    let prefix = pattern.literal_prefix();
    if pattern.is_bare_prefix() {
        // `*` alone: `CompiledAutomaton`'s `ALL`, every term of the field
        // listed by its own enum.
        if prefix.is_empty() && pattern.to_dfa_cached().is_some_and(|c| c.all) {
            return WildcardIntersect::All(CompiledTermsEnum::All(field.iter()));
        }
        // Every term of the range matches: no automaton needed.
        return WildcardIntersect::Prefix(Intersect::new(field, PrefixMatcher(pattern), prefix));
    }
    if prefix.is_empty() {
        // Text every match must contain: the term n-gram index (built once
        // the field keeps being asked such queries) names the few terms
        // holding it, where the walk would visit the whole dictionary.
        let keys = pattern.required_grams();
        if !keys.is_empty() {
            if let Some(index) = field.ngram_index_for_wide_query() {
                let limit = index.num_terms() / ngram::NGRAM_MAX_CANDIDATE_SHARE;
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
    }
    match pattern.to_dfa_cached() {
        Some(compiled) => {
            let mut walk = DfaIntersect::new(field, compiled);
            walk.literal_tail = pattern.literal_tail();
            // The walk starts below the block all matches share.
            walk.terms.st.term.copy_from(&prefix);
            WildcardIntersect::Walk(walk)
        }
        None => WildcardIntersect::Scan(Intersect::new(field, pattern, prefix)),
    }
}

/// [`FieldTerms::intersect_states`]'s walk. `Scan` tests every term of the
/// prefix range, for a pattern too large to determinize.
pub(super) enum WildcardIntersect<'a> {
    Walk(DfaIntersect<'a, Arc<CompiledDfa>>),
    Prefix(Intersect<'a, PrefixMatcher<'a>>),
    Scan(Intersect<'a, &'a WildcardPattern>),
    All(CompiledTermsEnum<'a>),
    Ngram {
        field: &'a FieldTerms,
        index: Arc<crate::term_ngram::TermNgramIndex>,
        candidates: std::vec::IntoIter<u32>,
        pattern: &'a WildcardPattern,
    },
}

impl TermWalk for WildcardIntersect<'_> {
    #[inline]
    fn next_term(&mut self) -> Option<Result<(&[u8], SeekedTerm)>> {
        match self {
            WildcardIntersect::Walk(w) => w.next_term(),
            WildcardIntersect::Prefix(w) => w.next_term(),
            WildcardIntersect::Scan(w) => w.next_term(),
            WildcardIntersect::All(w) => w.next_term(),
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
                        Ok(Some(seeked)) => Some(Ok((index.term(ord), seeked))),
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
owned_terms!(impl<> for WildcardIntersect<'_>);

/// A wildcard pattern's matcher behind its literal-prefix scan. A bare
/// prefix (`foo*`) matches every term the scan reaches whose bytes the
/// pattern accepts (any for `PrefixQuery`, UTF-8 for `WildcardQuery`).
pub(super) struct PrefixMatcher<'a>(&'a WildcardPattern);

impl TermMatcher for PrefixMatcher<'_> {
    fn matches(&mut self, term: &[u8]) -> bool {
        self.0.accepts_bytes(term)
    }
}

impl TermMatcher for &WildcardPattern {
    fn matches(&mut self, term: &[u8]) -> bool {
        WildcardPattern::matches(self, term)
    }
}

impl<A: TermAutomaton> DfaIntersect<'_, A> {
    /// Records the block just loaded into frame `ord`; see [`Self::visited`].
    pub(super) fn record_load(&mut self, ord: usize) -> Result<()> {
        if !self.visited.insert(self.terms.st.stack[ord].fp) {
            return Err(Error::Store(lucene_store::Error::Corrupted(
                "term dictionary walk reached the same block twice: the term index points back into blocks already walked"
                    .into(),
            )));
        }
        // IntersectTermsEnum tests the common suffix before advancing
        // the DFA. If the final pair must be inside the block and is
        // absent, none of its terms can match. Sub-block entries only
        // hold prefixes, so never apply this to an internal block.
        if let Some(tail) = self.literal_tail {
            let f = &mut self.terms.st.stack[ord];
            let offset = usize::from(tail.offset);
            if f.is_leaf_block && f.prefix_length <= offset {
                let bytes = &f.suffix_bytes[..f.suffix_bytes_len];
                // Use four bytes only when all four must be in the
                // suffix buffer. The shared prefix may contain the rest.
                let found = match tail.earlier {
                    Some([a, b]) if f.prefix_length.saturating_add(2) <= offset => {
                        contains_tail(bytes, [a, b, tail.pair[0], tail.pair[1]])
                    }
                    _ => contains_tail(bytes, tail.pair),
                };
                if !found {
                    f.next_ent = f.ent_count as i32;
                }
            }
        }
        Ok(())
    }

    /// Enter the deepest indexed block on the mandatory prefix, as
    /// SegmentTermsEnum.seekCeil does. No sibling can match, so this
    /// block is the root of the entire intersection.
    pub(super) fn start_block(&mut self, start: u32) -> Result<()> {
        let index = &self.terms.field.index;
        let mut node = index.root()?;
        let mut depth = 0usize;
        let mut state = start;
        for &byte in self.terms.st.term.get() {
            let Some(child) = index.child(index.trie_bytes(), &node, byte)? else {
                break;
            };
            if index.block_fp(&child)?.is_none() {
                break;
            }
            node = child;
            state = self.compiled.step(state, byte).ok_or_else(too_complex)?;
            depth = depth.saturating_add(1);
        }
        self.terms.st.term.set_length(depth);
        self.terms.ste().push_frame_node(&node, depth)?;
        self.set_state(0, state, Some(node));
        Ok(())
    }
}

// A tail spanning two entries is harmless since the DFA still checks
// all surviving terms.
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
pub(super) use lucene_util::simd::byte_range::contains_literal as contains_tail;

#[cfg(not(all(target_arch = "aarch64", target_feature = "neon")))]
pub(super) fn contains_tail<const N: usize>(bytes: &[u8], tail: [u8; N]) -> bool {
    use lucene_util::simd::byte_range::mask;
    // Every iteration needs 32 starts and N - 1 trailing bytes.
    // Repeat the last full window for a short remainder.
    if bytes.len() < 31usize.saturating_add(N)
        || !cfg!(all(target_arch = "x86_64", target_feature = "avx2"))
    {
        return bytes.windows(N).any(|p| p == tail);
    }
    let last = bytes.len().saturating_sub(31usize.saturating_add(N));
    let mut i = 0;
    loop {
        let chunk = &bytes[i..];
        let mut bits = u32::MAX;
        for (j, &b) in tail.iter().enumerate() {
            bits &= mask(chunk[j..].first_chunk().unwrap(), b, b);
        }
        if bits != 0 {
            return true;
        }
        if i == last {
            return false;
        }
        i = i.saturating_add(32).min(last);
    }
}

/// [`FieldTerms::regexp_intersect_states`]'s walk for `pattern`.
pub(super) fn open_regexp<'a>(
    field: &'a FieldTerms,
    pattern: &'a RegexpPattern,
) -> RegexpIntersect<'a> {
    if let Some(compiled) = pattern.compiled() {
        // `CompiledAutomaton.getTermsEnum`'s `ALL`: every term matches,
        // so the field's own enum lists them with no automaton to step.
        if compiled.all {
            return RegexpIntersect::All(CompiledTermsEnum::All(field.iter()));
        }
        // No literal prefix: the walk would visit the whole dictionary.
        // If the pattern forces some literal text, the n-gram index can
        // name the few terms containing it instead.
        if pattern.literal_prefix().is_empty() {
            let keys = pattern.required_grams();
            if !keys.is_empty() {
                if let Some(index) = field.ngram_index_for_wide_query() {
                    let limit = index.num_terms() / ngram::NGRAM_MAX_CANDIDATE_SHARE;
                    if let Some(candidates) = index.candidates(&keys, limit) {
                        return RegexpIntersect::Ngram(NgramIntersect {
                            field,
                            index,
                            candidates: candidates.into_iter(),
                            compiled,
                        });
                    }
                }
            }
        }
        let mut walk = DfaIntersect::new(field, compiled);
        walk.literal_tail = pattern.literal_tail();
        return RegexpIntersect::Dfa(walk);
    }
    // Too large to determinize whole: determinize only what the
    // dictionary reaches. Too large even as an NFA: refused, as Lucene
    // refuses a pattern it cannot determinize.
    match pattern.to_nfa() {
        Some((nfa, start, end)) => RegexpIntersect::Lazy(Box::new(DfaIntersect::new(
            field,
            LazyDfa::new(nfa, start, end),
        ))),
        None => RegexpIntersect::TooComplex(Some(Error::TooComplexToDeterminize(
            crate::automaton::MAX_NFA_STATES,
        ))),
    }
}

/// [`FieldTerms::regexp_intersect_states`] answered from the term n-gram
/// index: the terms containing every gram the pattern forces, in dictionary
/// order, each confirmed by the automaton and then looked up for its state.
pub(super) struct NgramIntersect<'a> {
    field: &'a FieldTerms,
    index: Arc<crate::term_ngram::TermNgramIndex>,
    candidates: std::vec::IntoIter<u32>,
    compiled: Arc<CompiledDfa>,
}

impl TermWalk for NgramIntersect<'_> {
    #[inline]
    fn next_term(&mut self) -> Option<Result<(&[u8], SeekedTerm)>> {
        for ord in self.candidates.by_ref() {
            let term = self.index.term(ord);
            if !self.compiled.dfa.run(term) {
                continue;
            }
            return match self.field.seek_term_state(term) {
                Ok(Some(seeked)) => Some(Ok((self.index.term(ord), seeked))),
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
owned_terms!(impl<> for NgramIntersect<'_>);

/// [`FieldTerms::regexp_intersect_states`]'s walk: the lockstep automaton
/// walk when the pattern determinizes, eagerly or lazily, and the refusal
/// when it is too large to build at all.
// One per query walk, held on the stack: boxing the common walk would add
// an allocation for nothing.
#[allow(clippy::large_enum_variant)]
pub(super) enum RegexpIntersect<'a> {
    Dfa(DfaIntersect<'a, std::sync::Arc<CompiledDfa>>),
    Lazy(Box<DfaIntersect<'a, LazyDfa>>),
    Ngram(NgramIntersect<'a>),
    All(CompiledTermsEnum<'a>),
    TooComplex(Option<Error>),
}

impl TermWalk for RegexpIntersect<'_> {
    #[inline]
    fn next_term(&mut self) -> Option<Result<(&[u8], SeekedTerm)>> {
        match self {
            RegexpIntersect::Dfa(w) => w.next_term(),
            RegexpIntersect::Lazy(w) => w.next_term(),
            RegexpIntersect::Ngram(w) => w.next_term(),
            RegexpIntersect::All(w) => w.next_term(),
            RegexpIntersect::TooComplex(e) => e.take().map(Err),
        }
    }
}
owned_terms!(impl<> for RegexpIntersect<'_>);

/// What [`FieldTerms::compiled_terms`] returns: `TermsEnum.EMPTY`, the
/// field's own `TermsEnum`, a `SingleTermsEnum`, or the automaton walk.
pub enum CompiledTermsEnum<'a> {
    Empty,
    All(TermsEnum<'a>),
    /// The field and the one term, until it is looked up.
    Single(Option<(&'a FieldTerms, &'a [u8])>),
    Normal(Box<DfaIntersect<'a, crate::automaton::RunnableTermAutomaton<'a>>>),
}

impl TermWalk for CompiledTermsEnum<'_> {
    /// A corrupt block ends the enumeration with an error.
    #[inline]
    fn next_term(&mut self) -> Option<Result<(&[u8], SeekedTerm)>> {
        match self {
            CompiledTermsEnum::Empty => None,
            CompiledTermsEnum::All(te) => {
                let step = match te.try_next_term() {
                    Ok(Some(_)) => te.try_seeked_term(),
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                };
                match step {
                    Ok(Some(s)) => match self {
                        CompiledTermsEnum::All(te) => Some(Ok((te.term().unwrap_or_default(), s))),
                        _ => None,
                    },
                    Ok(None) => None,
                    Err(e) => {
                        *self = CompiledTermsEnum::Empty;
                        Some(Err(e))
                    }
                }
            }
            CompiledTermsEnum::Single(pending) => {
                let (field, term) = pending.take()?;
                match field.seek_term_state(term) {
                    Ok(Some(s)) => Some(Ok((term, s))),
                    Ok(None) => None,
                    Err(e) => Some(Err(e)),
                }
            }
            CompiledTermsEnum::Normal(walk) => walk.next_term(),
        }
    }
}
owned_terms!(impl<> for CompiledTermsEnum<'_>);

/// A lazy automaton ran out of states: the pattern is too complex to run,
/// as `TooComplexToDeterminizeException` reports it in Lucene.
pub(super) fn too_complex() -> Error {
    Error::Unsupported("regexp too complex to run: its automaton exceeded the lazy state budget")
}
