//! The term walk behind a wildcard pattern: the prefix scan, the lockstep
//! automaton walk for bounded wildcards or patterns with no prefix, or the term n-gram
//! index when the pattern forces literal text.

use super::*;

/// [`FieldTerms::intersect_states`]'s walk for `pattern`.
pub(super) fn open<'a>(
    field: &'a FieldTerms,
    pattern: &'a WildcardPattern,
) -> WildcardIntersect<'a> {
    let prefix = pattern.literal_prefix();
    if prefix.is_empty() {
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
    }
    // A bare prefix needs just the scan bound. Otherwise follow
    // IntersectTermsEnum through shared prefixes when a scan would
    // visit the whole field or repeatedly seek past rejected suffixes.
    if !prefix.is_empty() && pattern.is_bare_prefix() {
        return WildcardIntersect::Prefix(Intersect::new(field, PrefixMatcher(pattern), prefix));
    }
    let dfa = pattern.to_dfa_cached();
    // A longer literal prefix usually narrows the scan to a few
    // entries. Avoid descending from the root for those short scans.
    if prefix.is_empty() || (prefix.len() <= 3 && pattern.bounded_wildcard()) {
        if let Some(compiled) = dfa {
            let mut walk = DfaIntersect::new(field, compiled);
            // Every accepted term shares these bytes. Before the first
            // next(), the term buffer holds the mandatory prefix.
            walk.literal_tail = pattern.literal_tail();
            walk.terms.st.term.copy_from(&prefix);
            return WildcardIntersect::Walk(walk, pattern);
        }
    }

    WildcardIntersect::Scan(Intersect::new(
        field,
        DfaFiltered::new(pattern, dfa),
        prefix,
    ))
}

/// [`FieldTerms::intersect_states`]'s walk: the lockstep automaton walk for a
/// bounded wildcard or a pattern without a literal prefix, the scan otherwise. The
/// walk's automaton may accept a superset (`?` next to multi-byte characters),
/// so each term is confirmed by the exact pattern.
pub(super) enum WildcardIntersect<'a> {
    Walk(DfaIntersect<'a, Arc<CompiledDfa>>, &'a WildcardPattern),
    Prefix(Intersect<'a, PrefixMatcher<'a>>),
    Scan(Intersect<'a, DfaFiltered<&'a WildcardPattern>>),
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
            WildcardIntersect::Prefix(w) => w.next(),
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
