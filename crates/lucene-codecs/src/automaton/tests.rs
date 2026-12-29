#![cfg(test)]
// The arithmetic gate is about values read off disk; a test's `i + 1` is
// not one. See docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use super::*;

/// The byte DFA of a code-point automaton.
fn dfa_of(a: &lucene_util::automaton::Automaton) -> ByteDfa {
    from_byte_automaton(&lucene_util::automaton::Utf32ToUtf8::new().convert(a)).expect("dfa")
}

const MAX_CODE_POINT: u32 = 0x10_FFFF;

/// A code point's three-byte form when it is a surrogate, else its UTF-8.
fn encode(cp: u32) -> Vec<u8> {
    match char::from_u32(cp) {
        Some(c) => c.to_string().into_bytes(),
        None => vec![
            0xE0 | (cp >> 12) as u8,
            0x80 | (cp >> 6 & 0x3F) as u8,
            0x80 | (cp & 0x3F) as u8,
        ],
    }
}

#[test]
fn a_code_point_range_accepts_exactly_its_encodings() {
    for (lo, hi) in [
        (0u32, 0x7F),
        (0x41, 0x5A),
        (0x7E, 0x81),
        (0x7FF, 0x800),
        (0x100, 0x2000),
        (0xD7FF, 0xE001),
        (0xFFFF, 0x10000),
        (0, MAX_CODE_POINT),
        (0x10FFFE, MAX_CODE_POINT),
    ] {
        let dfa = dfa_of(&lucene_util::automaton::automata::make_char_range(
            lo as i32, hi as i32,
        ));
        // Sample the whole space densely at the edges and sparsely inside.
        let probes = (0..0x900u32)
            .chain((0xD700..0xE100).step_by(7))
            .chain((0xF000..0x10100).step_by(13))
            .chain((0x10F000..=MAX_CODE_POINT).step_by(3));
        for cp in probes {
            assert_eq!(
                dfa.run(&encode(cp)),
                (lo..=hi).contains(&cp),
                "range {lo:#x}..={hi:#x}, code point {cp:#x}"
            );
        }
    }
}

#[test]
fn surrogates_are_code_points_and_other_ill_formed_bytes_are_not() {
    for yes in [
        &b""[..],
        b"abc",
        "é€𝄞".as_bytes(),
        b"a\xED\xA0\x80b",
        b"\xED\xBF\xBF",
    ] {
        assert!(is_code_points(yes), "{yes:?}");
    }
    for no in [
        &b"\xFF"[..],
        b"\xED",
        b"\xED\xA0",
        b"\xED\xA0\x80\xC3",
        b"\x80\xED\xA0\x80",
    ] {
        assert!(!is_code_points(no), "{no:?}");
    }
}

#[test]
fn an_empty_language_starts_dead() {
    let dfa = dfa_of(&lucene_util::automaton::automata::make_empty_string());
    assert!(dfa.run(b"") && !dfa.run(b"x"));
    let mut nfa = Nfa::new();
    let (start, accept) = (nfa.state().unwrap(), nfa.state().unwrap());
    let empty = lucene_util::automaton::automata::make_empty();
    nfa.add_byte_automaton(&empty, start, accept).unwrap();
    let dfa = nfa.determinize(start, accept).unwrap();
    assert_eq!(dfa.start(), DEAD);
    assert!(!dfa.run(b""));
}

#[test]
fn a_dead_state_is_reported_at_the_first_dead_byte() {
    // "ab" then any one byte, anything after that dead.
    let dfa = dfa_of(&lucene_util::automaton::wildcard_automaton("ab?"));
    let mut w = DfaWalker::new(&dfa);
    assert_eq!(w.feed(&dfa, b"ab"), Verdict::Reject);
    assert_eq!(w.feed(&dfa, b"abc"), Verdict::Accept);
    assert_eq!(w.feed(&dfa, b"abcd"), Verdict::DeadAt(4));
    assert_eq!(w.feed(&dfa, b"ac"), Verdict::DeadAt(2));
    assert_eq!(w.feed(&dfa, b"acz"), Verdict::DeadAt(2));
    assert_eq!(w.feed(&dfa, b"abz"), Verdict::Accept);
    assert_eq!(w.feed(&dfa, b""), Verdict::Reject);
    assert_eq!(w.feed(&dfa, b"b"), Verdict::DeadAt(1));
}

#[test]
fn an_automaton_that_does_not_fit_leaves_the_nfa_as_it_was() {
    use lucene_util::automaton::automata::{make_binary, make_char};
    let mut nfa = Nfa::new();
    let (start, accept) = (nfa.state().unwrap(), nfa.state().unwrap());
    let long = make_binary(&vec![b'x'; MAX_NFA_STATES]);
    assert!(nfa.add_byte_automaton(&long, start, accept).is_none());
    // A label above a byte is refused half way.
    let wide = lucene_util::automaton::operations::concatenate(&[&make_char(97), &make_char(300)]);
    assert!(nfa.add_byte_automaton(&wide, start, accept).is_none());
    assert_eq!(nfa.remaining_states(), MAX_NFA_STATES - 2);
    nfa.add_byte_automaton(&make_binary(b"ab"), start, accept)
        .unwrap();
    let dfa = nfa.determinize(start, accept).unwrap();
    assert!(dfa.run(b"ab") && !dfa.run(b"a") && !dfa.run(b"xx"));
}

/// Every accepted term ends in a byte the compiled automaton allows, and a
/// byte it rules out ends none.
#[test]
fn last_bytes_are_those_accepted_terms_end_in() {
    let ends = |pattern: &str| {
        let p = crate::regexp::RegexpPattern::parse(pattern).unwrap();
        let c = p.compiled().unwrap();
        (0..=255u8)
            .filter(|&b| c.can_end_with(b))
            .collect::<Vec<_>>()
    };
    assert_eq!(ends("a.*(b|cd)"), b"bd");
    assert_eq!(ends("x[0-3]?"), b"0123x");
    assert_eq!(ends("#"), b"");
    assert_eq!(ends("()"), b"");
    assert_eq!(ends("a*\u{e9}"), [0xA9]);
    assert_eq!(ends(".*").len(), 256);
}

/// Random terms over an alphabet that exercises ASCII, multi-byte UTF-8
/// and ill-formed bytes, so every superset path is reached.
fn random_terms(seed: u64, n: usize) -> Vec<Vec<u8>> {
    let mut s = seed;
    let alphabet: &[&[u8]] = &[
        b"a",
        b"b",
        b"c",
        b"t",
        b"1",
        b"2",
        b"9",
        b"0",
        b"x",
        b"-",
        b".",
        b"_",
        "é".as_bytes(),
        "€".as_bytes(),
        "𝄞".as_bytes(),
        &[0xFF],
        &[0xC3],
        &[0x80],
    ];
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let len = (s % 7) as usize;
            let mut t = Vec::new();
            let mut x = s;
            for _ in 0..len {
                x = x.rotate_left(9) ^ 0x9E37_79B9;
                t.extend_from_slice(alphabet[(x % alphabet.len() as u64) as usize]);
            }
            t
        })
        .collect()
}

/// `dfa` accepts exactly what `exact` does, and a prefix that leads to its
/// dead state has no accepted extension among the sample.
fn assert_exact(dfa: &ByteDfa, terms: &[Vec<u8>], exact: impl Fn(&[u8]) -> bool, what: &str) {
    // The precomputed live runs (`prune` builds them from the range
    // transitions) against a scan of the table itself, for every state and
    // byte: the next live byte, and runs that are maximal and ordered.
    for s in 0..dfa.num_states() as u32 {
        for after in 0..=255u8 {
            let want = (after.saturating_add(1)..=255)
                .filter(|_| after < 255)
                .find(|&b| dfa.step(s, b) != DEAD);
            assert_eq!(
                dfa.next_live_byte(s, after),
                want,
                "{what}: state {s} after {after}"
            );
        }
        let (lo, hi) = (
            dfa.live_offsets[s as usize] as usize,
            dfa.live_offsets[s as usize + 1] as usize,
        );
        for pair in dfa.live_ranges[lo..hi].windows(2) {
            assert!(
                pair[0].1 as usize + 1 < pair[1].0 as usize,
                "{what}: state {s} runs {pair:?} not maximal"
            );
        }
    }
    assert_eq!(dfa.live_offsets.len(), dfa.num_states() + 1, "{what}");

    let mut dead = std::collections::BTreeSet::new();
    for t in terms {
        assert_eq!(dfa.run(t), exact(t), "{what} on {t:?}");
        let mut s = dfa.start();
        for i in 0..=t.len() {
            if s == DEAD {
                dead.insert(&t[..i]);
                break;
            }
            if let Some(&b) = t.get(i) {
                s = dfa.step(s, b);
            }
        }
    }
    for t in terms.iter().filter(|t| exact(t)) {
        for k in 0..=t.len() {
            assert!(!dead.contains(&t[..k]), "{what}: {t:?} dead at {k}");
        }
    }
}

#[test]
fn regexp_automata_are_exact() {
    let terms = random_terms(0xABCDEF, 4000);
    for pattern in [
        "t1[0-9]",
        "t.9",
        "[a-c]+",
        "(ab|t)*1",
        "[^a]x?",
        "a{2,3}b",
        "é.",
        "\"ab\"c",
        "[a-c]+&.*b.*",
        "t<1-99>",
        "..€",
        "@",
    ] {
        let p = crate::regexp::RegexpPattern::parse(pattern).expect("parse");
        assert_exact(&p.to_dfa().unwrap(), &terms, |t| p.tree_matches(t), pattern);
    }
}

/// Intersection and numeric intervals compile to exact automata: every
/// digit string up to four wide, with and without leading zeros and with
/// a letter either side, gets the same answer from the DFA as from the
/// exact matcher.
#[test]
fn regexp_dfas_are_exact_for_intersection_and_intervals() {
    let mut terms: Vec<Vec<u8>> = Vec::new();
    for n in 0..10_000u32 {
        for w in 1..=5usize {
            let s = format!("{n:0w$}");
            if s.len() == w {
                terms.push(s.clone().into_bytes());
                terms.push(format!("t{s}").into_bytes());
                terms.push(format!("{s}x").into_bytes());
            }
        }
    }
    terms.extend(random_terms(0xFEED, 3000));
    for pattern in [
        "<0-0>",
        "<0-9>",
        "<5-123>",
        "<1-99>",
        "<007-120>",
        "<00-99>",
        "<10-9999>",
        "<0-2147483647>",
        "<2000000000-2147483647>",
        "<999-1000>",
        "t<1-99>",
        "<1-12>x",
        "<12-12>",
        "[a-c]+&.*b.*",
        "t.*&.*9",
        "(t1|t2).*&.*[0-4]",
        "<0-500>&<250-1000>",
        "#&.*",
        ".*&.*",
        "[0-9]{3}&<100-199>",
    ] {
        let p = crate::regexp::RegexpPattern::parse(pattern).expect("parse");
        let dfa = p.to_dfa().expect("dfa");
        for t in &terms {
            assert_eq!(
                dfa.run(t),
                p.tree_matches(t),
                "{pattern} on {:?}",
                String::from_utf8_lossy(t)
            );
        }
    }
}

#[test]
fn wildcard_automata_are_exact() {
    let mut terms = random_terms(0x1234, 4000);
    terms.push(b"t\xED\xA0\x809".to_vec());
    for pattern in [
        "t?9", "t*", "*1", "a?c*", "?", "\\*x", "t??", "*a*é*", "*??", "", "\\",
    ] {
        let p = crate::wildcard::WildcardPattern::new(pattern.as_bytes());
        assert_exact(&p.to_dfa().unwrap(), &terms, |t| p.matches(t), pattern);
    }
}

#[test]
fn levenshtein_automata_are_exact() {
    let terms = random_terms(0x77, 6000);
    for (target, edits, prefix, transpositions) in [
        (&b"t123"[..], 2u8, 0usize, true),
        (b"t12", 1, 0, true),
        (b"abc", 2, 1, false),
        ("té€".as_bytes(), 1, 0, true),
        (b"ba", 2, 0, true),
        (b"", 1, 0, true),
        // the prefix covering the whole term: an empty suffix
        (b"ab", 1, 2, true),
        (b"ab", 2, 5, false),
        // no edits: the exact term behind its prefix
        (b"abc", 0, 1, true),
        // non-ASCII at two edits: edges sharing a UTF-8 lead byte, the
        // subset-construction branch of `from_byte_automaton`
        ("é€x".as_bytes(), 2, 1, true),
    ] {
        let m = crate::fuzzy::FuzzyMatch::new(target, edits, prefix, transpositions);
        let dfa = m.to_dfa(edits).expect("dfa");
        // Lucene's automaton reads UTF-8: a term that is not valid UTF-8
        // never matches, whatever its lossy decoding is within reach of.
        assert_exact(
            &dfa,
            &terms,
            |t| m.edits_within(t, edits).is_some(),
            &format!("{:?}~{edits}", String::from_utf8_lossy(target)),
        );
        for t in terms.iter().filter(|t| std::str::from_utf8(t).is_err()) {
            assert!(!dfa.run(t), "{target:?}~{edits} accepts ill-formed {t:?}");
        }
    }
}

#[test]
fn construction_limits_refuse_rather_than_blow_up() {
    let mut nfa = Nfa::new();
    let mut last = None;
    for _ in 0..=MAX_NFA_STATES {
        last = nfa.state();
    }
    assert!(last.is_none());
}

/// `a*a{n}` keeps one more length alive per character, so its subsets hold
/// about n^2 / 2 states in all.
#[test]
fn an_eager_automaton_is_bounded_by_what_its_subsets_hold() {
    let big = crate::regexp::RegexpPattern::parse("a*a{4000}").unwrap();
    assert!(big.to_dfa().is_none());
    let (nfa, start, accept) = big.to_nfa().unwrap();
    let mut lazy = LazyDfa::new(nfa, start, accept);
    let mut s = lazy.start();
    for _ in 0..100 {
        s = lazy.step(s, b'a').unwrap();
    }
    assert!(s != DEAD && !lazy.is_accept(s));
}
