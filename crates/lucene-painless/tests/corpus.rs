//! Differential test against Painless itself: every script of Painless's
//! own test suite (`tests/data/corpus.bin`, written by the plugin's
//! `tools/painless-corpus`), run natively and compared with what Painless
//! returned or threw.
//!
//! `PAINLESS_CORPUS_VERBOSE=1` prints each mismatch.

use std::collections::BTreeMap;
use std::rc::Rc;

use lucene_painless::check::{check, Served};
use lucene_painless::compile::compile;
use lucene_painless::ingest::IngestError;
use lucene_painless::ir::{self, Constant};
use lucene_painless::jmap::{JMap, Order};
use lucene_painless::painless_test::evaluate;
use lucene_painless::specialize::{specialize, Facts};
use lucene_painless::typed::{lower, BatchEnv, BatchRegs};
use lucene_painless::value::{MapKind, Value};
use lucene_painless::vm::{ParamsEnv, Throw, Vm};

use crate::common;
use common::{corpus, executions, matches, same, show, Expected, Outcome};

/// A batch with no fields and no score, as the corpus's scripts read.
struct NoDocs;

impl BatchEnv for NoDocs {
    fn column(&mut self, field: usize) -> Result<(&[u64], &[u64]), Throw> {
        unreachable!("no fields: {field}")
    }
    fn scores(&mut self, _out: &mut [u64]) -> Result<(), Throw> {
        unreachable!("no score")
    }
}

type Actual = Result<Value, Throw>;

#[derive(Debug, PartialEq)]
enum Comparison {
    Exact,
    ExceptionDetail(String),
    Mismatch(String),
}

fn compare(expected: &Outcome, got: &Actual, at: i32) -> Comparison {
    let reason = match (expected, got) {
        (Ok(e), Ok(v)) if matches(e, v) => return Comparison::Exact,
        (Err((class, message, offset)), Err(t)) if *class == t.class() => {
            if *message == t.message() && *offset == at {
                return Comparison::Exact;
            }
            return Comparison::ExceptionDetail(format!(
                "expected {class} {message:?} at {offset}, got {} at {at}",
                show(got)
            ));
        }
        (_, Err(t)) if t.class() == lucene_painless::api::UNSUPPORTED => {
            format!("runtime unsupported: {}", t.message().unwrap_or_default())
        }
        (Ok(_), Ok(_)) => "wrong value".to_string(),
        (Ok(_), Err(t)) => format!("threw {}", t.class()),
        (Err((c, ..)), Ok(_)) => format!("returned, expected {c}"),
        (Err((c, ..)), Err(t)) => format!("threw {} expected {c}", t.class()),
    };
    Comparison::Mismatch(reason)
}

/// The known JVM method-handle differences cover message and offset only.
fn checked_difference<'a>(src: &str, result: &'a Comparison) -> Option<&'a str> {
    match result {
        Comparison::Exact => None,
        Comparison::ExceptionDetail(_) if KNOWN_GAPS.contains(&src) => None,
        Comparison::ExceptionDetail(reason) | Comparison::Mismatch(reason) => Some(reason),
    }
}

fn tier_difference(tier: &str, vm: &Actual, other: &Actual, expected: &Outcome) -> Option<String> {
    // Java renders arrays by identity. Compare each tier to the structured
    // fixture too, so stripping the identity cannot hide changed elements.
    if let (Ok(want), Ok(a), Ok(b)) = (expected, vm, other) {
        if matches(want, a) != matches(want, b) {
            return Some(format!("{tier} and VM disagree on the recorded value"));
        }
    }
    (!same(vm, other)).then(|| format!("vm {}\n{tier} {}", show(vm), show(other)))
}

#[test]
fn wrong_classes_and_values_are_never_known_exception_gaps() {
    let src = KNOWN_GAPS[0];
    let thrown = Err(Throw::illegal_arg("bad argument"));
    let expected = Err((
        "java.lang.IllegalArgumentException".into(),
        Some("bad argument".into()),
        7,
    ));
    assert_eq!(compare(&expected, &thrown, 7), Comparison::Exact);
    let offset = compare(&expected, &thrown, 8);
    assert!(checked_difference("other", &offset)
        .unwrap()
        .contains("at 8"));
    assert!(checked_difference(src, &offset).is_none());
    let message = compare(&expected, &Err(Throw::illegal_arg("changed")), 7);
    assert!(checked_difference("other", &message)
        .unwrap()
        .contains("changed"));
    let value = Ok(Expected::Double(0.0_f64.to_bits()));
    for (want, got, detail) in [
        (
            &expected,
            Err(Throw::npe("null")),
            "threw java.lang.NullPointerException expected",
        ),
        (&expected, Ok(Value::Null), "returned, expected"),
        (&value, thrown, "threw java.lang.IllegalArgumentException"),
        (&value, Ok(Value::Double(-0.0)), "wrong value"),
        (
            &value,
            Err(Throw::new(lucene_painless::api::UNSUPPORTED, "method")),
            "runtime unsupported: method",
        ),
    ] {
        let result = compare(want, &got, 7);
        assert!(checked_difference(src, &result).unwrap().contains(detail));
    }
}

#[test]
fn ordinary_text_after_an_at_sign_is_not_an_identity_hash() {
    let text = |s| Ok(Value::str(s));
    let diff =
        tier_difference("typed", &text("a@abc"), &text("a@def"), &Ok(Expected::Null)).unwrap();
    assert!(diff.contains("a@abc") && diff.contains("a@def"));
    assert!(tier_difference(
        "typed",
        &Err(Throw::npe("abc@f")),
        &Err(Throw::npe("abc@e")),
        &Ok(Expected::Null)
    )
    .is_some());
}

#[test]
fn array_identity_does_not_mask_a_changed_value_or_length() {
    let want = Ok(Expected::Array("[I".into(), vec![Expected::Int(1)]));
    let array = |items| Ok(Value::array("int", items));
    let vm = array(vec![Value::Int(1)]);
    assert!(tier_difference("typed", &vm, &array(vec![Value::Int(1)]), &want).is_none());
    for other in [array(vec![Value::Int(2)]), array(vec![])] {
        assert!(tier_difference("typed", &vm, &other, &want).is_some());
    }
}

#[derive(Debug)]
struct Summary {
    total: usize,
    pass: usize,
    lowered: usize,
    batched: usize,
    checked: usize,
    unsound: usize,
    tier_mismatches: usize,
    fallback: Vec<String>,
}

/// Each row ties the decoded IR refusal to the public source evaluator's
/// fallback signal and the recorded stock Painless value or exception.
/// Escape multiline scripts so that every execution occupies one TSV row.
fn fallback_row(src: &str, stage: &str, reason: &str, stock: &Outcome) -> String {
    let source = evaluate(src, &Constant::Map(vec![]));
    match (stage, source) {
        ("compile", Err(IngestError::Unsupported(msg)))
        | ("check", Err(IngestError::Refused(msg))) => assert_eq!(msg, reason, "{src}"),
        (_, other) => panic!("{src}: expected {stage} fallback, got {other:?}"),
    }
    let result = if src.contains("UUID.randomUUID()") {
        // The stock script already checks UUID.fromString(s).equals(a).
        // Round-trip its random result rather than pinning the sample.
        let Ok(Expected::Str(s)) = stock else {
            panic!("UUID script returned {stock:?}")
        };
        let bits = u128::from_str_radix(&s.replace('-', ""), 16).unwrap();
        assert_eq!((bits >> 76) & 15, 4, "UUID version");
        assert_eq!(bits >> 62 & 3, 2, "UUID variant");
        let hex = format!("{bits:032x}");
        assert_eq!(
            *s,
            format!(
                "{}-{}-{}-{}-{}",
                &hex[..8],
                &hex[8..12],
                &hex[12..16],
                &hex[16..20],
                &hex[20..]
            )
        );
        "UUIDv4".to_string()
    } else {
        format!("{stock:?}")
    };
    format!("{src:?}\t{stage}\t{reason}\t{result}")
}

fn compare_cases(
    cases: &mut dyn Iterator<Item = (String, Outcome, &[u8])>,
    filter: Option<&str>,
    verbose: bool,
    dump: bool,
) -> Summary {
    let mut fallback = Vec::new();
    let (mut total, mut pass) = (0, 0);
    let (mut lowered, mut batched, mut tier_mismatches) = (0, 0, 0);
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut refusals: BTreeMap<String, usize> = BTreeMap::new();
    let (mut checked, mut unsound) = (0, 0);
    for (src, expected, blob) in cases {
        if filter.is_some_and(|f| !src.contains(f)) {
            continue;
        }
        total += 1;
        let script = ir::decode(blob).unwrap_or_else(|e| panic!("decode: {e}\n{src}"));
        if dump {
            println!("{:#?}", script.functions);
            if let Ok(p) = compile(&script) {
                for f in &p.funcs {
                    println!("{:#?}", f.body);
                }
            }
        }
        let prog = match compile(&script) {
            Ok(p) => Rc::new(p),
            Err(e) => {
                fallback.push(fallback_row(&src, "compile", &e.to_string(), &expected));
                let key = format!("compile: {e}");
                let key: String = key.chars().take(90).collect();
                if verbose {
                    println!("--- {key}\n{src}");
                }
                *reasons.entry(key).or_default() += 1;
                continue;
            }
        };
        let mut env = ParamsEnv {
            params: Value::map(MapKind::HashMap, JMap::new(Order::Hash)),
        };
        let (got, at) = {
            let mut vm = Vm::new(prog, &mut env);
            let r = vm.execute(&[]);
            (r, vm.loc)
        };
        // The specialised program, and its typed form where it has one,
        // must do exactly what the program did.
        let mut special = compile(&script).unwrap();
        let params = Value::map(MapKind::HashMap, JMap::new(Order::Hash));
        specialize(
            &mut special,
            &Facts {
                params: Some(&params),
                fields: &[],
            },
        );
        let verdict = check(
            &script,
            &special,
            &Served {
                fields: &[],
                unmapped: &[],
                internals: &["getParams"],
            },
        );
        let typed = lower(&special, &[]);
        let mut env = ParamsEnv { params };
        let mut runs = vec![("specialised", {
            let mut vm = Vm::new(Rc::new(special), &mut env);
            vm.execute(&[])
        })];
        if let Some(t) = typed {
            lowered += 1;
            let mut regs = t.regs();
            runs.push(("typed", t.run(&mut env, &mut regs)));
            if t.batchable() {
                batched += 1;
                let mut out = [0.0; 3];
                let r = t
                    .run_batch(&mut NoDocs, &mut BatchRegs::default(), &mut out)
                    .and_then(|failed| match failed {
                        None if t.returns_bool() => Ok(Value::Bool(out[0] != 0.0)),
                        None => Ok(Value::Double(out[0])),
                        Some((_, t, _)) => Err(t),
                    });
                assert!(
                    out.iter().all(|v| v.to_bits() == out[0].to_bits()),
                    "{src}: lanes differ"
                );
                runs.push(("batch", r));
            }
        }
        for (tier, r) in runs {
            if let Some(detail) = tier_difference(tier, &got, &r, &expected) {
                println!("--- {src}\n{detail}");
                tier_mismatches += 1;
            }
        }
        let result = compare(&expected, &got, at);
        match &verdict {
            Ok(()) => {
                checked += 1;
                if let Some(detail) = checked_difference(&src, &result) {
                    println!("--- passed the check, differs\n{src}\n  {detail}");
                    unsound += 1;
                }
            }
            Err(why) => {
                fallback.push(fallback_row(&src, "check", &why.to_string(), &expected));
                if verbose {
                    println!("--- check refused: {why}\n{src}");
                }
                let key: String = format!("check: {why}").chars().take(90).collect();
                *refusals.entry(key).or_default() += 1;
            }
        }
        if let Comparison::Mismatch(reason) = result {
            if verbose {
                println!(
                    "--- {reason}\n{src}\n  expected {expected:?}\n  got {}",
                    show(&got)
                );
            }
            *reasons
                .entry(reason.chars().take(90).collect())
                .or_default() += 1;
        } else {
            pass += 1;
        }
    }
    let mut rs: Vec<_> = reasons.into_iter().collect();
    rs.sort_by_key(|r| std::cmp::Reverse(r.1));
    for (k, n) in rs.iter().take(60) {
        println!("{n:5}  {k}");
    }
    let mut rs: Vec<_> = refusals.into_iter().collect();
    rs.sort_by_key(|r| std::cmp::Reverse(r.1));
    for (k, n) in rs.iter().take(40) {
        println!("{n:5}  {k}");
    }
    println!("corpus: {pass}/{total} match Painless; {lowered} run typed, {batched} in batches");
    println!("check: {checked}/{total} pass, {unsound} of them differ from Painless");
    Summary {
        total,
        pass,
        lowered,
        batched,
        checked,
        unsound,
        tier_mismatches,
        fallback,
    }
}

#[test]
fn a_wrong_reference_value_is_counted_even_when_all_native_tiers_agree() {
    let data = corpus();
    let (_, _, blob) = executions(&data)
        .find(|(src, result, _)| src.len() <= 12 && matches!(result, Ok(Expected::Int(_))))
        .unwrap();
    let cases = [
        ("selected".into(), Ok(Expected::Null), blob),
        ("excluded".into(), Ok(Expected::Null), blob),
    ];
    let summary = compare_cases(&mut cases.into_iter(), Some("selected"), true, true);
    assert_eq!((summary.total, summary.checked, summary.pass), (1, 1, 0));
    assert_eq!(summary.unsound, 1);
    assert_eq!(summary.tier_mismatches, 0);
}

fn run_corpus() {
    let verbose = std::env::var("PAINLESS_CORPUS_VERBOSE").is_ok();
    let filter = std::env::var("PAINLESS_CORPUS_FILTER").ok();
    let dump = std::env::var("PAINLESS_CORPUS_DUMP").is_ok();
    let Summary {
        total,
        pass,
        lowered,
        batched,
        checked,
        unsound,
        tier_mismatches,
        fallback,
    } = compare_cases(&mut executions(&corpus()), filter.as_deref(), verbose, dump);
    if filter.is_none() {
        // Check exact source, stage and reason including duplicate cases. A
        // newly admitted script must not hide another losing support.
        let mut expected: Vec<_> = include_str!("data/fallback.tsv").lines().collect();
        let mut actual = fallback;
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual.len(), expected.len(), "fallback count");
        for (got, want) in actual.iter().zip(expected) {
            assert_eq!(got, want, "changed Painless fallback");
        }
        assert_eq!(total, 4964);
        assert!(lowered >= 2364, "only {lowered} typed scripts");
        assert!(batched >= 769, "only {batched} batch scripts");
    }
    assert_eq!(unsound, 0, "scripts the check passes differ from Painless");
    assert!(
        checked >= MIN_CHECKED,
        "{checked} scripts pass the check, expected at least {MIN_CHECKED}"
    );
    assert_eq!(
        tier_mismatches, 0,
        "specialised or typed runs differ from the VM"
    );
    let floor: usize = std::env::var("PAINLESS_CORPUS_FLOOR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(MIN_PASS);
    assert!(
        pass >= floor,
        "{pass} scripts match Painless, expected at least {floor}"
    );
}

/// Scripts the check passes whose exception differs from Painless's in its
/// message and position alone: a `WrongMethodTypeException` for a string
/// index into a list or array, whose text is the JVM's method handle types
/// and whose line is the call site's bootstrap.
const KNOWN_GAPS: &[&str] = &[
    "def x = new ArrayList(); return x.get('bogus');",
    "def x = new long[1]; x[0]=1; return x['bogus'];",
    "def x = new ArrayList(); x.add('foo'); return x['bogus'];",
];

/// Scripts that must match; raised as the runtime grows.
const MIN_PASS: usize = 4949;

/// Scripts the check must pass; raised as the runtime grows.
const MIN_CHECKED: usize = 4934;

#[test]
fn corpus_matches_painless() {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run_corpus)
        .unwrap()
        .join()
        .unwrap();
}
