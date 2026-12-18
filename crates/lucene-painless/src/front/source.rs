//! Script source to the IR a node runs: what an engine does with the source
//! of a `script` it is given, and which document fields that script reads.

use crate::front::{
    analyze_returning, parse, Binding, Limits, Refusal, AGG, DOC, INGEST, METRIC_MAP,
    METRIC_REDUCE, METRIC_STATE, PARAMS, SCORE,
};
use crate::ir::{Member, Node, Script};

/// Why source is not a script this runtime runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Painless would reject it: the message and where.
    Compile { offset: usize, message: String },
    /// A construct the front end does not lower yet.
    Unsupported(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Compile { offset, message } => write!(f, "{message} at offset {offset}"),
            Refused::Unsupported(what) => write!(f, "unsupported: {what}"),
        }
    }
}

/// The variables a script of engine context `context` reads (`0` and `1`
/// score, `2` filter, `3` and `4` number sort, `5` aggregation, `6`
/// `terms_set`, `10` an ingest script processor, `16` an ingest condition (`if`, read as a boolean), `15` a context-aware grouping script, `11` to `14` a `scripted_metric`'s map, init, combine and reduce, `17` the `_scripts/painless/_execute` default context, `params` only and any value returned); `None` for a context the front end does not serve.
pub fn bindings(context: u8) -> Option<&'static [Binding]> {
    Some(match context {
        0 | 1 | 4 => SCORE,
        2 | 3 | 6 => DOC,
        5 => AGG,
        10 | 15 | 16 => INGEST,
        11 => METRIC_MAP,
        12 | 13 => METRIC_STATE,
        14 => METRIC_REDUCE,
        17 => PARAMS,
        _ => return None,
    })
}

/// Lowers `source` as a script of engine context `context`.
///
/// # Errors
/// [`Refused`] when it does not parse, Painless would reject it, or it uses
/// something not served yet.
pub fn compile(source: &str, context: u8) -> Result<Script, Refused> {
    let bindings = bindings(context)
        .ok_or_else(|| Refused::Unsupported(format!("script context {context}")))?;
    let ast = parse(source, &Limits::default()).map_err(|e| Refused::Compile {
        offset: e.offset,
        message: e.message,
    })?;
    // The type `execute` returns: a score or a sort key is a `double`, a
    // filter a `boolean`.
    let ret = match context {
        0 | 1 | 3 | 4 => "double",
        2 | 16 => "boolean",
        10..=12 => "void",
        15 => "java.lang.String",
        _ => crate::types::DEF,
    };
    let script = analyze_returning(&ast, bindings, ret).map_err(|r| match r {
        Refusal::Compile { offset, message } => Refused::Compile {
            offset: offset as usize,
            message,
        },
        Refusal::Unsupported(what) => Refused::Unsupported(what),
    })?;
    let mut nodes = 0usize;
    for f in &script.functions {
        any_node(&f.body, &mut |_| nodes += 1);
    }
    let max = crate::arena::ir_nodes();
    if nodes > max {
        return Err(Refused::Compile {
            offset: 0,
            message: format!("the script has {nodes} operations, over the limit of {max}"),
        });
    }
    Ok(script)
}

/// The fields the script reads through a constant name (`doc['f']`,
/// `doc.get('f')`, `doc.containsKey('f')`), in the order it first reads them.
pub fn doc_fields(script: &Script) -> Vec<String> {
    let mut out = Vec::new();
    for f in &script.functions {
        fields(&f.body, &mut out);
    }
    out
}

/// Whether the script reads `_score`.
pub fn reads_score(script: &Script) -> bool {
    let mut found = false;
    for f in &script.functions {
        any_node(&f.body, &mut |n| {
            if let Node::InvokeCallMember {
                member: Member::Local { name, internal, .. },
                ..
            } = n
            {
                found |= *internal && name == "get_score";
            }
        });
    }
    found
}

fn is_doc(n: &Node) -> bool {
    match n {
        Node::At(_, _, c) => is_doc(c),
        Node::InvokeCallMember {
            member: Member::Local { name, internal, .. },
            ..
        } => *internal && name == "getDoc",
        _ => false,
    }
}

fn key(n: &Node) -> Option<&str> {
    match n {
        Node::At(_, _, c) => key(c),
        Node::Constant {
            value: crate::ir::Constant::Str(s),
            ..
        } => Some(s),
        _ => None,
    }
}

fn fields(n: &Node, out: &mut Vec<String>) {
    any_node(n, &mut |n| {
        let Node::BinaryImpl { left, right, .. } = n else {
            return;
        };
        let name = match (&**left, &**right) {
            // `doc['f']`: the document, then the key, then the map shortcut.
            (
                Node::BinaryImpl {
                    left: d, right: k, ..
                },
                Node::LoadMapShortcut { .. },
            ) if is_doc(d) => key(k),
            // `doc.get('f')` and `doc.containsKey('f')`.
            (d, Node::InvokeCall { method, args, .. })
                if is_doc(d)
                    && method
                        .as_ref()
                        .is_some_and(|m| matches!(m.name.as_str(), "get" | "containsKey")) =>
            {
                args.first().and_then(key)
            }
            _ => None,
        };
        if let Some(name) = name {
            if !out.iter().any(|o| o == name) {
                out.push(name.to_string());
            }
        }
    });
}

/// Calls `f` on `n` and every node under it, parents first.
fn any_node(n: &Node, f: &mut dyn FnMut(&Node)) {
    use Node::*;
    f(n);
    let mut each = |c: &Node| any_node(c, f);
    match n {
        At(_, _, c) | StatementExpression(c) | Throw(c) => each(c),
        Block(v) | DeclarationBlock(v) | StringConcat { args: v, .. } => v.iter().for_each(each),
        Declaration { init: c, .. } | While { cond: c, .. } | DoWhile { cond: c, .. } => {
            if let Some(c) = c {
                each(c)
            }
            if let While { body: Some(b), .. } | DoWhile { body: Some(b), .. } = n {
                each(b)
            }
        }
        Return(c) => {
            if let Some(c) = c {
                each(c)
            }
        }
        If { cond, then } => {
            each(cond);
            each(then);
        }
        IfElse {
            cond,
            then,
            otherwise,
        } => {
            each(cond);
            each(then);
            each(otherwise);
        }
        For {
            init,
            cond,
            after,
            body,
            ..
        } => {
            for c in [init, cond, after, body].into_iter().flatten() {
                each(c)
            }
        }
        ForEachArray { iterable, body, .. } | ForEachIterable { iterable, body, .. } => {
            each(iterable);
            if let Some(b) = body {
                each(b)
            }
        }
        Try { body, catches } => {
            each(body);
            catches.iter().for_each(each);
        }
        Catch { body, .. } => {
            if let Some(b) = body {
                each(b)
            }
        }
        BinaryImpl { left, right, .. }
        | BinaryMath { left, right, .. }
        | Boolean { left, right, .. }
        | Comparison { left, right, .. }
        | Elvis { left, right, .. } => {
            each(left);
            each(right);
        }
        Conditional {
            cond, left, right, ..
        } => {
            each(cond);
            each(left);
            each(right);
        }
        Cast { child, .. }
        | Instanceof { child, .. }
        | StoreVariable { child, .. }
        | UnaryMath { child, .. }
        | Dup { child, .. }
        | FlipArrayIndex { child, .. }
        | FlipCollectionIndex { child, .. }
        | FlipDefIndex { child, .. }
        | StoreBrace { child, .. }
        | StoreBraceDef { child, .. }
        | StoreFieldMember { child, .. }
        | StoreDotDef { child, .. }
        | StoreDot { child, .. }
        | StoreDotShortcut { child, .. }
        | StoreListShortcut { child, .. }
        | StoreMapShortcut { child, .. }
        | NullSafeSub { child, .. } => each(child),
        InvokeCall { args, .. }
        | InvokeCallDef { args, .. }
        | InvokeCallMember { args, .. }
        | ListInit { args, .. }
        | NewArray { args, .. }
        | NewObject { args, .. } => args.iter().for_each(each),
        MapInit { keys, values, .. } => {
            keys.iter().for_each(&mut each);
            values.iter().for_each(each);
        }
        Break
        | Continue
        | Constant { .. }
        | Null { .. }
        | LoadVariable { .. }
        | LoadBrace { .. }
        | LoadBraceDef { .. }
        | LoadDotArrayLength { .. }
        | LoadDotDef { .. }
        | LoadDot { .. }
        | LoadDotShortcut { .. }
        | LoadListShortcut { .. }
        | LoadMapShortcut { .. }
        | Static { .. }
        | LoadFieldMember { .. }
        | TypedInterfaceReference { .. }
        | DefInterfaceReference { .. }
        | TypedCaptureReference { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lower(src: &str) -> Script {
        compile(src, 1).unwrap_or_else(|e| panic!("{src}: {e}"))
    }

    #[test]
    fn the_fields_a_script_reads_by_constant_name() {
        let s = lower(
            "double a = doc['price'].value; if (doc.containsKey('qty')) { a += doc.get('qty').value; } a + doc['price'].value + params.x",
        );
        assert_eq!(doc_fields(&s), ["price", "qty"]);
        assert!(doc_fields(&lower("params.x + 1")).is_empty());
    }

    #[test]
    fn a_script_reads_the_score_or_does_not() {
        assert!(reads_score(&lower("_score * 2")));
        assert!(!reads_score(&lower("doc['f'].value")));
    }

    #[test]
    fn what_a_script_returns_is_cast_to_its_contexts_type() {
        // A filter returns a boolean, a score or a sort key a double.
        assert!(compile("doc['f'].value > 1", 2).is_ok());
        assert!(compile("1 + 1", 2).is_err());
        assert!(compile("return 'a';", 2).is_err());
        assert!(compile("doc['f'].value", 0).is_ok());
        assert!(compile("return 'a';", 0).is_err());
        assert!(compile("return true;", 3).is_err());
        // `def` casts at run time; an aggregation's script returns any object.
        assert!(compile("params.x", 2).is_ok());
        let r = compile("return 'a';", 5);
        assert!(r.is_ok(), "{r:?}");
    }

    #[test]
    fn a_context_without_bindings_or_a_bad_script_is_refused() {
        assert!(matches!(compile("1", 7), Err(Refused::Unsupported(_))));
        assert!(matches!(compile("1 +", 1), Err(Refused::Compile { .. })));
        assert!(matches!(
            compile("int x = 'a';", 1),
            Err(Refused::Compile { .. })
        ));
        // `_score` is not a variable of a filter.
        assert!(compile("_score", 2).is_err());
    }

    #[test]
    fn field_discovery_visits_control_flow_and_collection_updates_without_guessing_dynamic_keys() {
        let script = lower(
            r#"
            def x=0;
            while (doc['cond'].value) { x=doc['loop'].value; break; }
            if (doc['test'].value) { x=doc['yes'].value; } else { x=doc['no'].value; }
            try { x=doc['attempt'].value; } catch (Exception e) { x=doc['fallback'].value; }
            Map m=[doc['key'].value:doc['entry'].value];
            List l=[0]; l[0]=doc['list'].value;
            double[] a=new double[1]; a[0]=doc['array'].value;
            def d=l; d[0]=doc['dynamic'].value;
            for (v in l) { x+=doc['each'].value; }
            if (params.x instanceof String) { x+=doc[params.x].value; }
            return x + _score;
        "#,
        );
        assert_eq!(
            doc_fields(&script),
            [
                "cond", "loop", "test", "yes", "no", "attempt", "fallback", "key", "entry", "list",
                "array", "dynamic", "each"
            ]
        );
        assert!(reads_score(&script));
    }

    #[test]
    fn refusal_text_distinguishes_invalid_source_from_unavailable_features() {
        let error = compile("return 1;", 99).unwrap_err();
        assert_eq!(error.to_string(), "unsupported: script context 99");
        let error = compile("int n = 1; n.bad = 2;", 17).unwrap_err();
        assert!(error.to_string().starts_with("unsupported: assignment"));
        let error = compile("return 'text';", 1).unwrap_err();
        let Refused::Compile { message, offset } = &error else {
            panic!("{error}")
        };
        assert_eq!(error.to_string(), format!("{message} at offset {offset}"));
    }
}
