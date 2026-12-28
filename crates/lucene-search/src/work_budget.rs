#![cfg(test)]
//! Deterministic, thread-local work budgets for synchronous unit tests.
//! Count operations at their source. Measure workers separately if a plan fans out.

use std::cell::Cell;
use std::ops::RangeInclusive;
use std::thread::LocalKey;

pub(crate) struct Counter {
    name: &'static str,
    total: &'static LocalKey<Cell<usize>>,
}

impl Counter {
    pub(crate) const fn new(name: &'static str, total: &'static LocalKey<Cell<usize>>) -> Self {
        Self { name, total }
    }

    pub(crate) fn add(&self, units: usize) {
        self.total.set(
            self.total
                .get()
                .checked_add(units)
                .expect("work counter overflow"),
        );
    }

    /// Deltas compose across nested calls and need no cleanup on unwind.
    /// A positive lower bound catches missing instrumentation.
    #[track_caller]
    pub(crate) fn check<T>(&self, budget: RangeInclusive<usize>, run: impl FnOnce() -> T) -> T {
        let start = self.total.get();
        let result = run();
        let used = self.total.get() - start;
        assert!(
            budget.contains(&used),
            "{}: {used} outside {budget:?}",
            self.name
        );
        result
    }
}

/// Declare in the module that owns the operation, under `#[cfg(test)]`.
macro_rules! counter {
    ($name:ident) => {
        pub(crate) const $name: $crate::work_budget::Counter = {
            std::thread_local! {
                static TOTAL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
            }
            $crate::work_budget::Counter::new(stringify!($name), &TOTAL)
        };
    };
}
pub(crate) use counter;

counter!(READS);
counter!(BYTES);

#[test]
fn nested_budgets_are_independent_per_counter_and_thread() {
    READS.add(10);
    let answer = READS.check(3..=3, || {
        READS.add(1);
        BYTES.check(64..=64, || {
            BYTES.add(64);
            std::thread::spawn(|| READS.add(99)).join().unwrap();
            READS.check(2..=2, || READS.add(2));
            42
        })
    });
    assert_eq!(answer, 42);
}

#[test]
#[should_panic(expected = "READS: 3 outside 1..=2")]
fn rejects_excess_work() {
    READS.check(1..=2, || READS.add(3));
}

#[test]
#[should_panic(expected = "READS: 0 outside 1..=2")]
fn rejects_a_missing_probe() {
    READS.check(1..=2, || ());
}
