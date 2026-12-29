#![cfg(test)]
use super::*;

/// **A stream of distinct patterns cannot grow the process-wide automaton
/// cache past its bound.** Every distinct user pattern lands in it, so a
/// workload of unique wildcard queries is exactly the tight loop that
/// would grow an unbounded one. Three times the bound, checked after each.
#[test]
fn the_process_wide_automaton_cache_stays_bounded_under_distinct_patterns() {
    for i in 0..3 * MAX_CACHED_PATTERNS {
        WildcardPattern::new(format!("bound{i}*x?").as_bytes()).to_dfa_cached();
        let len = DFA_CACHE.lock().unwrap_or_else(|e| e.into_inner()).len();
        assert!(len <= MAX_CACHED_PATTERNS, "pattern {i}: {len} cached");
    }
}

/// An entry is charged for its pattern, its automaton's tables and the ranges
/// and offsets that index them.
#[test]
fn a_cached_pattern_is_charged_all_it_holds() {
    let literal = vec![b'a'; 4096];
    let p = WildcardPattern::new(&literal);
    let dfa = p.to_dfa_cached();
    let states = dfa.as_ref().unwrap().dfa.num_states();
    let table = states * 2 * 4;
    // A range per live state, an offset per state, two bytes per token.
    let indexes = (states - 1) * 2 + states * 4;
    assert!(entry_bytes(&p.tokens, &dfa) >= table + indexes + 2 * literal.len());
    // A pattern too long for an automaton is a large key all the same.
    let long = vec![Token::Literal(b'a'); MAX_CACHED_BYTES / 4];
    assert!(entry_bytes(&long, &None) > MAX_CACHED_BYTES / 4);
}

fn m(pattern: &str, term: &str) -> bool {
    WildcardPattern::new(pattern.as_bytes()).matches(term.as_bytes())
}

#[test]
fn an_empty_pattern_matches_nothing() {
    assert!(!m("", ""));
    assert!(!m("", "a"));
}

#[test]
fn pure_star_matches_everything_including_empty() {
    assert!(m("*", ""));
    assert!(m("*", "anything"));
    assert!(m("*", "with spaces and \0 bytes"));
}

#[test]
fn literal_pattern_matches_only_itself() {
    assert!(m("term", "term"));
    assert!(!m("term", "terms"));
    assert!(!m("term", "ter"));
    assert!(!m("term", "TERM"));
}

#[test]
fn question_mark_matches_exactly_one_ascii_byte() {
    assert!(m("a?c", "abc"));
    assert!(m("a?c", "axc"));
    assert!(!m("a?c", "ac"));
    assert!(!m("a?c", "abbc"));
    assert!(!m("?", ""));
    assert!(m("?", "x"));
}

#[test]
fn question_mark_matches_one_multi_byte_utf8_codepoint() {
    // Real Lucene's WildcardQuery.toAutomaton maps `?` to one Unicode
    // codepoint via codePointAt/charCount, not one encoded byte -- "a?"
    // must match "a€" (€ = 3 UTF-8 bytes: E2 82 AC) as a single `?`,
    // consuming the whole character, not just its first byte.
    assert!(m("a?", "a€"));
    assert!(!m("a?", "a€x")); // one extra byte left over after the `?`
    assert!(m("a?c", "a€c"));
    assert!(m("?", "𐍈")); // 4-byte codepoint (U+10348)
    assert!(m("?", "é")); // 2-byte codepoint
}

#[test]
fn star_suffix_is_prefix_matching() {
    assert!(m("term*", "term"));
    assert!(m("term*", "term0000"));
    assert!(m("term*", "termxyz"));
    assert!(!m("term*", "ter"));
    assert!(!m("term*", "xterm"));
}

#[test]
fn star_prefix_is_suffix_matching() {
    assert!(m("*0000", "term0000"));
    assert!(m("*0000", "0000"));
    assert!(!m("*0000", "0000x"));
}

#[test]
fn star_in_the_middle() {
    assert!(m("term0*99", "term00099"));
    assert!(m("term0*99", "term099"));
    assert!(!m("term0*99", "term098"));
}

#[test]
fn adjacent_stars_collapse_like_one_star() {
    assert!(m("**", "anything"));
    assert!(m("a**b", "ab"));
    assert!(m("a**b", "axxxb"));
    assert!(!m("a**b", "ba"));
}

#[test]
fn matches_nothing_when_no_term_can_satisfy_it() {
    assert!(!m("a?c", "ac"));
    assert!(!m("literal", "totally different"));
    assert!(!m("prefix*suffix", "prefix-only"));
}

#[test]
fn prefix_constructor_matches_prefix_query_semantics() {
    let p = WildcardPattern::prefix(b"term");
    assert!(p.matches(b"term"));
    assert!(p.matches(b"term0000"));
    assert!(!p.matches(b"ter"));
    assert!(!p.matches(b"xterm"));
}

#[test]
fn literal_prefix_extraction() {
    assert_eq!(
        WildcardPattern::new(b"foo*ba?").literal_prefix(),
        b"foo".to_vec()
    );
    assert_eq!(WildcardPattern::new(b"*abc").literal_prefix(), b"".to_vec());
    assert_eq!(
        WildcardPattern::new(b"abc").literal_prefix(),
        b"abc".to_vec()
    );
    assert_eq!(WildcardPattern::new(b"?abc").literal_prefix(), b"".to_vec());
    assert_eq!(WildcardPattern::new(b"").literal_prefix(), b"".to_vec());
}

#[test]
fn escaped_star_and_question_mark_match_only_the_literal_character() {
    assert!(m(r"a\*b", "a*b"));
    assert!(!m(r"a\*b", "axb"));
    assert!(!m(r"a\*b", "ab"));
    assert!(m(r"a\?b", "a?b"));
    assert!(!m(r"a\?b", "axb"));
}

#[test]
fn escaped_backslash_matches_a_literal_backslash() {
    assert!(m(r"a\\b", r"a\b"));
    assert!(!m(r"a\\b", "ab"));
}

#[test]
fn trailing_unescaped_backslash_matches_itself_literally() {
    assert!(m(r"abc\", r"abc\"));
    assert!(!m(r"abc\", "abc"));
}

#[test]
fn escaping_a_non_special_byte_is_a_harmless_no_op() {
    assert!(m(r"a\bc", "abc"));
}

/// A wildcard is over code points, so a term that is not UTF-8 matches none
/// but `*`, which Lucene answers with every term; `PrefixQuery` takes any
/// bytes after its prefix.
#[test]
fn a_wildcard_matches_only_utf8_terms_and_a_prefix_any_bytes() {
    let bad = b"ab\xff";
    for glob in [&b"*b*"[..], b"ab*", b"ab?", b"a*", b"*?"] {
        assert!(!WildcardPattern::new(glob).matches(bad), "{glob:?}");
    }
    for all in [&b"*"[..], b"**"] {
        assert!(WildcardPattern::new(all).matches(bad), "{all:?}");
    }
    assert!(WildcardPattern::new(b"ab*").matches("ab\u{20ac}".as_bytes()));
    assert!(WildcardPattern::new(b"ab?").matches(b"ab\xED\xA0\x80"));
    assert!(WildcardPattern::prefix(b"ab").matches(bad));
}

#[test]
fn many_stars_take_no_longer_than_one() {
    let term = "a".repeat(20_000);
    let pattern = "*a".repeat(2_000) + "*b";
    assert!(!m(&pattern, &term));
    assert!(m(&(pattern + "*"), &(term + "b")));
}

/// Lucene's star loops over code points, so it cannot end inside one and
/// leave a `?` to take the rest of the character.
#[test]
fn a_star_never_ends_inside_a_character() {
    assert!(!m("*??", "€"));
    assert!(!m("*??", "é"));
    assert!(!m("*???*", "\u{1f600}"));
    assert!(m("*?", "€"));
    assert!(m("*??", "a€"));
    assert!(m("*??", "€€"));
    assert!(m("*€", "a€"));
}
