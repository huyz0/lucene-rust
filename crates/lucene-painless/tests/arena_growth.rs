//! The allocation limits of one invocation hold for values that grow after
//! they are made (a `StringBuilder`, a list, a map or set) and for values
//! whose size is asked for up front (an array, `nCopies`, `setLength`): a
//! script past them fails with a `PainlessError` before the process holds
//! more than the limits and one operation.

use std::rc::Rc;
use std::time::{Duration, Instant};

use lucene_painless::arena;
use lucene_painless::compile::compile;
use lucene_painless::front::{analyze, parse, Limits};
use lucene_painless::jmap::{JMap, Order};
use lucene_painless::value::{MapKind, Value};
use lucene_painless::vm::{ParamsEnv, Vm};

fn run(src: &str) -> Result<Value, String> {
    let ast = parse(src, &Limits::default()).expect("parses");
    let script = analyze(&ast).expect("lowers");
    let prog = Rc::new(compile(&script).expect("compiles"));
    let mut env = ParamsEnv {
        params: Value::map(MapKind::HashMap, JMap::new(Order::Hash)),
    };
    Vm::new(prog, &mut env)
        .execute(&[])
        .map_err(|t| t.message().unwrap_or_default())
}

fn refused(src: &str) {
    let started = Instant::now();
    let e = run(src).expect_err(src);
    assert!(e.contains("allocated more than"), "{src}: {e}");
    assert!(started.elapsed() < Duration::from_secs(5), "{src}");
}

/// 64 KiB of `x`, made inside the limits.
const CHUNK: &str = "String s = 'xxxxxxxxxxxxxxxx'; for (int i = 0; i < 12; i++) { s += s; }";

/// One test: the limits are process-wide.
#[test]
fn values_that_grow_or_are_sized_up_front_are_held_by_the_limits() {
    arena::set_limits(arena::DEFAULT_INVOCATION, arena::DEFAULT_VALUE);
    // A builder appended past 1 MiB and 4 MiB, never turned into a string.
    refused(&format!(
        "{CHUNK} StringBuilder b = new StringBuilder(); for (int i = 0; i < 100; i++) {{ b.append(s); }} return b.length();"
    ));
    refused(&format!(
        "{CHUNK} StringBuilder b = new StringBuilder(); for (int i = 0; i < 100; i++) {{ b.insert(0, s); }} return b.length();"
    ));
    // Collections that grow one element at a time.
    refused(
        "List l = new ArrayList(); for (int i = 0; i < 300000; i++) { l.add(i); } return l.size();",
    );
    refused(
        "Map m = new HashMap(); for (int i = 0; i < 200000; i++) { m.put(i, i); } return m.size();",
    );
    refused(
        "Set m = new HashSet(); for (int i = 0; i < 200000; i++) { m.add(i); } return m.size();",
    );
    // Sizes asked for up front fail before they are allocated.
    refused("int[] a = new int[16777216]; return a.length;");
    refused("def l = Collections.nCopies(16777216, 'x'); return l.size();");
    refused("StringBuilder b = new StringBuilder(); b.setLength(16777216); return b.length();");
    // A list holding itself twice prints a bounded string, not 2^64 of them.
    refused("List l = new ArrayList(); l.add(l); l.add(l); return l.toString().length();");
    // What stays inside the limits runs, and the thread is clean after a failure.
    let v = run(&format!(
        "{CHUNK} StringBuilder b = new StringBuilder(); for (int i = 0; i < 4; i++) {{ b.append(s); }} List l = new ArrayList(); for (int i = 0; i < 1000; i++) {{ l.add(i); }} return b.length() + l.size();"
    ))
    .expect("inside the limits");
    assert!(format!("{v:?}").contains("263144"), "{v:?}");
    arena::set_limits(usize::MAX, usize::MAX);
}

/// A builder appended to itself appends its own text, as Java does, instead
/// of failing on a borrow.
#[test]
fn a_builder_appended_to_itself_doubles() {
    let v = run("StringBuilder b = new StringBuilder('ab'); b.append(b); return b.toString();")
        .expect("runs");
    assert!(format!("{v:?}").contains("abab"), "{v:?}");
}
