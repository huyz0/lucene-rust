//! ICU transliterators against ICU4J 77.1 and Lucene's `ICUTransformFilter`
//! (`fixtures/src/GenAnalysisIcuTransform.java`): every ID ICU4J lists plus
//! compound, filtered, inverse and malformed IDs over the texts (block
//! digests and `getID()`), full outputs and source sets of the
//! transliterators Lucene's tests use, rules built with `createFromRules`,
//! and the filter over the corpus.
#![allow(clippy::arithmetic_side_effects)] // test code: no value read off disk

#[path = "../../lucene-analysis/tests/support/mod.rs"]
mod support;

use lucene_analysis::util::WhitespaceTokenizer;
use lucene_analysis::KeywordTokenizer;
use lucene_analysis_icu::icu4j::translit::{FORWARD, REVERSE};
use lucene_analysis_icu::{ICUTransformFilter, IcuError, IcuErrorKind, Transliterator};
use support::{chain, comps, unesc};

const DIR: &str = "analysis_icu_transform";

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{}/{name}", support::data_dir(DIR)))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn units(hex: &str) -> Vec<u16> {
    hex.split(' ')
        .filter(|u| !u.is_empty())
        .map(|u| u16::from_str_radix(u, 16).unwrap())
        .collect()
}

fn strings() -> Vec<Vec<u16>> {
    read("tr_strings.txt").lines().map(units).collect()
}

/// IDs ICU4J builds that this port refuses by design (`UnsupportedOperation`):
/// the escape and name transliterators, and the specs that name a locale.
pub fn refused_by_design(spec: &str) -> bool {
    let id = spec.trim_end_matches("|R");
    id.contains("Hex")
        || id.contains("Name")
        || id.starts_with("Any-Any")
        || id == "Any-"
        || id.split(['-', '/', ';']).any(is_locale)
}

fn is_locale(part: &str) -> bool {
    let language = part.trim().split('_').next().unwrap();
    (language.len() == 2 || language.len() == 3) && language.bytes().all(|b| b.is_ascii_lowercase())
}

fn instance(spec: &str) -> Result<Transliterator, IcuError> {
    match spec.strip_suffix("|R") {
        Some(id) => Transliterator::get_instance(id, REVERSE),
        None => Transliterator::get_instance(spec, FORWARD),
    }
}

fn fnv(mut h: u64, s: &[u16]) -> u64 {
    for &c in s {
        h = (h ^ u64::from(c & 0xff)).wrapping_mul(0x100000001b3);
        h = (h ^ u64::from(c >> 8)).wrapping_mul(0x100000001b3);
    }
    h = (h ^ 0xff).wrapping_mul(0x100000001b3);
    (h ^ 0xff).wrapping_mul(0x100000001b3)
}

fn run(t: &Transliterator, s: &[u16]) -> Vec<u16> {
    let mut v = s.to_vec();
    t.transliterate_units(&mut v).unwrap();
    v
}

#[test]
fn ids_match_icu4j() {
    let texts = strings();
    assert_eq!(texts.len(), 517);
    let ids = read("tr_ids.tsv");
    assert_eq!(ids.lines().count(), 904);
    let (checked, refused, bad) = compare_ids(&texts, &ids);
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert!(checked > 750, "{checked}");
    assert!(refused < 130, "{refused}");
}

fn compare_ids(texts: &[Vec<u16>], ids: &str) -> (usize, usize, Vec<String>) {
    let mut bad = Vec::new();
    let mut refused = 0;
    let mut checked = 0;
    for row in ids.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let spec = f[0];
        let expected = if f.get(1) == Some(&"X") {
            3
        } else {
            2 + texts.len().div_ceil(50)
        };
        if f.len() != expected {
            bad.push(format!(
                "{spec}: expected {expected} columns, got {}",
                f.len()
            ));
            continue;
        }
        let got = instance(spec);
        if f[1] == "X" {
            if got.is_ok() {
                bad.push(format!("{spec}: Java refused ({}), Rust built it", f[2]));
            }
            continue;
        }
        let t = match got {
            Ok(t) => t,
            Err(e) if e.kind() == IcuErrorKind::UnsupportedOperation && refused_by_design(spec) => {
                refused += 1;
                continue;
            }
            Err(e) => {
                bad.push(format!("{spec}: {e}"));
                continue;
            }
        };
        if t.id() != f[1] {
            bad.push(format!("{spec}: id {} != {}", t.id(), f[1]));
        }
        let mut h = 0xcbf29ce484222325u64;
        let mut digests = Vec::new();
        for (i, s) in texts.iter().enumerate() {
            let mut v = s.clone();
            match t.transliterate_units(&mut v) {
                Ok(()) => h = fnv(h, &v),
                Err(e) => {
                    bad.push(format!("{spec}: line {i}: {e}"));
                    break;
                }
            }
            if (i + 1) % 50 == 0 || i + 1 == texts.len() {
                digests.push(format!("{h:x}"));
                h = 0xcbf29ce484222325;
            }
        }
        let first_bad = digests.iter().zip(&f[2..]).position(|(a, b)| a != b);
        if let Some(block) = first_bad {
            bad.push(format!("{spec}: block {block} differs"));
        }
        checked += 1;
    }
    (checked, refused, bad)
}

#[test]
fn id_comparison_rejects_missing_or_extra_digest_blocks() {
    // Two blocks including a one-text tail. The first digest agrees, so
    // comparing just the zipped prefix would silently accept the short row.
    let texts = vec![vec![0x61]; 51];
    let digest = texts[..50]
        .iter()
        .fold(0xcbf29ce484222325u64, |h, text| fnv(h, text));
    let tail = fnv(0xcbf29ce484222325, &texts[50]);
    let ids = format!("Null\tNull\t{digest:x}\t{tail:x}");
    assert_eq!(compare_ids(&texts, &ids), (1, 0, vec![]));
    for corrupt in [format!("Null\tNull\t{digest:x}"), format!("{ids}\t0")] {
        let (_, _, bad) = compare_ids(&texts, &corrupt);
        assert_eq!(bad.len(), 1);
        assert!(bad[0].contains("expected 4 columns"));
    }
}

#[test]
fn id_comparison_distinguishes_creation_and_output_failures() {
    let ids = "Null\tX\tIllegalArgumentException\nAny-Han\tAny-Han\t0\nNull\tOther\twrong";
    let (checked, _, bad) = compare_ids(&[vec![0x61]], ids);
    assert_eq!(checked, 1);
    assert_eq!(bad.len(), 4, "{bad:?}");
    for (message, expected) in bad.iter().zip([
        "Java refused",
        "Any-Han:",
        "id Null != Other",
        "block 0 differs",
    ]) {
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn full_outputs_and_source_sets_match_icu4j() {
    let texts = strings();
    let outputs = read("tr_full.tsv");
    let bad = compare_outputs(&texts, &outputs, 26);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let sources = read("tr_sources.tsv");
    assert_eq!(sources.lines().count(), 4);
    for row in sources.lines() {
        let (spec, ranges) = row.split_once('\t').unwrap();
        let set = instance(spec).unwrap().source_set().unwrap();
        let mut want = Vec::new();
        for r in ranges.split(',') {
            let (a, b) = r.split_once('-').unwrap();
            want.push((
                u32::from_str_radix(a, 16).unwrap(),
                u32::from_str_radix(b, 16).unwrap(),
            ));
        }
        assert_eq!(set.ranges(), &want[..], "{spec}");
    }
}

fn compare_outputs(texts: &[Vec<u16>], outputs: &str, groups: usize) -> Vec<String> {
    let mut current: Option<(String, Transliterator)> = None;
    let mut next = texts.len();
    let mut seen = std::collections::BTreeSet::new();
    let mut bad = Vec::new();
    for row in outputs.lines() {
        let f: Vec<&str> = row.splitn(3, '\t').collect();
        if current.as_ref().map(|(s, _)| s.as_str()) != Some(f[0]) {
            assert_eq!(next, texts.len(), "incomplete previous group");
            assert!(seen.insert(f[0]), "duplicate group {}", f[0]);
            next = 0;
            current = Some((f[0].to_string(), instance(f[0]).unwrap()));
        }
        let t = &current.as_ref().unwrap().1;
        let i: usize = f[1].parse().unwrap();
        assert_eq!(i, next, "{}: missing or duplicate output", f[0]);
        next += 1;
        let got = run(t, &texts[i]);
        if got != units(f[2]) && bad.len() < 20 {
            bad.push(format!(
                "{} line {i}: {:?} -> {:?}, want {:?}",
                f[0],
                String::from_utf16_lossy(&texts[i]),
                String::from_utf16_lossy(&got),
                String::from_utf16_lossy(&units(f[2]))
            ));
        }
    }
    assert_eq!(next, texts.len(), "incomplete final group");
    assert_eq!(seen.len(), groups);
    bad
}

#[test]
fn output_comparison_preserves_empty_strings_and_reports_changed_utf16() {
    let bad = compare_outputs(&[vec![], vec![0x61]], "Null\t0\t\nNull\t1\t0062", 1);
    assert_eq!(bad, [r#"Null line 1: "a" -> "a", want "b""#]);
}

#[test]
#[should_panic(expected = "missing or duplicate output")]
fn repeated_output_cannot_replace_a_missing_row() {
    compare_outputs(&[vec![], vec![]], "Null\t0\t\nNull\t0\t", 1);
}

#[test]
fn rules_match_icu4j() {
    let rows = read("tr_rules.tsv");
    let (n, bad) = compare_rules(&rows);
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert_eq!(n, 336);
}

fn compare_rules(rows: &str) -> (usize, Vec<String>) {
    const INPUTS: &[&str] = &[
        "",
        "a",
        "ab",
        "abc",
        "aab",
        "ba",
        "xay",
        "aaaa",
        "bbb",
        "c",
        "cab",
        "a1",
        "b2c3",
        "Hello World",
        "ABC abc",
        "zzz",
        "é",
        "e\u{301}",
        "αβγ",
        "Москва",
        "x a y",
        "aXb",
        "123",
        "a b c",
        "aa bb cc",
    ];
    let mut t: Option<Result<Transliterator, IcuError>> = None;
    let mut rules = String::new();
    let mut n = 0;
    let mut bad: Vec<String> = Vec::new();
    let mut active = None;
    let mut next_output = INPUTS.len();
    let mut needs_result = false;
    for row in rows.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(
            f.len(),
            if f[0] == "O" { 4 } else { 3 },
            "malformed rule row {row}"
        );
        let key = f[1];
        if f[0] != "R" {
            assert_eq!(active, Some(key), "rule key mismatch");
            assert_eq!(
                needs_result,
                matches!(f[0], "I" | "X"),
                "unexpected rule row {row}"
            );
            needs_result = false;
        }
        match f[0] {
            "R" => {
                assert!(
                    !needs_result && next_output == INPUTS.len(),
                    "incomplete rule group"
                );
                // GenAnalysisIcuTransform emits each rule forward, then reverse.
                let (suffix, dir) = [("F", FORWARD), ("R", REVERSE)][n % 2];
                assert_eq!(key, format!("{}{suffix}", n / 2), "unexpected rule group");
                active = Some(key);
                needs_result = true;
                rules = unesc(f[2]);
                t = Some(Transliterator::create_from_rules("Test", &rules, dir));
                n += 1;
            }
            "I" => {
                next_output = 0;
                match t.as_ref().unwrap() {
                    Ok(got) if got.id() == f[2] => {}
                    Ok(got) => bad.push(format!("{key} {rules:?}: id {} != {}", got.id(), f[2])),
                    Err(e) => bad.push(format!("{key} {rules:?}: refused: {e}")),
                }
            }
            "O" => {
                let i: usize = f[2].parse().unwrap();
                assert_eq!(i, next_output, "missing or duplicate rule output for {key}");
                next_output += 1;
                let Some(Ok(tr)) = t.as_ref() else {
                    continue;
                };
                let input: Vec<u16> = INPUTS[i].encode_utf16().collect();
                let want = f[3];
                let mut got = input.clone();
                let result = tr.transliterate_units(&mut got);
                match result {
                    Err(_) if want.starts_with('!') => {}
                    Ok(()) if want.starts_with('!') => {
                        bad.push(format!("{key} {rules:?} on {:?}: Java threw", INPUTS[i]))
                    }
                    Err(e) => bad.push(format!("{key} {rules:?} on {:?}: {e}", INPUTS[i])),
                    Ok(()) if got != units(want) => bad.push(format!(
                        "{key} {rules:?} on {:?}: {:?}, want {:?}",
                        INPUTS[i],
                        String::from_utf16_lossy(&got),
                        String::from_utf16_lossy(&units(want))
                    )),
                    Ok(()) => {}
                }
            }
            "X" => {
                if let Some(Ok(_)) = t.as_ref() {
                    bad.push(format!("{key} {rules:?}: Java threw {}", f[2]));
                }
            }
            _ => panic!("{row}"),
        }
    }
    assert!(
        !needs_result && next_output == INPUTS.len(),
        "incomplete final rule group"
    );
    (n, bad)
}

#[test]
fn rule_comparison_reports_wrong_id_exception_and_output() {
    let mut rows = String::from("R\t0F\ta > b;\nI\t0F\tWrong\n");
    for i in 0..25 {
        let want = if i == 0 {
            "!IllegalArgumentException"
        } else {
            "0000"
        };
        rows.push_str(&format!("O\t0F\t{i}\t{want}\n"));
    }
    rows.push_str("R\t0R\ta > b;\nX\t0R\tIllegalArgumentException\n");
    let (n, bad) = compare_rules(&rows);
    assert_eq!(n, 2);
    assert_eq!(bad.len(), 27);
    assert!(bad[0].contains("id Test != Wrong"));
    assert!(bad[1].contains("Java threw"));
    assert!(bad[2].contains(r#"on "a": "b", want"#));
    assert!(bad[26].contains("Java threw IllegalArgumentException"));
}

#[test]
#[should_panic(expected = "unexpected rule group")]
fn consistent_but_out_of_order_rule_keys_are_rejected() {
    compare_rules("R\t0R\ta > b;\nX\t0R\tIllegalArgumentException\n");
}

#[test]
#[should_panic(expected = "rule key mismatch")]
fn rule_output_must_belong_to_its_own_rule() {
    compare_rules("R\t0F\ta > b;\nI\t0F\tTest\nO\t0R\t0\t");
}

#[test]
fn filter_matches_lucene() {
    let names: std::collections::BTreeSet<String> = support::fixture_names(DIR)
        .into_iter()
        .filter(|n| n.starts_with("tr_lucene_"))
        .collect();
    let build = |name: &str| {
        let (id, dir, ws) = match name {
            "tr_lucene_ws_any_latin" => ("Any-Latin", FORWARD, true),
            "tr_lucene_ws_trad_simp" => ("Traditional-Simplified", FORWARD, true),
            "tr_lucene_ws_kata_hira" => ("Katakana-Hiragana", FORWARD, true),
            "tr_lucene_ws_full_half" => ("Fullwidth-Halfwidth", FORWARD, true),
            "tr_lucene_ws_strip_marks" => ("NFD; [:Nonspacing Mark:] Remove", FORWARD, true),
            "tr_lucene_ws_han_latin" => ("Han-Latin", FORWARD, true),
            "tr_lucene_ws_casefold" => ("CaseFold", FORWARD, true),
            "tr_lucene_ws_cyrl_latn" => ("Cyrillic-Latin", FORWARD, true),
            "tr_lucene_ws_latn_cyrl_rev" => ("Cyrillic-Latin", REVERSE, true),
            "tr_lucene_ws_null" => ("Null", FORWARD, true),
            "tr_lucene_kw_any_latin_ascii" => ("Any-Latin; Latin-ASCII; Lower", FORWARD, false),
            "tr_lucene_ws_rules" => ("", FORWARD, true),
            _ => return None,
        };
        let t = if id.is_empty() {
            Transliterator::create_from_rules(
                "test",
                "a > b; [:Lu:] > X; (é) > &Any-Upper($1);",
                FORWARD,
            )
        } else {
            Transliterator::get_instance(id, dir)
        }
        .unwrap();
        Some(if ws {
            chain(move || {
                comps(ICUTransformFilter::new(
                    WhitespaceTokenizer::new(),
                    t.clone(),
                ))
            })
        } else {
            chain(move || comps(ICUTransformFilter::new(KeywordTokenizer::new(), t.clone())))
        })
    };
    let lines = support::corpus("analysis-icu.txt");
    assert_eq!(
        support::check_chains_over(DIR, &lines, &names, build),
        names.len()
    );
    assert_eq!(names.len(), 12);
}
