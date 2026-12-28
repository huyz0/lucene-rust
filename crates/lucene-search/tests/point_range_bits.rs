#![allow(clippy::arithmetic_side_effects)]
//! A points range as a filter bit set (`filter_bitsets`), alone, as the one
//! filter of a boolean, however deep, and beside other clauses, holds exactly
//! the documents with a value in the range: for ranges of any width, over
//! segments whose last word is full and not.

use lucene_index::document::{Document, LongPoint};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{long_bytes, ExtendedQuery, PointRangeQuery};
use lucene_search::vector_query::filter_bitsets;
use lucene_search::{BooleanQuery, Clause, MatchAllDocsQuery};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// Each third document has no value.
fn value_of(i: usize, docs: usize) -> Option<i64> {
    (i % 3 != 1).then_some(((i * 2_399) % docs) as i64)
}

fn range(lo: i64, hi: i64) -> Clause {
    let query = PointRangeQuery::new("n", 1, long_bytes(lo).to_vec(), long_bytes(hi).to_vec());
    Clause::Extended(Box::new(ExtendedQuery::PointRange(query.unwrap())))
}

#[test]
fn a_range_marks_the_documents_with_a_value_inside() {
    for docs in [1usize, 63, 64, 65, 5_300, 5_312] {
        let tmp = TempDir::new("point-range-bits");
        let dir = FsDirectory::open(tmp.path());
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        for i in 0..docs {
            let mut d = Document::new();
            if let Some(n) = value_of(i, docs) {
                d.add(LongPoint::new("n", &[n]).unwrap());
            }
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        let reader = DirectoryReader::open(&dir).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let n = docs as i64;
        for (lo, hi) in [
            (0, 0),
            (0, n / 200),
            (n / 3, n / 2),
            (5, n),
            (i64::MIN, i64::MAX),
            (n, n + 9),
            (4, 3),
        ] {
            let inside =
                |i: usize, (lo, hi)| value_of(i, docs).is_some_and(|v| (lo..=hi).contains(&v));
            let marked = |clause: &Clause| {
                let bits = &filter_bitsets(&segments, clause).unwrap()[0];
                assert_eq!(bits.len(), docs);
                assert_eq!(
                    bits.cardinality(),
                    (0..docs).filter(|&i| bits.get(i)).count()
                );
                (0..docs).filter(|&i| bits.get(i)).collect::<Vec<_>>()
            };
            let want: Vec<usize> = (0..docs).filter(|&i| inside(i, (lo, hi))).collect();
            let only = |c: Clause| Clause::from(BooleanQuery::new().with_filter([c]));
            assert_eq!(marked(&range(lo, hi)), want, "{docs} [{lo}, {hi}]");
            assert_eq!(
                marked(&only(range(lo, hi))),
                want,
                "{docs} [{lo}, {hi}] in one"
            );
            assert_eq!(
                marked(&only(only(range(lo, hi)))),
                want,
                "{docs} [{lo}, {hi}] in two"
            );
            // Booleans that say more than their one filter.
            let rest = |b: BooleanQuery| marked(&Clause::from(b));
            let half = (0, n / 2);
            let both: Vec<usize> = want.iter().copied().filter(|&i| inside(i, half)).collect();
            let not: Vec<usize> = want.iter().copied().filter(|&i| !inside(i, half)).collect();
            let more = || range(half.0, half.1);
            let base = || BooleanQuery::new().with_filter([range(lo, hi)]);
            assert_eq!(rest(base().with_filter([range(lo, hi), more()])), both);
            assert_eq!(rest(base().with_must([more()])), both);
            assert_eq!(rest(base().with_must_not([more()])), not);
            assert_eq!(rest(base().with_should([more()])), want);
            let needed = base().with_should([more()]).with_minimum_should_match(1);
            assert_eq!(rest(needed), both);
            let every = Clause::from(MatchAllDocsQuery::new(docs as i32));
            assert_eq!(marked(&only(every)).len(), docs);
        }
    }
}
