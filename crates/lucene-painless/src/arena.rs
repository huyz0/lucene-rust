//! The bytes and the statements a script may use in one invocation.
//!
//! Every string, array and collection a script makes is charged here, on the
//! thread that runs it. Past the limit the run is marked, and the operation
//! that made the value (a call, a concatenation, a loop turn, a function
//! call) fails it with an exception; so the peak is the limit plus one
//! operation, and nothing accumulates across invocations because each one
//! begins at zero. A single value over the per-value limit marks the run as
//! well. Loop turns and function calls, across every call of an invocation,
//! count against a statement limit, so recursion with no loop is bounded
//! too; a caller adds an invocation's statements up against a budget of its
//! own across documents ([`steps`]).

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crate::vm::Throw;

pub(crate) mod render;
pub(crate) mod request;
pub use render::RequestText;
pub use request::{with_request, RequestLimits};

/// Bytes one invocation may allocate under the limits a node sets: 4 MiB.
pub const DEFAULT_INVOCATION: usize = 4 << 20;

/// Bytes one string or collection may take under the limits a node sets: 1 MiB.
pub const DEFAULT_VALUE: usize = 1 << 20;

/// IR nodes one script may lower to under the limits a node sets.
pub const DEFAULT_IR_NODES: usize = 20_000;

// Unlimited until a node sets them, so a user of the library that never
// asks for limits runs scripts as before.
static INVOCATION: AtomicUsize = AtomicUsize::new(usize::MAX);
static VALUE: AtomicUsize = AtomicUsize::new(usize::MAX);
static IR_NODES: AtomicUsize = AtomicUsize::new(usize::MAX);
static STEPS: AtomicU64 = AtomicU64::new(u64::MAX);
static SEARCH_STEPS: AtomicU64 = AtomicU64::new(u64::MAX);

/// Statements the invocations of one search's script may execute on one
/// segment, added up, under the limits a node sets: the bound on a search's
/// script work however many documents it scores.
pub const DEFAULT_SEARCH_STEPS: u64 = 1_000_000_000;

/// Statements (loop turns and function calls, across every call) one
/// invocation may execute under the limits a node sets.
pub const DEFAULT_STEPS: u64 = 10_000_000;

thread_local! {
    static STEPPED: Cell<u64> = const { Cell::new(0) };
    static USED: Cell<usize> = const { Cell::new(0) };
    static EXCEEDED: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Sets the limits of every later invocation: `invocation` bytes in all and
/// `value` bytes in one string or collection. Process-wide.
pub fn set_limits(invocation: usize, value: usize) {
    INVOCATION.store(invocation, Ordering::Relaxed);
    VALUE.store(value, Ordering::Relaxed);
}

/// Sets the most IR nodes a script may lower to. Process-wide.
pub fn set_ir_nodes(nodes: usize) {
    IR_NODES.store(nodes, Ordering::Relaxed);
}

/// The most IR nodes a script may lower to now.
pub fn ir_nodes() -> usize {
    request::active_limits().map_or_else(
        || IR_NODES.load(Ordering::Relaxed),
        |limits| limits.ir_nodes,
    )
}

/// The limits now: bytes an invocation and bytes a value.
pub fn limits() -> (usize, usize) {
    request::active_limits().map_or_else(
        || {
            (
                INVOCATION.load(Ordering::Relaxed),
                VALUE.load(Ordering::Relaxed),
            )
        },
        |limits| (limits.invocation_bytes, limits.value_bytes),
    )
}

/// Starts an invocation on this thread with nothing charged.
pub(crate) fn begin() {
    if request::active_limits().is_none() {
        STEPPED.with(|s| s.set(0));
        USED.with(|u| u.set(0));
        EXCEEDED.with(|e| e.set(None));
    }
}

/// Charges `bytes` for one new value.
pub(crate) fn charge(bytes: usize) {
    let (invocation, value) = limits();
    let used = USED.with(|u| {
        let n = u.get().saturating_add(bytes);
        u.set(n);
        n
    });
    if bytes > value {
        EXCEEDED.with(|e| e.set(Some(value)));
    } else if used > invocation {
        EXCEEDED.with(|e| {
            if e.get().is_none() {
                e.set(Some(invocation));
            }
        });
    }
}

/// Charges `added` bytes to a value that grew to `total` bytes: a builder,
/// a list, a map or a set. Marks the run like [`charge`] when the value is
/// now over the per-value limit or the invocation over its own.
pub(crate) fn grow(added: usize, total: usize) {
    let (invocation, value) = limits();
    let used = USED.with(|u| {
        let n = u.get().saturating_add(added);
        u.set(n);
        n
    });
    if total > value {
        EXCEEDED.with(|e| e.set(Some(value)));
    } else if used > invocation {
        EXCEEDED.with(|e| {
            if e.get().is_none() {
                e.set(Some(invocation));
            }
        });
    }
}

/// Fails now, before anything is allocated, when a value of `bytes` would
/// be over the per-value limit or take the invocation over its own: for a
/// size a script asks for up front (`new int[n]`, `nCopies`, `setLength`).
///
/// # Errors
/// A `PainlessError` naming the limit.
pub(crate) fn admit(bytes: usize) -> Result<(), Throw> {
    let (invocation, value) = limits();
    let limit = if bytes > value {
        value
    } else if used().saturating_add(bytes) > invocation {
        invocation
    } else {
        return Ok(());
    };
    EXCEEDED.with(|e| e.set(Some(limit)));
    check()
}

/// Whether a string of `len` bytes is over the per-value limit: a printer
/// stops there, as the value it builds would fail anyway.
pub(crate) fn over_value(len: usize) -> bool {
    len > limits().1
}

/// Sets the most statements an invocation may execute. Process-wide.
pub fn set_steps_limit(steps: u64) {
    STEPS.store(steps, Ordering::Relaxed);
}

/// Sets the most statements one search's script may execute on a segment,
/// across its invocations. Process-wide.
pub fn set_search_steps_limit(steps: u64) {
    SEARCH_STEPS.store(steps, Ordering::Relaxed);
}

/// The most statements one search's script may execute on a segment now.
pub fn search_steps_limit() -> u64 {
    request::active_limits().map_or_else(
        || SEARCH_STEPS.load(Ordering::Relaxed),
        |limits| limits.search_statements,
    )
}

/// The most statements an invocation may execute now.
pub fn steps_limit() -> u64 {
    request::active_limits()
        .map_or_else(|| STEPS.load(Ordering::Relaxed), |limits| limits.statements)
}

/// Statements executed on this thread since the invocation began: a caller
/// running many invocations adds them up against a budget of its own.
pub fn steps() -> u64 {
    STEPPED.with(Cell::get)
}

/// Starts counting an invocation's statements from zero, for a machine
/// that does not go through [`begin`].
pub(crate) fn begin_steps() {
    if request::active_limits().is_none() {
        STEPPED.with(|s| s.set(0));
    }
}

/// Counts `n` statements, failing the run past the limit.
///
/// # Errors
/// A `PainlessError` naming the limit.
pub(crate) fn step(n: u64) -> Result<(), Throw> {
    let done = STEPPED.with(|s| {
        let v = s.get().saturating_add(n);
        s.set(v);
        v
    });
    let limit = steps_limit();
    if done > limit {
        return Err(Throw::new(
            "org.opensearch.painless.PainlessError",
            format!("script executed more than the limit of {limit} statements"),
        ));
    }
    Ok(())
}

/// Bytes charged on this thread since the invocation began.
pub fn used() -> usize {
    USED.with(Cell::get)
}

/// Fails the invocation when it went past a limit.
///
/// # Errors
/// A `PainlessError` naming the limit.
pub fn check() -> Result<(), Throw> {
    match EXCEEDED.with(Cell::get) {
        None => Ok(()),
        Some(limit) => Err(Throw::new(
            "org.opensearch.painless.PainlessError",
            format!("script allocated more than the limit of {limit} bytes"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_or_an_invocation_past_its_limit_fails_the_run() {
        // The process defaults are shared with unrelated tests in this binary.
        let limits = RequestLimits {
            invocation_bytes: 1000,
            value_bytes: 600,
            ..RequestLimits::DEFAULT
        };
        with_request(limits, || {
            charge(500);
            assert!(check().is_ok());
            assert_eq!(used(), 500);
            charge(400);
            assert!(check().is_ok());
            charge(200);
            let e = check().expect_err("past the invocation limit");
            assert!(e.message().unwrap_or_default().contains("1000"));
        });
        with_request(limits, || {
            assert!(check().is_ok(), "a new invocation starts clean");
            charge(601);
            assert!(check()
                .expect_err("past the value limit")
                .message()
                .unwrap_or_default()
                .contains("600"));
        });
    }
}
