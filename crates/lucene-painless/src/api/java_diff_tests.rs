#![cfg(test)]
//! Differential check against JDK 21: `java_reference.tsv` holds calls on
//! `String`, the number wrappers, `Math` and `Character` with what the JDK
//! returned or threw, and every one must give the same here.
//!
//! Each row is `kind class method args... # result`: kind `S` is a static,
//! `I` an instance call on a `String` receiver (the first argument), `F`
//! `String.format`. An argument is `i:`, `l:`, `d:`, `f:`, `c:`, `s:` or `b:`
//! and a value, or `null`. A result is the JDK's `String.valueOf`, an array as
//! `Arrays.toString`, or `!class: message` for a throw, with everything
//! outside printable ASCII as `\uXXXX`.

use super::*;
use crate::api::test_support::{call, elems, vm_call};

fn arg(t: &str) -> Value {
    if t == "null" || t == "-" {
        return Value::Null;
    }
    let (kind, v) = t.split_once(':').expect("expected tagged argument");
    match kind {
        "i" => Value::Int(v.parse().unwrap()),
        "l" => Value::Long(v.parse().unwrap()),
        "d" => Value::Double(num(v)),
        "f" => Value::Float(num(v) as f32),
        "c" => Value::Char(if v == "\\t" {
            9
        } else {
            v.encode_utf16().next().unwrap()
        }),
        "b" => Value::Bool(v.parse().unwrap()),
        "s" => Value::string(v.replace("\\n", "\n").replace("\\t", "\t")),
        k => panic!("argument kind {k}"),
    }
}

fn num(v: &str) -> f64 {
    match v {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => v.parse().unwrap(),
    }
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for u in s.encode_utf16() {
        match u {
            10 => out.push_str("\\n"),
            9 => out.push_str("\\t"),
            32..=126 => out.push(u as u8 as char),
            _ => out.push_str(&format!("\\u{u:04x}")),
        }
    }
    out
}

fn show(r: std::result::Result<Value, crate::vm::Throw>) -> String {
    match r {
        Ok(Value::Array(_)) => elems(r),
        Ok(v) => v.java_to_string(),
        Err(e) => format!(
            "!{}: {}",
            e.class(),
            e.message().unwrap_or_else(|| "null".into())
        ),
    }
}

fn run(
    kind: &str,
    class: &str,
    name: &str,
    args: &[Value],
) -> Option<std::result::Result<Value, crate::vm::Throw>> {
    Some(match kind {
        "F" => string::format(&args[0].java_to_string(), &args[1..]).map(Value::string),
        "S" => vm_call(static_method(class, name, args.len())?, args),
        "I" => call(&args[0], name, &args[1..]),
        _ => panic!("unknown library call {kind}"),
    })
}

/// Only a dispatch refusal can skip a row. The same words in returned text
/// or another exception must still be compared with the JDK.
fn compare_call(spec: &str, want: &str) -> Option<std::result::Result<(), String>> {
    let f: Vec<&str> = spec.split('\t').collect();
    let args: Vec<Value> = f[3..].iter().map(|a| arg(a)).collect();
    let result = run(f[0], f[1], f[2], &args)?;
    if let Err(e) = &result {
        let class = e.class();
        if class == UNSUPPORTED
            || (class == "java.lang.IllegalArgumentException"
                && e.message().is_some_and(|msg| {
                    msg.starts_with("dynamic method [") && msg.ends_with("] not found")
                }))
        {
            return None;
        }
        // Exception messages vary between JDK releases.
        if want
            .strip_prefix('!')
            .and_then(|w| w.split_once(':'))
            .is_some_and(|(c, _)| c == class)
        {
            return Some(Ok(()));
        }
    }
    let got = escape(&show(result));
    Some(if got == want {
        Ok(())
    } else {
        Err(format!("{spec}\n    got  {got}\n    want {want}"))
    })
}

#[test]
fn malformed_arguments_cannot_silently_change_library_calls() {
    for corrupt in ["b:flase", "s|hello", "x:42"] {
        assert!(
            std::panic::catch_unwind(|| arg(corrupt)).is_err(),
            "{corrupt}"
        );
    }
}

#[test]
fn returned_strings_are_not_dispatch_failures() {
    for text in [
        "Unsupported",
        "not found",
        "?missing",
        "!java.lang.Exception: fake",
    ] {
        let spec = format!("I\tjava.lang.String\ttoString\ts:{text}");
        let mismatch = compare_call(&spec, "!java.lang.Exception: other")
            .unwrap()
            .unwrap_err();
        assert!(mismatch.contains(&format!("got  {text}")));
    }
}

#[test]
fn array_results_and_exceptions_use_distinct_jdk_representations() {
    assert_eq!(
        compare_call("I\tjava.lang.String\ttoCharArray\ts:ab", "[a, b]"),
        Some(Ok(()))
    );
    let spec = "I\tjava.lang.String\tcharAt\ts:a\ti:1";
    assert_eq!(
        compare_call(
            spec,
            "!java.lang.StringIndexOutOfBoundsException: different text"
        ),
        Some(Ok(()))
    );
    let detail = compare_call(spec, "!java.lang.IllegalArgumentException: bad index")
        .unwrap()
        .unwrap_err();
    assert!(detail.contains("got  !java.lang.StringIndexOutOfBoundsException:"));
}

#[test]
#[should_panic(expected = "unknown library call")]
fn malformed_call_cannot_run_as_an_instance_method() {
    let _ = compare_call("X\tjava.lang.String\tlength\ts:a", "1");
}

#[test]
fn library_calls_match_the_jdk() {
    let (mut rows, mut bad) = (0, Vec::new());
    let calls = include_str!("java_reference.tsv");
    assert_eq!(calls.lines().count(), 7885);
    for line in calls.lines() {
        let (spec, want) = line.split_once("\t#\t").unwrap();
        if let Some(result) = compare_call(spec, want) {
            rows += 1;
            if let Err(detail) = result {
                bad.push(detail);
            }
        }
    }
    assert!(rows >= 7681, "only {rows} supported library calls");
    let report = bad.join("\n");
    if let Ok(p) = std::env::var("JAVA_DIFF_REPORT") {
        std::fs::write(p, &report).unwrap();
    }
    assert!(
        bad.is_empty(),
        "{} of {rows} differ:\n{}",
        bad.len(),
        report.lines().take(60).collect::<Vec<_>>().join("\n")
    );
}

fn matcher_index(op: &str) -> Option<i32> {
    match op.get(1..) {
        Some("") => None,
        Some(suffix) if op.starts_with(['f', 'g', 's', 'e']) => {
            Some(suffix.parse().expect("invalid matcher index"))
        }
        _ => panic!("unexpected matcher operation {op:?}"),
    }
}

#[test]
fn malformed_matcher_arguments_do_not_select_another_overload() {
    for op in ["gfoo", "s2147483648", "r2", ""] {
        assert!(
            std::panic::catch_unwind(|| matcher_index(op)).is_err(),
            "{op}"
        );
    }
}

/// `java_regex.tsv` rows are `pattern input ops # results`: each op is one
/// `Matcher` call (`m` matches, `l` lookingAt, `f[n]` find, `g[n]` group,
/// `s[n]` start, `e[n]` end, `c` groupCount, `r` reset, `h` hitEnd, `A`/`F`
/// replaceAll/replaceFirst of `<$1>`).
#[test]
fn matcher_calls_match_the_jdk() {
    let mut bad = Vec::new();
    let mut checked = 0;
    let cases = include_str!("java_regex.tsv");
    assert_eq!(cases.lines().count(), 224);
    for line in cases.lines() {
        let (spec, want) = line.split_once("\t#\t").unwrap();
        let f: Vec<&str> = spec.split('\t').collect();
        assert_eq!(f.len(), 3, "malformed matcher spec {spec:?}");
        // A pattern the engine cannot run natively (a back-reference, an inline
        // flag) is refused before it runs.
        let Ok(pat) = regex::compile_pattern(f[0], 0) else {
            continue;
        };
        checked += 1;
        let m = call(&pat, "matcher", &[Value::str(f[1])]).unwrap();
        let mut got = Vec::new();
        for op in f[2].split(',') {
            let n = matcher_index(op);
            let name = match &op[..1] {
                "m" => "matches",
                "l" => "lookingAt",
                "f" => "find",
                "g" => "group",
                "s" => "start",
                "e" => "end",
                "c" => "groupCount",
                "h" => "hitEnd",
                "A" => "replaceAll",
                "F" => "replaceFirst",
                "r" => "reset",
                _ => panic!("unknown matcher operation {op}"),
            };
            let args: Vec<Value> = match (name, n) {
                (_, Some(n)) => vec![Value::Int(n)],
                ("replaceAll" | "replaceFirst", _) => vec![Value::str("<$1>")],
                _ => Vec::new(),
            };
            got.push(match call(&m, name, &args) {
                Ok(_) if name == "reset" => "reset".to_string(),
                Ok(Value::Null) => "null".to_string(),
                Ok(v) => v.java_to_string(),
                Err(e) => format!("!{}", e.class()),
            });
        }
        let got = got.join(";");
        if got != want {
            bad.push(format!("{spec}\n    got  {got}\n    want {want}"));
        }
    }
    assert!(checked >= 144, "only {checked} matcher cases");
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

/// `java_collections.tsv`: a collection class, `name,arg,...` calls and the
/// JDK's results (`?` where the JDK has no such member), then its final text.
#[test]
fn collections_match_the_jdk() {
    let mut bad = Vec::new();
    let cases = include_str!("java_collections.tsv");
    assert_eq!(cases.lines().count(), 21);
    for line in cases.lines() {
        let (spec, want) = line.split_once("\t#\t").unwrap();
        let (class, ops) = spec.split_once('\t').unwrap();
        let make =
            constructor(class, 0).unwrap_or_else(|| panic!("missing constructor for {class}"));
        let recv = vm_call(make, &[]).unwrap();
        let want: Vec<&str> = want.split(" | ").collect();
        let mut got = Vec::new();
        assert_eq!(
            ops.split(';').count() + 1,
            want.len(),
            "one result per call and final state: {line}"
        );
        for (op, java) in ops.split(';').zip(&want) {
            let mut p = op.split(',');
            let name = p.next().unwrap();
            let args: Vec<Value> = p.map(arg).collect();
            let r = call(&recv, name, &args);
            got.push(match r {
                _ if *java == "?" => "?".to_string(),
                Ok(Value::Null) => "null".to_string(),
                Ok(v) => v.java_to_string(),
                Err(e) => format!("!{}", e.class()),
            });
        }
        got.push(recv.java_to_string());
        let got = got.join(" | ");
        let want = want.join(" | ");
        if got != want {
            bad.push(format!("{class} {ops}\n    got  {got}\n    want {want}"));
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}
