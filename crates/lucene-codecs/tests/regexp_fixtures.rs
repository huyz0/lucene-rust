//! Differential test for [`lucene_codecs::regexp::RegexpPattern`] against real
//! Lucene's `RegExp` grammar.
//!
//! `fixtures/src/GenRegexp.java` builds each pattern exactly the way
//! `RegexpQuery(Term)` does -- `RegExp.ALL` syntax flags, no match flags, a
//! provider that knows no named automata, `Operations.determinize` at the
//! default work limit -- and records, for every term, whether the resulting
//! `ByteRunAutomaton` accepts its UTF-8 bytes. Patterns real Lucene rejects are
//! recorded as `ERR`.
//!
//! This is the check that a hand-written parser for a *non-PCRE* grammar needs:
//! the failure mode it guards against is not "fails to compile" but "compiles
//! and quietly means something else" -- `#`, `@`, `&`, `"..."` and `<n-m>` are
//! operators here and ordinary characters in every other regex dialect, while
//! `~` is an ordinary character here and an operator in some.
// Test-support code opts out of the arithmetic gate at the file boundary:
// the gate exists for values read off disk in production decode paths, not
// for a fixture builder's own index arithmetic. See
// `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::regexp::RegexpPattern;

fn dir() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/data/regexp/").to_string()
}

fn terms() -> Vec<String> {
    let text = std::fs::read_to_string(format!("{}terms.txt", dir()))
        .expect("run fixtures generator first (GenRegexp)");
    // The file ends in a newline, so the last `lines()` entry is real content;
    // the *first* is deliberately empty (the empty term is a real case).
    text.lines().map(str::to_string).collect()
}

fn cases() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(format!("{}cases.tsv", dir()))
        .expect("run fixtures generator first (GenRegexp)");
    text.lines()
        .map(|line| {
            let (pattern, mask) = line.split_once('\t').expect("every case line has a tab");
            (pattern.to_string(), mask.to_string())
        })
        .collect()
}

#[test]
fn matches_real_lucene_regexp_on_every_pattern_and_term() {
    let terms = terms();
    let cases = cases();
    assert!(cases.len() > 80, "fixture looks truncated: {}", cases.len());

    let divergences = compare_cases(&terms, &cases);
    assert!(
        divergences.is_empty(),
        "{} divergence(s) from real Lucene:\n{}",
        divergences.len(),
        divergences.join("\n")
    );
}

fn compare_cases(terms: &[String], cases: &[(String, String)]) -> Vec<String> {
    let mut divergences = Vec::new();
    for (pattern, mask) in cases {
        match RegexpPattern::parse(pattern) {
            Err(err) => {
                if mask != "ERR" {
                    divergences.push(format!(
                        "{pattern:?}: this port rejected it ({err}), real Lucene compiled it"
                    ));
                }
            }
            Ok(compiled) => {
                if mask == "ERR" {
                    divergences.push(format!(
                        "{pattern:?}: this port compiled it, real Lucene rejected it"
                    ));
                    continue;
                }
                assert_eq!(
                    mask.len(),
                    terms.len(),
                    "{pattern:?}: mask width does not match terms.txt"
                );
                for (term, accepted) in terms.iter().zip(mask.chars()) {
                    let actual = compiled.matches(term.as_bytes());
                    let expected = accepted == '1';
                    if actual != expected {
                        divergences.push(format!(
                            "{pattern:?} vs term {term:?}: this port says {actual}, \
                             real Lucene says {expected}"
                        ));
                    }
                }
            }
        }
    }
    divergences
}

#[test]
fn the_fixture_reports_both_parse_disagreements_and_wrong_matches() {
    let terms = ["a".into(), "b".into()];
    let cases = [
        ("[".into(), "00".into()),
        ("a".into(), "ERR".into()),
        ("b".into(), "10".into()),
    ];
    let errors = compare_cases(&terms, &cases);
    assert_eq!(errors.len(), 4);
    assert!(errors[0].contains("this port rejected"));
    assert!(errors[1].contains("this port compiled"));
    assert!(errors[2].contains("this port says false"));
    assert!(errors[3].contains("this port says true"));
}

/// `literal_prefix` narrows `FieldTerms::regexp_intersect`'s scan to a
/// contiguous sorted range before any term is tested, so a prefix that is *not*
/// actually shared by every match would silently drop hits. It is allowed to be
/// shorter than `CompiledAutomaton.commonPrefix`; it is never allowed to be
/// wrong.
#[test]
fn literal_prefix_is_a_true_prefix_of_every_term_real_lucene_accepts() {
    let terms = terms();
    for (pattern, mask) in cases() {
        if mask == "ERR" {
            continue;
        }
        let compiled =
            RegexpPattern::parse(&pattern).unwrap_or_else(|e| panic!("{pattern:?}: {e}"));
        let prefix = compiled.literal_prefix();
        for (term, accepted) in terms.iter().zip(mask.chars()) {
            if accepted == '1' {
                assert!(
                    term.as_bytes().starts_with(&prefix),
                    "{pattern:?}: literal_prefix {prefix:?} is not a prefix of matching term \
                     {term:?}"
                );
            }
        }
    }
}

fn unhex(s: &str) -> Vec<u8> {
    let digits: Vec<u8> = s
        .chars()
        .filter_map(|c| c.to_digit(16).map(|d| d as u8))
        .collect();
    digits.chunks(2).map(|p| p[0] << 4 | p[1]).collect()
}

/// `fixtures/src/GenRandomPatterns.java`: random regular expressions and
/// wildcards over terms of any bytes. The answer, or the message of the
/// refusal, is Lucene's, by the automaton and by a doc-values matcher.
#[test]
fn random_patterns_match_as_in_lucene() {
    let text = std::fs::read_to_string(format!("{}random.tsv", dir()))
        .expect("run fixtures generator first (GenRandomPatterns)");
    let mut lines = text.lines();
    let terms: Vec<Vec<u8>> = lines
        .next()
        .expect("the terms")
        .split('\t')
        .skip(1)
        .map(unhex)
        .collect();
    let (mut patterns, mut refused) = (0, 0);
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        let [kind, flags, fold, pattern, answer] = f[..] else {
            panic!("{line}");
        };
        let source = unhex(pattern);
        let what = format!("{kind} {flags} {fold} {}", String::from_utf8_lossy(&source));
        patterns += 1;
        let parsed = if kind == "W" {
            None
        } else {
            match RegexpPattern::with_flags(&source, flags.parse().unwrap()) {
                Err(e) => {
                    refused += 1;
                    assert_eq!(format!("E{e}"), answer, "{what}");
                    continue;
                }
                Ok(p) if fold == "1" => Some(p.ascii_case_insensitive()),
                Ok(p) => Some(p),
            }
        };
        assert!(!answer.starts_with('E'), "{what}: accepted, not {answer}");
        let wildcard = lucene_codecs::wildcard::WildcardPattern::new(&source);
        let mut by_value = parsed.clone().map(RegexpPattern::term_matcher);
        for (i, term) in terms.iter().enumerate() {
            let digit = answer.as_bytes()[i / 4] as char;
            let want = digit.to_digit(16).unwrap() >> (3 - i % 4) & 1 == 1;
            match (&parsed, &mut by_value) {
                (Some(p), Some(m)) => {
                    assert_eq!(p.matches(term), want, "{what} on {term:x?}");
                    assert_eq!(m(term).unwrap(), want, "{what} by value on {term:x?}");
                }
                _ => assert_eq!(wildcard.matches(term), want, "{what} on {term:x?}"),
            }
        }
    }
    assert!(patterns >= 800 && refused > 50, "{patterns} {refused}");
}
