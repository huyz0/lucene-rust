#![cfg(test)]

use super::*;
use crate::flexible::constants::*;

// The literal DFA normally consumes a shared prefix before handing off to
// the NFA. Starting at state zero must recognize the same complete names.
#[test]
fn function_nfa_agrees_with_the_literal_fast_path() {
    for (name, kind) in [
        ("unorderedNoOverlaps", UNORDERED_NO_OVERLAPS),
        ("unorderednooverlaps", UNORDERED_NO_OVERLAPS),
        ("atLeast", ATLEAST),
        ("atleast", ATLEAST),
        ("containedBy", CONTAINED_BY),
        ("containedby", CONTAINED_BY),
        ("notcontainedby", NOT_CONTAINED_BY),
        ("notcontaining", NOT_CONTAINING),
    ] {
        let mut tm = TokenManager::new(CharStream::new(name));
        assert!(tm.read());
        tm.jjmatched_kind = NO_KIND;
        let end = tm.move_nfa_0(0, 0);
        assert_eq!(end as usize, name.len(), "{name}");
        assert_eq!(tm.jjmatched_kind, kind, "{name}");
        assert_eq!(tm.jjmatched_pos, end - 1);
        let mut lexer = TokenManager::new(CharStream::new(&format!("fn:{name}(")));
        assert_eq!(lexer.next_token().unwrap().kind, FN_PREFIX);
        let token = lexer.next_token().unwrap();
        assert_eq!(token.kind, kind);
        assert_eq!(String::from_utf16(&token.image).unwrap(), name);
        assert_eq!(lexer.next_token().unwrap().kind, LPAREN);
    }
}

#[test]
fn range_keywords_must_match_the_entire_bound() {
    for (input, expected, kind, next) in [
        ("[T", "T", RANGE_GOOP, EOF),
        ("[Tuesday TO z]", "Tuesday", RANGE_GOOP, RANGE_TO),
        ("[TOday TO z]", "TOday", RANGE_GOOP, RANGE_TO),
        // A standalone ideographic space is whitespace. As part of a
        // longer unquoted bound, the longest match includes it.
        ("[\u{3000}東京 TO z]", "\u{3000}東京", RANGE_GOOP, RANGE_TO),
        ("[\u{3000} 東京 TO z]", "東京", RANGE_GOOP, RANGE_TO),
        (r#"["東京" TO z]"#, r#""東京""#, RANGE_QUOTED, RANGE_TO),
    ] {
        let mut lexer = TokenManager::new(CharStream::new(input));
        assert_eq!(lexer.next_token().unwrap().kind, RANGEIN_START);
        let token = lexer.next_token().unwrap();
        assert_eq!(String::from_utf16(&token.image).unwrap(), expected);
        assert_eq!(token.kind, kind, "{input}");
        assert_eq!(lexer.next_token().unwrap().kind, next, "{input}");
    }
}
