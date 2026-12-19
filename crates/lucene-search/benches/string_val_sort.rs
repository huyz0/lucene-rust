//! What a `STRING_VAL` sort costs per collected document.
//!
//! `TermValComparator` reads each candidate's `BINARY` value and compares it
//! with the queue's bottom; until the search perf pass this port copied the
//! value into a fresh `Vec` for every comparison (and again into the slot on
//! a copy), where Java compares the `BytesRef` it was handed. This bench sorts
//! the `sort_val_index` fixture (two segments, 700 documents, a sparse `bv`
//! column of zero to three bytes) by that column, all 642 live documents eligible,
//! at a small and a large `topN` -- the small one spends its time in
//! `compareBottom`, the large one in `copy`.
//!
//! Run with `cargo bench -p lucene-search --bench string_val_sort`. Skips
//! itself when the fixture has not been generated.

#[path = "../tests/extended_support/mod.rs"]
mod extended_support;

use std::collections::HashMap;

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use extended_support::{fixture, Grammar};
use lucene_codecs::doc_values::binary_value;
use lucene_search::collector::TotalHitsRelation;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::top_field::{search_sorted, SortField};
use lucene_store::FsDirectory;

fn bench(c: &mut Criterion) {
    let dir = fixture("sort_val_index");
    if !std::path::Path::new(&dir).exists() {
        eprintln!("string_val_sort: {dir} is absent -- run scripts/gen-fixtures.sh. Skipping.");
        return;
    }
    let reader = DirectoryReader::open(&FsDirectory::open(&dir)).expect("open reader");
    let opened = reader.open_segments().expect("open postings");
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = vec![None; segments.len()];
    let grammar = Grammar {
        text: "body",
        range: "r",
    };
    let query = grammar.query("(all)");

    // Build the reference order from live documents. In ascending order
    // missing values precede empty bytes. Global doc IDs break ties both ways.
    assert_eq!(readers.len(), 2);
    assert_eq!(reader.max_doc(), 700);
    let mut expected = Vec::new();
    let mut base = 0;
    for leaf in readers {
        let number = leaf.field_infos().field_by_name("bv").unwrap().number;
        let (meta, data) = leaf.doc_values_for_field(number).unwrap();
        let entry = meta.binary_entry(number).expect("binary sort column");
        for doc in 0..leaf.max_doc {
            if leaf.live_docs().is_some_and(|live| !live.get(doc as usize)) {
                continue;
            }
            let value = binary_value(data, entry, doc).unwrap();
            expected.push((value, base + doc));
        }
        base += leaf.max_doc;
    }
    assert_eq!(expected.len(), 642);
    assert!(expected.iter().any(|(value, _)| value.is_none()));
    assert!(expected.iter().any(|(value, _)| matches!(value, Some([]))));

    let mut group = c.benchmark_group("string_val_sort");
    for reverse in [false, true] {
        let sort = [SortField::string_val("bv", reverse)];
        expected.sort_unstable_by(|(a, x), (b, y)| {
            let order = if reverse { b.cmp(a) } else { a.cmp(b) };
            order.then(x.cmp(y))
        });
        for top_n in [10usize, 500] {
            let result = search_sorted(
                &segments,
                readers,
                &query,
                &norms,
                &sort,
                top_n,
                u64::MAX,
                None,
            )
            .unwrap();
            assert_eq!(result.total.relation, TotalHitsRelation::EqualTo);
            assert_eq!(result.total.value, expected.len() as u64);
            assert_eq!(result.hits.len(), top_n);
            for (hit, (value, doc)) in result.hits.iter().zip(&expected) {
                assert_eq!(hit.doc, *doc);
                assert_eq!(hit.terms[0].as_deref(), *value);
            }
            drop(result);
            let name = format!("top{top_n}{}", if reverse { "_rev" } else { "" });
            group.bench_function(name, |b| {
                b.iter(|| {
                    let hits = search_sorted(
                        &segments,
                        readers,
                        &query,
                        &norms,
                        &sort,
                        top_n,
                        u64::MAX,
                        None,
                    )
                    .unwrap();
                    black_box(hits.hits.len())
                })
            });
        }
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
