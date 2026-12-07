//! Compile-time validation for division of primitive numeric constants.

use crate::compile::{cast_op, constant};
use crate::def;
use crate::ir::{Constant, Node};
use crate::types::{as_i64, prim};
use crate::value::Value;
use crate::vm::BinOp;

pub(super) fn divides_by_zero(op: &str, ty: &str, left: &Node, right: &Node) -> bool {
    if !matches!(op, "DIV" | "REM") || !matches!(ty, "int" | "long") {
        return false;
    }
    // The source parser also bounds expression depth. This bounds the amount
    // of constant-expression work done for a single division.
    let mut remaining = 64;
    value(right, &mut remaining).and_then(|v| as_i64(&v)) == Some(0)
        && value(left, &mut remaining).is_some()
}

fn value(node: &Node, remaining: &mut usize) -> Option<Value> {
    *remaining = remaining.checked_sub(1)?;
    match node {
        Node::Constant { value, .. }
            if matches!(
                value,
                Constant::Byte(_)
                    | Constant::Short(_)
                    | Constant::Char(_)
                    | Constant::Int(_)
                    | Constant::Long(_)
                    | Constant::Float(_)
                    | Constant::Double(_)
            ) =>
        {
            constant(value).ok()
        }
        Node::Cast {
            cast: Some(cast),
            child,
            ..
        } => def::cast(&value(child, remaining)?, &cast_op(cast)?).ok(),
        Node::BinaryMath {
            op,
            binary_ty,
            left,
            right,
            ..
        } => {
            let op = BinOp::parse(op)?;
            let primitive = prim(binary_ty)?;
            let left = value(left, remaining)?;
            let right = value(right, remaining)?;
            def::arith(op, primitive, &left, &right).ok()
        }
        _ => None,
    }
}
