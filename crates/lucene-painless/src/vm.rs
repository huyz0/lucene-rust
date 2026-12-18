//! The register program a script compiles to, and its interpreter.
//!
//! Every value an IR node pushes on the JVM stack gets a register, so the
//! program evaluates in the IR's order (Java's left-to-right) without an
//! operand stack. Control flow is structured: a block runs to its end or
//! leaves with a [`Flow`].

use std::rc::Rc;

use crate::object::JObject;
use crate::types::{self, Prim};
use crate::value::Value;

pub type Reg = u32;
pub type Block = Box<[Op]>;

/// A runtime library function: `args[0]` is the receiver for an instance
/// method.
pub type ApiFn = fn(&mut Vm, &[Value]) -> Result<Value, Throw>;

/// A compiled call whose behaviour depends on more than a plain function.
pub type Native = Rc<dyn Fn(&mut Vm, &[Value]) -> Result<Value, Throw>>;

/// A thrown Java exception (or error): the exception object.
#[derive(Debug, Clone)]
pub struct Throw(pub Value);

impl Throw {
    pub fn new(class: &str, message: impl Into<String>) -> Throw {
        Throw(Value::object(JException {
            class: class.into(),
            message: Some(message.into()),
            cause: None,
            at: None,
        }))
    }

    pub fn no_message(class: &str) -> Throw {
        Throw(Value::object(JException {
            class: class.into(),
            message: None,
            cause: None,
            at: None,
        }))
    }

    pub fn npe(message: impl Into<String>) -> Throw {
        Throw::new("java.lang.NullPointerException", message)
    }

    pub fn class_cast(message: impl Into<String>) -> Throw {
        Throw::new("java.lang.ClassCastException", message)
    }

    /// The JVM's `ClassCastException` for a checked cast of a `from` to
    /// `to` (both JVM names), with its module and loader note.
    pub fn cast_failure(from: &str, to: &str) -> Throw {
        let place = |c: &str| {
            if c.starts_with("java.") || c.starts_with('[') {
                "module java.base of loader 'bootstrap'"
            } else {
                "unnamed module of loader 'app'"
            }
        };
        let (pf, pt) = (place(from), place(to));
        let note = if pf == pt {
            format!("{from} and {to} are in {pf}")
        } else {
            format!("{from} is in {pf}; {to} is in {pt}")
        };
        Throw::class_cast(format!(
            "class {from} cannot be cast to class {to} ({note})"
        ))
    }

    pub fn illegal_arg(message: impl Into<String>) -> Throw {
        Throw::new("java.lang.IllegalArgumentException", message)
    }

    pub fn unsupported(message: impl Into<String>) -> Throw {
        Throw::new("java.lang.UnsupportedOperationException", message)
    }

    pub fn index(class: &str, index: i64, len: usize) -> Throw {
        Throw::new(
            class,
            format!("Index {index} out of bounds for length {len}"),
        )
    }

    /// The thrown object's class.
    pub fn class(&self) -> String {
        self.0.class_name()
    }

    /// `getMessage()`, for a native exception.
    pub fn message(&self) -> Option<String> {
        crate::object::downcast::<JException>(&self.0).and_then(|e| e.message.clone())
    }
}

/// A Java exception created by the runtime or by a script's `new`.
#[derive(Debug, Clone)]
pub struct JException {
    pub class: String,
    pub message: Option<String>,
    pub cause: Option<Value>,
    /// Where it was made: Java fills an exception's stack trace when it is
    /// made, so its offset is the constructor call's (or, for the runtime's
    /// own, the failing operation's), wherever it is thrown again. `None`
    /// for a runtime exception no `catch` has taken yet: the VM's
    /// [`Vm::loc`] is still where it was raised.
    pub at: Option<i32>,
}

impl JObject for JException {
    fn class_name(&self) -> &str {
        &self.class
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn instance_of(&self, class: &str) -> bool {
        types::exception_is(&self.class, class)
    }

    fn java_to_string(&self) -> String {
        match &self.message {
            Some(m) => format!("{}: {m}", self.class),
            None => self.class.clone(),
        }
    }

    fn call(
        &self,
        _vm: &mut Vm,
        _this: &Value,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, Throw>> {
        Some(Ok(match (name, args.len()) {
            ("getMessage" | "getLocalizedMessage", 0) => {
                self.message.as_deref().map_or(Value::Null, Value::str)
            }
            ("getCause", 0) => self.cause.clone().unwrap_or_default(),
            ("toString", 0) => Value::string(self.java_to_string()),
            _ => return None,
        }))
    }
}

/// How a block ended.
#[derive(Debug)]
pub enum Flow {
    Normal,
    Break,
    Continue,
    Return(Value),
}

/// Arithmetic on typed operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Mul,
    Div,
    Rem,
    Add,
    Sub,
    Lsh,
    Rsh,
    Ush,
    And,
    Xor,
    Or,
    Find,
    Match,
}

impl BinOp {
    pub fn parse(s: &str) -> Option<BinOp> {
        Some(match s {
            "MUL" => BinOp::Mul,
            "DIV" => BinOp::Div,
            "REM" => BinOp::Rem,
            "ADD" => BinOp::Add,
            "SUB" => BinOp::Sub,
            "LSH" => BinOp::Lsh,
            "RSH" => BinOp::Rsh,
            "USH" => BinOp::Ush,
            "BWAND" => BinOp::And,
            "XOR" => BinOp::Xor,
            "BWOR" => BinOp::Or,
            "FIND" => BinOp::Find,
            "MATCH" => BinOp::Match,
            _ => return None,
        })
    }

    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Lsh => "<<",
            BinOp::Rsh => ">>",
            BinOp::Ush => ">>>",
            BinOp::And => "&",
            BinOp::Xor => "^",
            BinOp::Or => "|",
            BinOp::Find => "=~",
            BinOp::Match => "==~",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    EqR,
    NeR,
    Lt,
    Lte,
    Gt,
    Gte,
}

impl CmpOp {
    pub fn parse(s: &str) -> Option<CmpOp> {
        Some(match s {
            "EQ" => CmpOp::Eq,
            "NE" => CmpOp::Ne,
            "EQR" => CmpOp::EqR,
            "NER" => CmpOp::NeR,
            "LT" => CmpOp::Lt,
            "LTE" => CmpOp::Lte,
            "GT" => CmpOp::Gt,
            "GTE" => CmpOp::Gte,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Plus,
    BwNot,
    Not,
}

/// A conversion a `PainlessCast` performs on a value.
#[derive(Debug, Clone)]
pub enum CastOp {
    /// `char` to a one-character `String`.
    CharToString,
    /// A one-character `String` to `char`.
    StringToChar,
    /// Primitive conversion; `unbox` makes a null throw.
    Prim {
        to: Prim,
        unbox: bool,
    },
    /// `def` to a primitive (`boxed`: to its box class, null passes).
    DefTo {
        to: Prim,
        explicit: bool,
        boxed: bool,
    },
    DefToString {
        explicit: bool,
    },
    /// A reference cast (`checkcast`).
    Check(Rc<str>),
}

/// What a [`Op::Native`] call does, where [`crate::specialize`] can use it.
#[derive(Debug, Clone, Default)]
pub enum Tag {
    #[default]
    None,
    /// One of the script class's own methods (`getParams`, `getDoc`).
    Internal(Rc<str>),
    /// An instance method by name; the receiver is the first argument.
    Call(Rc<str>),
    /// `receiver.name` on a `def` receiver.
    LoadDot(Rc<str>),
    /// A static method of a whitelisted class.
    Static { class: Rc<str>, name: Rc<str> },
    /// `receiver[index]` on a `def` receiver.
    BraceLoad,
    /// A negative index from the end, on a `def` receiver.
    FlipIndex,
    /// A for-each loop's own iteration: `iterator()`, `hasNext()`, `next()`.
    ForEach(&'static str),
}

/// What [`Op::Doc`] reads of a field in the current document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocAccess {
    /// The `ScriptDocValues` view itself.
    Values,
    /// `.value`: the first value, `IllegalStateException` without one.
    Value,
    /// `.size()`, `.length`: how many values.
    Count,
    /// `[i]`, `.get(i)`.
    Get,
    /// A `def` index counted from the end when negative.
    Flip,
}

/// A `catch` clause.
#[derive(Debug)]
pub struct Catch {
    pub class: Rc<str>,
    pub slot: Reg,
    pub body: Block,
}

pub enum Op {
    Const(Reg, Value),
    Move(Reg, Reg),
    /// A library call with a fixed function.
    Api {
        dst: Reg,
        f: ApiFn,
        args: Box<[Reg]>,
        /// What the call is, for [`crate::specialize`].
        tag: Tag,
    },
    /// A library call with captured state.
    Native {
        dst: Reg,
        f: Native,
        args: Box<[Reg]>,
        /// What the call is, for [`crate::specialize`].
        tag: Tag,
    },
    /// A document field read through [`Env::doc_at`].
    Doc {
        dst: Reg,
        field: u32,
        access: DocAccess,
        /// `Get`'s index register.
        index: Reg,
    },
    /// A call of one of the script's functions.
    Local {
        dst: Reg,
        func: u32,
        args: Box<[Reg]>,
    },
    /// Arithmetic on primitives of the given promoted type.
    Arith {
        dst: Reg,
        op: BinOp,
        ty: Prim,
        a: Reg,
        b: Reg,
    },
    /// `def` arithmetic; `cast` is the call site's conversion of the result.
    DefArith {
        dst: Reg,
        op: BinOp,
        a: Reg,
        b: Reg,
        flags: i32,
        ret: Option<Rc<str>>,
    },
    Cmp {
        dst: Reg,
        op: CmpOp,
        ty: Option<Prim>,
        def: bool,
        a: Reg,
        b: Reg,
    },
    Unary {
        dst: Reg,
        op: UnOp,
        ty: Option<Prim>,
        src: Reg,
        ret: Option<Rc<str>>,
        explicit: bool,
    },
    Cast {
        dst: Reg,
        src: Reg,
        cast: CastOp,
    },
    InstanceOf {
        dst: Reg,
        src: Reg,
        class: Rc<str>,
    },
    Concat {
        dst: Reg,
        args: Box<[Reg]>,
    },
    If {
        cond: Reg,
        then: Block,
        otherwise: Block,
    },
    IfNull {
        src: Reg,
        then: Block,
        otherwise: Block,
    },
    Loop {
        head: Block,
        body: Block,
        after: Block,
    },
    BreakUnless(Reg),
    Break,
    Continue,
    Return(Option<Reg>),
    Throw(Reg),
    Try {
        body: Block,
        catches: Box<[Catch]>,
    },
    /// One loop iteration against the function's loop counter.
    Count,
    /// The source offset of the code that follows, as the class's line
    /// table has it: where an exception thrown from here on is reported.
    At(i32),
}

impl std::fmt::Debug for Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Op::Const(d, v) => write!(f, "r{d} = {v:?}"),
            Op::Move(d, s) => write!(f, "r{d} = r{s}"),
            Op::Api { dst, args, tag, .. } => write!(f, "r{dst} = api{args:?} {tag:?}"),
            Op::Native { dst, args, tag, .. } => write!(f, "r{dst} = native{args:?} {tag:?}"),
            Op::Doc {
                dst,
                field,
                access,
                index,
            } => write!(f, "r{dst} = doc[{field}].{access:?}(r{index})"),
            Op::Local { dst, func, args } => write!(f, "r{dst} = fn{func}{args:?}"),
            Op::Arith { dst, op, ty, a, b } => write!(f, "r{dst} = r{a} {op:?}.{ty:?} r{b}"),
            Op::DefArith { dst, op, a, b, .. } => write!(f, "r{dst} = r{a} {op:?}.def r{b}"),
            Op::Cmp { dst, op, a, b, .. } => write!(f, "r{dst} = r{a} {op:?} r{b}"),
            Op::Unary { dst, op, src, .. } => write!(f, "r{dst} = {op:?} r{src}"),
            Op::Cast { dst, src, cast } => write!(f, "r{dst} = ({cast:?}) r{src}"),
            Op::InstanceOf { dst, src, class } => write!(f, "r{dst} = r{src} instanceof {class}"),
            Op::Concat { dst, args } => write!(f, "r{dst} = concat{args:?}"),
            Op::If {
                cond,
                then,
                otherwise,
            } => write!(f, "if r{cond} {then:?} else {otherwise:?}"),
            Op::IfNull {
                src,
                then,
                otherwise,
            } => write!(f, "ifnull r{src} {then:?} else {otherwise:?}"),
            Op::Loop { head, body, after } => write!(f, "loop {head:?} {body:?} {after:?}"),
            Op::BreakUnless(r) => write!(f, "break unless r{r}"),
            Op::Break => write!(f, "break"),
            Op::Continue => write!(f, "continue"),
            Op::Return(r) => write!(f, "return {r:?}"),
            Op::Throw(r) => write!(f, "throw r{r}"),
            Op::Try { body, catches } => write!(f, "try {body:?} {catches:?}"),
            Op::Count => write!(f, "count"),
            Op::At(o) => write!(f, "at {o}"),
        }
    }
}

/// A compiled function.
#[derive(Debug)]
pub struct Func {
    pub name: String,
    pub arity: usize,
    pub regs: usize,
    /// Each register's static primitive type, where it has one.
    pub reg_types: Vec<Option<Prim>>,
    pub body: Block,
    pub max_loop_counter: i32,
}

/// A compiled script.
#[derive(Debug, Default)]
pub struct Program {
    pub funcs: Vec<Func>,
    /// The function `execute` compiles to.
    pub entry: u32,
    /// Class bindings: the call sites that keep a bound instance.
    pub binding_sites: usize,
}

/// What a script's context provides: its parameters, the document, the
/// score, and the context's internal methods.
pub trait Env {
    /// Calls one of the script class's own methods (`getParams`, `getDoc`,
    /// `get_score`, `getCtx`).
    fn internal(&mut self, name: &str, args: &[Value]) -> Result<Value, Throw>;

    /// `doc[field]`: the current document's values of `field`, a
    /// [`crate::api::doc::DocValues`]. Not implemented by default: a
    /// context without documents never reaches it.
    fn doc_values(&mut self, field: &str) -> Result<Value, Throw> {
        Err(crate::compile::missing(format!("doc[{field}]")))
    }

    /// Field `field` (by its position in the table the program was
    /// specialised with) of the current document.
    fn doc_at(&mut self, field: usize, access: DocAccess, index: i32) -> Result<Value, Throw> {
        let _ = (access, index);
        Err(crate::compile::missing(format!("doc field {field}")))
    }

    /// [`Env::doc_at`]'s `Value`/`Get` of a `Longs` field.
    fn doc_long(&mut self, field: usize, index: i32) -> Result<i64, Throw> {
        match self.doc_at(field, DocAccess::Get, index)? {
            Value::Long(v) => Ok(v),
            v => Err(crate::compile::missing(format!(
                "doc long {}",
                v.class_name()
            ))),
        }
    }

    /// [`Env::doc_at`]'s `Value`/`Get` of a `Doubles` field.
    fn doc_double(&mut self, field: usize, index: i32) -> Result<f64, Throw> {
        match self.doc_at(field, DocAccess::Get, index)? {
            Value::Double(v) => Ok(v),
            v => Err(crate::compile::missing(format!(
                "doc double {}",
                v.class_name()
            ))),
        }
    }

    /// [`Env::doc_at`]'s `Count`.
    fn doc_count(&mut self, field: usize) -> Result<i32, Throw> {
        crate::api::int_arg(&self.doc_at(field, DocAccess::Count, 0)?)
    }

    /// `get_score()`.
    fn score(&mut self) -> Result<f64, Throw> {
        match self.internal("get_score", &[])? {
            Value::Double(v) => Ok(v),
            v => Err(crate::compile::missing(format!("score {}", v.class_name()))),
        }
    }

    /// `doc.containsKey(field)`: whether the index maps `field`.
    fn doc_contains(&mut self, field: &str) -> Result<bool, Throw> {
        Err(crate::compile::missing(format!("doc.containsKey({field})")))
    }
}

/// An [`Env`] with only `params`.
#[derive(Debug, Default)]
pub struct ParamsEnv {
    pub params: Value,
}

impl Env for ParamsEnv {
    fn internal(&mut self, name: &str, _args: &[Value]) -> Result<Value, Throw> {
        match name {
            "getParams" => Ok(self.params.clone()),
            _ => Err(Throw::unsupported(format!(
                "[{name}] is not available in this context"
            ))),
        }
    }
}

/// Deepest call nesting before a `StackOverflowError`.
const MAX_CALL_DEPTH: u32 = 200;

pub const LOOP_LIMIT_MESSAGE: &str =
    "The maximum number of statements that can be executed in a loop has been reached.";

/// An execution: the program, the context, and per-execution state.
pub struct Vm<'a> {
    pub prog: Rc<Program>,
    pub env: &'a mut dyn Env,
    depth: u32,
    /// Class binding instances by call site.
    pub bindings: Vec<Option<Value>>,
    /// Register files of returned calls, for the next calls to reuse: a
    /// caller running many executions keeps it across them.
    pub pool: Vec<Vec<Value>>,
    /// The source offset of the code running ([`Op::At`]); `-1` before the
    /// first.
    pub loc: i32,
}

/// A call's arguments, copied out of the caller's registers: on the stack
/// for the few arguments nearly every call has.
enum Args {
    Small([Value; 4], usize),
    Big(Vec<Value>),
}

impl std::ops::Deref for Args {
    type Target = [Value];
    fn deref(&self) -> &[Value] {
        match self {
            Args::Small(a, n) => &a[..*n],
            Args::Big(v) => v,
        }
    }
}

struct Frame {
    regs: Vec<Value>,
    counter: i32,
    counting: bool,
}

impl<'a> Vm<'a> {
    pub fn new(prog: Rc<Program>, env: &'a mut dyn Env) -> Self {
        let sites = prog.binding_sites;
        Vm {
            prog,
            env,
            depth: 0,
            bindings: vec![None; sites],
            pool: Vec::new(),
            loc: -1,
        }
    }

    /// Runs the script's `execute` with `args`.
    ///
    /// On an exception a script made, [`Self::loc`] is where it made it:
    /// the offset Painless's `ScriptException` reports.
    pub fn execute(&mut self, args: &[Value]) -> Result<Value, Throw> {
        let entry = self.prog.entry;
        let r = self.call_local(entry, args);
        if let Err(t) = &r {
            if let Some(at) = crate::object::downcast::<JException>(&t.0).and_then(|e| e.at) {
                self.loc = at;
            }
        }
        r
    }

    /// Calls function `func` of the script.
    /// The number of parameters of the script function `func`.
    pub fn function_arity(&self, func: u32) -> usize {
        self.prog.funcs[func as usize].arity
    }

    /// The name of the script function `func`.
    pub fn function_name(&self, func: u32) -> &str {
        &self.prog.funcs[func as usize].name
    }

    pub fn call_local(&mut self, func: u32, args: &[Value]) -> Result<Value, Throw> {
        if self.depth >= MAX_CALL_DEPTH {
            return Err(Throw::no_message("java.lang.StackOverflowError"));
        }
        let prog = self.prog.clone();
        let f = &prog.funcs[func as usize];
        let mut regs = self.pool.pop().unwrap_or_default();
        regs.extend_from_slice(args);
        regs.resize(f.regs.max(args.len()), Value::Null);
        let mut frame = Frame {
            regs,
            counter: f.max_loop_counter,
            counting: f.max_loop_counter > 0,
        };
        if self.depth == 0 {
            crate::arena::begin();
        } else {
            // A call is a statement, so recursion with no loop is counted.
            crate::arena::step(1)?;
            crate::arena::check()?;
        }
        self.depth += 1;
        let r = self.run(&mut frame, &f.body);
        self.depth -= 1;
        let r = match r {
            Ok(flow) if self.depth == 0 => crate::arena::check().map(|()| flow),
            other => other,
        };
        let mut regs = frame.regs;
        regs.clear();
        self.pool.push(regs);
        match r? {
            Flow::Return(v) => Ok(v),
            _ => Ok(Value::Null),
        }
    }

    fn args(frame: &Frame, regs: &[Reg]) -> Args {
        if regs.len() <= 4 {
            let a = std::array::from_fn(|i| match regs.get(i) {
                Some(&r) => frame.regs[r as usize].clone(),
                None => Value::Null,
            });
            Args::Small(a, regs.len())
        } else {
            Args::Big(
                regs.iter()
                    .map(|&r| frame.regs[r as usize].clone())
                    .collect(),
            )
        }
    }

    fn run(&mut self, frame: &mut Frame, ops: &[Op]) -> Result<Flow, Throw> {
        for op in ops {
            match op {
                Op::Const(d, v) => frame.regs[*d as usize] = v.clone(),
                Op::Move(d, s) => frame.regs[*d as usize] = frame.regs[*s as usize].clone(),
                Op::Api { dst, f, args, .. } => {
                    let a = Self::args(frame, args);
                    frame.regs[*dst as usize] = f(self, &a)?;
                    // A value over a limit fails where it was made.
                    crate::arena::check()?;
                }
                Op::Doc {
                    dst,
                    field,
                    access,
                    index,
                } => {
                    let i = match access {
                        DocAccess::Get | DocAccess::Flip => {
                            crate::api::int_arg(&frame.regs[*index as usize])?
                        }
                        _ => 0,
                    };
                    frame.regs[*dst as usize] = self.env.doc_at(*field as usize, *access, i)?;
                }
                Op::Native { dst, f, args, .. } => {
                    let a = Self::args(frame, args);
                    frame.regs[*dst as usize] = f(self, &a)?;
                    crate::arena::check()?;
                }
                Op::Local { dst, func, args } => {
                    let a = Self::args(frame, args);
                    frame.regs[*dst as usize] = self.call_local(*func, &a)?;
                }
                Op::Arith { dst, op, ty, a, b } => {
                    let v = crate::def::arith(
                        *op,
                        *ty,
                        &frame.regs[*a as usize],
                        &frame.regs[*b as usize],
                    )?;
                    if let Value::Str(_) = v {
                        crate::arena::check()?;
                    }
                    frame.regs[*dst as usize] = v;
                }
                Op::DefArith {
                    dst,
                    op,
                    a,
                    b,
                    flags,
                    ret,
                } => {
                    let v = crate::def::def_arith(
                        self,
                        *op,
                        &frame.regs[*a as usize],
                        &frame.regs[*b as usize],
                        *flags,
                        ret.as_deref(),
                    )?;
                    if let Value::Str(_) = v {
                        crate::arena::check()?;
                    }
                    frame.regs[*dst as usize] = v;
                }
                Op::Cmp {
                    dst,
                    op,
                    ty,
                    def,
                    a,
                    b,
                } => {
                    let v = crate::def::compare(
                        *op,
                        *ty,
                        *def,
                        &frame.regs[*a as usize],
                        &frame.regs[*b as usize],
                    )?;
                    frame.regs[*dst as usize] = Value::Bool(v);
                }
                Op::Unary {
                    dst,
                    op,
                    ty,
                    src,
                    ret,
                    explicit,
                } => {
                    let v = crate::def::unary(
                        *op,
                        *ty,
                        &frame.regs[*src as usize],
                        ret.as_deref(),
                        *explicit,
                    )?;
                    frame.regs[*dst as usize] = v;
                }
                Op::Cast { dst, src, cast } => {
                    let v = crate::def::cast(&frame.regs[*src as usize], cast)?;
                    frame.regs[*dst as usize] = v;
                }
                Op::InstanceOf { dst, src, class } => {
                    let v = types::instance_of(&frame.regs[*src as usize], class);
                    frame.regs[*dst as usize] = Value::Bool(v);
                }
                Op::Concat { dst, args } => {
                    let mut s = String::new();
                    for &r in args.iter() {
                        frame.regs[r as usize].write_java(&mut s, 0);
                    }
                    frame.regs[*dst as usize] = Value::string(s);
                    crate::arena::check()?;
                }
                Op::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    let c = matches!(frame.regs[*cond as usize], Value::Bool(true));
                    let flow = self.run(frame, if c { then } else { otherwise })?;
                    if !matches!(flow, Flow::Normal) {
                        return Ok(flow);
                    }
                }
                Op::IfNull {
                    src,
                    then,
                    otherwise,
                } => {
                    let c = frame.regs[*src as usize].is_null();
                    let flow = self.run(frame, if c { then } else { otherwise })?;
                    if !matches!(flow, Flow::Normal) {
                        return Ok(flow);
                    }
                }
                Op::Loop { head, body, after } => loop {
                    match self.run(frame, head)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        r @ Flow::Return(_) => return Ok(r),
                    }
                    match self.run(frame, body)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        r @ Flow::Return(_) => return Ok(r),
                    }
                    match self.run(frame, after)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        r @ Flow::Return(_) => return Ok(r),
                    }
                },
                Op::BreakUnless(r) => {
                    if !matches!(frame.regs[*r as usize], Value::Bool(true)) {
                        return Ok(Flow::Break);
                    }
                }
                Op::Break => return Ok(Flow::Break),
                Op::Continue => return Ok(Flow::Continue),
                Op::Return(r) => {
                    return Ok(Flow::Return(
                        r.map_or(Value::Null, |r| frame.regs[r as usize].clone()),
                    ))
                }
                Op::Throw(r) => {
                    let v = frame.regs[*r as usize].clone();
                    if v.is_null() {
                        return Err(Throw::no_message("java.lang.NullPointerException"));
                    }
                    return Err(Throw(v));
                }
                Op::Try { body, catches } => match self.run(frame, body) {
                    Ok(Flow::Normal) => {}
                    Ok(flow) => return Ok(flow),
                    Err(t) => {
                        let class = t.class();
                        let Some(c) = catches.iter().find(|c| {
                            types::exception_is(&class, &c.class)
                                || types::instance_of(&t.0, &c.class)
                        }) else {
                            return Err(t);
                        };
                        // A runtime exception keeps where it was raised, for
                        // a `throw` of it after the catch.
                        frame.regs[c.slot as usize] =
                            match crate::object::downcast::<JException>(&t.0) {
                                Some(e) if e.at.is_none() => Value::object(JException {
                                    at: Some(self.loc),
                                    ..e.clone()
                                }),
                                _ => t.0,
                            };
                        let flow = self.run(frame, &c.body)?;
                        if !matches!(flow, Flow::Normal) {
                            return Ok(flow);
                        }
                    }
                },
                Op::At(o) => self.loc = *o,
                Op::Count => {
                    crate::arena::check()?;
                    crate::arena::step(1)?;
                    if frame.counting {
                        frame.counter -= 1;
                        if frame.counter <= 0 {
                            return Err(Throw::new(
                                "org.opensearch.painless.PainlessError",
                                LOOP_LIMIT_MESSAGE,
                            ));
                        }
                    }
                }
            }
        }
        Ok(Flow::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Numbers;

    impl Env for Numbers {
        fn internal(&mut self, name: &str, args: &[Value]) -> Result<Value, Throw> {
            assert_eq!(name, "get_score");
            assert!(args.is_empty());
            Ok(Value::Int(1))
        }
        fn doc_at(&mut self, field: usize, access: DocAccess, index: i32) -> Result<Value, Throw> {
            match (field, access, index) {
                (0, DocAccess::Get, 1) => Ok(Value::Long(42)),
                (1, DocAccess::Get, 0) => Ok(Value::Double(-0.5)),
                (0, DocAccess::Count, 0) => Ok(Value::Int(2)),
                _ => Err(Throw::illegal_arg("invalid read")),
            }
        }
    }

    #[test]
    fn numeric_accessors_keep_types_and_indices_and_propagate_missing_values() {
        let mut env = Numbers;
        assert_eq!(env.doc_count(0).unwrap(), 2);
        assert_eq!(env.doc_long(0, 1).unwrap(), 42);
        assert_eq!(env.doc_double(1, 0).unwrap(), -0.5);
        assert_eq!(
            env.doc_long(0, 2).unwrap_err().message().as_deref(),
            Some("invalid read")
        );
        for (err, message) in [
            (env.doc_long(1, 0).unwrap_err(), "doc long java.lang.Double"),
            (
                env.doc_double(0, 1).unwrap_err(),
                "doc double java.lang.Long",
            ),
            (env.score().unwrap_err(), "score java.lang.Integer"),
            (env.doc_contains("x").unwrap_err(), "doc.containsKey(x)"),
            (
                ParamsEnv::default()
                    .doc_at(2, DocAccess::Value, 0)
                    .unwrap_err(),
                "doc field 2",
            ),
        ] {
            assert_eq!(err.class(), crate::api::UNSUPPORTED);
            assert_eq!(err.message().as_deref(), Some(message));
        }
        assert_eq!(
            ParamsEnv::default().score().unwrap_err().class(),
            "java.lang.UnsupportedOperationException"
        );
    }

    #[test]
    fn parsed_operator_symbols_distinguish_pattern_matching_from_search() {
        for (name, symbol) in [
            ("MUL", "*"),
            ("DIV", "/"),
            ("REM", "%"),
            ("ADD", "+"),
            ("SUB", "-"),
            ("FIND", "=~"),
            ("MATCH", "==~"),
        ] {
            assert_eq!(BinOp::parse(name).unwrap().symbol(), symbol);
        }
        assert!(BinOp::parse("EQ").is_none());
        assert!(CmpOp::parse("ADD").is_none());
    }

    #[test]
    fn program_diagnostics_identify_nested_control_flow_and_registers() {
        let source = r#"
            int twice(int x) { return x*2; }
            int i=0;
            try {
                while (i<4) {
                    i++;
                    if (i==1) continue;
                    if (params.value instanceof String) break;
                }
                def n = params.value ?: 2;
                if (i>0) return 'value=' + Math.abs(-twice((int)n));
                throw new IllegalArgumentException('bad');
            } catch (Exception e) { return e.getMessage(); }
        "#;
        let script = crate::front::source::compile(source, 17).unwrap();
        let program = crate::compile::compile(&script).unwrap();
        let listing = format!("{program:?}");
        for op in [
            "loop ",
            "break unless r",
            "continue",
            "ifnull r",
            "instanceof java.lang.String",
            "try ",
            "throw r",
            "return Some",
            " = fn",
            " = concat",
            "Mul.Int",
            "Neg r",
        ] {
            assert!(listing.contains(op), "missing {op} in {listing}");
        }
        let read = Op::Doc {
            dst: 2,
            field: 7,
            access: DocAccess::Get,
            index: 3,
        };
        assert_eq!(format!("{read:?}"), "r2 = doc[7].Get(r3)");
    }
}
