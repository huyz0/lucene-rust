//! The `painless_test` context of `_scripts/painless/_execute`: a script that
//! reads `params` alone and returns any value, answered as the text
//! `String.valueOf` gives it.

use std::rc::Rc;

use crate::check::{check, Served};
use crate::compile::{compile, constant};
use crate::front::source;
use crate::ingest::IngestError;
use crate::ir::Constant;
use crate::specialize::{specialize, Facts};
use crate::value::Value;
use crate::vm::{Env, Throw, Vm};

struct TestEnv {
    params: Value,
}

impl Env for TestEnv {
    fn internal(&mut self, name: &str, _args: &[Value]) -> Result<Value, Throw> {
        match name {
            "getParams" => Ok(self.params.clone()),
            _ => Err(Throw::unsupported(format!(
                "[{name}] is not available in this context"
            ))),
        }
    }
}

/// Runs `source` with `params` and returns what it returns, as text
/// (`Objects.toString`: `null` for no value).
///
/// # Errors
/// [`IngestError`] for source Painless rejects, one this runtime does not
/// serve or cannot run as Painless does, or an exception the script throws.
pub fn evaluate(source: &str, params: &Constant) -> Result<String, IngestError> {
    let script = source::compile(source, 17)?;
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
            internals: &["getParams"],
        },
    )
    .map_err(|r| IngestError::Refused(r.0))?;
    let mut env = TestEnv { params };
    let value = Vm::new(Rc::new(program), &mut env)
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
    Ok(value.java_to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Constant {
        Constant::Map(vec![(Constant::Str("a".into()), Constant::Int(2))])
    }

    #[test]
    fn a_returned_value_is_its_text() {
        assert_eq!(evaluate("params.a + 1", &params()).unwrap(), "3");
        assert_eq!(evaluate("return 1.0 * params.a", &params()).unwrap(), "2.0");
        assert_eq!(evaluate("[1, 'x']", &params()).unwrap(), "[1, x]");
        assert_eq!(evaluate("'hi'", &params()).unwrap(), "hi");
    }

    #[test]
    fn no_value_is_null_and_a_throw_is_an_error() {
        assert_eq!(evaluate("return null", &params()).unwrap(), "null");
        assert!(matches!(
            evaluate("throw new IllegalStateException('no')", &params()),
            Err(IngestError::Thrown { .. })
        ));
        assert!(matches!(
            evaluate("ctx.a", &params()),
            Err(IngestError::Compile { .. })
        ));
    }
}
