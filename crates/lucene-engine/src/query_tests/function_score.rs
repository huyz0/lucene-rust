use crate::function_score::*;
use crate::painless_score::{OPENSEARCH_ERROR, SCORE_ERROR};
use crate::query_blob::{decode_query, test_support::Blob, Cursor, NODE_MATCH_ALL};
use lucene_search::values_source::ValuesContext;

#[test]
fn id_random_hashes_decoded_digits_and_resets_on_a_missing_id() {
    let h = super::reader();
    let segment = &h.reader.segment_readers()[0];
    let ctx = ValuesContext::for_reader(segment);
    let input = Blob::default().u8(FUNCTION_RANDOM).i32(42).u8(3);
    let function = decode_function(&mut Cursor::new(&input.0), 0).unwrap();
    let mut f = LeafFunction::new(&function, &ctx, 0, segment).unwrap();
    let hash = lucene_util::string_helper::murmurhash3_x86_32(b"123", 42);
    assert_eq!(f.score(0, 0.0, false).unwrap(), random(hash));
    assert_eq!(f.score(1, 0.0, false).unwrap(), random(42));
}

#[test]
fn geo_linear_decay_distinguishes_nearest_from_farthest_and_defaults_missing_to_one() {
    let h = super::reader();
    let segment = &h.reader.segment_readers()[0];
    let ctx = ValuesContext::for_reader(segment);
    // One point coincides with the origin, the other is over 10,000 km away.
    for (mode, expected) in [(3, 1.0), (4, 0.0)] {
        let input = Blob::default()
            .u8(FUNCTION_GEO_DECAY)
            .u8(2)
            .str("geo")
            .f64(0.0)
            .f64(0.0)
            .f64(1000.0)
            .f64(100.0)
            .u8(mode);
        let function = decode_function(&mut Cursor::new(&input.0), 0).unwrap();
        let mut f = LeafFunction::new(&function, &ctx, 0, segment).unwrap();
        assert_eq!(f.score(0, 0.0, false).unwrap(), expected);
        assert_eq!(f.score(1, 0.0, false).unwrap(), 1.0);
    }
}

#[test]
fn scripted_field_failures_preserve_the_request_alias_and_log_advice() {
    let h = super::reader();
    let segment = &h.reader.segment_readers()[0];
    let ctx = ValuesContext::for_reader(segment);
    for (field, modifier, marker, detail) in [
        (
            "absent",
            0,
            OPENSEARCH_ERROR,
            "Missing value for field [cost]",
        ),
        ("price", 1, SCORE_ERROR, "log1p or log2p"),
        ("price", 4, SCORE_ERROR, "ln1p or ln2p"),
    ] {
        let input = Blob::default()
            .u8(FUNCTION_FIELD_VALUE)
            .str(field)
            .str("cost")
            .u8(0)
            .f32(0.01)
            .u8(modifier)
            .u8(0)
            .f64(0.0);
        let function = decode_function(&mut Cursor::new(&input.0), 0).unwrap();
        let mut f = LeafFunction::new(&function, &ctx, 0, segment).unwrap();
        let error = f.score(0, 0.0, true).unwrap_err().to_string();
        assert!(error.contains(marker) && error.contains(detail), "{error}");
    }
}

#[test]
fn numeric_wire_types_preserve_unsigned_precision_scale_and_time_units() {
    for (ty, raw, want) in [
        (3, 0x3e00, 1.5),
        (4, i64::MIN, 9_223_372_036_854_775_808.0),
        (5, 7_999_999, 7.0),
        (6, 25, 2.5),
    ] {
        let mut input = Blob::default().u8(ty);
        if ty == 6 {
            input = input.f64(0.1);
        }
        let mut cursor = Cursor::new(&input.0);
        let kind = numeric(&mut cursor).unwrap();
        assert_eq!(cursor.remaining(), 0);
        assert_eq!(kind.decode(raw), want);
    }
}

#[test]
fn filtered_weights_sum_before_capping_with_a_neutral_unmatched_factor() {
    let h = super::reader();
    let input = crate::writer_blob::test_support::Blob::default()
        .u8(crate::query_blob::QUERY_TREE)
        .u8(crate::nodes::NODE_FUNCTION_SCORE)
        .u8(0)
        .u8(3)
        .f32(4.0)
        .u8(NODE_MATCH_ALL)
        .i32(2)
        .u8(1)
        .u8(crate::query_blob::NODE_TERM)
        .bytes(b"kind")
        .bytes(b"child")
        .u8(FUNCTION_WEIGHT)
        .f32(2.0)
        .u8(FUNCTION_ONE)
        .u8(1)
        .u8(crate::queries::NODE_POINT_RANGE_OR_DV)
        .bytes(b"price")
        .i64(20)
        .i64(30)
        .u8(FUNCTION_WEIGHT)
        .f32(3.0)
        .u8(FUNCTION_ONE);
    let q = decode_query(&input.0).unwrap();
    let (hits, total, lower) = crate::reader_search::search(&h, &q, 4, 10, None).unwrap();
    assert_eq!((total, lower), (4, false));
    assert_eq!(
        hits.iter()
            .map(|hit| (hit.doc_id, hit.score))
            .collect::<Vec<_>>(),
        [(1, 4.0), (2, 3.0), (0, 2.0), (3, 1.0)]
    );
}
