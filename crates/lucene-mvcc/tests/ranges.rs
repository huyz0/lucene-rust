//! Filters of several ranges find the rows that are in each, however many of
//! a part's rows are: none, some, or all in every range.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::FieldInfo;
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_mvcc::{Change, Document, Schema, VersionedIndex};
use lucene_search::points_query::pack_i64;
use lucene_search::query::{BooleanQuery, PointsRangeQuery};
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

const FIELDS: [&str; 2] = ["a", "b"];
const RANGES: [(i64, i64); 4] = [(0, 9), (5, 9), (0, 0), (i64::MIN, i64::MAX)];

/// What the rows of a part have in each field, by the row's number.
type Values = fn(i64) -> [Option<i64>; 2];

#[test]
fn ranges_that_hold_for_all_rows_of_a_part_lose_none() {
    let all: Values = |_| [Some(7), Some(0)];
    let some: Values = |n| [Some(n % 10), (n % 3 > 0).then_some(n % 7)];
    for (values, rows) in [(all, 1), (all, 700), (some, 1), (some, 700)] {
        for is_sealed in [false, true] {
            let infos = [0, 1].map(|f| FieldInfo::new(FIELDS[f], f as i32).with_points(1, 1, 8));
            let index = VersionedIndex::new(Schema::new(infos.to_vec()).unwrap()).unwrap();
            for n in 0..rows {
                let mut doc = Document::default();
                for (field, value) in (0..).zip(values(n)) {
                    doc.points.extend(value.map(|v| StoredField {
                        field_number: field,
                        value: FieldValue::Binary(pack_i64(v).to_vec()),
                    }));
                }
                let row = Change::upsert(n.to_be_bytes(), doc);
                index.apply(n as u64 + 1, vec![row]).unwrap();
            }
            let dir = ByteBuffersDirectory::new();
            if is_sealed {
                index.seal(&dir, rows as u64).unwrap();
            }
            let seen = index.snapshot(rows as u64).unwrap();
            let one = (0..2).flat_map(|f| RANGES.map(|r| (f, r)));
            for (x, y) in one.clone().flat_map(|x| one.clone().map(move |y| (x, y))) {
                let ranges = [x, y].map(|(f, (lo, hi))| PointsRangeQuery::new(FIELDS[f], lo, hi));
                let query = BooleanQuery::new().with_filter(ranges);
                let is_in = |values: [Option<i64>; 2], (f, (lo, hi)): (usize, (i64, i64))| {
                    values[f].is_some_and(|v| (lo..=hi).contains(&v))
                };
                let want = (0..rows).filter(|&n| [x, y].iter().all(|&r| is_in(values(n), r)));
                let want: Vec<Vec<u8>> = want.map(|n| n.to_be_bytes().to_vec()).collect();
                let mut found = Vec::new();
                seen.keys(&query, usize::MAX, |key| found.push(key.to_vec()))
                    .unwrap();
                found.sort_unstable();
                assert_eq!(found, want, "{rows} rows, {is_sealed}, {x:?} and {y:?}");
                assert_eq!(seen.count(&query).unwrap(), want.len() as u64);
            }
        }
    }
}
