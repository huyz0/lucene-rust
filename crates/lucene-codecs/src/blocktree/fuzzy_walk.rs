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
