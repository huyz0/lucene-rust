//! The front end's site table against Painless's own: for each corpus
//! script the front end lowers, the members it resolves by name, and
//! Painless's answer for each native class, are the ones the Java front
//! end wrote.
//!
//! `PAINLESS_FRONT_VERBOSE=1` prints each script whose table differs.

use lucene_painless::check::{check, Served};
use lucene_painless::compile::compile;
use lucene_painless::front::{analyze, parse, Limits};
use lucene_painless::ir::{decode, Script, Site};
use lucene_painless::jmap::{JMap, Order};
use lucene_painless::specialize::{specialize, Facts};
use lucene_painless::value::{MapKind, Value};

use crate::common;
use common::{corpus, executions};

/// The scripts whose site tables matched when this floor was last raised;
/// it only goes up.
const MIN_EQUAL: usize = 4963;

/// Whether the check passes `script` as a script with no fields.
fn verdict(script: &Script) -> Option<bool> {
    let mut prog = compile(script).ok()?;
    let params = Value::map(MapKind::HashMap, JMap::new(Order::Hash));
    specialize(
        &mut prog,
        &Facts {
            params: Some(&params),
            fields: &[],
        },
    );
    Some(
        check(
            script,
            &prog,
            &Served {
                fields: &[],
                unmapped: &[],
                internals: &["getParams"],
            },
        )
        .is_ok(),
    )
}

fn key(s: &Site) -> String {
    let bits = |v: &[bool]| {
        v.iter()
            .map(|b| if *b { '1' } else { '0' })
            .collect::<String>()
    };
    format!(
        "{:?} {} /{} on {} admits {} resolves {}",
        s.kind,
        s.name,
        s.arity,
        s.receiver,
        bits(&s.admits),
        bits(&s.resolves)
    )
}

fn site_difference(java: &Script, rust: &Script) -> Option<String> {
    // The bit positions must name the same classes on both sides.
    if java.classes != rust.classes {
        return Some(format!(
            "class tables: {:?} != {:?}",
            java.classes, rust.classes
        ));
    }
    let mut a: Vec<String> = java.sites.iter().map(key).collect();
    let mut b: Vec<String> = rust.sites.iter().map(key).collect();
    a.sort();
    b.sort();
    // A reference cast Painless adds between two static types the front
    // end leaves out has no member to resolve.
    a.retain(|x| !x.starts_with("InstanceOf") || b.contains(x));
    if a == b {
        return None;
    }
    // Include multiplicity: a repeated site may appear in both tables.
    let index = a
        .iter()
        .zip(&b)
        .position(|(j, r)| j != r)
        .unwrap_or(a.len().min(b.len()));
    Some(format!(
        "site {index}: Java {:?}, Rust {:?}",
        a.get(index),
        b.get(index)
    ))
}

#[test]
fn equal_site_counts_do_not_hide_reordered_classes_or_changed_resolutions() {
    let java = executions(&corpus())
        .map(|(_, _, blob)| decode(blob).unwrap())
        .find(|s| {
            s.sites.iter().any(|site| {
                !site.resolves.is_empty() && site.kind != lucene_painless::ir::SiteKind::InstanceOf
            })
        })
        .unwrap();
    let mut rust = java.clone();
    rust.classes.hash ^= 1;
    assert!(site_difference(&java, &rust)
        .unwrap()
        .contains("class tables"));
    rust.classes = java.classes;
    let site = rust
        .sites
        .iter_mut()
        .find(|s| !s.resolves.is_empty() && s.kind != lucene_painless::ir::SiteKind::InstanceOf)
        .unwrap();
    site.resolves[0] = !site.resolves[0];
    assert!(site_difference(&java, &rust).unwrap().contains("site "));
    let mut doubled = java.clone();
    doubled.sites.extend(java.sites.clone());
    assert!(site_difference(&java, &doubled).is_some());
}

#[test]
fn site_tables_equal_painless() {
    let verbose = std::env::var_os("PAINLESS_FRONT_VERBOSE").is_some();
    let mut compared = 0;
    let mut failures = Vec::new();
    for (src, _, blob) in executions(&corpus()) {
        let java = decode(blob).expect("valid Painless IR");
        let ast = parse(&src, &Limits::default()).expect("compiled scripts parse");
        let Ok(rust) = analyze(&ast) else { continue };
        compared += 1;
        // Both sides must agree whether compilation produced a verdict.
        let (j, r) = (verdict(&java), verdict(&rust));
        if j != r {
            failures.push(format!("{src}: verdict Java {j:?}, Rust {r:?}"));
        }
        if let Some(detail) = site_difference(&java, &rust) {
            failures.push(format!("{src}: {detail}"));
        }
    }
    let limit = if verbose {
        failures.len()
    } else {
        failures.len().min(10)
    };
    assert!(
        failures.is_empty(),
        "{} disagreements in {compared} scripts\n{}",
        failures.len(),
        failures[..limit].join("\n")
    );
    assert!(compared >= MIN_EQUAL);
}
