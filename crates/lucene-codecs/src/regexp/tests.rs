#![cfg(test)]
use super::*;

/// **A stream of distinct patterns cannot grow the process-wide compiled
/// cache past its bound** -- the regexp counterpart of the wildcard
/// cache's test. Three times the bound, checked after each.
/// **Large automata cannot fill the compiled cache past its bytes**: each
/// pattern below determinizes to thousands of states.
#[test]
fn the_compiled_cache_stays_within_its_bytes() {
    let mut largest = 0;
    for i in 0..24 {
        let p = RegexpPattern::parse(&format!("big{i}(a|b)*a(a|b){{10}}")).unwrap();
        largest = largest.max(p.compiled().map_or(0, |d| d.ram_bytes()));
        let held: usize = compiled_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(entry_bytes)
            .sum();
        assert!(
            held <= COMPILED_CACHE_BYTES,
            "pattern {i}: {held} bytes cached"
        );
    }
    assert!(
        largest > COMPILED_CACHE_BYTES / 64,
        "{largest} bytes: not a large automaton"
    );
}

#[test]
fn the_process_wide_compiled_cache_stays_bounded_under_distinct_patterns() {
    for i in 0..3 * COMPILED_CACHE_ENTRIES {
        RegexpPattern::parse(&format!("bound{i}[a-c]+"))
            .unwrap()
            .compiled();
        let len = compiled_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len();
        assert!(len <= COMPILED_CACHE_ENTRIES, "pattern {i}: {len} cached");
    }
}

fn m(pattern: &str, term: &str) -> bool {
    RegexpPattern::parse(pattern)
        .unwrap()
        .matches(term.as_bytes())
}

fn err(pattern: &str) -> String {
    RegexpPattern::parse(pattern).unwrap_err().to_string()
}

#[test]
fn literal_pattern_matches_only_itself() {
    assert!(m("cat", "cat"));
    assert!(!m("cat", "cats"));
    assert!(!m("cat", "ca"));
    assert!(!m("cat", "CAT"));
}

#[test]
fn whole_term_match_is_enforced_not_substring() {
    assert!(!m("ca", "cat"));
    assert!(m("ca", "ca"));
    assert!(!m("at", "cat"));
}

#[test]
fn dot_matches_any_single_codepoint() {
    assert!(m("c.t", "cat"));
    assert!(m("c.t", "cot"));
    assert!(!m("c.t", "ct"));
    assert!(!m("c.t", "caat"));
    // `Automata.makeAnyChar` is one *codepoint*, not one UTF-8 byte:
    // `€` is 3 bytes and still matches a single `.`.
    assert!(m(".", "€"));
    assert!(m("a.c", "a€c"));
    assert!(m(".", "\u{10348}"));
}

#[test]
fn ill_formed_utf8_matches_only_a_pattern_for_every_string() {
    // Not UTF-8, truncated, overlong.
    for bad in [&[0xFF][..], &[0x80], &[0xE2, 0x82], &[0xC0, 0xAF]] {
        for pattern in ["[^a]", ".", ".+", ".?.?"] {
            let p = RegexpPattern::parse(pattern).unwrap();
            assert!(!p.matches(bad), "{pattern} {bad:?}");
        }
        // Lucene enumerates every term for these (`AUTOMATON_TYPE.ALL`).
        for pattern in [".*", "@", "(.*)*", "a|@", "@&.*"] {
            let p = RegexpPattern::parse(pattern).unwrap();
            assert!(p.matches(bad), "{pattern} {bad:?}");
        }
    }
    // A surrogate is a code point.
    let p = RegexpPattern::parse("a.").unwrap();
    assert!(p.matches(&[b'a', 0xED, 0xA0, 0x80]));
}

#[test]
fn star_is_zero_or_more_of_preceding_atom() {
    assert!(m("ca*t", "ct"));
    assert!(m("ca*t", "cat"));
    assert!(m("ca*t", "caaaat"));
    assert!(!m("ca*t", "cbt"));
}

#[test]
fn plus_is_one_or_more_of_preceding_atom() {
    assert!(!m("ca+t", "ct"));
    assert!(m("ca+t", "cat"));
    assert!(m("ca+t", "caaaat"));
}

#[test]
fn question_mark_is_zero_or_one_of_preceding_atom() {
    assert!(m("ca?t", "ct"));
    assert!(m("ca?t", "cat"));
    assert!(!m("ca?t", "caat"));
}

#[test]
fn repeated_quantifiers_stack_like_lucene_rather_than_erroring() {
    // `parseRepeatExp` loops `while (peek("?*+{"))`, so `a**` is a repeat
    // of a repeat, not a parse error.
    assert!(m("a**", ""));
    assert!(m("a**", "aaa"));
    assert!(m("a?+", "aa"));
    assert!(m("a{2}?", ""));
    assert!(m("a{2}?", "aa"));
    assert!(!m("a{2}?", "a"));
}

#[test]
fn character_class_matches_any_listed_codepoint() {
    assert!(m("[cb]at", "cat"));
    assert!(m("[cb]at", "bat"));
    assert!(!m("[cb]at", "hat"));
}

#[test]
fn character_class_range_matches_any_codepoint_in_range() {
    assert!(m("[a-c]at", "aat"));
    assert!(m("[a-c]at", "bat"));
    assert!(m("[a-c]at", "cat"));
    assert!(!m("[a-c]at", "dat"));
}

#[test]
fn negated_character_class_is_one_codepoint_not_listed() {
    assert!(m("[^ab]at", "cat"));
    assert!(!m("[^ab]at", "aat"));
    assert!(!m("[^ab]at", "bat"));
    // Lucene builds `[^..]` as `anyChar & complement(class)`, so it spans
    // the whole codepoint space, not just ASCII.
    assert!(m("[^a]", "€"));
    assert!(m("[^a]", "\u{10348}"));
}

#[test]
fn escaped_member_inside_a_class_cannot_open_a_range() {
    // Lucene's escape branch in `parseCharClasses` adds the codepoint and
    // loops without checking for `-`, so `[\--z]` is the members `-`, `-`
    // and `z`, not the range `-`..`z`.
    assert!(m(r"[\--z]", "-"));
    assert!(m(r"[\--z]", "z"));
    assert!(!m(r"[\--z]", "a"));
}

#[test]
fn dash_before_the_closing_bracket_is_a_range_end_in_lucene() {
    // `[a-]` is *not* "a literal trailing dash": `parseCharExp` consumes
    // the `]` as the range's upper bound, and `makeCharRange('a', ']')`
    // throws before the unclosed class is noticed.
    assert_eq!(err("[a-]"), "invalid range: from (97) cannot be > to (93)");
    // With an upper bound above `a`, the unclosed class is the error.
    assert_eq!(err("[a-~"), "expected ']' at position 4");
}

#[test]
fn escaped_bracket_inside_class_is_a_literal_class_member() {
    assert!(m(r"[\]]", "]"));
    assert!(!m(r"[\]]", "x"));
}

#[test]
fn trailing_backslash_inside_class_is_an_end_of_string_error() {
    assert_eq!(err(r"[a\"), "unexpected end-of-string");
}

#[test]
fn predefined_classes_expand_like_javas() {
    assert!(m(r"\d+", "1234"));
    assert!(!m(r"\d+", "12a4"));
    assert!(m(r"\D", "a"));
    assert!(!m(r"\D", "1"));
    assert!(m(r"\w+", "a_Z9"));
    assert!(!m(r"\w+", "a-b"));
    assert!(m(r"\W", "-"));
    assert!(m(r"\s", " "));
    assert!(m(r"\s", "\t"));
    assert!(m(r"\s", "\n"));
    assert!(m(r"\s", "\r"));
    assert!(!m(r"\s", "a"));
    assert!(m(r"\S", "a"));
    assert!(!m(r"\S", " "));
    // ... and inside a class, where they union with the other members.
    assert!(m(r"[\dx]+", "1x2"));
    assert!(!m(r"[\dx]+", "1y2"));
    assert!(m(r"[^\d]", "a"));
    assert!(!m(r"[^\d]", "7"));
    // `\\` is the escape for a literal backslash in both positions.
    assert!(m(r"\\", "\\"));
    assert!(m(r"[\\]", "\\"));
}

#[test]
fn an_alphabetic_escape_that_is_not_a_predefined_class_is_an_error() {
    assert_eq!(err(r"\A"), "invalid character class \\65");
    assert_eq!(err(r"\q"), "invalid character class \\113");
    assert_eq!(err(r"[\A]"), "invalid character class \\65");
}

#[test]
fn alternation_matches_either_side() {
    assert!(m("cat|dog", "cat"));
    assert!(m("cat|dog", "dog"));
    assert!(!m("cat|dog", "bird"));
}

#[test]
fn intersection_requires_both_sides_to_accept_the_same_string() {
    // `&` is enabled by `RegExp.ALL`, which is what `RegexpQuery(Term)`
    // uses.
    assert!(m("[a-z]+&...", "abc"));
    assert!(!m("[a-z]+&...", "ab"));
    assert!(!m("[a-z]+&...", "ab1"));
    assert!(m("(cat|dog)&(dog|bird)", "dog"));
    assert!(!m("(cat|dog)&(dog|bird)", "cat"));
    // Intersection binds tighter than union.
    assert!(m("ab&ab|cd", "cd"));
    assert!(m("ab&ab|cd", "ab"));
    // ... and looser than concatenation, so both sides are whole spans.
    assert!(m("a.&.b", "ab"));
    assert!(!m("a.&.b", "ac"));
}

#[test]
fn grouping_scopes_quantifiers_and_alternation() {
    assert!(m("(cat)+", "catcat"));
    assert!(!m("(cat)+", "ca"));
    assert!(m("(cat|dog)s", "cats"));
    assert!(m("(cat|dog)s", "dogs"));
    assert!(!m("(cat|dog)s", "birds"));
}

#[test]
fn empty_group_is_the_empty_string() {
    assert!(m("()", ""));
    assert!(!m("()", "a"));
    assert!(m("a()b", "ab"));
}

#[test]
fn quoted_string_is_a_literal_with_no_escapes_inside() {
    assert!(m(r#""a*b""#, "a*b"));
    assert!(!m(r#""a*b""#, "aab"));
    assert!(m(r#""""#, ""));
    assert!(m(r#"x"[](){}"y"#, "x[](){}y"));
    assert_eq!(err(r#""abc"#), "expected '\"' at position 4");
}

#[test]
fn hash_is_the_empty_language() {
    // `#` (the `EMPTY` flag, on in `RegExp.ALL`) accepts nothing at all,
    // not the empty string.
    assert!(!m("#", ""));
    assert!(!m("#", "a"));
    assert!(!m("a#b", "ab"));
    // Union with the empty language is the other side.
    assert!(m("#|cat", "cat"));
}

#[test]
fn at_sign_is_any_string() {
    assert!(m("@", ""));
    assert!(m("@", "anything at all"));
    assert!(m("@", "€uro"));
    assert!(m("cat@", "catalog"));
    assert!(!m("cat@", "dog"));
}

#[test]
fn tilde_is_an_ordinary_literal_because_complement_is_not_in_regexp_all() {
    // `DEPRECATED_COMPLEMENT` (0x10000) is not part of `RegExp.ALL`, so
    // `RegexpQuery(Term)` treats `~` as a plain character. This port used
    // to reject the whole pattern.
    assert!(m("a~b", "a~b"));
    assert!(!m("a~b", "ab"));
    assert!(m("~", "~"));
}

#[test]
fn numeric_interval_with_equal_width_bounds_is_fixed_width() {
    // `<05-40>`: both bounds two characters, so `digits == 2` and only
    // zero-padded two-digit strings match.
    assert!(m("<05-40>", "05"));
    assert!(m("<05-40>", "40"));
    assert!(m("<05-40>", "23"));
    assert!(!m("<05-40>", "5"));
    assert!(!m("<05-40>", "41"));
    assert!(!m("<05-40>", "004"));
}

#[test]
fn numeric_interval_with_unequal_width_bounds_accepts_any_width() {
    // `<5-40>`: bounds of different widths, so `digits == 0` and Lucene
    // adds a `0*` prefix loop -- any number of leading zeros, any width.
    assert!(m("<5-40>", "5"));
    assert!(m("<5-40>", "05"));
    assert!(m("<5-40>", "0005"));
    assert!(m("<5-40>", "40"));
    assert!(!m("<5-40>", "4"));
    assert!(!m("<5-40>", "41"));
    assert!(!m("<5-40>", ""));
}

#[test]
fn numeric_interval_swaps_out_of_order_bounds_and_composes() {
    assert!(m("<40-5>", "23"));
    assert!(m("x<1-3>y", "x2y"));
    assert!(!m("x<1-3>y", "x4y"));
    // A value far beyond `u32` is out of range, not an overflow panic.
    assert!(!m("<1-30>", "999999999999999999999"));
    assert!(m("<1-30>", "0000000009"));
}

#[test]
fn malformed_interval_is_a_parse_error() {
    assert_eq!(err("<-3>"), "interval syntax error at position 3");
    assert_eq!(err("<1->"), "interval syntax error at position 3");
    assert_eq!(err("<1-2-3>"), "interval syntax error at position 6");
    assert_eq!(err("<a-b>"), "interval syntax error at position 4");
    assert_eq!(err("<1-2"), "expected '>' at position 4");
}

#[test]
fn named_automaton_is_not_found_because_there_is_no_provider() {
    // `RegexpQuery.DEFAULT_PROVIDER` returns null for every name, so
    // `RegExp.toAutomaton` throws `"'name' not found"`.
    assert_eq!(err("<name>"), "'name' not found");
}

#[test]
fn nested_groups_and_alternation_compose() {
    assert!(m("(a(b|c)d)+", "abdacd"));
    assert!(!m("(a(b|c)d)+", "abdaed"));
}

#[test]
fn escaped_metacharacter_is_a_literal() {
    assert!(m(r"a\*b", "a*b"));
    assert!(!m(r"a\*b", "aab"));
    assert!(m(r"a\.b", "a.b"));
    assert!(!m(r"a\.b", "axb"));
    assert!(m(r"a\[b", "a[b"));
    assert!(m(r"a\&b", "a&b"));
    assert!(m(r"a\@b", "a@b"));
    assert!(m(r"a\#b", "a#b"));
}

#[test]
fn trailing_unescaped_backslash_is_an_end_of_string_error() {
    // Lucene's `parseCharExp` calls `next()` past the end and throws.
    assert_eq!(err(r"ab\"), "unexpected end-of-string");
}

#[test]
fn empty_pattern_matches_only_empty_term() {
    assert!(m("", ""));
    assert!(!m("", "a"));
}

#[test]
fn a_leading_quantifier_is_an_ordinary_literal_in_lucene() {
    // Lucene's `parseSimpleExp` falls through to `makeChar`, so `*cat`
    // matches the literal term `*cat` -- it is not a "dangling
    // quantifier" error.
    assert!(m("*cat", "*cat"));
    assert!(m("{2,3}", "{2,3}"));
    assert!(m("+x", "+x"));
    assert!(m("?", "?"));
}

#[test]
fn a_leading_union_or_intersection_operator_is_a_literal() {
    // `iterativeParseExp` gathers before testing its stop condition, so
    // the operator at position 0 has no left-hand side and falls through
    // to `makeChar`.
    assert!(m("|a", "|a"));
    assert!(m("&a", "&a"));
    assert!(!m("|a", "a"));
}

#[test]
fn a_trailing_operator_runs_off_the_end_of_the_pattern() {
    assert_eq!(err("a|"), "unexpected end-of-string");
    assert_eq!(err("a&"), "unexpected end-of-string");
}

#[test]
fn unmatched_open_paren_is_a_parse_error() {
    assert_eq!(err("(cat"), "expected ')' at position 4");
}

#[test]
fn unmatched_close_paren_is_a_parse_error() {
    assert_eq!(err("cat)"), "end-of-string expected at position 3");
}

#[test]
fn unmatched_open_bracket_is_a_parse_error() {
    assert_eq!(err("[cat"), "expected ']' at position 4");
}

#[test]
fn empty_class_is_an_unclosed_class_error_not_an_empty_class_error() {
    // Lucene's do-while consumes the `]` as a member, then fails to find
    // the real closing bracket.
    assert_eq!(err("[]"), "expected ']' at position 2");
    assert_eq!(err("[^]"), "expected ']' at position 3");
}

// -- {n,m} bounded repetition -------------------------------------

#[test]
fn exact_count_repeat_matches_only_that_many() {
    assert!(!m("a{3}", "aa"));
    assert!(m("a{3}", "aaa"));
    assert!(!m("a{3}", "aaaa"));
}

#[test]
fn zero_zero_repeat_matches_zero_occurrences_only() {
    assert!(m("a{0,0}b", "b"));
    assert!(!m("a{0,0}b", "ab"));
}

#[test]
fn min_only_repeat_is_unbounded_above() {
    assert!(!m("a{2,}", "a"));
    assert!(m("a{2,}", "aa"));
    assert!(m("a{2,}", "aaa"));
    assert!(m("a{2,}", "aaaaaaaa"));
}

#[test]
fn min_max_repeat_bounds_both_ends() {
    assert!(!m("a{2,4}", "a"));
    assert!(m("a{2,4}", "aa"));
    assert!(m("a{2,4}", "aaa"));
    assert!(m("a{2,4}", "aaaa"));
    assert!(!m("a{2,4}", "aaaaa"));
}

#[test]
fn repeat_zero_min_allows_absence() {
    assert!(m("a{0,2}b", "b"));
    assert!(m("a{0,2}b", "ab"));
    assert!(m("a{0,2}b", "aab"));
    assert!(!m("a{0,2}b", "aaab"));
}

#[test]
fn repeat_composes_with_other_operators() {
    assert!(m("a{2,3}b*", "aa"));
    assert!(m("a{2,3}b*", "aaab"));
    assert!(m("a{2,3}b*", "aaabbb"));
    assert!(!m("a{2,3}b*", "a"));
    assert!(!m("a{2,3}b*", "aaaab"));
}

#[test]
fn repeat_on_group_applies_to_whole_group() {
    assert!(m("(ab){2,3}", "abab"));
    assert!(m("(ab){2,3}", "ababab"));
    assert!(!m("(ab){2,3}", "ab"));
    assert!(!m("(ab){2,3}", "abababab"));
}

/// A nested bounded-repeat pattern whose two `{1,15}` counts combine
/// multiplicatively against a matching-but-ultimately-failing input
/// (an all-`a` term with no trailing `b`) -- without the step budget in
/// `RegexpPattern::matches`, this would backtrack combinatorially and
/// hang; with it, this must return promptly (the test itself times out
/// the whole suite otherwise) and correctly report no match.
#[test]
fn nested_bounded_repeat_does_not_hang_on_a_failing_match() {
    assert!(!m("(a{1,15}){1,15}b", &"a".repeat(40)));
}

#[test]
fn zero_width_repeat_inner_terminates() {
    // `(a?)*` can consume nothing per iteration; without the
    // no-progress guard in `repeat_match` this loops forever.
    assert!(m("(a?)*", "aaa"));
    assert!(m("(a?)*", ""));
    assert!(!m("(a?)*b", "aaa"));
}

#[test]
fn malformed_repeat_missing_close_brace_is_a_parse_error() {
    assert_eq!(err("a{2,3"), "expected '}' at position 5");
}

#[test]
fn malformed_repeat_non_numeric_bound_is_a_parse_error() {
    assert_eq!(err("a{x}"), "integer expected at position 2");
    assert_eq!(err("a{}"), "integer expected at position 2");
}

#[test]
fn malformed_repeat_max_less_than_min_is_a_parse_error() {
    assert_eq!(
        err("a{3,2}"),
        "invalid repetition range(out of order): 3..2"
    );
}

#[test]
fn repeat_bound_too_large_for_u32_is_a_parse_error() {
    assert_eq!(err("a{99999999999}"), "For input string: \"99999999999\"");
}

#[test]
fn bounds_past_i32_max_are_errors_as_in_java() {
    // `Integer.parseInt` rejects 2^31 .. 2^32-1, which a `u32` accepts.
    assert_eq!(err("a{3000000000}"), "For input string: \"3000000000\"");
    assert_eq!(
        err("<0-3000000000>"),
        "interval syntax error at position 13"
    );
}

#[test]
fn inverted_class_range_is_an_error_as_in_java() {
    let e = err("[z-a]");
    assert_eq!(e, "invalid range: from (122) cannot be > to (97)");
    assert_eq!(err("[^z-a]"), e);
    assert!(RegexpPattern::parse("[a-a]").is_ok());
}

// -- literal_prefix ------------------------------------------------

fn prefix(pattern: &str) -> Vec<u8> {
    RegexpPattern::parse(pattern).unwrap().literal_prefix()
}

#[test]
fn literal_prefix_of_pure_literal_pattern_is_the_whole_pattern() {
    assert_eq!(prefix("cat"), b"cat".to_vec());
    assert_eq!(prefix("c"), b"c".to_vec());
}

#[test]
fn literal_prefix_stops_at_first_non_literal_atom() {
    assert_eq!(prefix("ca.*"), b"ca".to_vec());
    assert_eq!(prefix("ca*t"), b"c".to_vec());
    assert_eq!(prefix("ca?t"), b"c".to_vec());
}

#[test]
fn literal_prefix_uses_a_mandatory_repeats_minimum_count() {
    // `a{2,3}` guarantees two leading `a`s; the old implementation gave
    // up at any quantifier and returned just `c`.
    assert_eq!(prefix("ca{2,3}t"), b"caa".to_vec());
    assert_eq!(prefix("ca+t"), b"ca".to_vec());
    assert_eq!(prefix("c(ab){2,}t"), b"cabab".to_vec());
    assert_eq!(prefix("ca{0,3}t"), b"c".to_vec());
}

#[test]
fn literal_prefix_of_alternation_is_empty() {
    assert_eq!(prefix("cat|dog"), Vec::<u8>::new());
}

#[test]
fn literal_prefix_of_leading_wildcard_atom_is_empty() {
    assert_eq!(prefix(".*cat"), Vec::<u8>::new());
    assert_eq!(prefix("[ab]cat"), Vec::<u8>::new());
    assert_eq!(prefix("@cat"), Vec::<u8>::new());
    assert_eq!(prefix("#"), Vec::<u8>::new());
    assert_eq!(prefix("<1-9>a"), Vec::<u8>::new());
}

#[test]
fn literal_prefix_of_quoted_string_and_intersection() {
    assert_eq!(prefix(r#""cat".*"#), b"cat".to_vec());
    assert_eq!(prefix("cat.*&catalog"), b"catalog".to_vec());
}

#[test]
fn literal_prefix_of_empty_pattern_is_empty() {
    assert_eq!(prefix(""), Vec::<u8>::new());
}

#[test]
fn literal_prefix_is_a_true_prefix_of_every_match() {
    // Property check: whatever `literal_prefix` claims must actually be a
    // prefix of every term the pattern accepts, or `regexp_intersect`'s
    // binary-search narrowing would silently drop matches.
    let cases: &[(&str, &[&str])] = &[
        ("ca{2,3}t", &["caat", "caaat"]),
        ("ca+t", &["cat", "caaat"]),
        ("cat.*", &["cat", "catalog"]),
        (r#""cat"[0-9]"#, &["cat7"]),
        ("cat.*&catalog", &["catalog"]),
        ("c(ab){2,}t", &["cababt", "cabababt"]),
    ];
    for (pattern, terms) in cases {
        let p = RegexpPattern::parse(pattern).unwrap();
        let pfx = p.literal_prefix();
        for term in *terms {
            assert!(p.matches(term.as_bytes()), "{pattern} should match {term}");
            assert!(
                term.as_bytes().starts_with(&pfx),
                "{pattern}: prefix {pfx:?} is not a prefix of {term}"
            );
        }
    }
}

#[test]
fn new_accepts_raw_bytes_and_decodes_them_leniently() {
    assert!(RegexpPattern::new(b"cat").unwrap().matches(b"cat"));
    // Ill-formed pattern bytes decode to U+FFFD rather than failing.
    assert!(RegexpPattern::new(&[0xFF]).is_ok());
}

#[test]
fn an_operator_whose_flag_is_off_is_an_ordinary_codepoint() {
    use super::{ALL, ANYSTRING, EMPTY, INTERSECTION, INTERVAL};
    let with = |p: &str, f: u32| RegexpPattern::with_flags(p.as_bytes(), f).unwrap();
    // `&` intersects under ALL and is a literal with the flag off.
    assert!(!with("a&b", ALL).matches(b"a&b"));
    assert!(with("a&b", 0).matches(b"a&b"));
    assert!(with("a&b", ANYSTRING).matches(b"a&b"));
    assert!(!with("a&b", INTERSECTION).matches(b""));
    // `@` is any string only with ANYSTRING, `#` the empty language only with EMPTY.
    assert!(with("x@", ANYSTRING).matches(b"xyz"));
    assert!(!with("x@", 0).matches(b"xyz"));
    assert!(with("x@", 0).matches(b"x@"));
    assert!(!with("x#", EMPTY).matches(b"x"));
    assert!(with("x#", 0).matches(b"x#"));
    // `<n-m>` needs INTERVAL; `<name>` needs AUTOMATON; both fail as Lucene's do.
    assert!(with("<1-3>", INTERVAL).matches(b"2"));
    // With neither flag `<` is a literal.
    assert!(with("<1-3>", 0).matches(b"<1-3>"));
    assert_eq!(
        RegexpPattern::with_flags(b"<1-3>", super::AUTOMATON)
            .unwrap_err()
            .to_string(),
        "illegal identifier at position 4"
    );
    assert_eq!(
        RegexpPattern::with_flags(b"<x>", INTERVAL)
            .unwrap_err()
            .to_string(),
        "interval syntax error at position 2"
    );
    assert_eq!(
        RegexpPattern::with_flags(b"<x>", ALL)
            .unwrap_err()
            .to_string(),
        "'x' not found"
    );
    // The compiled-pattern cache keeps flagged and unflagged apart.
    assert_eq!(with("a&b", ALL).dfa_matches(b"a&b"), Some(false));
    assert_eq!(with("a&b", 0).dfa_matches(b"a&b"), Some(true));
}

#[test]
fn compiled_keys_keep_literal_text_separate_from_flags_and_case_mode() {
    for (tag, folded) in [("flags0", false), ("ascii-ci", true)] {
        for literal_first in [true, false] {
            let word = format!("key{tag}{literal_first}");
            let tagged = format!("\0{tag}\0{word}");
            let literal = RegexpPattern::parse(&tagged).unwrap();
            let special = if folded {
                RegexpPattern::parse(&word)
                    .unwrap()
                    .ascii_case_insensitive()
            } else {
                RegexpPattern::with_flags(word.as_bytes(), 0).unwrap()
            };
            assert_ne!(literal.compiled.key, special.compiled.key);
            let order = if literal_first {
                [&literal, &special]
            } else {
                [&special, &literal]
            };
            for pattern in order {
                for term in [&tagged, &word, &word.to_uppercase()] {
                    let bytes = term.as_bytes();
                    assert_eq!(
                        pattern.dfa_matches(bytes),
                        Some(pattern.matches(bytes)),
                        "{term:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn dictionary_predicate_uses_lazy_states_or_reports_complexity() {
    let pattern = RegexpPattern::parse("(a|b)*a(a|b){16}").unwrap();
    assert!(pattern.compiled().is_none());
    let mut accepts = pattern.term_matcher();
    assert!(accepts(&[b'a'; 17]).unwrap());
    assert!(!accepts(b"c").unwrap());
    assert!(!accepts(&[b'b'; 17]).unwrap());
    let mut too_large = RegexpPattern::parse("z((a|z){30000}|q){1,40000}")
        .unwrap()
        .term_matcher();
    assert!(!too_large(b"z").unwrap());
    assert!(matches!(
        too_large(&[b'z'; 300]),
        Err(crate::blocktree::Error::TooComplexToDeterminize(_))
    ));

    let pattern = RegexpPattern::parse("ab").unwrap();
    let (nfa, start, end) = pattern.to_nfa().unwrap();
    let mut lazy = DictionaryMatcher::Lazy(Box::new(crate::automaton::LazyDfa::with_limit(
        nfa, start, end, 1,
    )));
    assert!(matches!(
        lazy.accepts(&pattern.root, b"ab", &mut RunScratch::default()),
        Err(crate::blocktree::Error::TooComplexToDeterminize(_))
    ));
}

#[test]
fn doc_values_limit_subset_members_before_retaining_a_quadratic_dfa() {
    // Each additional 'a' keeps one more suffix length alive. Even 1200
    // repeats exceed the cumulative budget well below the DFA state cap.
    let text = "zza*a{1200}";
    let mut pattern = RegexpPattern::parse(text).unwrap();
    let mut matcher = pattern.dictionary_matcher();
    assert!(matches!(matcher, DictionaryMatcher::Lazy(_)));
    assert!(!matcher
        .accepts(&pattern.root, b"zza", &mut RunScratch::default())
        .unwrap());
    assert!(matcher
        .accepts(
            &pattern.root,
            format!("zz{}", "a".repeat(1200)).as_bytes(),
            &mut RunScratch::default()
        )
        .unwrap());
    // A limited build does not cache failure for a later indexed walk.
    assert!(RegexpPattern::parse(text).unwrap().compiled().is_some());

    let mut intersection = RegexpPattern::parse("(zza*a{1200})&@").unwrap();
    let mut matcher = intersection.dictionary_matcher();
    assert!(matches!(matcher, DictionaryMatcher::Lazy(_)));
    assert!(!matcher
        .accepts(&intersection.root, b"zza", &mut RunScratch::default())
        .unwrap());
}

#[test]
fn oversized_literal_alternatives_match_without_recursion_or_expansion() {
    let mut accepts = RegexpPattern::parse("a|b{10000}").unwrap().term_matcher();
    assert!(accepts(b"a").unwrap());
    assert!(!accepts(&[b'b'; 128]).unwrap());
    assert!(accepts(&[b'b'; 10_000]).unwrap());
    assert!(!accepts(&[b'b'; 10_001]).unwrap());
    let mut accepts = RegexpPattern::parse("a{128}|b{10000}")
        .unwrap()
        .term_matcher();
    assert!(accepts(&[b'a'; 128]).unwrap());
    assert!(!accepts(&[b'a'; 127]).unwrap());

    let literal = "a".repeat(20_000);
    let mut accepts = RegexpPattern::parse(&literal).unwrap().term_matcher();
    assert!(accepts(literal.as_bytes()).unwrap());
    assert!(!accepts(&literal.as_bytes()[1..]).unwrap());

    let mut accepts = RegexpPattern::parse(r#"x"é!"{2}(){2000000000}y|b{10000}"#)
        .unwrap()
        .term_matcher();
    assert!(accepts("xé!é!y".as_bytes()).unwrap());
    assert!(!accepts("xé!é?y".as_bytes()).unwrap());
}

#[test]
fn oversized_literal_preserves_automaton_for_other_branches() {
    let mut pattern = RegexpPattern::parse("a*b|z{10000}|c+d|xy{10000}|w{10000}x").unwrap();
    let mut matcher = pattern.dictionary_matcher();
    assert!(matches!(matcher, DictionaryMatcher::Mixed(..)));
    for (value, expected) in [
        ("a".repeat(128) + "b", true),
        ("a".repeat(128) + "d", false),
        ("c".repeat(256) + "d", true),
        ("z".repeat(10000), true),
        ("z".repeat(9999), false),
        ("x".to_owned() + &"y".repeat(10000), true),
        ("w".repeat(10000) + "x", true),
        ("w".repeat(10000) + "d", false),
    ] {
        assert_eq!(
            matcher
                .accepts(&pattern.root, value.as_bytes(), &mut RunScratch::default())
                .unwrap(),
            expected
        );
    }
}

#[test]
fn oversized_character_classes_count_scalars_and_keep_other_alternatives() {
    // Lucene 10.6.1 DocValuesRewriteMethod against this dictionary.
    let terms = [
        "a".repeat(128) + "b",
        "1".repeat(128),
        "1".repeat(10000),
        "é".repeat(10000),
    ];
    for (pattern, expected) in [
        ("a*b|[0-9]{10000}", vec![0, 2]),
        ("[0-9]{10000}", vec![2]),
        (".{10000}", vec![2, 3]),
        ("[^0-9]{10000}", vec![3]),
    ] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        let hits: Vec<_> = terms
            .iter()
            .enumerate()
            .filter_map(|(i, term)| accepts(term.as_bytes()).unwrap().then_some(i))
            .collect();
        assert_eq!(hits, expected, "{pattern}");
        assert!(!accepts(&[0xff; 10000]).unwrap());
    }
}

#[test]
fn oversized_branch_does_not_discard_sibling_automata() {
    for pattern in [
        "a*b|[0-9]{10000}(x|y)",
        "[0-9]{10000}(x|y)|a*b",
        "[0-9]{10000}(x|y)|[A-Z]{10000}(x|y)|a*b",
        "a*b|[0-9]{9999}1(x|y)",
    ] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        assert!(accepts(("a".repeat(128) + "b").as_bytes()).unwrap());
        assert!(!accepts(("a".repeat(128) + "c").as_bytes()).unwrap());
        assert!(accepts(("1".repeat(10000) + "x").as_bytes()).unwrap());
        assert!(!accepts(("1".repeat(10000) + "z").as_bytes()).unwrap());
    }
}

#[test]
fn near_limit_branches_are_independent_of_alternative_order() {
    let branches = ["[0-9]{9999}(x|y)", "[A-Z]{9999}(x|y)", "a*b"];
    for order in [
        [0, 1, 2],
        [1, 0, 2],
        [0, 2, 1],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let pattern = order.map(|i| branches[i]).join("|");
        let mut accepts = RegexpPattern::parse(&pattern).unwrap().term_matcher();
        for (term, expected) in [
            ("a".repeat(128) + "b", true),
            ("a".repeat(128) + "c", false),
            ("1".repeat(9999) + "x", true),
            ("A".repeat(9999) + "y", true),
            ("A".repeat(9999) + "z", false),
        ] {
            assert_eq!(accepts(term.as_bytes()).unwrap(), expected, "{pattern}");
        }
    }
}

#[test]
fn folding_twice_preserves_the_tree_and_the_compile_key() {
    let once = RegexpPattern::parse("θ{1200}")
        .unwrap()
        .ascii_case_insensitive();
    let twice = once.ascii_case_insensitive();
    assert_eq!(once.root, twice.root);
    assert_eq!(once.compiled.key, twice.compiled.key);
    let literal = RegexpPattern::with_flags(b"a@", 0).unwrap();
    let enabled = RegexpPattern::parse("a@").unwrap();
    assert_ne!(literal.compiled.key, enabled.compiled.key);
    assert_ne!(
        literal.ascii_case_insensitive().compiled.key,
        enabled.ascii_case_insensitive().compiled.key
    );
}

#[test]
fn a_class_keeps_its_ranges_merged_after_case_expansion() {
    let source = format!("[{}b-da-c]{{9999}}", "a".repeat(1000));
    let pattern = RegexpPattern::parse(&source)
        .unwrap()
        .ascii_case_insensitive();
    let Node::Repeat { inner, .. } = &pattern.root else {
        panic!()
    };
    let Node::Class { ranges, .. } = inner.as_ref() else {
        panic!()
    };
    assert_eq!(ranges, &[(65, 65), (97, 100)]);
    let mut accepts = pattern.term_matcher();
    assert!(accepts(&[b'A'; 9999]).unwrap());
    assert!(!accepts(&[b'D'; 9999]).unwrap());
}

#[test]
fn dictionary_limits_repeated_seek_prefixes() {
    let pattern = RegexpPattern::parse("a{2000000000}").unwrap();
    assert_eq!(pattern.literal_prefix().len(), 32_766);
    assert!(!pattern.term_matcher()(b"a").unwrap());
}

#[test]
fn a_dictionary_limit_never_reaches_an_indexed_search() {
    // Within the indexed limit and past the dictionary's.
    for indexed_first in [true, false] {
        let source = format!("[é-ü]*é{{{}}}", if indexed_first { 300 } else { 301 });
        let parse = || RegexpPattern::parse(&source).unwrap();
        let hit = "é".repeat(400);
        if indexed_first {
            assert!(parse().compiled().is_some());
        }
        assert!(parse().term_matcher()(hit.as_bytes()).unwrap());
        assert!(parse().compiled().is_some());
    }
}

#[test]
fn repeated_intersections_keep_small_alternatives() {
    for source in [
        "z{10000}&@|y{10000}&@|a*b",
        "a*b|y{10000}&@|z{10000}&@",
        "(a{400}&#){0,900}|a*b",
    ] {
        let mut accepts = RegexpPattern::parse(source).unwrap().term_matcher();
        assert!(accepts(("a".repeat(128) + "b").as_bytes()).unwrap());
        assert!(!accepts(("a".repeat(128) + "c").as_bytes()).unwrap());
    }
}

/// The automaton and the tree are two readings of one pattern.
#[test]
fn the_tree_matcher_agrees_with_the_automaton() {
    let words: Vec<String> = (0..5usize.pow(5))
        .map(|mut id| {
            let mut w = String::new();
            while id > 0 {
                w.push(['a', 'b', '1', 'é', 'K'][id % 5]);
                id /= 5;
            }
            w
        })
        .collect();
    for source in [
        "(a|b1)*é?",
        "[^a-b]+",
        ".{2}&@b@",
        "a&a&[^b]&.",
        "<1-11>(a|())",
        "<01-11>.*",
        "\\w+\\W",
        "(ab?){2,3}|k+",
        "#|b#?",
        "[a-bk]{1,2}\"b\"*",
        "",
    ] {
        let plain = RegexpPattern::parse(source).unwrap();
        for p in [plain.ascii_case_insensitive(), plain] {
            for w in &words {
                let w = w.as_bytes();
                assert_eq!(p.dfa_matches(w), Some(p.tree_matches(w)), "{source} {w:?}");
            }
            for w in [
                &b"\xED\xA0\x80a"[..],
                b"a\xED\xBF\xBF",
                b"a\xFF",
                b"\xED\xA0",
            ] {
                let total = p.dfa_matches(b"\xFF") == Some(true);
                assert!(
                    total || p.dfa_matches(w) == Some(p.tree_matches(w)),
                    "{source} {w:?}"
                );
            }
        }
    }
}

#[test]
fn dictionary_limits_and_fixed_suffixes_are_independent_of_indexed_warmup() {
    let terms = [
        "b".repeat(128),
        "b".repeat(10000),
        "a".repeat(360) + &"b".repeat(180),
        "a".repeat(128),
    ];
    for (pattern, expected) in [
        ("a*b{10000}", 1),
        ("a*b{10000}|a", 1),
        ("(a*a{360}b{180})&@", 2),
    ] {
        for warm in [false, true] {
            let p = RegexpPattern::parse(pattern).unwrap();
            if warm {
                let _ = p.compiled();
            }
            let mut accepts = p.term_matcher();
            for (i, term) in terms.iter().enumerate() {
                assert_eq!(
                    accepts(term.as_bytes()).unwrap(),
                    i == expected,
                    "{pattern} warm={warm}"
                );
            }
        }
    }
    let mut accepts = RegexpPattern::parse("a*é{10000}").unwrap().term_matcher();
    assert!(accepts(("aaa".to_owned() + &"é".repeat(10000)).as_bytes()).unwrap());
    assert!(!accepts(&[0xff; 10000]).unwrap());
}

#[test]
fn successive_variable_runs_agree_with_small_reference_languages() {
    let mut scratch = RunScratch::default();
    for first in [r#""aé"*"#, "a*", "[ab]+", ".?", "[^a]{1,3}", "é{0,2}"] {
        for second in [r#""éa"{1,2}"#, "a+", "b*", ".{1,3}", "é?", "[aé]{2,4}"] {
            let source = format!("{first}{second}");
            let pattern = RegexpPattern::parse(&source).unwrap();
            let Node::Concat(parts) = &pattern.root else {
                panic!()
            };
            for len in 0..=5 {
                for mut id in 0..3usize.pow(len) {
                    let word: String = (0..len)
                        .map(|_| {
                            let c = ['a', 'b', 'é'][id % 3];
                            id /= 3;
                            c
                        })
                        .collect();
                    scratch.remaining = MATCH_STEP_BUDGET;
                    assert_eq!(
                        run_matches(parts, word.as_bytes(), &mut scratch),
                        Some(pattern.matches(word.as_bytes())),
                        "{source} {word}"
                    );
                }
            }
        }
    }
}

#[test]
fn oversized_variable_runs_reuse_reachable_offsets() {
    let terms = [
        "b".repeat(128),
        "b".repeat(10000),
        "a".repeat(360) + &"b".repeat(180),
        "a".repeat(128),
    ];
    for (source, expected) in [
        ("a*b{1,10000}", [true, true, true, false]),
        ("a*b{10000}c?", [false, true, false, false]),
    ] {
        let mut accepts = RegexpPattern::parse(source).unwrap().term_matcher();
        for (term, hit) in terms.iter().zip(expected) {
            assert_eq!(accepts(term.as_bytes()).unwrap(), hit);
        }
    }
}

#[test]
fn quoted_runs_share_one_work_allowance_across_alternatives() {
    let p = RegexpPattern::parse(r#"a*"b"{1,10000}"#).unwrap();
    let Node::Concat(parts) = &p.root else {
        panic!()
    };
    let mut scratch = RunScratch {
        remaining: 8,
        ..RunScratch::default()
    };
    assert_eq!(run_matches(parts, b"abb", &mut scratch), Some(true));
    assert_eq!(run_matches(parts, b"abb", &mut scratch), None);
    let mut accepts = p.term_matcher();
    assert!(accepts(&[b'b'; 128]).unwrap());
    assert!(!accepts(&[b'b'; 10001]).unwrap());
}

#[test]
fn grouped_and_quoted_literal_runs_have_identical_dictionary_semantics() {
    for pattern in ["(b(cd)){1,7000}", "((bc)d){1,7000}", r#""bcd"{1,7000}"#] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        assert!(accepts("bcd".repeat(64).as_bytes()).unwrap());
        assert!(!accepts("bcd".repeat(7001).as_bytes()).unwrap());
    }
    for pattern in [r#"(bc){1,7000}"#, r#""bc"{1,7000}"#, r#"(b"c"){1,7000}"#] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        for count in [0, 1, 64, 7000, 7001] {
            assert_eq!(
                accepts("bc".repeat(count).as_bytes()).unwrap(),
                (1..=7000).contains(&count)
            );
        }
        assert!(!accepts(b"bcb").unwrap());
    }
}

#[test]
fn repeated_groups_advance_all_distinct_suffixes_without_recursive_copies() {
    let terms = [
        "bc".repeat(64),
        "bd".repeat(7000),
        "bc".repeat(7001),
        "ad".repeat(128),
        "bc".repeat(127) + "ba",
    ];
    for (pattern, expected) in [
        ("(b[cd]){1,7000}", vec![0, 1]),
        ("(bc|bd){1,7000}", vec![0, 1]),
        ("(bc|a){1,7000}", vec![0]),
    ] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        let hits: Vec<_> = terms
            .iter()
            .enumerate()
            .filter_map(|(i, t)| accepts(t.as_bytes()).unwrap().then_some(i))
            .collect();
        assert_eq!(hits, expected);
    }
    let mut accepts = RegexpPattern::parse("(a|aa){100,10000}b")
        .unwrap()
        .term_matcher();
    assert!(accepts(("a".repeat(155) + "b").as_bytes()).unwrap());
    assert!(!accepts(("a".repeat(99) + "b").as_bytes()).unwrap());
    let mut empty = RegexpPattern::parse("(a|()){10000,20000}")
        .unwrap()
        .term_matcher();
    assert!(empty(b"").unwrap());
    assert!(empty(b"aaa").unwrap());
    assert!(!empty(b"Z").unwrap());
}

#[test]
fn oversized_groups_compose_with_variable_runs_on_either_side() {
    for (pattern, term) in [
        ("(b[cd]){1,7000}a*", "bc".to_owned() + &"a".repeat(128)),
        ("a*(b[cd]){1,7000}", "bc".repeat(64)),
        (
            "a*(b[cd]){1,7000}é*",
            "aaaa".to_owned() + &"bd".repeat(64) + "éé",
        ),
        ("<1-2>{30000}", "1".repeat(30000)),
    ] {
        let mut accepts = RegexpPattern::parse(pattern).unwrap().term_matcher();
        assert!(accepts(term.as_bytes()).unwrap(), "{pattern}");
        assert!(!accepts((term + "x").as_bytes()).unwrap(), "{pattern}");
    }
}

#[test]
fn overlapping_runs_expand_each_optional_suffix_once() {
    let mut scratch = RunScratch {
        remaining: 50000,
        ..RunScratch::default()
    };
    let pattern = RegexpPattern::parse("(a|b){0,30000}a*b").unwrap();
    let Node::Concat(parts) = &pattern.root else {
        panic!()
    };
    let term = "a".repeat(3000) + "b";
    assert_eq!(
        group_matches(parts, term.as_bytes(), &mut scratch),
        Some(true)
    );
    let pattern =
        RegexpPattern::parse(&("(a|b){0,30000}".to_owned() + &"x{0}".repeat(100))).unwrap();
    let Node::Concat(parts) = &pattern.root else {
        panic!()
    };
    scratch.remaining = 50000;
    assert_eq!(
        group_matches(parts, term.as_bytes(), &mut scratch),
        Some(true)
    );
}

/// What a pattern forces is written out to a bounded length: nested exact
/// repeats multiply to far more than any filter reads.
#[test]
fn a_repeats_forced_text_is_bounded() {
    let deep = RegexpPattern::new(b"(a{1000}){1000}b").unwrap();
    assert!(!deep.required_grams().is_empty());
    assert!(deep.required_literal().len() <= 2 * MAX_REPEATED_LITERAL);
    assert!(deep.literal_prefix().len() <= 2 * MAX_REPEATED_LITERAL);
    // A short repeat is still written out whole.
    let short = RegexpPattern::new(b"x(ab){3}y").unwrap();
    assert_eq!(short.required_literal(), b"xabababy");
    let open = RegexpPattern::new(b"x(ab){2,}.*").unwrap();
    assert_eq!(open.required_literal(), b"xabab");
}

/// The ending every match has, and how many bytes come before it at least.
#[test]
fn literal_tails_start_at_the_shortest_match() {
    let tail = |p: &str| {
        RegexpPattern::parse(p)
            .unwrap()
            .literal_tail()
            .map(|t| (t.offset, t.pair, t.earlier))
    };
    for (pattern, before) in [
        (".*ing", 0),
        ("(a|bcd)ing", 1),
        ("(\u{e9}x*|abcd)+ing", 2),
        ("(abc&[a-c]{2,3})ing", 3),
        // A lower bound: a class counts as one byte.
        ("[\u{e9}\u{20ac}]ing", 1),
        ("(x[0-9]){2}ing", 4),
        ("<1-20>ing", 1),
        ("#ing", 0),
        ("ing", 0),
    ] {
        let want = Some((before + 1, *b"ng", None));
        assert_eq!(tail(pattern), want, "{pattern}");
    }
    assert_eq!(tail(".*king"), Some((2, *b"ng", Some(*b"ki"))));
    for none in ["ing.*", ".*g", "(a|b)", ".*[gh]"] {
        assert_eq!(tail(none), None, "{none}");
    }
}

/// Text inside groups, repeats and intersections is still required.
#[test]
fn literals_are_required_through_nesting() {
    for (pattern, want) in [
        (".*((x|y)abcd(x|y))+.*", "abcd"),
        (".*(.*abcd.*&.*efghi.*).*", "efghi"),
        ("((x|y)abc){2}", "abc"),
    ] {
        let p: RegexpPattern = pattern.parse().unwrap();
        assert_eq!(p.required_literal(), want.as_bytes(), "{pattern}");
        assert!(!p.required_grams().is_empty(), "{pattern}");
        assert_eq!(p, RegexpPattern::parse(pattern).unwrap());
    }
}
