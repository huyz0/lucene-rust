#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
//! A column a merge visits by its listed documents comes out byte for byte
//! as the one it visits every document for.

use super::merged_doc_values::{VISITED, VISIT_ALL};
use crate::buffered_updates::Term;
use crate::document::{
    BinaryDocValuesField, Document, NumericDocValuesField, SortedDocValuesField,
    SortedNumericDocValuesField, SortedSetDocValuesField, Store, StringField, TextField,
};
use crate::index_writer::IndexWriter;
use crate::merge_policy::upgrade::LATEST;
use crate::segment_info::IndexSortField;
use lucene_store::{ByteBuffersDirectory, Directory};

const DOCS: usize = 1200;
/// Every document has the sort key; one in 40 has one of each sparse column.
const EVERY: usize = 40;

fn doc(i: usize) -> Document {
    let mut d = Document::new();
    d.add(NumericDocValuesField::new(
        "key",
        (i * 7919 % 10_007) as i64,
    ));
    d.add(StringField::new(
        "half",
        format!("{}", i / EVERY % 2),
        Store::No,
    ));
    if i % EVERY == 3 {
        d.add(NumericDocValuesField::new("num", i as i64 * 3));
        d.add(BinaryDocValuesField::new("bin", vec![b'b'; i % 7]));
        d.add(SortedDocValuesField::new(
            "sorted",
            format!("s{}", i % 90).into_bytes(),
        ));
        for k in 0..=i % 3 {
            d.add(SortedNumericDocValuesField::new("multi", (i + k) as i64));
            d.add(SortedSetDocValuesField::new(
                "set",
                format!("t{}", i % 90 + k).into_bytes(),
            ));
        }
        d.add(TextField::new("text", "a b ".repeat(i % 5 + 1), Store::No));
    }
    d
}

fn writer(dir: &ByteBuffersDirectory, sorted: bool) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", LATEST).unwrap();
    w.set_use_compound_file(false);
    w.enable_explicit_documents().unwrap();
    if sorted {
        w.set_index_sort(Some(&[IndexSortField::long("key", false, None)]))
            .unwrap();
    }
    w
}

/// The doc-values and norms data, without the header (it holds the
/// segment's random id) and the checksum.
fn columns(dir: &ByteBuffersDirectory) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for file in dir.list_all().unwrap() {
        let Some((_, ext)) = file.rsplit_once('.') else {
            continue;
        };
        if ["dvd", "nvd"].contains(&ext) {
            let bytes = dir.open(&file).unwrap();
            out.push((ext.to_string(), bytes[64..bytes.len() - 16].to_vec()));
        }
    }
    out.sort();
    out
}

fn on_one_thread<R: Send>(run: impl FnOnce() -> R + Send) -> R {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    pool.install(run)
}

/// Three segments merged into one; the documents the merge visited.
fn merge(dir: &ByteBuffersDirectory, sorted: bool, deletes: bool, visit_all: bool) -> usize {
    let mut w = writer(dir, sorted);
    for i in 0..DOCS {
        w.add_fields_document(&doc(i)).unwrap();
        if i % 400 == 399 {
            w.commit().unwrap();
        }
    }
    if deletes {
        // Half the documents with a value.
        w.delete_documents_by_term(&[Term::new("half", "1")])
            .unwrap();
        w.commit().unwrap();
    }
    VISITED.set(0);
    VISIT_ALL.set(visit_all);
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    VISIT_ALL.set(false);
    VISITED.get()
}

#[test]
fn a_sparse_column_merges_as_a_full_scan_does() {
    for (sorted, deletes) in [(false, false), (false, true), (true, false), (true, true)] {
        let [listed, scanned] = [false, true].map(|visit_all| {
            let dir = ByteBuffersDirectory::new();
            on_one_thread(|| merge(&dir, sorted, deletes, visit_all));
            columns(&dir)
        });
        assert_eq!(listed.len(), 2);
        assert!(listed == scanned, "sorted {sorted}, deletes {deletes}");
    }
}

/// Six sparse columns of 30 values and one dense one: a merge visits their
/// values and not every document for each of them.
#[test]
fn a_sparse_column_costs_its_values() {
    let dir = ByteBuffersDirectory::new();
    let visited = on_one_thread(|| merge(&dir, false, false, false));
    let sparse = 6 * DOCS / EVERY;
    assert!(visited >= sparse, "{visited}");
    assert!(visited <= DOCS + 2 * sparse, "{visited}");
}

/// A repetitive dictionary compresses to less than a byte a term; a source
/// with deletions still hands over every term its live documents use.
#[test]
fn a_dictionary_with_more_terms_than_bytes_merges_whole() {
    let gone = |i: usize| i % 1_000 == 5;
    let merged = |deletes: bool| {
        let dir = ByteBuffersDirectory::new();
        let mut w = writer(&dir, false);
        for i in 0..2_000 {
            if deletes || !gone(i) {
                let mut d = Document::new();
                let id = if gone(i) { "gone" } else { "kept" };
                d.add(StringField::new("id", id, Store::No));
                let term = |k: usize| format!("{:04}", (i + k) % 1_000).into_bytes();
                d.add(SortedDocValuesField::new("sorted", term(0)));
                for k in 0..2 {
                    d.add(SortedSetDocValuesField::new("set", term(k)));
                }
                w.add_fields_document(&d).unwrap();
            }
            if i % 1_000 == 999 {
                w.commit().unwrap();
            }
        }
        if deletes {
            w.delete_documents_by_term(&[Term::new("id", "gone")])
                .unwrap();
            w.commit().unwrap();
        }
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        columns(&dir)
    };
    assert!(merged(true) == merged(false));
}
