#![cfg(test)]
//! Differential checks against JDK 21: `String.format` of doubles and floats
//! and `Base64.getDecoder().decode`, from tables the JDK produced.
use super::*;
use crate::api::test_support::{s, text};

fn parse(v: &str) -> f64 {
    match v {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => v.parse().unwrap(),
    }
}

fn format_difference(f: &str, arg: Value, want: &str) -> Option<String> {
    let result = format(f, std::slice::from_ref(&arg));
    match (&result, want.strip_prefix('!')) {
        (Err(e), Some(class)) if e.class() == class => None,
        (Ok(got), None) if got == want => None,
        _ => Some(format!(
            "{f} of {}: {result:?} != {want}",
            arg.java_to_string()
        )),
    }
}

#[test]
fn format_results_distinguish_exceptions_from_returned_text() {
    let arg = Value::Double(-0.0);
    assert!(format_difference("%g", arg.clone(), "0.00000").is_some());
    assert!(format_difference("%,e", arg.clone(), "!java.lang.Exception").is_some());
    assert!(format_difference("java.lang.Exception: text", arg, "!java.lang.Exception").is_some());
}

#[test]
fn float_formats_match_the_jdk() {
    let (mut rows, mut bad) = (0, Vec::new());
    for line in include_str!("java_float_format.tsv").lines() {
        let mut p = line.split('\t');
        let (f, v, want) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
        let arg = match v.strip_suffix('f') {
            Some(x) => Value::Float(parse(x) as f32),
            None => Value::Double(parse(v)),
        };
        assert!(p.next().is_none(), "extra formatter columns: {line}");
        if let Some(detail) = format_difference(f, arg, want) {
            bad.push(detail);
        }
        rows += 1;
    }
    assert!(
        bad.is_empty(),
        "{} of {rows}:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert_eq!(rows, 1002);
}

#[test]
fn base64_decoding_matches_the_jdk() {
    let cases = include_str!("java_base64.tsv");
    assert_eq!(cases.lines().count(), 33);
    let mut checked = 0;
    for line in cases.lines() {
        let (input, want) = line.split_once('\t').unwrap();
        if input.contains('?') {
            continue; // the table lost the non-ASCII input to the console encoding
        }
        let input = input.replace("\\n", "\n");
        checked += 1;
        let got = match base64_decode(&input) {
            Ok(b) => format!(
                "ok:{}",
                b.iter().map(|x| format!("{x:02x}")).collect::<String>()
            ),
            Err(m) => format!("IAE:{m}"),
        };
        assert_eq!(got, want, "decode of {input:?}");
    }
    assert_eq!(checked, 31);
    assert_eq!(
        base64_decode("\u{e9}AAA"),
        Err("Illegal base64 character -17".to_string())
    );
    assert_eq!(
        base64_decode("\u{4e2d}AAA"),
        Err("Illegal base64 character 3f".to_string())
    );
    assert_eq!(
        text(call_decode("A")),
        "java.lang.IllegalArgumentException: Input byte[] should at least have 2 bytes for base64 bytes"
    );
}

fn call_decode(x: &str) -> Result<Value, crate::vm::Throw> {
    crate::api::test_support::call(&s(x), "decodeBase64", &[])
}
