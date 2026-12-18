//! An ingest `script` processor: Painless source run over one document's
//! `ctx`, the document a map, and the map it leaves.
//!
//! The source goes through the front end (context `10`), the checker (the
//! native runtime must equal Painless on it) and the VM, over plain values:
//! `null`, booleans, numbers, strings, lists and maps with string keys.

use std::rc::Rc;

use crate::check::{check, Served};
use crate::compile::{compile, constant};
use crate::front::source::{self, Refused};
use crate::ir::Constant;
use crate::jmap::{JMap, Order};
use crate::specialize::{specialize, Facts};
use crate::value::{ListKind, MapKind, Value};
use crate::vm::{Env, Throw, Vm};

/// Why an ingest script did not run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestError {
    /// Painless rejects the source: the message and where.
    Compile { offset: usize, message: String },
    /// The front end or the runtime does not serve a construct yet.
    Unsupported(String),
    /// The runtime does not run the script exactly as Painless does.
    Refused(String),
    /// The script threw: the exception's class and message.
    Thrown {
        class: String,
        message: Option<String>,
    },
    /// The script left a value in `ctx` a document cannot hold.
    Unstorable(String),
}

impl std::fmt::Display for IngestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestError::Compile { offset, message } => write!(f, "{message} at offset {offset}"),
            IngestError::Unsupported(what) | IngestError::Refused(what) => f.write_str(what),
            IngestError::Thrown { class, message } => match message {
                Some(m) => write!(f, "{class}: {m}"),
                None => f.write_str(class),
            },
            IngestError::Unstorable(what) => write!(f, "cannot store a value of {what}"),
        }
    }
}

impl From<Refused> for IngestError {
    fn from(r: Refused) -> Self {
        match r {
            Refused::Compile { offset, message } => IngestError::Compile { offset, message },
            Refused::Unsupported(what) => IngestError::Unsupported(what),
        }
    }
}

/// The context's own methods: `getParams` and `getCtx`.
struct IngestEnv {
    params: Value,
    ctx: Value,
}

impl Env for IngestEnv {
    fn internal(&mut self, name: &str, _args: &[Value]) -> Result<Value, Throw> {
        match name {
            "getParams" => Ok(self.params.clone()),
            "getCtx" => Ok(self.ctx.clone()),
            _ => Err(Throw::unsupported(format!(
                "[{name}] is not available in this context"
            ))),
        }
    }
}

/// The document as a `LinkedHashMap`, the order it was read in, with lists
/// as `ArrayList`s.
pub fn to_value(c: &Constant) -> Value {
    match c {
        Constant::List(items) => {
            Value::list(ListKind::ArrayList, items.iter().map(to_value).collect())
        }
        Constant::Map(entries) => {
            let mut m = JMap::with_capacity(Order::Insertion, entries.len());
            for (k, v) in entries {
                m.insert(to_value(k), to_value(v));
            }
            Value::map(MapKind::LinkedHashMap, m)
        }
        // Scalars carry no identity: the constant's own value.
        other => constant(other).unwrap_or(Value::Null),
    }
}

/// The constant a value stands for in a document, or the class that cannot.
pub fn from_value(v: &Value) -> Result<Constant, IngestError> {
    Ok(match v {
        Value::Null => Constant::Null,
        Value::Bool(b) => Constant::Bool(*b),
        Value::Byte(n) => Constant::Int(i32::from(*n)),
        Value::Short(n) => Constant::Int(i32::from(*n)),
        Value::Char(n) => Constant::Str(String::from_utf16_lossy(&[*n])),
        Value::Int(n) => Constant::Int(*n),
        Value::Long(n) => Constant::Long(*n),
        Value::Float(n) => Constant::Double(f64::from(*n)),
        Value::Double(n) => Constant::Double(*n),
        Value::Str(s) => Constant::Str(s.to_string()),
        Value::List(l) => Constant::List(
            l.borrow()
                .items
                .iter()
                .map(from_value)
                .collect::<Result<_, _>>()?,
        ),
        Value::Array(a) => Constant::List(
            a.borrow()
                .items
                .iter()
                .map(from_value)
                .collect::<Result<_, _>>()?,
        ),
        Value::Map(m) => {
            let mut out = Vec::new();
            for (k, v) in m.borrow().map.iter() {
                let Value::Str(key) = k else {
                    return Err(IngestError::Unstorable(format!(
                        "a map key of {}",
                        k.class_name()
                    )));
                };
                out.push((Constant::Str(key.to_string()), from_value(v)?));
            }
            Constant::Map(out)
        }
        other => return Err(IngestError::Unstorable(other.class_name())),
    })
}

/// Runs `source` with `params` and the document `ctx` (a map), returning the
/// document the script leaves.
///
/// # Errors
/// [`IngestError`] for source Painless rejects, one this runtime does not
/// serve or cannot run as Painless does, an exception the script throws, or a
/// value the document cannot hold.
pub fn run(source: &str, params: &Constant, ctx: &Constant) -> Result<Constant, IngestError> {
    let script = source::compile(source, 10)?;
    let mut program = compile(&script).map_err(|e| IngestError::Unsupported(e.to_string()))?;
    let params = constant(params).map_err(|e| IngestError::Unsupported(e.to_string()))?;
    specialize(
        &mut program,
        &Facts {
            params: Some(&params),
            fields: &[],
        },
    );
    check(
        &script,
        &program,
        &Served {
            fields: &[],
            unmapped: &[],
            internals: &["getParams", "getCtx"],
        },
    )
    .map_err(|r| IngestError::Refused(r.0))?;
    let doc = to_value(ctx);
    let mut env = IngestEnv {
        params,
        ctx: doc.clone(),
    };
    Vm::new(Rc::new(program), &mut env)
        .execute(&[])
        .map_err(|t| {
            if t.class() == crate::api::UNSUPPORTED {
                IngestError::Unsupported(t.message().unwrap_or_default())
            } else {
                IngestError::Thrown {
                    class: t.class(),
                    message: t.message(),
                }
            }
        })?;
    from_value(&doc)
}

/// How many conditions' programs one thread keeps; past it the thread's
/// programs are dropped and compiled again on use.
const PROGRAMS_PER_THREAD: usize = 1024;

std::thread_local! {
    /// The programs this thread has built for conditions, by condition id: a
    /// program holds `Rc`s, so it stays on the thread that built it.
    static PROGRAMS: std::cell::RefCell<std::collections::HashMap<u64, Rc<crate::vm::Program>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// A source's identity: each [`Condition`] is its own.
static NEXT_CONDITION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// An ingest `if`: Painless source that reads the document's `ctx` (read-only)
/// and answers a `boolean`, checked when it is made and run once a document.
///
/// A condition holds only its source and parameters, so it is `Send + Sync`;
/// each thread compiles it once, on first use, and keeps the program.
#[derive(Debug, Clone)]
pub struct Condition {
    id: u64,
    source: String,
    params: Constant,
}

impl Condition {
    /// Compiles `source` with `params` now, so what Painless rejects or this
    /// runtime does not serve is reported before any document runs it.
    ///
    /// # Errors
    /// [`IngestError`] for source Painless rejects (including one that does
    /// not answer a `boolean`) or this runtime does not serve exactly.
    pub fn compile(source: &str, params: &Constant) -> Result<Condition, IngestError> {
        build(source, params)?;
        Ok(Condition {
            id: NEXT_CONDITION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            source: source.to_owned(),
            params: params.clone(),
        })
    }

    /// Runs the condition over the document `ctx` (a map), which the script
    /// cannot change.
    ///
    /// # Errors
    /// [`IngestError::Thrown`] for an exception the script throws (a missing
    /// parent field is a `NullPointerException`, as in Painless).
    pub fn eval(&self, ctx: &Constant) -> Result<bool, IngestError> {
        let (program, params) = PROGRAMS.with(|cache| -> Result<_, IngestError> {
            let mut cache = cache.borrow_mut();
            if let Some(found) = cache.get(&self.id) {
                return Ok((Rc::clone(found), params_value(&self.params)?));
            }
            if cache.len() >= PROGRAMS_PER_THREAD {
                cache.clear();
            }
            let (program, params) = build(&self.source, &self.params)?;
            let program = Rc::new(program);
            cache.insert(self.id, Rc::clone(&program));
            Ok((program, params))
        })?;
        let doc = match to_value(ctx) {
            Value::Map(m) => {
                // `ctx` of a condition is an unmodifiable view.
                let entries = m.borrow().map.clone();
                Value::map(MapKind::Immutable, entries)
            }
            other => other,
        };
        let mut env = IngestEnv { params, ctx: doc };
        match Vm::new(program, &mut env).execute(&[]) {
            Ok(Value::Bool(b)) => Ok(b),
            Ok(other) => Err(IngestError::Thrown {
                class: "java.lang.ClassCastException".to_owned(),
                message: Some(format!(
                    "the condition answered {}, not a boolean",
                    other.class_name()
                )),
            }),
            Err(t) => Err(thrown(&t)),
        }
    }
}

fn params_value(params: &Constant) -> Result<Value, IngestError> {
    constant(params).map_err(|e| IngestError::Unsupported(e.to_string()))
}

/// The program of a condition (context 16), and its parameters as a value.
fn build(source: &str, params: &Constant) -> Result<(crate::vm::Program, Value), IngestError> {
    let script = source::compile(source, 16)?;
    let mut program = compile(&script).map_err(|e| IngestError::Unsupported(e.to_string()))?;
    let params = params_value(params)?;
    specialize(
        &mut program,
        &Facts {
            params: Some(&params),
            fields: &[],
        },
    );
    check(
        &script,
        &program,
        &Served {
            fields: &[],
            unmapped: &[],
            internals: &["getParams", "getCtx"],
        },
    )
    .map_err(|r| IngestError::Refused(r.0))?;
    Ok((program, params))
}

fn thrown(t: &Throw) -> IngestError {
    if t.class() == crate::api::UNSUPPORTED {
        IngestError::Unsupported(t.message().unwrap_or_default())
    } else {
        IngestError::Thrown {
            class: t.class(),
            message: t.message(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Constant {
        Constant::Str(v.into())
    }

    fn doc(entries: Vec<(&str, Constant)>) -> Constant {
        Constant::Map(entries.into_iter().map(|(k, v)| (s(k), v)).collect())
    }

    fn get<'a>(d: &'a Constant, key: &str) -> Option<&'a Constant> {
        match d {
            Constant::Map(m) => m.iter().find(|(k, _)| *k == s(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    #[test]
    fn a_script_reads_and_sets_fields_of_the_document() {
        let ctx = doc(vec![("a", Constant::Int(2)), ("b", s("x"))]);
        let params = doc(vec![("k", Constant::Int(10))]);
        let out = run(
            "ctx.c = ctx.a * params.k; ctx.b = ctx.b + 'y'; ctx.remove('a');",
            &params,
            &ctx,
        )
        .expect("runs");
        assert_eq!(get(&out, "c"), Some(&Constant::Int(20)));
        assert_eq!(get(&out, "b"), Some(&s("xy")));
        assert_eq!(get(&out, "a"), None);
    }

    #[test]
    fn nested_maps_and_lists_are_edited_in_place() {
        let ctx = doc(vec![
            ("o", doc(vec![("n", Constant::Int(1))])),
            ("l", Constant::List(vec![Constant::Int(1)])),
        ]);
        let out = run(
            "ctx.o.n += 1; ctx.l.add(2); ctx.o.m = 'new';",
            &doc(vec![]),
            &ctx,
        )
        .expect("runs");
        assert_eq!(
            get(&out, "l"),
            Some(&Constant::List(vec![Constant::Int(1), Constant::Int(2)]))
        );
        let o = get(&out, "o").expect("o");
        assert_eq!(get(o, "n"), Some(&Constant::Int(2)));
        assert_eq!(get(o, "m"), Some(&s("new")));
    }

    #[test]
    fn what_painless_rejects_or_throws_is_reported() {
        let ctx = doc(vec![]);
        assert!(matches!(
            run("int x = 'a';", &doc(vec![]), &ctx),
            Err(IngestError::Compile { .. })
        ));
        assert!(matches!(
            run("throw new IllegalArgumentException('no');", &doc(vec![]), &ctx),
            Err(IngestError::Thrown { class, message })
                if class.ends_with("IllegalArgumentException") && message.as_deref() == Some("no")
        ));
    }

    #[test]
    fn a_value_a_document_cannot_hold_is_refused() {
        let out = run("ctx.x = new StringBuilder();", &doc(vec![]), &doc(vec![]));
        assert!(out.is_err(), "{out:?}");
    }

    #[test]
    fn a_condition_answers_a_boolean_over_the_document() {
        let params = doc(vec![("limit", Constant::Int(5))]);
        let c = Condition::compile("ctx.n > params.limit && ctx.s == 'x'", &params).expect("ok");
        let yes = doc(vec![("n", Constant::Int(9)), ("s", s("x"))]);
        let no = doc(vec![("n", Constant::Int(2)), ("s", s("x"))]);
        assert_eq!(c.eval(&yes), Ok(true));
        assert_eq!(c.eval(&no), Ok(false));
        // A second document reuses the program built for the first.
        assert_eq!(c.eval(&yes), Ok(true));
        // Numbers promote as Painless does.
        let promoted = Condition::compile("ctx.n == 1.0", &doc(vec![])).expect("ok");
        assert_eq!(promoted.eval(&doc(vec![("n", Constant::Int(1))])), Ok(true));
        // A statement body with `return` works too.
        let body = Condition::compile(
            "if (ctx.n > 1) { return true; } return false;",
            &doc(vec![]),
        )
        .expect("ok");
        assert_eq!(body.eval(&doc(vec![("n", Constant::Int(2))])), Ok(true));
    }

    #[test]
    fn a_condition_that_is_not_a_boolean_is_refused_when_made() {
        // A typed non-boolean cannot be returned as one; a `def` one fails when it runs.
        assert!(matches!(
            Condition::compile("1 + 1", &doc(vec![])),
            Err(IngestError::Compile { .. })
        ));
        let late = Condition::compile("ctx.n + 1", &doc(vec![])).expect("def result");
        assert!(matches!(
            late.eval(&doc(vec![("n", Constant::Int(1))])),
            Err(IngestError::Thrown { class, .. }) if class.ends_with("ClassCastException")
        ));
        assert!(matches!(
            Condition::compile("ctx.n >", &doc(vec![])),
            Err(IngestError::Compile { .. })
        ));
    }

    #[test]
    fn a_condition_cannot_change_the_document_and_a_throw_is_an_error() {
        let c = Condition::compile("ctx.put('a', 1); return true;", &doc(vec![])).expect("ok");
        assert!(matches!(
            c.eval(&doc(vec![])),
            Err(IngestError::Thrown { class, .. }) if class.ends_with("UnsupportedOperationException")
        ));
        // A field under a missing parent throws; `?.` does not.
        let deep = Condition::compile("ctx.a.b == 1", &doc(vec![])).expect("ok");
        assert!(matches!(
            deep.eval(&doc(vec![])),
            Err(IngestError::Thrown { class, .. }) if class.ends_with("NullPointerException")
        ));
        let safe = Condition::compile("ctx.a?.b == 1", &doc(vec![])).expect("ok");
        assert_eq!(safe.eval(&doc(vec![])), Ok(false));
        // `null == null`, and a missing field compares as null.
        let nulls = Condition::compile("ctx.missing == null", &doc(vec![])).expect("ok");
        assert_eq!(nulls.eval(&doc(vec![])), Ok(true));
    }

    #[test]
    fn a_condition_is_shared_between_threads() {
        let c = std::sync::Arc::new(Condition::compile("ctx.n == 3", &doc(vec![])).expect("ok"));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let c = std::sync::Arc::clone(&c);
                std::thread::spawn(move || c.eval(&doc(vec![("n", Constant::Int(3))])))
            })
            .collect();
        for h in handles {
            assert_eq!(h.join().expect("joined"), Ok(true));
        }
    }

    #[test]
    fn object_arrays_normalize_primitive_values_for_documents() {
        let values = Value::array(
            "java.lang.Object",
            vec![
                Value::Null,
                Value::Bool(true),
                Value::Byte(-2),
                Value::Short(i16::MIN),
                Value::Char(0x03bb),
                Value::Char(0xd800),
                Value::Float(0.5),
            ],
        );
        assert_eq!(
            from_value(&values).unwrap(),
            Constant::List(vec![
                Constant::Null,
                Constant::Bool(true),
                Constant::Int(-2),
                Constant::Int(-32768),
                s("λ"),
                s("\u{fffd}"),
                Constant::Double(0.5)
            ])
        );
    }

    #[test]
    fn nested_non_string_keys_are_rejected_without_stringifying_them() {
        let value = to_value(&doc(vec![(
            "nested",
            Constant::Map(vec![(Constant::Int(1), Constant::Null)]),
        )]));
        let error = from_value(&value).unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot store a value of a map key of java.lang.Integer"
        );
    }

    #[test]
    fn ingest_diagnostics_preserve_the_cause_and_source_location() {
        let mut env = IngestEnv {
            params: Value::Null,
            ctx: Value::Null,
        };
        let unavailable = env.internal("getScore", &[]).unwrap_err();
        assert_eq!(
            thrown(&unavailable),
            IngestError::Thrown {
                class: "java.lang.UnsupportedOperationException".into(),
                message: Some("[getScore] is not available in this context".into())
            }
        );
        assert_eq!(
            thrown(&crate::compile::missing("binding")),
            IngestError::Unsupported("binding".into())
        );
        let error = IngestError::from(Refused::Unsupported("unknown binding".into()));
        assert_eq!(error.to_string(), "unknown binding");
        let error = IngestError::from(Refused::Compile {
            offset: 4,
            message: "invalid type".into(),
        });
        assert_eq!(error.to_string(), "invalid type at offset 4");
        for (message, expected) in [
            (Some("missing".into()), "Exception: missing"),
            (None, "Exception"),
        ] {
            let error = IngestError::Thrown {
                class: "Exception".into(),
                message,
            };
            assert_eq!(error.to_string(), expected);
        }
    }
}
