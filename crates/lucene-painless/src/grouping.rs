//! A context-aware grouping script: Painless source run over a map `ctx`
//! (the grouping field's name and value) that returns the bucket's name, as
//! OpenSearch's `ContextAwareGroupingScript` does.
//!
//! The compiled program is kept per thread by source, so a script is
//! compiled once on each thread that runs it, not once a document.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::check::{check, Served};
use crate::compile::compile;
use crate::front::source;
use crate::ingest::{to_value, IngestError};
use crate::ir::Constant;
use crate::specialize::{specialize, Facts};
use crate::value::Value;
use crate::vm::{Env, Throw, Vm};

/// The front end's context for a grouping script: the ingest bindings, a
/// `String` result.
const GROUPING_CONTEXT: u8 = 15;

/// The scripts a thread keeps compiled, before the cache starts over.
const CACHED_SCRIPTS: usize = 64;

thread_local! {
    static PROGRAMS: RefCell<HashMap<String, Rc<crate::vm::Program>>> =
        RefCell::new(HashMap::new());
}

/// The context's own method: `getCtx`.
struct GroupingEnv {
    ctx: Value,
}

impl Env for GroupingEnv {
    fn internal(&mut self, name: &str, _args: &[Value]) -> Result<Value, Throw> {
        match name {
            "getCtx" => Ok(self.ctx.clone()),
            _ => Err(Throw::unsupported(format!(
                "[{name}] is not available in this context"
            ))),
        }
    }
}

fn compiled(source_text: &str) -> Result<Rc<crate::vm::Program>, IngestError> {
    if let Some(hit) = PROGRAMS.with(|c| c.borrow().get(source_text).cloned()) {
        return Ok(hit);
    }
    let script = source::compile(source_text, GROUPING_CONTEXT)?;
    let mut program = compile(&script).map_err(|e| IngestError::Unsupported(e.to_string()))?;
    specialize(
        &mut program,
        &Facts {
            params: None,
            fields: &[],
        },
    );
    check(
        &script,
        &program,
        &Served {
            fields: &[],
            unmapped: &[],
            internals: &["getCtx"],
        },
    )
    .map_err(|r| IngestError::Refused(r.0))?;
    let program = Rc::new(program);
    PROGRAMS.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= CACHED_SCRIPTS {
            cache.clear();
        }
        cache.insert(source_text.to_owned(), Rc::clone(&program));
    });
    Ok(program)
}

/// Runs `source` over `ctx` (a map) and returns the string it evaluates to.
///
/// # Errors
/// [`IngestError`] for source Painless rejects, one this runtime does not
/// serve or cannot run as Painless does, an exception the script throws, or a
/// result that is not a string.
pub fn bucket(source_text: &str, ctx: &Constant) -> Result<String, IngestError> {
    let program = compiled(source_text)?;
    let mut env = GroupingEnv { ctx: to_value(ctx) };
    let out = Vm::new(program, &mut env).execute(&[]).map_err(|t| {
        if t.class() == crate::api::UNSUPPORTED {
            IngestError::Unsupported(t.message().unwrap_or_default())
        } else {
            IngestError::Thrown {
                class: t.class(),
                message: t.message(),
            }
        }
    })?;
    match out {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(IngestError::Unstorable(other.class_name())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(value: Constant) -> Constant {
        Constant::Map(vec![(Constant::Str("value".into()), value)])
    }

    // OpenSearch's ContextAwareGroupingScriptTests.
    #[test]
    fn a_string_expression_is_the_bucket() {
        let out = bucket(
            "ctx.value + \"-context-aware\"",
            &ctx(Constant::Str("value".into())),
        );
        assert_eq!(out.as_deref(), Ok("value-context-aware"));
    }

    #[test]
    fn a_number_is_bucketed_by_a_string_of_its_quotient() {
        let out = bucket("String.valueOf(ctx.value / 100)", &ctx(Constant::Int(200)));
        assert_eq!(out.as_deref(), Ok("2"));
    }

    #[test]
    fn a_script_runs_again_from_the_cache() {
        for n in [100, 250, 399] {
            let out = bucket("String.valueOf(ctx.value / 100)", &ctx(Constant::Int(n)));
            assert_eq!(
                out.as_deref(),
                Ok(["1", "2", "3"][usize::try_from(n / 100 - 1).unwrap()])
            );
        }
        assert!(PROGRAMS.with(|c| c.borrow().contains_key("String.valueOf(ctx.value / 100)")));
    }

    #[test]
    fn a_result_that_is_not_a_string_is_refused_as_painless_refuses_it() {
        let out = bucket("ctx.value", &ctx(Constant::Int(1)));
        assert!(
            matches!(&out, Err(IngestError::Thrown { class, .. }) if class == "java.lang.ClassCastException"),
            "{out:?}"
        );
    }

    #[test]
    fn a_script_that_throws_or_does_not_compile_is_an_error() {
        assert!(matches!(
            bucket(
                "throw new IllegalStateException('no')",
                &ctx(Constant::Int(1))
            ),
            Err(IngestError::Thrown { .. })
        ));
        assert!(matches!(
            bucket("ctx.value +", &ctx(Constant::Int(1))),
            Err(IngestError::Compile { .. })
        ));
    }

    #[test]
    fn evicted_program_is_recompiled_on_demand() {
        let source = "'first'";
        let first = compiled(source).unwrap();
        assert!(Rc::ptr_eq(&first, &compiled(source).unwrap()));
        for n in 0..CACHED_SCRIPTS {
            compiled(&format!("'bucket{n}'")).unwrap();
        }
        assert!(!Rc::ptr_eq(&first, &compiled(source).unwrap()));
        assert_eq!(
            bucket(source, &Constant::Map(vec![])).as_deref(),
            Ok("first")
        );
    }

    #[test]
    fn grouping_rejects_score_bindings() {
        let mut env = GroupingEnv { ctx: Value::Null };
        let error = env.internal("getScore", &[]).unwrap_err();
        assert_eq!(error.class(), "java.lang.UnsupportedOperationException");
        assert!(error.message().unwrap().contains("getScore"));
    }
}
