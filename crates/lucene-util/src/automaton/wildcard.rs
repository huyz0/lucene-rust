//! `WildcardQuery.toAutomaton`: a glob pattern as an automaton.

use super::{automata, operations, Automaton};

/// `WildcardQuery.toAutomaton(term, workLimit)` before it determinizes: `*`
/// is any string, `?` any one code point, and `\` takes the character after
/// it literally (itself, at the end of the pattern).
///
/// A run of `*`s is built as one, which it is equal to; Lucene joins each to
/// all that follow it.
pub fn wildcard_automaton(pattern: &str) -> Automaton {
    let mut parts = Vec::new();
    let mut chars = pattern.chars();
    let mut after_star = false;
    while let Some(c) = chars.next() {
        if c != '*' || !after_star {
            parts.push(match c {
                '*' => automata::make_any_string(),
                '?' => automata::make_any_char(),
                '\\' => automata::make_char(chars.next().unwrap_or('\\') as i32),
                _ => automata::make_char(c as i32),
            });
        }
        after_star = c == '*';
    }
    let refs: Vec<&Automaton> = parts.iter().collect();
    operations::concatenate(&refs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automaton::operations::{determinize, is_total, run};

    #[test]
    fn stars_question_marks_and_escapes() {
        let accepts = |pattern: &str, s: &str| {
            run(
                &determinize(&wildcard_automaton(pattern), 10_000).unwrap(),
                s,
            )
        };
        for (pattern, yes, no) in [
            ("a*c", "abbc", "abb"),
            ("a**c", "ac", "a"),
            ("a?c", "a\u{20AC}c", "ac"),
            (r"a\*", "a*", "ab"),
            (r"a\\*", r"a\b", "ab"),
            (r"a\b", "ab", r"a\b"),
            (r"a\", r"a\", "a"),
        ] {
            assert!(accepts(pattern, yes), "{pattern} {yes}");
            assert!(!accepts(pattern, no), "{pattern} {no}");
        }
        // `concatenate` of nothing has no states: not even the empty string.
        assert_eq!(wildcard_automaton("").get_num_states(), 0);
        assert!(is_total(
            &determinize(&wildcard_automaton("***"), 10).unwrap()
        ));
        // Joined one by one, these would make 5 * 10^9 transitions.
        assert!(wildcard_automaton(&"*".repeat(100_000)).get_num_states() <= 2);
    }
}
