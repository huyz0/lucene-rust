//! The decoded columns a segment keeps for its sort keys, and the points a
//! key skips by.

use lucene_index::document::{self as d, Document, Store};
use lucene_index::index_writer::IndexWriter;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

use super::*;
use crate::query::{Clause, TermQuery};

/// One segment of `docs` documents, each as `fill` makes it.
fn index(docs: usize, fill: impl Fn(usize, &mut Document)) -> (TempDir, DirectoryReader) {
    let version = lucene_index::segment_info::LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let tmp = TempDir::new("sort-columns");
    let dir = FsDirectory::open(tmp.path());
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    for i in 0..docs {
        let mut doc = Document::new();
        fill(i, &mut doc);
        w.add_fields_document(&doc).unwrap();
    }
    w.commit().unwrap();
    drop(w);
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(reader.segment_readers().len(), 1);
    (tmp, reader)
}

/// The best `n` of the documents with the id `x`, by `key`.
fn picked(reader: &DirectoryReader, key: &SortField, n: usize) -> Vec<i32> {
    let q = BooleanQuery::new().with_must([Clause::Term(TermQuery::new("id", "x"))]);
    let top = sorted(reader, &q, key, n, u64::MAX, None);
    top.hits.iter().map(|h| h.doc).collect()
}

fn sorted(
    reader: &DirectoryReader,
    q: &BooleanQuery,
    key: &SortField,
    n: usize,
    threshold: u64,
    after: Option<&FieldDoc>,
) -> TopFieldDocs {
    run_t(reader, q, std::slice::from_ref(key), n, threshold, after).unwrap()
}

const DOCS: usize = 20_000;

fn is_picked(i: usize, doc: &mut Document) {
    if i < 2 {
        doc.add(d::StringField::new("id", "x", Store::No));
    }
}

#[test]
fn a_field_named_after_a_key_keeps_its_own_ordinals() {
    let other = format!("f\0{:?}", Selector::Min);
    let (_t, reader) = index(DOCS, |i, doc| {
        is_picked(i, doc);
        let values: [&[&str]; 2] = [&["a", "b"], &["b"]];
        for v in values.get(i).copied().unwrap_or(&[]) {
            doc.add(d::SortedSetDocValuesField::new("f", v.as_bytes().to_vec()));
        }
        if let Some(v) = [b"b", b"a"].get(i) {
            doc.add(d::SortedDocValuesField::new(other.clone(), v.to_vec()));
        }
    });
    for _ in 0..4 {
        assert_eq!(picked(&reader, &keyword("f", false, true), 2), [0, 1]);
        assert_eq!(picked(&reader, &keyword(&other, false, true), 2), [1, 0]);
    }
}

#[test]
fn a_sum_is_kept_by_the_type_it_adds() {
    let bits = |v: f32| i64::from(v.to_bits());
    let (_t, reader) = index(DOCS, |i, doc| {
        is_picked(i, doc);
        let values = [vec![bits(1.0), bits(1.0)], vec![bits(3.0)]];
        for &v in values.get(i).into_iter().flatten() {
            doc.add(d::SortedNumericDocValuesField::new("n", v));
        }
    });
    let sum = |ty| SortField {
        selector: Selector::Sum,
        ..SortField::numeric("n", ty, false)
    };
    for _ in 0..4 {
        assert_eq!(picked(&reader, &sum(SortType::Long), 2), [1, 0]);
        assert_eq!(picked(&reader, &sum(SortType::Float), 2), [0, 1]);
    }
}

#[test]
fn an_average_between_the_points_is_found_past_a_full_page() {
    const DOCS: usize = 1 << 16;
    let (_t, reader) = index(DOCS, |i, doc| {
        let values: &[i64] = match i {
            0 => &[10],
            _ if i + 1 == DOCS => &[0, 120],
            _ => &[100],
        };
        for &v in values {
            doc.add(d::LongPoint::new("n", &[v]).unwrap());
            doc.add(d::SortedNumericDocValuesField::new("n", v));
        }
    });
    for selector in [Selector::Avg, Selector::Median] {
        let key = SortField {
            selector,
            ..SortField::numeric("n", SortType::Long, false)
        };
        let first = sorted(&reader, &all(), &key, 1, 1, None);
        assert_eq!(first.hits[0].doc, 0);
        let next = sorted(&reader, &all(), &key, 1, 1, first.hits.last());
        assert_eq!(next.hits[0].doc, DOCS as i32 - 1, "{selector:?}");
        assert_eq!(next.hits[0].values[0], 60);
    }
}
