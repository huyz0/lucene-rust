//! Syntax index for check-algorithms.py. Read source paths on stdin and
//! emit tab-separated declarations and control flow with byte ranges.
use std::io::{self, BufRead, Write};
use tree_sitter::{Node, Parser};

fn field<'a>(node: Node<'a>, key: &str, src: &'a [u8]) -> Option<&'a str> {
    node.child_by_field_name(key)?.utf8_text(src).ok()
}

fn emit(
    node: Node,
    tag: &str,
    scope: &str,
    label: &str,
    out: &mut impl Write,
) -> io::Result<String> {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let symbol = if scope.is_empty() {
        label
    } else {
        format!("{scope}::{label}")
    };
    writeln!(
        out,
        "{tag}\t{symbol}\t{}\t{}\t{}\t{}",
        node.start_position().row + 1,
        node.end_position().row + 1,
        node.start_byte(),
        node.end_byte()
    )?;
    Ok(symbol)
}

fn visit(node: Node, src: &[u8], scope: &str, out: &mut impl Write) -> io::Result<()> {
    let kind = node.kind();
    let name = field(node, "name", src).unwrap_or("?");
    let mut owner = scope.to_owned();
    let tag = match kind {
        "class_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "interface_declaration"
        | "annotation_type_declaration"
        | "struct_item"
        | "enum_item"
        | "union_item"
        | "trait_item"
        | "mod_item"
        | "type_item" => "type",
        "impl_item" => "impl",
        "enum_variant" => "variant",
        "method_declaration"
        | "annotation_type_element_declaration"
        | "constructor_declaration"
        | "compact_constructor_declaration"
        | "function_item"
        | "function_signature_item" => "method",
        "lambda_expression" | "closure_expression" => "lambda",
        "const_item" | "static_item" | "field_declaration" | "constant_declaration" => "field",
        "macro_definition" | "macro_invocation" => "macro",
        "if_expression"
        | "if_statement"
        | "match_arm"
        | "switch_label"
        | "ternary_expression"
        | "for_statement"
        | "enhanced_for_statement"
        | "while_statement"
        | "do_statement"
        | "while_expression"
        | "loop_expression"
        | "for_expression"
        | "catch_clause"
        | "try_expression"
        | "else_clause" => "branch",
        "let_declaration" if node.child_by_field_name("alternative").is_some() => "branch",
        "binary_expression" if matches!(field(node, "operator", src), Some("&&" | "||")) => {
            "branch"
        }
        "ERROR" => "error",
        _ if node.is_missing() => "error",
        _ => "",
    };
    if tag == "field" && name == "?" {
        // Java shares modifiers and type across declarators. Each name is
        // independently addressable and fingerprints the entire declaration.
        let mut cursor = node.walk();
        for decl in node.children_by_field_name("declarator", &mut cursor) {
            emit(
                node,
                tag,
                scope,
                field(decl, "name", src).unwrap_or("?"),
                out,
            )?;
        }
    } else if !tag.is_empty() {
        let label = match tag {
            "impl" => {
                let ty = field(node, "type", src).unwrap_or("?");
                match field(node, "trait", src) {
                    Some(tr) => format!("{ty} as {tr}"),
                    None => ty.to_owned(),
                }
            }
            "method" | "type" | "field" | "variant" => name.to_owned(),
            "macro" => field(node, "macro", src).unwrap_or(name).to_owned(),
            _ => kind.to_owned(),
        };
        let symbol = emit(node, tag, scope, &label, out)?;
        if matches!(tag, "type" | "impl" | "method") {
            owner = symbol;
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.is_named() || child.is_missing() {
            visit(child, src, &owner, out)?;
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut java = Parser::new();
    java.set_language(&tree_sitter_java::LANGUAGE.into())
        .unwrap();
    let mut rust = Parser::new();
    rust.set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let path = line?;
        let src = std::fs::read(&path)?;
        let parser = if path.ends_with(".java") {
            &mut java
        } else {
            &mut rust
        };
        let tree = parser.parse(&src, None).expect("parser cancelled");
        writeln!(out, "file\t{path}\t{}", tree.root_node().has_error())?;
        visit(tree.root_node(), &src, "", &mut out)?;
    }
    Ok(())
}
