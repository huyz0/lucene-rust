//! Java's parallel run and live ID comparison are in VerifyQueryDeletes.java.

use lucene_index::document::{
    Document, LongPoint, NumericDocValuesField, Store, StringField, TextField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::delete_query::{boolean, document};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::document::SortedNumericDocValuesRangeQuery;
use lucene_search::query::{BooleanQuery, PhraseQuery, PointsRangeQuery, WildcardQuery};
use lucene_store::FsDirectory;

#[test]
fn retry_does_not_recheck_an_updated_value_against_an_earlier_delete() {
    use lucene_index::buffered_updates::{DeleteQuery, SegmentPredicate, Term};
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = lucene_store::ByteBuffersDirectory::new();
    let version = LuceneVersion {
        major: 10,
        minor: 6,
        bugfix: 1,
    };
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    for base in [0, 4] {
        add(&mut w, base);
        w.commit().unwrap();
    }
    let fail = AtomicBool::new(true);
    let once = DeleteQuery::Search(SegmentPredicate::new(move |_, sci| {
        if sci.segment_name == "_1" && fail.swap(false, Ordering::SeqCst) {
            return Err(lucene_index::index_writer::Error::DeleteQuery(
                "injected".into(),
            ));
        }
        Ok(vec![])
    }));
    let two = document(SortedNumericDocValuesRangeQuery::new("dv", 2, 2));
    w.delete_documents_by_query(&[two.clone(), once]).unwrap();
    w.update_numeric_doc_value(Term::new("id", "1"), "dv", 2)
        .unwrap();
    assert!(w.commit().unwrap_err().to_string().contains("injected"));
    w.commit().unwrap();
    assert_eq!(DirectoryReader::open(&dir).unwrap().num_docs(), 6);
    w.delete_documents_by_query(&[two]).unwrap();
    w.commit().unwrap();
    assert_eq!(DirectoryReader::open(&dir).unwrap().num_docs(), 5);
}

fn add(writer: &mut IndexWriter<'_>, base: i64) {
    for (i, body) in ["blue red", "red blue", "red blue green", "red white blue"]
        .into_iter()
        .enumerate()
    {
        let n = i as i64;
        let mut d = Document::new();
        d.add(StringField::new("id", (base + n).to_string(), Store::Yes));
        d.add(TextField::new("body", body, Store::No));
        d.add(StringField::new(
            "tag",
            if n == 3 { "alpha" } else { "alps" },
            Store::No,
        ));
        d.add(LongPoint::new("p", &[n]).unwrap());
        d.add(NumericDocValuesField::new("dv", n));
        writer.add_fields_document(&d).unwrap();
    }
}

#[test]
fn delete_committed_and_buffered_matches_only_before_the_cutoff() {
    let temp = lucene_util::test_support::TempDir::new("query-deletes");
    let root = std::env::var_os("LUCENE_DELETE_INTEROP_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned());
    let cases = [
        (
            "point",
            boolean(BooleanQuery::new().with_must([PointsRangeQuery::new("p", 0, 1)])),
            vec![0, 1],
        ),
        (
            "dv",
            document(SortedNumericDocValuesRangeQuery::new("dv", 2, 3)),
            vec![2, 3],
        ),
        (
            "all",
            document(SortedNumericDocValuesRangeQuery::new(
                "dv",
                i64::MIN,
                i64::MAX,
            )),
            vec![0, 1, 2, 3],
        ),
        (
            "none",
            document(SortedNumericDocValuesRangeQuery::new("dv", 3, 2)),
            vec![],
        ),
        (
            "phrase",
            boolean(BooleanQuery::new().with_must([PhraseQuery::new("body", ["red", "blue"])])),
            vec![1, 2],
        ),
        (
            "wildcard",
            boolean(BooleanQuery::new().with_must([WildcardQuery::new("tag", "al?h*")])),
            vec![3],
        ),
    ];
    for (name, query, deleted) in cases {
        let path = root.join(name);
        std::fs::create_dir(&path).unwrap();
        let dir = FsDirectory::open(&path);
        let version = LuceneVersion {
            major: 10,
            minor: 6,
            bugfix: 1,
        };
        let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
        writer.set_use_compound_file(matches!(name, "dv" | "phrase"));
        if name == "dv" {
            writer.enable_explicit_documents().unwrap();
            writer
                .set_index_sort(Some(&[lucene_index::segment_info::IndexSortField::long(
                    "dv", true, None,
                )]))
                .unwrap();
        }
        add(&mut writer, 0);
        writer.commit().unwrap();
        add(&mut writer, 4);
        writer.delete_documents_by_query(&[query]).unwrap();
        add(&mut writer, 8);
        writer.commit().unwrap();
        let reader = DirectoryReader::open(&dir).unwrap();
        let mut live = Vec::new();
        for seg in reader.segment_readers() {
            for d in 0..seg.max_doc {
                if seg.live_docs().is_none_or(|bits| bits.get(d as usize)) {
                    let doc = seg.stored_document(d).unwrap().unwrap();
                    live.push(
                        doc.fields[0]
                            .value
                            .as_text()
                            .unwrap()
                            .parse::<i32>()
                            .unwrap(),
                    );
                }
            }
        }
        live.sort_unstable();
        let expected: Vec<_> = (0..12)
            .filter(|&i| i >= 8 || !deleted.contains(&(i % 4)))
            .collect();
        assert_eq!(live, expected, "{name}");
    }
}

/// Two ranges that each hold every document of a segment delete all of them,
/// and of the others only those in both.
#[test]
fn ranges_that_cover_a_segment_delete_it() {
    let dir = lucene_store::ByteBuffersDirectory::new();
    let version = LuceneVersion {
        major: 10,
        minor: 6,
        bugfix: 1,
    };
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    for (id, points) in [("a", [1, 2, 3]), ("b", [2, 3, 4])] {
        for p in points {
            let mut d = Document::new();
            d.add(StringField::new("id", format!("{id}{p}"), Store::Yes));
            d.add(LongPoint::new("p", &[p]).unwrap());
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    let ranges = [(0, 3), (1, 9)].map(|(lo, hi)| PointsRangeQuery::new("p", lo, hi));
    let query = boolean(BooleanQuery::new().with_filter(ranges));
    w.delete_documents_by_query(&[query]).unwrap();
    w.commit().unwrap();
    assert_eq!(DirectoryReader::open(&dir).unwrap().num_docs(), 1);
}
