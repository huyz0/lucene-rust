//! Java text rendering for values that belong to a bounded request.

use std::cell::Cell;
use std::fmt::{self, Write as _};

use crate::value::{array_class_name, char_string, Value};

const MAX_DEPTH: usize = 64;

/// A writer for the scoped renderer. Object wrappers use the same writer for
/// nested values so their traversal shares the depth, work and byte limits.
pub struct RequestText<'a> {
    out: &'a mut String,
    depth: usize,
    work: usize,
    bytes: usize,
}

impl RequestText<'_> {
    /// Writes a nested value with the same limits as the enclosing object.
    ///
    /// # Errors
    /// The scoped renderer's depth, work or byte bound was reached.
    pub fn write_value(&mut self, value: &Value) -> fmt::Result {
        if self.depth >= MAX_DEPTH || self.work == 0 {
            return Err(fmt::Error);
        }
        self.depth = self.depth.saturating_add(1);
        self.work = self.work.saturating_sub(1);
        let answer = self.value(value);
        self.depth = self.depth.saturating_sub(1);
        answer
    }

    /// Writes a Java list representation sharing the enclosing object's limits.
    ///
    /// # Errors
    /// The scoped renderer's depth, work or byte bound was reached.
    pub fn write_list<'v>(&mut self, values: impl IntoIterator<Item = &'v Value>) -> fmt::Result {
        self.write_char('[')?;
        for (index, value) in values.into_iter().enumerate() {
            if index > 0 {
                self.write_str(", ")?;
            }
            self.write_value(value)?;
        }
        self.write_char(']')
    }

    fn value(&mut self, value: &Value) -> fmt::Result {
        match value {
            Value::Null => self.write_str("null"),
            Value::Bool(v) => self.write_str(if *v { "true" } else { "false" }),
            Value::Byte(v) => write!(self, "{v}"),
            Value::Short(v) => write!(self, "{v}"),
            Value::Int(v) => write!(self, "{v}"),
            Value::Long(v) => write!(self, "{v}"),
            Value::Char(v) => self.write_str(&char_string(*v)),
            Value::Float(v) => self.write_str(&crate::number::float_to_string(*v)),
            Value::Double(v) => self.write_str(&crate::number::double_to_string(*v)),
            Value::Str(v) => self.write_str(v),
            Value::List(v) => self.write_list(&v.borrow().items),
            Value::Set(v) => self.write_list(v.borrow().map.iter().map(|(key, _)| key)),
            Value::Map(v) => {
                self.write_char('{')?;
                for (index, (key, value)) in v.borrow().map.iter().enumerate() {
                    if index > 0 {
                        self.write_str(", ")?;
                    }
                    self.write_value(key)?;
                    self.write_char('=')?;
                    self.write_value(value)?;
                }
                self.write_char('}')
            }
            Value::Array(v) => write!(
                self,
                "{}@{:x}",
                array_class_name(&v.borrow().component),
                value.java_hash()
            ),
            Value::Object(v) => v.write_request_text(self),
        }
    }
}

impl fmt::Write for RequestText<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let (invocation, _) = super::limits();
        let total = self.out.len().saturating_add(text.len());
        if total > self.bytes || super::used().saturating_add(text.len()) > invocation {
            return Err(fmt::Error);
        }
        super::grow(text.len(), total);
        self.out.push_str(text);
        Ok(())
    }
}

pub(crate) fn write(out: &mut String, value: &Value) {
    let (_, bytes) = super::limits();
    let mut writer = RequestText {
        out,
        depth: 0,
        work: bytes.saturating_add(MAX_DEPTH),
        bytes,
    };
    if writer.write_value(value).is_err() {
        super::EXCEEDED.with(|exceeded| exceeded.set(Some(bytes)));
    }
}

// Hashing and equality also visit script values recursively (for example,
// when a mutable collection is used as a map key). They share one guard
// across nested object dispatch. A scalar sentinel is discarded by the VM's
// usual arena check after an over-limit operation.
thread_local! {
    static WALK: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

pub(crate) struct Visit;

impl Visit {
    pub(crate) fn enter() -> Option<Self> {
        WALK.with(|state| {
            let (depth, mut left) = state.get();
            let (_, limit) = super::limits();
            if depth == 0 {
                left = limit.saturating_add(MAX_DEPTH);
            }
            if depth >= MAX_DEPTH || left == 0 {
                super::EXCEEDED.with(|exceeded| exceeded.set(Some(limit)));
                return None;
            }
            state.set((depth.saturating_add(1), left.saturating_sub(1)));
            Some(Self)
        })
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        WALK.with(|state| {
            let (depth, left) = state.get();
            state.set((depth.saturating_sub(1), left));
        });
    }
}
