//! (`expressions`) against Lucene 10.5.0: what `JavascriptCompiler`
//! makes of 12,098 compilation cases -- Lucene's own tests' and random ones -- the
//! values it evaluates to bit for bit, the errors it reports, and
//! `VariableContext.parse`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use lucene_expressions::variable_context::{self, Type};
use lucene_expressions::{compile_with, default_functions, Error, ExprFunction};
use lucene_search::values_source::{BoxDoubleValues, ConstantDoubleValues};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/expressions")
}

/// `AnalysisRows.esc` undone.
fn unesc(s: &str) -> String {
    let mut out: Vec<u16> = Vec::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            let mut buf = [0u16; 2];
            out.extend_from_slice(c.encode_utf16(&mut buf));
            continue;
        }
        match it.next() {
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                out.push(u16::from_str_radix(&h, 16).unwrap());
            }
            Some('t') => out.push(9),
            Some('n') => out.push(10),
            Some('r') => out.push(13),
            Some(o) => out.push(o as u16),
            None => out.push(u16::from(b'\\')),
        }
    }
    String::from_utf16_lossy(&out)
}

const SETS: [[f64; 5]; 4] = [
    [0.0, 1.0, -1.0, 2.5, 3.0],
    [f64::NAN, f64::INFINITY, -0.0, 1e20, f64::NEG_INFINITY],
    [3.0, 7.9, -7.9, (1u64 << 40) as f64, 0.5],
    [
        -2.5e-300,
        i64::MAX as f64,
        -9.3e18,
        2147483648.0,
        -2147483649.5,
    ],
];

/// `Double.doubleToLongBits`.
fn bits(d: f64) -> u64 {
    if d.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        d.to_bits()
    }
}

fn custom() -> HashMap<String, ExprFunction> {
    let mut m = default_functions();
    m.insert("foo".into(), ExprFunction::new(0, |_| 5.0));
    m.insert("bar".into(), ExprFunction::new(1, |a| a[0] * 3.0 + 1.0));
    m.insert(
        "method.method".into(),
        ExprFunction::new(3, |a| a[0] * 100.0 + a[1] * 10.0 + a[2]),
    );
    m
}

fn expression_difference(
    text: &str,
    functions: &HashMap<String, ExprFunction>,
    c: &[&str],
) -> Option<String> {
    let got = compile_with(text, functions);
    if c[3] == "OK" {
        match got {
            Err(e) => Some(format!("compile failed: {e}")),
            Ok(e) => {
                // joined with U+001F, which `esc` escapes
                let joined = unesc(c[4]);
                let vars: Vec<String> = joined
                    .split('\u{1f}')
                    .filter(|v| !v.is_empty())
                    .map(str::to_string)
                    .collect();
                if e.variables != vars {
                    Some(format!("variables {:?} want {vars:?}", e.variables))
                } else {
                    let expected: Vec<&str> = c[5].split(',').collect();
                    assert_eq!(expected.len(), SETS.len(), "{text}");
                    let mut problem = None;
                    for (k, set) in SETS.iter().enumerate() {
                        let mut vals: Vec<BoxDoubleValues<'_>> = (0..e.variables.len())
                            .map(|i| {
                                Box::new(ConstantDoubleValues(set[(i + k) % set.len()]))
                                    as BoxDoubleValues<'_>
                            })
                            .collect();
                        let v = bits(e.evaluate(&mut vals).unwrap());
                        if format!("{v:x}") != expected[k] {
                            problem = Some(format!(
                                "set {k}: got {v:x} ({}) want {}",
                                f64::from_bits(v),
                                expected[k]
                            ));
                            break;
                        }
                    }
                    problem
                }
            }
        }
    } else {
        // ERR, class, offset, message
        match got {
            Ok(_) => Some("compiled, Java refused".to_string()),
            Err(Error::NumberFormat(message)) => {
                let expected = unesc(c[6]);
                (c[4] != "NumberFormatException" || c[5] != "-1" || message != expected).then(
                    || {
                        format!(
                            "NumberFormatException at -1: {message:?} want {} at {}: {expected:?}",
                            c[4], c[5]
                        )
                    },
                )
            }
            Err(Error::Parse(p)) => {
                let message = unesc(c[6]);
                if c[4] != "ParseException" || p.error_offset.to_string() != c[5] {
                    Some(format!(
                        "{} at {} want {} at {}: {}",
                        "ParseException", p.error_offset, c[4], c[5], message
                    ))
                } else if p.message != message {
                    Some(format!("message {:?} want {message:?}", p.message))
                } else {
                    None
                }
            }
        }
    }
}

#[test]
fn stale_expression_rows_report_the_first_disagreement() {
    let defaults = default_functions();
    let check = |row: &str, detail: &str| {
        let c: Vec<_> = row.split('\t').collect();
        let got =
            expression_difference(&unesc(c[2]), &defaults, &c).expect("stale expectation accepted");
        assert!(got.contains(detail), "{row}: {got}");
    };
    check("E\tD\tfoo()\tOK\t\t0,0,0,0", "compile failed");
    check("E\tD\tx+y\tOK\ty\\u001fx\t0,0,0,0", "variables");
    // Set 1 rotates y into a negative zero.
    check(
        "E\tD\tx ? y : y\tOK\tx\\u001fy\t3ff0000000000000,0,0,0",
        "set 1: got 8000000000000000",
    );
    check(
        "E\tD\t1\tERR\tParseException\t0\tbad",
        "compiled, Java refused",
    );
    check(
        "E\tD\t0xffffffffffffffff\tERR\tParseException\t0\tbad",
        "want ParseException",
    );
    check(
        "E\tD\tfoo()\tERR\tParseException\t1\tbad",
        "at 0 want ParseException at 1",
    );
    check("E\tD\tfoo()\tERR\tParseException\t0\tbad", "message");
    check(
        "E\tD\tobject.0invalid\tERR\tParseException\t6\tunexpected token '.0' on line (1) position (6) was expecting one of RP",
        "message",
    );
}

#[test]
fn call_arguments_distinguish_optional_and_required_expressions() {
    let defaults = default_functions();
    for (text, offset, message) in [
        (
            "cos(",
            4,
            "unexpected token '<EOF>' on line (1) position (4) was expecting one of RP",
        ),
        (
            "max(\n>=",
            5,
            "unexpected token '>=' on line (2) position (0) was expecting one of RP",
        ),
        ("max(1,", 6, "unexpected end of expression"),
        (
            "max(1,)",
            6,
            "invalid sequence of tokens near ')' on line (1) position (6)",
        ),
        (
            "x?1",
            3,
            "unexpected token '<EOF>' on line (1) position (3) was expecting one of COLON",
        ),
    ] {
        let Err(Error::Parse(error)) = compile_with(text, &defaults) else {
            panic!("expected a parse error for {text}");
        };
        assert_eq!(error.error_offset, offset, "{text}");
        assert_eq!(error.message, message, "{text}");
    }
}

#[test]
fn escaped_expression_text_preserves_whitespace_and_utf16_pairs() {
    assert_eq!(unesc(r"x\ty\nz\r\uD83D\uDE80\\"), "x\ty\nz\r🚀\\");
    assert_eq!(unesc("x\\"), "x\\");
}

#[track_caller]
fn assert_agreement(checked: usize, bad: &[String]) {
    assert!(
        bad.is_empty(),
        "{} of {checked} differ:\n{}",
        bad.len(),
        bad[..bad.len().min(20)].join("\n")
    );
}

#[test]
#[should_panic(expected = "2 of 3 differ:\nfirst\nlast")]
fn disagreement_reports_count_and_examples_in_fixture_order() {
    assert_agreement(3, &["first".to_owned(), "last".to_owned()]);
}

#[test]
fn compiled_expressions_equal_lucenes() {
    let want = fs::read_to_string(dir().join("expressions.tsv")).unwrap();
    let (defaults, custom) = (default_functions(), custom());
    let (mut checked, mut ok_rows, mut bad) = (0usize, 0usize, Vec::new());
    for row in want.lines().filter(|r| r.starts_with("E\t")) {
        let c: Vec<&str> = row.split('\t').collect();
        assert!(
            matches!(
                c.as_slice(),
                ["E", _, _, "OK", _, _] | ["E", _, _, "ERR", _, _, _]
            ),
            "malformed expression row {row:?}"
        );
        let functions = match c[1] {
            "D" => &defaults,
            "C" => &custom,
            _ => panic!("unknown function set: {row}"),
        };
        let text = unesc(c[2]);
        checked += 1;
        ok_rows += usize::from(c[3] == "OK");
        if let Some(m) = expression_difference(&text, functions, &c) {
            bad.push(format!("{} {text:?}: {m}", c[1]));
        }
    }
    assert_agreement(checked, &bad);
    assert_eq!((checked, ok_rows), (12_098, 8_958));
}

fn kind(t: Type) -> &'static str {
    match t {
        Type::Member => "MEMBER",
        Type::StrIndex => "STR_INDEX",
        Type::IntIndex => "INT_INDEX",
        Type::Method => "METHOD",
    }
}

#[test]
fn variable_contexts_equal_lucenes() {
    let want = fs::read_to_string(dir().join("expressions.tsv")).unwrap();
    let (mut checked, mut bad) = (0usize, Vec::new());
    for row in want.lines().filter(|r| r.starts_with("V\t")) {
        let c: Vec<&str> = row.split('\t').collect();
        assert_eq!(c.len(), 3, "malformed variable row {row:?}");
        let variable = unesc(c[1]);
        let expected = c[2];
        let got = match variable_context::parse(&variable) {
            Err(e) if e.0.starts_with("For input string:") => {
                "ERR NumberFormatException".to_owned()
            }
            Err(e) => format!("ERR {e}"),
            Ok(cs) => cs
                .iter()
                .map(|v| {
                    format!(
                        "{}:{}:{}",
                        kind(v.kind),
                        v.text.clone().map_or("null".to_string(), |t| t),
                        v.integer
                    )
                })
                .collect::<Vec<_>>()
                .join("\u{1f}"),
        };
        let expected = if expected.starts_with("ERR ") {
            expected.to_owned()
        } else {
            // escaped texts: compare after undoing `esc` on each part
            expected
                .split('\u{1f}')
                .map(|p| {
                    let (k, rest) = p.split_once(':').unwrap();
                    let (t, i) = rest.rsplit_once(':').unwrap();
                    format!("{k}:{}:{i}", unesc(t))
                })
                .collect::<Vec<_>>()
                .join("\u{1f}")
        };
        checked += 1;
        if got != expected {
            bad.push(format!("{variable:?}: got {got:?} want {expected:?}"));
        }
    }
    assert_agreement(checked, &bad);
    assert_eq!(checked, 97);
}

/// Every backend evaluates every fixture expression to Lucene's bits, one
/// document at a time and over a batch of the four value sets.
#[test]
fn every_backend_equals_lucene() {
    use lucene_expressions::Backend;
    let want = fs::read_to_string(dir().join("expressions.tsv")).unwrap();
    let (defaults, custom) = (default_functions(), custom());
    let backends = [Backend::Closure, Backend::Vector];
    let mut bad = Vec::new();
    let mut checked = 0;
    for row in want.lines().filter(|r| r.starts_with("E\t")) {
        let c: Vec<&str> = row.split('\t').collect();
        if c[3] != "OK" {
            continue;
        }
        assert!(
            matches!(
                c.as_slice(),
                ["E", _, _, "OK", _, _] | ["E", _, _, "ERR", _, _, _]
            ),
            "malformed expression row {row:?}"
        );
        let functions = match c[1] {
            "D" => &defaults,
            "C" => &custom,
            _ => panic!("unknown function set: {row}"),
        };
        let text = unesc(c[2]);
        let base = compile_with(&text, functions).unwrap();
        let expected: Vec<&str> = c[5].split(',').collect();
        let nv = base.variables.len();
        let n = SETS.len();
        let mut cols = vec![0.0; nv * n];
        for i in 0..nv {
            for (k, set) in SETS.iter().enumerate() {
                cols[i * n + k] = set[(i + k) % set.len()];
            }
        }
        for &b in &backends {
            let e = base.with_backend(b);
            checked += 1;
            let mut out = vec![0.0; n];
            e.evaluate_columns(&cols, &mut out).unwrap();
            for (k, set) in SETS.iter().enumerate() {
                let mut vals: Vec<BoxDoubleValues<'_>> = (0..nv)
                    .map(|i| {
                        Box::new(ConstantDoubleValues(set[(i + k) % set.len()]))
                            as BoxDoubleValues<'_>
                    })
                    .collect();
                let one = format!("{:x}", bits(e.evaluate(&mut vals).unwrap()));
                let batch = format!("{:x}", bits(out[k]));
                if one != expected[k] || batch != expected[k] {
                    bad.push(format!(
                        "{b:?} {text:?} set {k}: doc {one} batch {batch} want {}",
                        expected[k]
                    ));
                    break;
                }
            }
        }
    }
    assert_eq!(checked, 8_958 * backends.len());
    assert_agreement(checked, &bad);
}
