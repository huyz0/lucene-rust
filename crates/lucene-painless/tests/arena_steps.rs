//! A script's work and memory are held as it runs, not only at a loop's
//! next turn or its end: statements executed across every function call of
//! one invocation are counted against a limit, so recursion and calls in a
//! loop cannot run without bound, and an allocation over a limit fails at
//! the operation that made it.

use std::rc::Rc;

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

/// One test: the limits are process-wide.
#[test]
fn work_and_memory_are_held_across_calls_and_at_the_operation() {
    assert_eq!(
        arena::steps_limit(),
        u64::MAX,
        "unlimited until a node sets it"
    );
    arena::set_steps_limit(1_000_000);
    // Recursion with no loop: about 8 million calls.
    let r = run("int f(int n) { return n == 0 ? 0 : f(n - 1) + f(n - 1); } return f(22);");
    let e = r.expect_err("past the statement limit");
    assert!(e.contains("statements"), "{e}");
    // Loops in a called function, called in a loop: 4.5 million turns.
    let r = run(
        "int g() { int s = 0; for (int i = 0; i < 900000; i++) { s++; } return s; } int t = 0; for (int j = 0; j < 5; j++) { t += g(); } return t;",
    );
    assert!(r
        .expect_err("past the statement limit")
        .contains("statements"));
    // Inside the limit, the same shapes run, and steps are counted.
    let r = run("int f(int n) { return n == 0 ? 0 : f(n - 1) + f(n - 1); } return f(10);");
    assert!(r.is_ok(), "{r:?}");
    assert!(arena::steps() > 2_000, "{}", arena::steps());
    arena::set_steps_limit(u64::MAX);

    arena::set_limits(arena::DEFAULT_INVOCATION, arena::DEFAULT_VALUE);
    // Straight-line allocation: 512 KiB doubled into a list, 1 MiB at a
    // time, fails at the fifth add, not at the end of the script.
    let adds = "l.add(s + s); ".repeat(40);
    let src = format!(
        "String s = 'xxxxxxxxxxxxxxxx'; for (int i = 0; i < 15; i++) {{ s += s; }} List l = new ArrayList(); {adds}return l.size();"
    );
    let r = run(&src);
    assert!(r
        .expect_err("past the invocation limit")
        .contains("allocated more than"));
    // Charged when it stopped: the limit and the operation past it, not
    // all forty megabytes.
    assert!(arena::used() < 8 << 20, "{} bytes", arena::used());
    arena::set_limits(usize::MAX, usize::MAX);
}
