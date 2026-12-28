//! The front end's analysis against Painless's own test suite
//! (`tests/data/corpus.bin`): each script it lowers runs natively and must
//! do what Painless did (the value, or the exception's class), and the
//! rest are counted by why they were refused.
//!
//! `PAINLESS_FRONT_VERBOSE=1` prints each refusal and mismatch.

use std::collections::BTreeMap;
use std::rc::Rc;

use lucene_painless::compile::compile;
use lucene_painless::front::{analyze, parse, Limits, Refusal};
use lucene_painless::jmap::{JMap, Order};
use lucene_painless::value::{MapKind, Value};
use lucene_painless::vm::{ParamsEnv, Throw, Vm};

use crate::common;
use common::{corpus, executions, matches, show, Outcome};

/// The scripts that lowered and matched when this floor was last raised;
/// it only goes up.
const MIN_LOWERED: usize = 4948;

fn run(src: &str, expected: &Outcome) -> Result<Result<(), String>, Refusal> {
    let ast = parse(src, &Limits::default()).expect("every corpus script parses");
    let script = analyze(&ast)?;
    let prog = Rc::new(compile(&script).map_err(|e| Refusal::Unsupported(e.to_string()))?);
    let mut env = ParamsEnv {
        params: Value::map(MapKind::HashMap, JMap::new(Order::Hash)),
    };
    let got: Result<Value, Throw> = Vm::new(prog, &mut env).execute(&[]);
    // A method the runtime has no code for yet is a script it cannot run,
    // counted as refused rather than as a script that did the wrong thing.
    if let Err(t) = &got {
        if t.class() == lucene_painless::api::UNSUPPORTED {
            return Err(Refusal::Unsupported(show(&got)));
        }
    }
    let ok = match (expected, &got) {
        (Ok(e), Ok(v)) => matches(e, v),
        (Err((class, ..)), Err(t)) => *class == t.class(),
        _ => false,
    };
    Ok(if ok {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {}", show(&got)))
    })
}

#[derive(Default)]
struct Counts {
    total: usize,
    lowered: usize,
    mismatched: usize,
    rejected: usize,
    refusals: BTreeMap<String, usize>,
}

impl Counts {
    fn record(&mut self, src: &str, result: Result<Result<(), String>, Refusal>, verbose: bool) {
        self.total += 1;
        match result {
            Ok(Ok(())) => self.lowered += 1,
            Ok(Err(why)) => {
                self.mismatched += 1;
                println!("--- differs\n{src}\n  {why}");
            }
            Err(Refusal::Compile { offset, message }) => {
                self.rejected += 1;
                if verbose {
                    println!("--- rejected: {message} at {offset}\n{src}");
                }
            }
            Err(Refusal::Unsupported(what)) => {
                if verbose {
                    println!("--- unsupported: {what}\n{src}");
                }
                let key: String = what.chars().take(60).collect();
                *self.refusals.entry(key).or_default() += 1;
            }
        }
    }
}

#[test]
fn compile_rejections_and_wrong_results_are_not_unsupported_scripts() {
    let mut counts = Counts::default();
    let expected = Ok(common::Expected::Int(1));
    for src in [
        "return 1",
        "return 2",
        "throw new IllegalArgumentException('x')",
        "return missingName",
    ] {
        counts.record(src, run(src, &expected), true);
    }
    assert_eq!(
        (
            counts.total,
            counts.lowered,
            counts.mismatched,
            counts.rejected
        ),
        (4, 1, 2, 1)
    );
    assert!(counts.refusals.is_empty());
}

#[test]
fn dynamic_stream_array_constructors_preserve_component_type() {
    let src = "def l = new ArrayList(); l.add(1.0); l.add(2.0); return l.stream().toArray(Double[]::new);";
    let expected = common::Expected::Array(
        "[Ljava.lang.Double;".into(),
        vec![
            common::Expected::Double(1.0_f64.to_bits()),
            common::Expected::Double(2.0_f64.to_bits()),
        ],
    );
    run(src, &Ok(expected)).unwrap().unwrap();
    let empty = "def l = new ArrayList(); return l.stream().toArray(def[]::new);";
    run(
        empty,
        &Ok(common::Expected::Array(
            "[Ljava.lang.Object;".into(),
            vec![],
        )),
    )
    .unwrap()
    .unwrap();
    let bad = "def l = new ArrayList(); l.add(1.0); return l.stream().toArray(String[]::new);";
    run(
        bad,
        &Err(("java.lang.ArrayStoreException".into(), None, -1)),
    )
    .unwrap()
    .unwrap();
}

#[test]
fn object_streams_do_not_resize_or_retype_generated_arrays() {
    for (generator, reason) in [
        ("n -> new Object[n+1]", "generator length"),
        ("int[]::new", "primitive array"),
    ] {
        let src =
            format!("def l = new ArrayList(); l.add(1); return l.stream().toArray({generator});");
        let refusal = run(&src, &Ok(common::Expected::Null)).unwrap_err();
        assert!(
            matches!(refusal, Refusal::Unsupported(ref msg) if msg.contains(reason)),
            "{refusal}"
        );
    }
}

#[test]
fn lowered_scripts_do_what_painless_did() {
    let verbose = std::env::var("PAINLESS_FRONT_VERBOSE").is_ok();
    let mut counts = Counts::default();
    for (src, expected, _) in executions(&corpus()) {
        counts.record(&src, run(&src, &expected), verbose);
    }
    let Counts {
        total,
        lowered,
        mismatched,
        rejected,
        refusals,
    } = counts;
    assert_eq!(total, 4964);
    let mut rs: Vec<_> = refusals.into_iter().collect();
    rs.sort_by_key(|r| std::cmp::Reverse(r.1));
    for (k, n) in rs.iter().take(40) {
        println!("{n:5}  {k}");
    }
    println!(
        "front end: {lowered}/{total} lower and match Painless; {mismatched} differ, \
         {rejected} wrongly rejected"
    );
    assert!(
        lowered >= MIN_LOWERED,
        "{lowered} scripts lower and match Painless, expected at least {MIN_LOWERED}"
    );
    assert_eq!(mismatched, 0, "lowered scripts differ from Painless");
    assert_eq!(rejected, 0, "scripts Painless compiled were rejected");
}
