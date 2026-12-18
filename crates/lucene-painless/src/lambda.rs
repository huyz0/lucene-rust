//! Lambdas and method references: a function value a script passes to a
//! `List.sort`, a `Map.computeIfAbsent`, or calls through its interface.

use std::rc::Rc;

use crate::api;
use crate::object::JObject;
use crate::value::Value;
use crate::vm::{Throw, Vm};

/// What a function value calls.
#[derive(Debug, Clone)]
pub enum Target {
    /// One of the script's functions (a lambda body or a user function).
    Local(u32),
    /// A static method `class.name`.
    Static(Rc<str>, Rc<str>),
    /// An instance method: the first argument is the receiver.
    Virtual(Rc<str>),
    /// A constructor.
    Ctor(Rc<str>),
    /// `int[]::new`: the component type.
    NewArray(Rc<str>),
    /// `Type::name` resolved when called: static if the class has a static
    /// method of that arity, otherwise an instance method of the receiver.
    ByName(Rc<str>, Rc<str>),
}

#[derive(Debug, Clone)]
pub struct Lambda {
    pub target: Target,
    pub captures: Vec<Value>,
    /// The functional interface, when the compiler knew it.
    pub iface: Option<Rc<str>>,
    /// The interface method's return type.
    pub ret: Option<Rc<str>>,
}

impl JObject for Lambda {
    fn class_name(&self) -> &str {
        self.iface
            .as_deref()
            .unwrap_or("org.opensearch.painless.Lambda")
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn instance_of(&self, class: &str) -> bool {
        match &self.iface {
            Some(i) => &**i == class || class == "java.lang.Object",
            None => true,
        }
    }

    fn call(
        &self,
        vm: &mut Vm,
        this: &Value,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, Throw>> {
        Some(match name {
            "equals" if args.len() == 1 => Ok(Value::Bool(crate::def::identical(this, &args[0]))),
            "hashCode" if args.is_empty() => Ok(Value::Int(self.java_hash())),
            "toString" if args.is_empty() => Ok(Value::string(self.java_to_string())),
            // Default methods of the functional interfaces.
            "reversed" if args.is_empty() => Ok(api::functional::reversed(this.clone())),
            "thenComparing" if args.len() == 1 => Ok(api::functional::then_comparing(
                this.clone(),
                args[0].clone(),
            )),
            "andThen" if args.len() == 1 => {
                Ok(api::functional::and_then(this.clone(), args[0].clone()))
            }
            "compose" if args.len() == 1 => {
                Ok(api::functional::and_then(args[0].clone(), this.clone()))
            }
            "negate" if args.is_empty() => Ok(api::functional::negate(this.clone())),
            "and" if args.len() == 1 => Ok(api::functional::and(this.clone(), args[0].clone())),
            "or" if args.len() == 1 => Ok(api::functional::or(this.clone(), args[0].clone())),
            // Any other name is the interface's single abstract method.
            _ => invoke_lambda(vm, self, args),
        })
    }
}

/// Calls a function value a library method takes as `interface`'s `method`.
/// A script function the method binds to the wrong number of arguments is
/// refused as Painless refuses it when it binds the reference.
pub fn invoke_as(
    vm: &mut Vm,
    f: &Value,
    interface: &str,
    method: &str,
    args: &[Value],
) -> Result<Value, Throw> {
    check_as(vm, f, interface, method, args.len())?;
    invoke(vm, f, args)
}

/// The refusal for binding `f` as `interface`'s `method` taking `nargs`
/// arguments, when `f` is a script function of another arity.
pub fn check_as(
    vm: &Vm,
    f: &Value,
    interface: &str,
    method: &str,
    nargs: usize,
) -> Result<(), Throw> {
    if let Value::Object(o) = f {
        if let Some(Lambda {
            target: Target::Local(func),
            captures,
            iface: None,
            ..
        }) = o.as_any().downcast_ref::<Lambda>()
        {
            if vm.function_arity(*func) != captures.len() + nargs {
                let name = vm.function_name(*func).to_string();
                let why = if name.contains('$') {
                    " due to an incorrect number of arguments"
                } else {
                    ""
                };
                return Err(Throw::new(
                    "java.lang.IllegalArgumentException",
                    format!(
                        "function reference [this::{name}/{}] matching [{interface}, {method}/{nargs}] not found{why}",
                        captures.len() + nargs,
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Calls a function value with `args`.
pub fn invoke(vm: &mut Vm, f: &Value, args: &[Value]) -> Result<Value, Throw> {
    match f {
        Value::Object(o) => {
            if let Some(l) = o.as_any().downcast_ref::<Lambda>() {
                return invoke_lambda(vm, l, args);
            }
            if let Some(c) = o.as_any().downcast_ref::<api::functional::Composed>() {
                return c.invoke(vm, args);
            }
            Err(Throw::class_cast(format!(
                "{} is not a function",
                o.class_name()
            )))
        }
        Value::Null => Err(Throw::no_message("java.lang.NullPointerException")),
        other => Err(Throw::class_cast(format!(
            "{} is not a function",
            other.class_name()
        ))),
    }
}

fn invoke_lambda(vm: &mut Vm, l: &Lambda, args: &[Value]) -> Result<Value, Throw> {
    let mut all: Vec<Value> = Vec::with_capacity(l.captures.len() + args.len());
    all.extend_from_slice(&l.captures);
    all.extend_from_slice(args);
    let r = match &l.target {
        Target::Local(f) => vm.call_local(*f, &all)?,
        Target::Static(class, name) => match api::static_method(class, name, all.len()) {
            Some(f) => f(vm, &all)?,
            None => {
                return Err(crate::compile::missing(format!(
                    "static method {class}.{name}/{}",
                    all.len()
                )))
            }
        },
        Target::Virtual(name) => {
            let (recv, rest) = all
                .split_first()
                .ok_or_else(|| Throw::illegal_arg("reference without a receiver"))?;
            api::dynamic::call(vm, recv, name, rest)?
        }
        Target::Ctor(class) => match api::constructor(class, all.len()) {
            Some(f) => f(vm, &all)?,
            None => {
                return Err(crate::compile::missing(format!(
                    "constructor {class}/{}",
                    all.len()
                )))
            }
        },
        Target::NewArray(comp) => {
            if all.len() != 1 {
                return Err(crate::compile::missing(format!(
                    "array constructor {comp}/{}",
                    all.len()
                )));
            }
            // Java cannot adapt a constructor's length by narrowing a
            // floating-point or long argument to int.
            if matches!(all[0], Value::Long(_) | Value::Float(_) | Value::Double(_)) {
                return Err(crate::compile::missing(
                    "array constructor requires an int length",
                ));
            }
            api::array::new_dims(comp, &all)?
        }
        Target::ByName(class, name) => {
            if let Some(f) = api::static_method(class, name, all.len()) {
                f(vm, &all)?
            } else if name.as_ref() == "new" {
                match api::constructor(class, all.len()) {
                    Some(f) => f(vm, &all)?,
                    None => {
                        return Err(crate::compile::missing(format!(
                            "constructor {class}/{}",
                            all.len()
                        )))
                    }
                }
            } else {
                let (recv, rest) = all
                    .split_first()
                    .ok_or_else(|| Throw::illegal_arg("reference without a receiver"))?;
                api::dynamic::call(vm, recv, name, rest)?
            }
        }
    };
    Ok(match l.ret.as_deref() {
        Some(ret) => adapt_return(r, ret)?,
        None => r,
    })
}

/// The conversion `LambdaMetafactory` applies to a delegate's result for
/// the interface's return type.
fn adapt_return(v: Value, ret: &str) -> Result<Value, Throw> {
    use crate::types::{convert, prim};
    match prim(ret) {
        Some(p) if !v.is_null() => Ok(convert(&v, p).unwrap_or(v)),
        Some(_) => Err(Throw::no_message("java.lang.NullPointerException")),
        None => Ok(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{ParamsEnv, Program};

    fn reference(target: Target) -> Value {
        Value::object(Lambda {
            target,
            captures: vec![],
            iface: None,
            ret: None,
        })
    }

    #[test]
    fn array_constructor_references_take_exactly_one_length() {
        let mut env = ParamsEnv::default();
        let mut vm = Vm::new(Rc::new(Program::default()), &mut env);
        let ctor = reference(Target::NewArray("java.lang.Double".into()));
        for args in [&[][..], &[Value::Int(1), Value::Int(2)]] {
            assert_eq!(
                invoke(&mut vm, &ctor, args).unwrap_err().class(),
                crate::api::UNSUPPORTED
            );
        }
        for length in [
            Value::Long(1_i64 << 32),
            Value::Double(1.5),
            Value::Float(1.5),
        ] {
            assert_eq!(
                invoke(&mut vm, &ctor, &[length]).unwrap_err().class(),
                crate::api::UNSUPPORTED
            );
        }
        let array = invoke(&mut vm, &ctor, &[Value::Int(2)]).unwrap();
        assert_eq!(array.class_name(), "[Ljava.lang.Double;");
        let Value::Array(a) = array else {
            panic!("expected array")
        };
        assert_eq!(a.borrow().items.len(), 2);
        assert_eq!(
            invoke(&mut vm, &ctor, &[Value::Int(-1)])
                .unwrap_err()
                .class(),
            "java.lang.NegativeArraySizeException"
        );
    }

    #[test]
    fn by_name_references_dispatch_on_actual_arity_and_receiver() {
        let mut env = ParamsEnv::default();
        let mut vm = Vm::new(Rc::new(Program::default()), &mut env);
        let by_name =
            |class: &str, name: &str| reference(Target::ByName(class.into(), name.into()));
        let length = by_name("java.lang.String", "length");
        assert!(matches!(
            invoke(&mut vm, &length, &[Value::str("abc")]),
            Ok(Value::Int(3))
        ));
        assert_eq!(
            invoke(&mut vm, &length, &[])
                .unwrap_err()
                .message()
                .as_deref(),
            Some("reference without a receiver")
        );
        for ctor in [
            by_name("java.util.ArrayList", "new"),
            reference(Target::Ctor("java.util.ArrayList".into())),
        ] {
            assert_eq!(invoke(&mut vm, &ctor, &[]).unwrap().java_to_string(), "[]");
        }
        for bad in [
            by_name("java.lang.Integer", "new"),
            reference(Target::Ctor("java.lang.Integer".into())),
            reference(Target::Static(
                "java.lang.Integer".into(),
                "parseInt".into(),
            )),
        ] {
            let error = invoke(&mut vm, &bad, &[]).unwrap_err();
            assert_eq!(error.class(), crate::api::UNSUPPORTED);
            assert!(error.message().unwrap().ends_with("/0"));
        }
        let object = Throw::illegal_arg("not callable").0;
        assert_eq!(
            invoke(&mut vm, &object, &[]).unwrap_err().class(),
            "java.lang.ClassCastException"
        );
        assert_eq!(
            adapt_return(Value::Null, "int").unwrap_err().class(),
            "java.lang.NullPointerException"
        );
    }

    #[test]
    fn default_function_methods_apply_arguments_in_the_requested_order() {
        let mut env = ParamsEnv::default();
        let mut vm = Vm::new(Rc::new(Program::default()), &mut env);
        let length = Lambda {
            target: Target::Virtual("length".into()),
            captures: vec![],
            iface: Some("java.util.function.Function".into()),
            ret: None,
        };
        assert!(length.instance_of("java.util.function.Function"));
        assert!(length.instance_of("java.lang.Object"));
        assert!(!length.instance_of("java.util.Comparator"));
        let this = Value::object(length.clone());
        let trim = reference(Target::Virtual("trim".into()));
        let to_string = reference(Target::Virtual("toString".into()));
        let composed = length
            .call(&mut vm, &this, "compose", &[trim])
            .unwrap()
            .unwrap();
        let after = length
            .call(&mut vm, &this, "andThen", &[to_string])
            .unwrap()
            .unwrap();
        let args = [Value::str(" abc ")];
        assert!(matches!(
            invoke(&mut vm, &composed, &args),
            Ok(Value::Int(3))
        ));
        assert!(matches!(invoke(&mut vm, &after, &args), Ok(Value::Str(v)) if &*v == "5"));
    }

    #[test]
    fn comparator_chaining_uses_case_only_as_a_tie_breaker() {
        let mut env = ParamsEnv::default();
        let mut vm = Vm::new(Rc::new(Program::default()), &mut env);
        let primary = Lambda {
            target: Target::Virtual("compareToIgnoreCase".into()),
            captures: vec![],
            iface: None,
            ret: None,
        };
        assert!(primary.instance_of("java.util.Comparator"));
        let secondary = reference(Target::Virtual("compareTo".into()));
        let comparator = primary
            .call(
                &mut vm,
                &Value::object(primary.clone()),
                "thenComparing",
                &[secondary],
            )
            .unwrap()
            .unwrap();
        for (left, right, order) in [("a", "B", -1), ("a", "A", 1), ("a", "a", 0)] {
            let result =
                invoke(&mut vm, &comparator, &[Value::str(left), Value::str(right)]).unwrap();
            assert!(matches!(result, Value::Int(n) if n == order));
        }
    }
}
