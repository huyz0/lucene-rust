//! Script-owned values and fixed limits for a bounded request.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::object::JObject;
use crate::value::{JArray, JList, JMapValue, JSet};

/// Limits that a caller can reserve before compiling or running a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestLimits {
    /// Bytes charged by the invocation.
    pub invocation_bytes: usize,
    /// Bytes a single value may hold.
    pub value_bytes: usize,
    /// Operations the compiler may lower into its intermediate program.
    pub ir_nodes: usize,
    /// Statements executed by one invocation.
    pub statements: u64,
    /// Statements executed within one search-script segment.
    pub search_statements: u64,
}

impl RequestLimits {
    /// The finite limits used by a node that has not configured overrides.
    pub const DEFAULT: Self = Self {
        invocation_bytes: super::DEFAULT_INVOCATION,
        value_bytes: super::DEFAULT_VALUE,
        ir_nodes: super::DEFAULT_IR_NODES,
        statements: super::DEFAULT_STEPS,
        search_statements: super::DEFAULT_SEARCH_STEPS,
    };

    /// Captures the current limits for use at admission and execution.
    #[must_use]
    pub fn current() -> Self {
        let (invocation_bytes, value_bytes) = super::limits();
        Self {
            invocation_bytes,
            value_bytes,
            ir_nodes: super::ir_nodes(),
            statements: super::steps_limit(),
            search_statements: super::search_steps_limit(),
        }
    }

    /// Replaces any unlimited setting with its finite request default.
    #[must_use]
    pub fn with_finite_defaults(mut self) -> Self {
        if self.invocation_bytes == usize::MAX {
            self.invocation_bytes = Self::DEFAULT.invocation_bytes;
        }
        if self.value_bytes == usize::MAX {
            self.value_bytes = Self::DEFAULT.value_bytes;
        }
        if self.ir_nodes == usize::MAX {
            self.ir_nodes = Self::DEFAULT.ir_nodes;
        }
        if self.statements == u64::MAX {
            self.statements = Self::DEFAULT.statements;
        }
        if self.search_statements == u64::MAX {
            self.search_statements = Self::DEFAULT.search_statements;
        }
        self
    }
}

thread_local! {
    static LIMITS: Cell<Option<RequestLimits>> = const { Cell::new(None) };
    static OWNED: RefCell<Vec<Owned>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn active_limits() -> Option<RequestLimits> {
    LIMITS.with(Cell::get)
}

/// Runs `call` under one immutable limit snapshot, then releases the script's
/// temporary object graph, including strong cycles in mutable containers.
/// Compile the script, build its params and consume the result inside `call`.
/// The value returned from `call` must be independent of the script graph.
pub fn with_request<R>(limits: RequestLimits, call: impl FnOnce() -> R) -> R {
    let _saved = Saved {
        limits: LIMITS.with(|current| current.replace(Some(limits))),
        owned: OWNED.with_borrow_mut(std::mem::take),
        used: super::USED.with(|used| used.replace(0)),
        stepped: super::STEPPED.with(|stepped| stepped.replace(0)),
        exceeded: super::EXCEEDED.with(|exceeded| exceeded.replace(None)),
    };
    call()
}

struct Saved {
    limits: Option<RequestLimits>,
    owned: Vec<Owned>,
    used: usize,
    stepped: u64,
    exceeded: Option<usize>,
}

impl Drop for Saved {
    fn drop(&mut self) {
        let mut created = OWNED.with(|owned| owned.replace(std::mem::take(&mut self.owned)));
        LIMITS.with(|limits| limits.set(self.limits));
        super::USED.with(|used| used.set(self.used));
        super::STEPPED.with(|stepped| stepped.set(self.stepped));
        super::EXCEEDED.with(|exceeded| exceeded.set(self.exceeded));
        for value in &created {
            value.clear_links();
        }
        // Immutable links point to earlier allocations. Keep each child alive
        // until its parents are gone so dropping a deep chain stays iterative.
        while let Some(value) = created.pop() {
            drop(value);
        }
    }
}

/// A script allocation that can hold owned references to another value.
pub(crate) enum Owned {
    List(Rc<RefCell<JList>>),
    Map(Rc<RefCell<JMapValue>>),
    Set(Rc<RefCell<JSet>>),
    Array(Rc<RefCell<JArray>>),
    Object(Rc<dyn JObject>),
}

impl Owned {
    fn clear_links(&self) {
        match self {
            Self::List(value) => value.borrow_mut().items.clear(),
            Self::Map(value) => value.borrow_mut().map.clear(),
            Self::Set(value) => value.borrow_mut().map.clear(),
            Self::Array(value) => value.borrow_mut().items.clear(),
            Self::Object(value) => value.clear_request_links(),
        }
    }
}

pub(crate) fn record(bytes: usize, value: impl FnOnce() -> Owned) {
    if active_limits().is_some() {
        let entry = std::mem::size_of::<Owned>().saturating_mul(2);
        let rc = std::mem::size_of::<usize>().saturating_mul(2);
        super::grow(bytes.saturating_add(entry).saturating_add(rc), 0);
        OWNED.with_borrow_mut(|owned| owned.push(value()));
    }
}

#[cfg(test)]
mod tests;
