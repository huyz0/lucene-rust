//! Lucene's `TestRegExpParsing`: for each `RegExp` node type, the `toString`,
//! the parse tree, the language of the resulting automaton, and its shape
//! (minimal, deterministic, no dead states).

use lucene_test_framework::util::automaton_test_util::{
    assert_clean_dfa, assert_clean_nfa, assert_minimal_dfa,
};
use lucene_util::automaton::{automata, operations, Automaton, AutomatonProvider, RegExp};
use std::collections::HashMap;

struct LetterProvider;

impl AutomatonProvider for LetterProvider {
    fn get_automaton(&self, _name: &str) -> Result<Option<Automaton>, String> {
        Ok(Some(automata::make_char('z' as i32)))
    }
}

struct FailingProvider;

impl AutomatonProvider for FailingProvider {
    fn get_automaton(&self, _name: &str) -> Result<Option<Automaton>, String> {
        Err("fake ioexception".to_string())
    }
}

fn assert_same_language(expected: &Automaton, actual: &Automaton) {
    let limit = operations::DEFAULT_DETERMINIZE_WORK_LIMIT;
    let expected = operations::determinize(expected, limit).unwrap();
    let actual = operations::determinize(actual, limit).unwrap();
    assert!(operations::same_language(&expected, &actual).unwrap());
}

#[test]
fn test_any_char() {
    let re = RegExp::new(".").unwrap();
    assert_eq!(re.to_string(), ".");
    assert_eq!(re.to_string_tree(), "REGEXP_ANYCHAR\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_any_char();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_any_string() {
    let re = RegExp::with_flags("@", RegExp::ANYSTRING, 0).unwrap();
    assert_eq!(re.to_string(), "@");
    assert_eq!(re.to_string_tree(), "REGEXP_ANYSTRING\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_any_string();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char() {
    let re = RegExp::new("c").unwrap();
    assert_eq!(re.to_string(), "\\c");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=c\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(99);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_char() {
    let re = RegExp::with_flags("c", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\c");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=c\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_set(&[99, 67]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_class_char() {
    let re = RegExp::with_flags("[c]", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_CHAR_CLASS starts=[U+0043 U+0063] ends=[U+0043 U+0063]\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_case_insensitive_class_range_disabled() {
    let re = RegExp::with_flags("[c-d]", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_RANGE from=c to=d\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_case_insensitive_class_range() {
    let re = RegExp::with_flags("[c-d]", RegExp::NONE, RegExp::CASE_INSENSITIVE_RANGE).unwrap();
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_CHAR_CLASS starts=[U+0043 U+0063] ends=[U+0044 U+0064]\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_case_insensitive_class_range_compression() {
    let re = RegExp::with_flags("[a-z]", RegExp::NONE, RegExp::CASE_INSENSITIVE_RANGE).unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_CLASS starts=[U+0041 U+0061 U+017F U+212A] ends=[U+005A U+007A U+017F U+212A]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_case_insensitive_char_upper() {
    let re = RegExp::with_flags("C", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\C");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=C\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_set(&[99, 67]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_char_not_sensitive() {
    let re = RegExp::with_flags("4", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\4");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=4\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(52);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_char_non_ascii() {
    let re = RegExp::with_flags("Ж", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\Ж");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=Ж\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_set(&[1046, 1078]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_char_unicode() {
    let re = RegExp::with_flags("Ж", RegExp::NONE, RegExp::CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\Ж");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=Ж\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_set(&[1046, 1078]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_char_unicode_sigma() {
    let re = RegExp::with_flags("σ", RegExp::NONE, RegExp::CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\\σ");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=σ\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_set(&[931, 963, 962]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_negated_char() {
    let re = RegExp::new("[^c]").unwrap();
    assert_eq!(re.to_string(), "(.&~(\\c))");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_INTERSECTION\n  REGEXP_ANYCHAR\n  REGEXP_COMPLEMENT\n    REGEXP_CHAR char=c\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::union(&[
        &(automata::make_char_range(0, 98)),
        &(automata::make_char_range(100, i32::MAX)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_negated_class() {
    let re = RegExp::new("[^c-da]").unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_INTERSECTION\n  REGEXP_ANYCHAR\n  REGEXP_COMPLEMENT\n    REGEXP_CHAR_CLASS starts=[U+0063 U+0061] ends=[U+0064 U+0061]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_char_range() {
    let re = RegExp::new("[b-d]").unwrap();
    assert_eq!(re.to_string(), "[\\b-\\d]");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_RANGE from=b to=d\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_range(98, 100);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_negated_char_range() {
    let re = RegExp::new("[^b-d]").unwrap();
    assert_eq!(re.to_string(), "(.&~([\\b-\\d]))");
    assert_eq!(re.to_string_tree(), "REGEXP_INTERSECTION\n  REGEXP_ANYCHAR\n  REGEXP_COMPLEMENT\n    REGEXP_CHAR_RANGE from=b to=d\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::union(&[
        &(automata::make_char_range(0, 97)),
        &(automata::make_char_range(101, i32::MAX)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_illegal_char_range() {
    assert!(RegExp::new("[z-a]").is_err());
}

#[test]
fn test_char_class_digit() {
    let re = RegExp::new("[\\d]").unwrap();
    assert_eq!(re.to_string(), "[\\0-\\9]");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_RANGE from=0 to=9\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char_range(48, 57);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char_class_non_digit() {
    let re = RegExp::new("[\\D]").unwrap();
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_CHAR_CLASS starts=[U+0000 U+003A] ends=[U+002F U+10FFFF]\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::minus(
        &(automata::make_any_char()),
        &(automata::make_char_range(48, 57)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char_class_whitespace() {
    let re = RegExp::new("[\\s]").unwrap();
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_CHAR_CLASS starts=[U+0009 U+000D U+0020] ends=[U+000A U+000D U+0020]\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::union(&[
        &(automata::make_char(32)),
        &(automata::make_char(10)),
        &(automata::make_char(13)),
        &(automata::make_char(9)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char_class_non_whitespace() {
    let re = RegExp::new("[\\S]").unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_CLASS starts=[U+0000 U+000B U+000E U+0021] ends=[U+0008 U+000C U+001F U+10FFFF]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_any_char();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char(32)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char(10)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char(13)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char(9)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char_class_word() {
    let re = RegExp::new("[\\w]").unwrap();
    assert_eq!(re.to_string(), "[\\0-\\9\\A-\\Z\\_\\a-\\z]");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_CLASS starts=[U+0030 U+0041 U+005F U+0061] ends=[U+0039 U+005A U+005F U+007A]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::union(&[
        &(automata::make_char_range(97, 122)),
        &(automata::make_char_range(65, 90)),
        &(automata::make_char_range(48, 57)),
        &(automata::make_char(95)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_char_class_non_word() {
    let re = RegExp::new("[\\W]").unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_CLASS starts=[U+0000 U+003A U+005B U+0060 U+007B] ends=[U+002F U+0040 U+005E U+0060 U+10FFFF]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_any_char();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char_range(97, 122)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char_range(65, 90)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char_range(48, 57)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    let expected = operations::minus(
        &(expected.clone()),
        &(automata::make_char(95)),
        operations::DEFAULT_DETERMINIZE_WORK_LIMIT,
    )
    .unwrap();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_jumbo_char_class() {
    let re = RegExp::new("[0-5a\\sbc-d]").unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR_CLASS starts=[U+0030 U+0061 U+0009 U+000D U+0020 U+0062 U+0063] ends=[U+0035 U+0061 U+000A U+000D U+0020 U+0062 U+0064]\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
}

#[test]
fn test_truncated_char_class() {
    assert!(RegExp::new("[b-d").is_err());
}

#[test]
fn test_bogus_char_class() {
    assert!(RegExp::new("[\\q]").is_err());
}

#[test]
fn test_excaped_not_char_class() {
    let re = RegExp::new("[\\?]").unwrap();
    assert_eq!(re.to_string(), "\\?");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=?\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(63);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_excaped_slash_not_char_class() {
    let re = RegExp::new("[\\\\]").unwrap();
    assert_eq!(re.to_string(), "\\\\");
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=\\\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(92);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_escaped_dash_char_class() {
    let re = RegExp::new("[\\-]").unwrap();
    assert_eq!(re.to_string_tree(), "REGEXP_CHAR char=-\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(45);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_empty() {
    let re = RegExp::with_flags("#", RegExp::EMPTY, 0).unwrap();
    assert_eq!(re.to_string(), "#");
    assert_eq!(re.to_string_tree(), "REGEXP_EMPTY\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_empty();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_empty_class() {
    let e = RegExp::new("[]").unwrap_err();
    assert_eq!(e.to_string(), "expected ']' at position 2");
}

#[test]
fn test_escaped_invalid_class() {
    let e = RegExp::new("[\\]").unwrap_err();
    assert_eq!(e.to_string(), "expected ']' at position 3");
}

#[test]
fn test_interval() {
    let re = RegExp::new("<5-40>").unwrap();
    assert_eq!(re.to_string(), "<5-40>");
    assert_eq!(re.to_string_tree(), "REGEXP_INTERVAL<5-40>\n");
    let actual = re.to_automaton().unwrap();
    assert_clean_nfa(&actual);
    let expected = automata::make_decimal_interval(5, 40, 0).unwrap();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_backwards_interval() {
    let re = RegExp::new("<40-5>").unwrap();
    assert_eq!(re.to_string(), "<5-40>");
    assert_eq!(re.to_string_tree(), "REGEXP_INTERVAL<5-40>\n");
    let actual = re.to_automaton().unwrap();
    assert_clean_nfa(&actual);
    let expected = automata::make_decimal_interval(5, 40, 0).unwrap();
    assert_same_language(&expected, &actual);
}

#[test]
fn test_truncated_interval() {
    assert!(RegExp::new("<1-").is_err());
}

#[test]
fn test_truncated_interval2() {
    assert!(RegExp::new("<1").is_err());
}

#[test]
fn test_empty_interval() {
    assert!(RegExp::new("<->").is_err());
}

#[test]
fn test_optional() {
    let re = RegExp::new("a?").unwrap();
    assert_eq!(re.to_string(), "(\\a)?");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_OPTIONAL\n  REGEXP_CHAR char=a\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::optional(&(automata::make_char(97)));
    assert_same_language(&expected, &actual);
}

#[test]
fn test_repeat0() {
    let re = RegExp::new("a*").unwrap();
    assert_eq!(re.to_string(), "(\\a)*");
    assert_eq!(re.to_string_tree(), "REGEXP_REPEAT\n  REGEXP_CHAR char=a\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::repeat(&(automata::make_char(97)));
    assert_same_language(&expected, &actual);
}

#[test]
fn test_repeat1() {
    let re = RegExp::new("a+").unwrap();
    assert_eq!(re.to_string(), "(\\a){1,}");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_REPEAT_MIN min=1\n  REGEXP_CHAR char=a\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_clean_dfa(&actual);
    assert_eq!(actual.get_num_states(), 3);
    let expected = operations::repeat_min(&(automata::make_char(97)), 1);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_repeat_n() {
    let re = RegExp::new("a{5}").unwrap();
    assert_eq!(re.to_string(), "(\\a){5,5}");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_REPEAT_MINMAX min=5 max=5\n  REGEXP_CHAR char=a\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::repeat_range(&(automata::make_char(97)), 5, 5);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_repeat_n_plus() {
    let re = RegExp::new("a{5,}").unwrap();
    assert_eq!(re.to_string(), "(\\a){5,}");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_REPEAT_MIN min=5\n  REGEXP_CHAR char=a\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_clean_dfa(&actual);
    assert_eq!(actual.get_num_states(), 7);
    let expected = operations::repeat_min(&(automata::make_char(97)), 5);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_repeat_m_n() {
    let re = RegExp::new("a{5,8}").unwrap();
    assert_eq!(re.to_string(), "(\\a){5,8}");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_REPEAT_MINMAX min=5 max=8\n  REGEXP_CHAR char=a\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::repeat_range(&(automata::make_char(97)), 5, 8);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_truncated_repeat() {
    assert!(RegExp::new("a{5,8").is_err());
}

#[test]
fn test_bogus_repeat() {
    assert!(RegExp::new("a{Z}").is_err());
}

#[test]
fn test_string() {
    let re = RegExp::new("boo").unwrap();
    assert_eq!(re.to_string(), "\"boo\"");
    assert_eq!(re.to_string_tree(), "REGEXP_STRING string=boo\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_string("boo");
    assert_same_language(&expected, &actual);
}

#[test]
fn test_case_insensitive_string() {
    let re = RegExp::with_flags("boo", RegExp::NONE, RegExp::ASCII_CASE_INSENSITIVE).unwrap();
    assert_eq!(re.to_string(), "\"boo\"");
    assert_eq!(re.to_string_tree(), "REGEXP_STRING string=boo\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let c1 = operations::union(&[&(automata::make_char(98)), &(automata::make_char(66))]);
    let c2 = operations::union(&[&(automata::make_char(111)), &(automata::make_char(79))]);
    let expected = operations::concatenate(&[&(c1.clone()), &(c2.clone()), &(c2.clone())]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_explicit_string() {
    let re = RegExp::new("\"boo\"").unwrap();
    assert_eq!(re.to_string(), "\"boo\"");
    assert_eq!(re.to_string_tree(), "REGEXP_STRING string=boo\n");
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_string("boo");
    assert_same_language(&expected, &actual);
}

#[test]
fn test_not_terminated_string() {
    assert!(RegExp::new("\"boo").is_err());
}

#[test]
fn test_concatenation() {
    let re = RegExp::new("[b-c][e-f]").unwrap();
    assert_eq!(re.to_string(), "[\\b-\\c][\\e-\\f]");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_CONCATENATION\n  REGEXP_CHAR_RANGE from=b to=c\n  REGEXP_CHAR_RANGE from=e to=f\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::concatenate(&[
        &(automata::make_char_range(98, 99)),
        &(automata::make_char_range(101, 102)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_intersection() {
    let re = RegExp::new("[b-f]&[e-f]").unwrap();
    assert_eq!(re.to_string(), "([\\b-\\f]&[\\e-\\f])");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_INTERSECTION\n  REGEXP_CHAR_RANGE from=b to=f\n  REGEXP_CHAR_RANGE from=e to=f\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::intersection(
        &(automata::make_char_range(98, 102)),
        &(automata::make_char_range(101, 102)),
    );
    assert_same_language(&expected, &actual);
}

#[test]
fn test_truncated_intersection() {
    assert!(RegExp::new("a&").is_err());
}

#[test]
fn test_truncated_intersection_parens() {
    assert!(RegExp::new("(a)&(").is_err());
}

#[test]
fn test_union() {
    let re = RegExp::new("[b-c]|[e-f]").unwrap();
    assert_eq!(re.to_string(), "([\\b-\\c]|[\\e-\\f])");
    assert_eq!(
        re.to_string_tree(),
        "REGEXP_UNION\n  REGEXP_CHAR_RANGE from=b to=c\n  REGEXP_CHAR_RANGE from=e to=f\n"
    );
    let actual = re.to_automaton().unwrap();
    assert_minimal_dfa(&actual);
    let expected = operations::union(&[
        &(automata::make_char_range(98, 99)),
        &(automata::make_char_range(101, 102)),
    ]);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_truncated_union() {
    assert!(RegExp::new("a|").is_err());
}

#[test]
fn test_truncated_union_parens() {
    assert!(RegExp::new("(a)|(").is_err());
}

#[test]
fn test_automaton() {
    let re = RegExp::with_flags("<myletter>", RegExp::ALL, 0).unwrap();
    assert_eq!(re.to_string(), "<myletter>");
    assert_eq!(re.to_string_tree(), "REGEXP_AUTOMATON\n");
    assert_eq!(
        re.get_identifiers().into_iter().collect::<Vec<_>>(),
        vec!["myletter"]
    );
    let actual = re.to_automaton_with_provider(&LetterProvider).unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(122);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_automaton_map() {
    let re = RegExp::with_flags("<myletter>", RegExp::ALL, 0).unwrap();
    assert_eq!(re.to_string(), "<myletter>");
    assert_eq!(re.to_string_tree(), "REGEXP_AUTOMATON\n");
    assert_eq!(
        re.get_identifiers().into_iter().collect::<Vec<_>>(),
        vec!["myletter"]
    );
    let mut map = HashMap::new();
    map.insert("myletter".to_string(), automata::make_char(122));
    let actual = re.to_automaton_with_map(&map).unwrap();
    assert_minimal_dfa(&actual);
    let expected = automata::make_char(122);
    assert_same_language(&expected, &actual);
}

#[test]
fn test_automaton_i_o_exception() {
    let re = RegExp::with_flags("<myletter>", RegExp::ALL, 0).unwrap();
    assert_eq!(re.to_string(), "<myletter>");
    assert_eq!(re.to_string_tree(), "REGEXP_AUTOMATON\n");
    assert_eq!(
        re.get_identifiers().into_iter().collect::<Vec<_>>(),
        vec!["myletter"]
    );
    assert!(re.to_automaton_with_provider(&FailingProvider).is_err());
}

#[test]
fn test_automaton_not_found() {
    let re = RegExp::with_flags("<bogus>", RegExp::ALL, 0).unwrap();
    assert_eq!(re.to_string(), "<bogus>");
    assert_eq!(re.to_string_tree(), "REGEXP_AUTOMATON\n");
    let mut map = HashMap::new();
    map.insert("myletter".to_string(), automata::make_char(122));
    assert!(re.to_automaton_with_map(&map).is_err());
}

#[test]
fn test_illegal_syntax_flags() {
    assert!(RegExp::with_flags("bogus", i32::MAX, 0).is_err());
}

#[test]
fn test_illegal_match_flags() {
    assert!(RegExp::with_flags("bogus", RegExp::ALL, 1).is_err());
}
