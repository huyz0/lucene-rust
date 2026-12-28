//! (`suggest`) against Lucene 10.5.0 (`fixtures/src/GenSuggest.java`):
//! `TSTLookup`'s answers to every short prefix of a 324-entry corpus, its
//! `get`, and the bytes of `store()`, both ways.

use crate::support;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use support::unesc;

use lucene_store::{SliceInput, VecDataOutput};
use lucene_suggest::input::InputIterator;
use lucene_suggest::lookup::{Lookup, LookupResult};
use lucene_suggest::tst::TstLookup;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/suggest")
}

/// The weighted terms of `terms.tsv`, in input order.
struct Terms {
    rows: Vec<(String, i64)>,
    next: usize,
}

impl InputIterator for Terms {
    fn next(&mut self) -> Option<Vec<u8>> {
        let row = self.rows.get(self.next)?;
        self.next += 1;
        Some(row.0.as_bytes().to_vec())
    }
    fn weight(&self) -> i64 {
        self.rows[self.next - 1].1
    }
    fn payload(&self) -> Option<&[u8]> {
        None
    }
    fn has_payloads(&self) -> bool {
        false
    }
    fn contexts(&self) -> Option<&BTreeSet<Vec<u8>>> {
        None
    }
    fn has_contexts(&self) -> bool {
        false
    }
}

fn terms() -> Terms {
    let rows = fs::read_to_string(dir().join("terms.tsv"))
        .unwrap()
        .lines()
        .map(|l| {
            let (t, w) = l.split_once('\t').unwrap();
            (unesc(t), w.parse().unwrap())
        })
        .collect();
    Terms { rows, next: 0 }
}

fn built() -> TstLookup {
    let mut tst = TstLookup::new();
    tst.build(&mut terms()).unwrap();
    tst
}

fn rendered(res: &[LookupResult]) -> String {
    res.iter()
        .map(|r| format!("{}\u{1e}{}", r.key, r.value))
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

#[test]
fn tst_lookup_answers_as_lucenes_does() {
    let tst = built();
    assert_eq!(tst.get_count().unwrap(), 324);
    let text = fs::read_to_string(dir().join("tst.tsv")).unwrap();
    let (mut checked, mut bad) = (0, Vec::new());
    for line in text.lines() {
        let c: Vec<&str> = line.split('\t').collect();
        let prefix = unesc(c[0]);
        let more = c[1] == "1";
        let num: usize = c[2].parse().unwrap();
        let got = match tst.lookup_no_contexts(&prefix, more, num) {
            Ok(res) => format!("R\t{}", rendered(&res)),
            // the fixture records the exception class; any error will do
            Err(_) => "X".to_string(),
        };
        let want = if c[3] == "R" {
            format!("R\t{}", unesc(c[4]))
        } else {
            "X".to_string()
        };
        checked += 1;
        if got != want {
            bad.push(format!(
                "{prefix:?} more={more} num={num}\n  want {want:?}\n  got  {got:?}"
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {checked} differ:\n{}",
        bad.len(),
        bad.iter().take(5).cloned().collect::<Vec<_>>().join("\n")
    );
    assert_eq!(checked, 792);
}

#[test]
fn tst_get_equals_lucenes() {
    let tst = built();
    let text = fs::read_to_string(dir().join("tst_get.tsv")).unwrap();
    let mut checked = 0;
    for line in text.lines() {
        let (k, v) = line.split_once('\t').unwrap();
        let key = unesc(k);
        let want: Option<i64> = if v == "-" {
            None
        } else {
            Some(v.parse().unwrap())
        };
        assert_eq!(tst.get(&key).unwrap(), want, "get({key:?})");
        checked += 1;
    }
    assert_eq!(checked, 234);
}

#[test]
fn tst_store_writes_lucenes_bytes_and_loads_them() {
    let tst = built();
    let mut out = VecDataOutput::new();
    assert!(tst.store(&mut out).unwrap());
    let want = fs::read(dir().join("tst.bin")).unwrap();
    assert_eq!(out.into_inner(), want, "store() bytes");

    let mut loaded = TstLookup::new();
    assert!(loaded.load(&mut SliceInput::new(&want)).unwrap());
    assert_eq!(loaded.get_count().unwrap(), 324);
    // Java's own reload: the keys with a supplementary character are gone
    let text = fs::read_to_string(dir().join("tst_reload.tsv")).unwrap();
    let mut lost = 0;
    for line in text.lines() {
        let (k, v) = line.split_once('\t').unwrap();
        let key = unesc(k);
        let want: Option<i64> = if v == "-" {
            None
        } else {
            Some(v.parse().unwrap())
        };
        assert_eq!(loaded.get(&key).unwrap(), want, "after load: get({key:?})");
        lost += usize::from(want.is_none() && tst.get(&key).unwrap().is_some());
    }
    assert!(
        lost > 0,
        "the corpus should include keys that do not survive"
    );
    for prefix in ["ca", "x", "\u{65e5}", "a"] {
        assert_eq!(
            rendered(&loaded.lookup_no_contexts(prefix, true, 5).unwrap()),
            rendered(&tst.lookup_no_contexts(prefix, true, 5).unwrap()),
            "after load: {prefix:?}"
        );
    }
}

#[test]
fn escaped_fixture_keys_preserve_utf16_pairs_and_literal_backslashes() {
    let rows = [
        (r"mix\uD83D\uDE80", "mix🚀", 41),
        (r"mix\tone\ntwo\rthree", "mix\tone\ntwo\rthree", 27),
        (r"mix\\path\", "mix\\path\\", 12),
    ];
    let input = || Terms {
        rows: rows
            .iter()
            .map(|(escaped, _, weight)| (unesc(escaped), *weight))
            .collect(),
        next: 0,
    };
    let mut lookup = TstLookup::new();
    lookup.build(&mut input()).unwrap();
    let ranked = lookup.lookup_no_contexts("mix", true, rows.len()).unwrap();
    assert_eq!(ranked.len(), rows.len());
    let mut expected = input();
    for hit in ranked {
        assert_eq!(Some(hit.key.into_bytes()), expected.next());
        assert_eq!(hit.value, expected.weight());
        assert_eq!(hit.payload.as_deref(), expected.payload());
        assert_eq!(hit.contexts.as_ref(), expected.contexts());
    }
    for (_, key, weight) in rows {
        assert_eq!(lookup.get(key).unwrap(), Some(weight), "{key:?}");
    }
    assert_eq!(unesc(r"left\uD800right"), "left\u{fffd}right");
}
