//! Yield fuzzy matches with or without their postings pointers.

use super::*;

impl Iterator for FuzzyIntersect<'_> {
    type Item = Result<(Vec<u8>, TermStats)>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_state()
            .map(|r| r.map(|(term, state)| (term, state.stats)))
    }
}

impl FuzzyIntersect<'_> {
    /// Like FuzzyTermsEnum.termState, retain the postings pointers already
    /// decoded for the accepted term.
    pub fn next_state(&mut self) -> Option<Result<(Vec<u8>, SeekedTerm)>> {
        match &mut self.walk {
            FuzzyWalk::Dfa(walk, matcher) => loop {
                match walk.next()? {
                    Ok((term, seeked)) => {
                        if let Some(after) = &self.resume_after {
                            if term.as_slice() <= after.as_slice() {
                                continue;
                            }
                            self.resume_after = None;
                        }
                        // FuzzyTermsEnum.next already knows the outer
                        // automaton matched. At one edit only equality
                        // remains. A tightened walk may still be running
                        // a wider DFA, so keep its exact distance check.
                        if matcher.max_edits == 1 && matcher.pattern.max_edits() == 1 {
                            if std::str::from_utf8(&term).is_err() {
                                continue;
                            }
                            matcher.last_edits = usize::from(!matcher.pattern.exact(&term));
                        } else if !matcher.matches(&term) {
                            continue;
                        }
                        let last = self.last_term.get_or_insert_default();
                        last.clear();
                        last.extend_from_slice(&term);
                        return Some(Ok((term, seeked)));
                    }
                    Err(e) => return Some(Err(e)),
                }
            },
            FuzzyWalk::Scan(scan) => scan.next(),
        }
    }
}

pub(super) struct FuzzyMatcher<'a, 'b> {
    pattern: &'a FuzzyMatch<'b>,
    /// The budget **currently in force**, which starts at the pattern's own
    /// `maxEdits` and can only fall -- see [`FuzzyIntersect::set_max_edits`].
    max_edits: u8,
    /// The exact edit distance of the last term this matcher **accepted**, so
    /// a consumer scoring that term does not run the DP a second time for an
    /// answer already computed -- see [`FuzzyIntersect::last_edits`]. Java gets
    /// this for free: `FuzzyTermsEnum.next` computes `ed` and sets
    /// `boostAtt` in the same method.
    last_edits: usize,
}
impl TermMatcher for FuzzyMatcher<'_, '_> {
    fn matches(&mut self, term: &[u8]) -> bool {
        match self.pattern.edits_within(term, self.max_edits) {
            Some(ed) => {
                self.last_edits = ed;
                true
            }
            None => false,
        }
    }
}

/// [`FieldTerms::fuzzy_intersect`]'s walk, as a named type so a caller can
/// tighten the edit budget **while it is running**.
///
/// That is `FuzzyTermsEnum`'s `MaxNonCompetitiveBoostAttribute` channel:
/// `TopTermsRewrite.collectTerms` publishes the worst boost still in its
/// size-`maxExpansions` queue, `FuzzyTermsEnum.next` notices it changed, and
/// `bottomChanged` drops `maxEdits` for as long as no term at that distance
/// could still compete --
///
/// ```java
/// while (maxEdits > 0) {
///   float maxBoost = 1.0f - ((float) maxEdits / (float) termLength);
///   if (bottom < maxBoost || (bottom == maxBoost && termAfter == false)) break;
///   maxEdits--;
/// }
/// ```
///
/// -- then swaps in `automata[maxEdits]`, seeked back to where it was
/// (`getAutomatonEnum(maxEdits, lastTerm)`). The block-tree walk does the
/// same: it restarts over the smaller automaton, which prunes far more of
/// the dictionary, and passes over the terms up to the last one it yielded
/// (`resume_after`) -- a restart from the root standing in for the seek,
/// which a smaller automaton keeps cheap. The forward scan (no automaton)
/// needs no swap: tightening the exact test takes effect on the next term
/// and the position is already correct.
pub struct FuzzyIntersect<'a> {
    walk: FuzzyWalk<'a>,
    field: &'a FieldTerms,
    /// The term this walk last yielded: `lastTerm`, `None` before the first
    /// (the empty term is one it can yield).
    last_term: Option<Vec<u8>>,
    /// After an automaton swap, the terms at or before this one were already
    /// walked under the larger automaton and are passed over.
    resume_after: Option<Vec<u8>>,
}

/// How a [`FuzzyIntersect`] finds its candidates.
pub(super) enum FuzzyWalk<'a> {
    /// The block-tree intersection with the Levenshtein DFA, each term it
    /// accepts confirmed by the exact matcher.
    Dfa(
        Box<DfaIntersect<'a, std::sync::Arc<crate::automaton::CompiledDfa>>>,
        FuzzyMatcher<'a, 'a>,
    ),
    /// A pattern too large for a DFA: the forward scan, every term tested.
    /// Boxed like the DFA walk: both carry a terms enum's frame stack.
    Scan(Box<Intersect<'a, FuzzyMatcher<'a, 'a>>>),
}

impl<'a> FuzzyIntersect<'a> {
    fn matcher(&self) -> &FuzzyMatcher<'a, 'a> {
        match &self.walk {
            FuzzyWalk::Dfa(_, m) => m,
            FuzzyWalk::Scan(scan) => &scan.matcher,
        }
    }

    fn matcher_mut(&mut self) -> &mut FuzzyMatcher<'a, 'a> {
        match &mut self.walk {
            FuzzyWalk::Dfa(_, m) => m,
            FuzzyWalk::Scan(scan) => &mut scan.matcher,
        }
    }

    /// `bottomChanged`'s `actualEnum = getAutomatonEnum(maxEdits, lastTerm)`.
    ///
    /// Only ever lowers: a budget at or above the one in force is ignored,
    /// because widening mid-scan would make the walk yield terms it had
    /// already rejected further back, which no caller could interpret.
    pub fn set_max_edits(&mut self, max_edits: u8) {
        let m = self.matcher_mut();
        if max_edits >= m.max_edits {
            return;
        }
        m.max_edits = max_edits;
        let pattern = m.pattern;
        if let FuzzyWalk::Dfa(walk, _) = &mut self.walk {
            if let Some(compiled) = pattern.cached_compiled_dfa_within(max_edits) {
                **walk = DfaIntersect::new(self.field, compiled);
                self.resume_after.clone_from(&self.last_term);
            }
        }
    }

    /// The budget currently in force.
    pub fn max_edits(&self) -> u8 {
        self.matcher().max_edits
    }

    /// The exact edit distance of the term this walk last yielded -- what
    /// `FuzzyTermsEnum.next` has in hand when it sets `BoostAttribute`. Pair
    /// it with [`crate::fuzzy::FuzzyMatch::boost_from_edits`] rather than
    /// re-deriving the distance from the term.
    ///
    /// Meaningless before the first yielded term (it reads `0`, which is also
    /// a legitimate distance), which is why it is not an `Option`: every
    /// caller reads it immediately after a `Some` from [`Iterator::next`].
    pub fn last_edits(&self) -> usize {
        self.matcher().last_edits
    }
}

impl FieldTerms {
    /// `FuzzyQuery`-equivalent term matching: every term within `pattern`'s
    /// edit-distance budget, in sorted order, with its stats. Same shape as
    /// [`Self::intersect`], with `pattern`'s required `prefixLength`-byte
    /// exact prefix as the seek target.
    pub fn fuzzy_intersect<'a>(&'a self, pattern: &'a FuzzyMatch<'a>) -> FuzzyIntersect<'a> {
        let matcher = FuzzyMatcher {
            pattern,
            max_edits: pattern.max_edits(),
            last_edits: 0,
        };
        // `FuzzyTermsEnum`'s `terms.intersect(compiled, lastTerm)`: the
        // block-tree walk stepping the Levenshtein automaton, which skips
        // every block whose prefix it proves dead. The exact distance still
        // confirms each term (the budget can fall mid-walk).
        if let Some(compiled) = pattern.cached_compiled_dfa() {
            return FuzzyIntersect {
                walk: FuzzyWalk::Dfa(Box::new(DfaIntersect::new(self, compiled)), matcher),
                field: self,
                last_term: None,
                resume_after: None,
            };
        }
        let prefix = pattern.literal_prefix().to_vec();
        FuzzyIntersect {
            walk: FuzzyWalk::Scan(Box::new(Intersect::new(self, matcher, prefix))),
            field: self,
            last_term: None,
            resume_after: None,
        }
    }
}
