//! Measure cold source compilation separately from repeated document scoring.
//! Run with `cargo bench -p lucene-painless --bench script_stages`.

use std::hint::black_box;
use std::rc::Rc;

use criterion::{criterion_group, criterion_main, Criterion};
use lucene_painless::check::{check, Served};
use lucene_painless::compile::compile;
use lucene_painless::front::{parse, source, Limits};
use lucene_painless::typed::lower;
use lucene_painless::value::Value;
use lucene_painless::vm::{Env, Throw, Vm};

struct Score(f64);

impl Env for Score {
    fn internal(&mut self, name: &str, args: &[Value]) -> Result<Value, Throw> {
        debug_assert_eq!(name, "get_score");
        debug_assert!(args.is_empty());
        Ok(Value::Double(self.0))
    }
}

fn bench_stages(c: &mut Criterion) {
    let src = "double s = _score; return s * 1.5 + 0.25;";
    let script = source::compile(src, 0).unwrap();
    let program = Rc::new(compile(&script).unwrap());
    check(
        &script,
        &program,
        &Served {
            fields: &[],
            unmapped: &[],
            internals: &["get_score"],
        },
    )
    .expect("score script must be admitted");
    let typed = lower(&program, &[]).expect("score script must lower");
    let mut regs = typed.regs();
    let mut score = Score(2.0);
    let mut vm = Vm::new(Rc::clone(&program), &mut score);
    let mut input = Score(2.0);
    for _ in 0..2 {
        assert!(
            matches!(vm.execute(&[]).unwrap(), Value::Double(v) if v.to_bits() == 3.25f64.to_bits())
        );
        assert_eq!(
            typed
                .run_double(&mut input, &mut regs)
                .unwrap()
                .unwrap()
                .to_bits(),
            3.25f64.to_bits()
        );
    }

    let mut group = c.benchmark_group("painless_score");
    let limits = Limits::default();
    group.bench_function("parse", |b| {
        b.iter(|| parse(black_box(src), &limits).unwrap())
    });
    group.bench_function("source_to_ir", |b| {
        b.iter(|| source::compile(black_box(src), 0).unwrap())
    });
    group.bench_function("ir_to_program", |b| {
        b.iter(|| compile(black_box(&script)).unwrap())
    });
    group.bench_function("lower_typed", |b| {
        b.iter(|| lower(black_box(&program), &[]).unwrap())
    });
    group.bench_function("vm_fresh", |b| {
        b.iter(|| {
            Vm::new(Rc::clone(&program), black_box(&mut input))
                .execute(&[])
                .unwrap()
        })
    });
    group.bench_function("vm_reused", |b| {
        b.iter(|| black_box(&mut vm).execute(&[]).unwrap())
    });
    group.bench_function("typed_reused", |b| {
        b.iter(|| {
            typed
                .run_double(black_box(&mut input), &mut regs)
                .unwrap()
                .unwrap()
        })
    });
    group.finish();
}

criterion_group!(benches, bench_stages);
criterion_main!(benches);
