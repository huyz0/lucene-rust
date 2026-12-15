//! An export reads a multi-valued field as its smallest value, refuses to
//! filter on it, and refuses a long column over keyword doc values.

use std::sync::Arc;

use arrow::array::{Array, AsArray};
use arrow::datatypes::Int64Type;
use lucene_index::document::{
    Document, KeywordField, SortedNumericDocValuesField, SortedSetDocValuesField, Store,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_sql::export::{Filter, Literal, Op, Scan, ScanOptions};
use lucene_sql::{Snapshot, TableSpec};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

fn index() -> TempDir {
    let dir = TempDir::new("export-multi");
    let fs = FsDirectory::open(dir.path_str());
    let v = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut w = IndexWriter::open(&fs, Vec::new(), "Lucene104", v).unwrap();
    for i in 0..100i64 {
        let mut d = Document::new();
        d.add(KeywordField::new("cat", format!("c{}", i % 4), Store::No));
        if i % 5 != 0 {
            d.add(SortedNumericDocValuesField::new("n", 10 + i));
        }
        if i == 8 {
            d.add(SortedNumericDocValuesField::new("n", 3));
            d.add(SortedSetDocValuesField::new("tag", b"z".to_vec()));
            d.add(SortedSetDocValuesField::new("tag", b"a".to_vec()));
        } else if i % 2 == 0 {
            d.add(SortedSetDocValuesField::new("tag", b"m".to_vec()));
        }
        w.add_fields_document(&d).unwrap();
        if i == 49 {
            w.commit().unwrap();
        }
    }
    w.commit().unwrap();
    dir
}

fn snapshot(dir: &TempDir, spec: TableSpec) -> lucene_sql::Result<Arc<Snapshot>> {
    let reader = DirectoryReader::open(&FsDirectory::open(dir.path_str())).unwrap();
    Snapshot::new(reader, spec).map(Arc::new)
}

#[test]
fn a_multi_valued_field_reads_as_its_smallest_value() {
    let dir = index();
    let s = snapshot(&dir, TableSpec::new("t").long("n").keyword("tag")).unwrap();
    let o = ScanOptions {
        columns: Some(vec!["n".into(), "tag".into()]),
        dictionary: false,
        batch_rows: 64,
        ..ScanOptions::default()
    };
    let batches: Vec<_> = Scan::new(s, &o)
        .unwrap()
        .open()
        .map(|b| b.unwrap())
        .collect();
    let n: Vec<Option<i64>> = batches
        .iter()
        .flat_map(|b| {
            b.column(0)
                .as_primitive::<Int64Type>()
                .iter()
                .collect::<Vec<_>>()
        })
        .collect();
    let tag: Vec<Option<String>> = batches
        .iter()
        .flat_map(|b| {
            let a = b.column(1).as_string::<i32>();
            (0..a.len())
                .map(|i| a.is_valid(i).then(|| a.value(i).to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(n.len(), 100);
    for i in 0..100usize {
        let want = if i == 8 {
            Some(3)
        } else {
            (i % 5 != 0).then_some(10 + i as i64)
        };
        assert_eq!(n[i], want, "n of doc {i}");
        let want_tag = if i == 8 {
            Some("a")
        } else {
            (i % 2 == 0).then_some("m")
        };
        assert_eq!(tag[i].as_deref(), want_tag, "tag of doc {i}");
    }
}

#[test]
fn filtering_on_a_multi_valued_field_is_refused() {
    let dir = index();
    let s = snapshot(&dir, TableSpec::new("t").long("n").keyword("cat")).unwrap();
    let o = ScanOptions {
        filters: vec![Filter::Cmp {
            column: "n".into(),
            op: Op::Ge,
            value: Literal::Long(0),
        }],
        ..ScanOptions::default()
    };
    let err = Scan::new(s, &o)
        .unwrap()
        .open()
        .find_map(Result::err)
        .expect("a scan error");
    assert!(err.to_string().contains("multi-valued"), "{err}");
}

#[test]
fn a_long_column_over_keyword_doc_values_is_refused() {
    let dir = index();
    let err = snapshot(&dir, TableSpec::new("t").long("cat"))
        .err()
        .expect("refused");
    assert!(err.to_string().contains("declare it keyword"), "{err}");
}
