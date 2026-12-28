//! The front end's parser against Painless's own test suite
//! (`tests/data/corpus.bin`): every script Painless compiled parses, and the
//! parse failures are counted by their first words.
//!
//! `PAINLESS_FRONT_VERBOSE=1` prints each failure.

use std::collections::BTreeMap;

use lucene_painless::front::{parse, Limits};

use crate::common;
use common::{corpus, scripts, Status};

#[test]
fn corrupt_corpus_records_cannot_silently_drop_scripts() {
    for data in [
        b"PCO1".as_slice(),
        b"PCO2\0\0\0\0\x04",               // Unknown status
        b"PCO2\0\0\0\0\x01\0\0\0\0\x02",   // Invalid message flag
        b"PCO2\0\0\0\0\x00\xff",           // Unknown return tag
        b"PCO2\0\0\0\0\x00\x00\x01\0\0\0", // Truncated IR
    ] {
        assert!(
            std::panic::catch_unwind(|| scripts(data).count()).is_err(),
            "{data:?}"
        );
    }
}

fn check_parse(
    src: &str,
    limits: &Limits,
    failures: &mut BTreeMap<String, usize>,
    verbose: bool,
) -> bool {
    match parse(src, limits) {
        Ok(_) => true,
        Err(e) => {
            if verbose {
                println!("{e}: {src}");
            }
            let key = e.message.split(',').next().unwrap_or("").to_string();
            *failures.entry(key).or_default() += 1;
            false
        }
    }
}

#[test]
fn repeated_parse_failures_are_counted_even_after_a_valid_script() {
    let mut failures = BTreeMap::new();
    let limits = Limits::default();
    assert!(!check_parse("return (", &limits, &mut failures, true));
    assert!(check_parse("return 1", &limits, &mut failures, false));
    assert!(!check_parse("return (", &limits, &mut failures, false));
    assert_eq!(failures.values().copied().collect::<Vec<_>>(), [2]);
}

#[test]
fn every_script_painless_compiled_parses() {
    let verbose = std::env::var("PAINLESS_FRONT_VERBOSE").is_ok();
    let limits = Limits::default();
    let (mut compiled, mut parsed) = (0, 0);
    let (mut refused, mut refused_parsed) = (0, 0);
    let mut failures: BTreeMap<String, usize> = BTreeMap::new();
    for (src, status) in scripts(&corpus()) {
        if matches!(status, Status::Rejected) {
            refused += 1;
            refused_parsed += parse(&src, &limits).is_ok() as usize;
        } else {
            compiled += 1;
            parsed += usize::from(check_parse(&src, &limits, &mut failures, verbose));
        }
    }
    assert_eq!((compiled, refused), (4995, 1620));
    println!("compiled by Painless: {compiled}, parsed: {parsed}; failures: {failures:?}");
    println!("not compiled by Painless: {refused}, of which parse: {refused_parsed}");
    assert_eq!(
        parsed, compiled,
        "scripts Painless compiled that do not parse: {failures:?}"
    );
}

/// Cut anywhere, a script is parsed or refused: never a panic.
#[test]
fn truncated_scripts_never_panic() {
    let limits = Limits::default();
    for (src, _) in scripts(&corpus()) {
        let cuts: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        for &i in cuts.iter().step_by((cuts.len() / 24).max(1)) {
            let _ = parse(&src[..i], &limits);
            let _ = parse(&src[i..], &limits);
        }
    }
}
