//! Unit tests.

use std::sync::Arc;

use super::*;
use crate::range::LongRange;
use lucene_search::values_source::long_from_long_field;

#[test]
fn prints_as_java_and_debugs_its_check() {
    let r = LongRange::new("x", 0, true, 10, true).unwrap();
    let q = r.get_query(None, long_from_long_field("f"));
    assert_eq!(q.to_string(), "Filter(LongRange(x: 0 to 10))");
    assert_eq!(format!("{q:?}"), q.to_string());
    let check = ValueSourceQuery {
        values: RangeValues::Long {
            min: 0,
            max: 1,
            source: Arc::clone(&long_from_long_field("f")),
        },
    };
    assert_eq!(format!("{check:?}"), "ValueSourceQuery(long(f))");
}

/// Sources that print alike are told apart, and equal ones are not.
#[test]
fn equal_when_range_source_and_fast_match_are() {
    use crate::multi_double_values_source as mdvs;
    use crate::multi_long_values_source as mlvs;
    use crate::range::DoubleRange;
    use lucene_search::query::{BooleanQuery, TermQuery};
    use lucene_search::values_source::{from_double_field, from_long_field};

    let long = LongRange::new("x", 0, true, 10, true).unwrap();
    let double = DoubleRange::new("x", 0.0, true, 10.0, true).unwrap();
    let fast = |t: &str| Some(BooleanQuery::new().with_must([TermQuery::new("q", t)]));
    let make = || {
        vec![
            long.get_query(None, long_from_long_field("f")),
            long.get_query(None, long_from_long_field("g")),
            long.get_query(fast("a"), long_from_long_field("f")),
            long.get_query(fast("b"), long_from_long_field("f")),
            long.get_query_multi(None, mlvs::from_long_field("f")),
            long.get_query_multi(
                None,
                mdvs::to_multi_long_values_source(mdvs::from_double_field("f")),
            ),
            long.get_query_multi(
                None,
                mdvs::to_sortable_multi_long_values_source(mdvs::from_double_field("f")),
            ),
            double.get_query(None, from_double_field("f")),
            double.get_query(None, from_long_field("f")),
            double.get_query_multi(None, mdvs::from_double_field("f")),
            double.get_query_multi(None, mdvs::from_float_field("f")),
            double.get_query_multi(
                None,
                mlvs::to_multi_double_values_source(mlvs::from_long_field("f")),
            ),
        ]
        .into_iter()
        .map(|q| q.clause())
        .collect::<Vec<_>>()
    };
    let (a, b) = (make(), make());
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            assert_eq!(x == y, i == j, "{i} {j}");
        }
    }
}
