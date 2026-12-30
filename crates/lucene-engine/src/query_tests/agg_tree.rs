use crate::agg_tree::*;
use crate::query_blob::{test_support::Blob, Cursor, NODE_MATCH_ALL, QUERY_MIN_SCORE, QUERY_TREE};
use crate::status::Status;
use crate::writer_blob::test_support::Blob as Bytes;
use lucene_aggs::bucket_aggs::{
    AggNode, AggResult, CompositeKeyValue, TermsOrder, DEFAULT_REWRITE_FILTERS,
};
use lucene_aggs::metric_aggs::{Source, ValueKind, NEED_MAX};

const ALL: &[u8] = &[QUERY_TREE, NODE_MATCH_ALL];

#[test]
fn shard_partitions_keep_the_requested_order_and_defer_filtered_queries() {
    let h = super::reader();
    let plan = Blob::default()
        .u8(1)
        .u8(AGG_SHARD)
        .u8(8)
        .i32(2)
        .i32(2)
        .i32(4)
        .i32(0)
        .i32(2)
        .u8(0)
        .str("price")
        .u8(0)
        .f64(0.5);
    let bytes = aggregate_tree_blobs(&h, ALL, &plan.0).unwrap();
    let mut c = Cursor::new(&bytes);
    for expected in [35.0, 15.0] {
        assert_eq!(c.i32().unwrap(), 1);
        assert_eq!(c.i64().unwrap(), 2);
        assert_eq!(c.f64().unwrap(), expected);
        for _ in 0..5 {
            c.f64().unwrap();
        }
    }
    assert_eq!(c.remaining(), 0);
    let filtered = Blob::tree().term("kind", "parent");
    assert!(aggregate_tree_blobs(&h, &filtered.0, &plan.0)
        .unwrap()
        .is_empty());
}

#[test]
fn shard_collectors_count_filtered_docs_and_defer_multi_leaf_reduction() {
    let h = super::reader();
    let query = Blob::tree().term("kind", "parent");
    let request = Blob::default().u8(1).u8(AGG_SHARD).u8(1).str("price").u8(0);
    assert_eq!(
        aggregate_tree_blobs(&h, &query.0, &request.0).unwrap(),
        70f64.to_le_bytes()
    );
    let dates = Blob::default()
        .u8(1)
        .u8(AGG_SHARD)
        .u8(3)
        .str("price")
        .u8(0)
        .i32(4);
    let result = aggregate_tree_blobs(&h, ALL, &dates.0).unwrap();
    let mut c = Cursor::new(&result);
    let _unit = c.u8().unwrap();
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 0);
    assert_eq!(c.i64().unwrap(), 4);
    assert_eq!(c.remaining(), 0);
    let minimum = Blob::default().u8(QUERY_MIN_SCORE).f32(0.5).raw(&query);
    assert_eq!(
        aggregate_tree_blobs(&h, &minimum.0, &[1, AGG_MATCHES, 0, 0]),
        Err(Status::InvalidArgument)
    );
    let (dir, generation) = super::index(true);
    let split = super::open(&dir, generation, &[2, 2]);
    assert!(aggregate_tree_blobs(&split, &query.0, &request.0)
        .unwrap()
        .is_empty());
}

#[test]
fn significant_terms_preserve_first_seen_order_for_filtered_and_full_columns() {
    let h = super::reader();
    let tree = Blob::default()
        .u8(1)
        .u8(AGG_SIGNIFICANT_TERMS)
        .u8(2)
        .str("family")
        .u8(0)
        .u8(0)
        .i32(0);
    let filtered = Blob::tree().term("kind", "parent");
    for (query, keys, total, count) in [
        (ALL, [b"A", b"B"], 4, 2),
        (&filtered.0[..], [b"B", b"A"], 2, 1),
    ] {
        let expected = Bytes::default()
            .i32(1)
            .i64(total)
            .i32(2)
            .bytes(keys[0])
            .i64(count)
            .bytes(keys[1])
            .i64(count);
        let result = aggregate_tree_blobs(&h, query, &tree.0).unwrap();
        assert_eq!(result, expected.0);
        assert_eq!(
            aggregate_tree_blobs_cached(&h, query, &tree.0, true).unwrap(),
            result
        );
    }
}

#[test]
fn nested_terms_reverse_to_the_owning_root_and_reject_child_scores() {
    let h = super::reader();
    let parents = Blob::tree().term("kind", "parent");
    let children = Blob::tree().term("kind", "child");
    let nested = Blob::default()
        .u8(1)
        .u8(AGG_NESTED)
        .bytes(&parents.0)
        .bytes(&children.0)
        .u8(1);
    let tree = nested
        .clone()
        .u8(AGG_TERMS)
        .str("family")
        .i32(10)
        .u8(0)
        .u8(0)
        .u8(1)
        .u8(AGG_REVERSE_NESTED)
        .bytes(&parents.0)
        .u8(0)
        .u8(0)
        .i32(0);
    let result = aggregate_tree_blobs(&h, &parents.0, &tree.0).unwrap();
    assert_eq!(
        aggregate_tree_blobs_cached(&h, &parents.0, &tree.0, true).unwrap(),
        result
    );
    let mut c = Cursor::new(&result);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 2);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 0);
    assert_eq!(c.i32().unwrap(), 2);
    for key in [b"A", b"B"] {
        assert_eq!(c.i64().unwrap(), 1);
        assert_eq!(c.bytes().unwrap(), key);
    }
    assert_eq!(c.i32().unwrap(), 2);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 1);
    assert_eq!(c.remaining(), 0);
    let scored = nested.u8(AGG_TOP_HITS).i32(2).u8(0).u8(0).i32(0);
    assert!(matches!(
        decode_tree(&scored.0),
        Err(Status::InvalidArgument)
    ));
    assert!(crate::status::last_error().contains("scored aggregation under nested"));
}

#[test]
fn composite_results_tag_each_key_kind_independently() {
    let result = AggResult::Composite {
        buckets: vec![(
            vec![
                CompositeKeyValue::Missing,
                CompositeKeyValue::Long(-2),
                CompositeKeyValue::Double(-0.0),
                CompositeKeyValue::Term(vec![0, 255]),
            ],
            3,
        )],
        subs: vec![],
    };
    let mut out = Vec::new();
    encode_result(&result, &mut out).unwrap();
    let expected = Bytes::default()
        .i32(1)
        .i64(3)
        .u8(0)
        .u8(1)
        .i64(-2)
        .u8(2)
        .i64(i64::MIN)
        .u8(3)
        .bytes(&[0, 255]);
    assert_eq!(out, expected.0);
}

#[test]
fn composite_sources_check_intervals_missing_order_and_page_flags() {
    let head = Blob::default()
        .u8(1)
        .u8(AGG_COMPOSITE)
        .i32(5)
        .u8(1)
        .str("price");
    let source = head.clone().u8(1).u8(2);
    let mut trees = vec![
        (head.clone().u8(9), "composite values 9"),
        (source.clone().u8(3), "missing order 3"),
        (source.clone().u8(2).u8(3), "after flag 3"),
        (source.u8(2).u8(0).i32(1).u8(2), "sorted lead flag 2"),
    ];
    for interval in [0.0, f64::NAN, f64::INFINITY] {
        trees.push((head.clone().u8(3).u8(0).f64(interval), "histogram interval"));
    }
    for (tree, reason) in trees {
        assert!(matches!(decode_tree(&tree.0), Err(Status::InvalidArgument)));
        assert!(crate::status::last_error().contains(reason));
    }
    for source in [
        head.clone().u8(1),
        head.clone().u8(2).u8(2),
        // Daily rounding in UTC with no offset.
        head.u8(4)
            .u8(4)
            .raw(&Blob(Bytes::default().i64(0).i64(0).0)),
    ] {
        let tree = source.u8(2).u8(2).u8(0).i32(0).u8(0).u8(0).i32(0);
        let decoded = decode_tree(&tree.0).unwrap();
        let AggNode::Composite { sources, size, .. } = &decoded.nodes[0] else {
            panic!("expected composite")
        };
        assert_eq!(*size, 5);
        assert!(sources[0].missing_bucket);
        assert_eq!(
            sources[0].missing_order,
            lucene_aggs::bucket_aggs::MissingOrder::Last
        );
    }
}

#[test]
fn numeric_metrics_validate_scale_and_reject_trailing_bytes() {
    let metric = |scale| {
        Blob::default()
            .u8(1)
            .u8(AGG_METRIC)
            .u8(4)
            .f64(scale)
            .u8(2)
            .u8(NEED_MAX)
            .str("price")
            .u8(0)
            .i32(0)
    };
    let decoded = decode_tree(&metric(100.0).0).unwrap();
    assert!(matches!(decoded.nodes[0],
            AggNode::Metric { kind: ValueKind::Scaled(bits), source: Source::PointsMax, .. }
            if bits == 100.0f64.to_bits()));
    assert_eq!(
        wide_value_kind(&mut Cursor::new(&[3])).unwrap(),
        ValueKind::HalfFloat
    );
    // Trailing limits: none, the bucket limit, then the rewrite filters.
    let limits = |blob: Blob| decode_tree(&blob.0).map(|t| (t.bucket_limit, t.rewrite_filters));
    assert_eq!(
        limits(metric(1.0)),
        Ok((usize::MAX, DEFAULT_REWRITE_FILTERS))
    );
    assert_eq!(
        limits(metric(1.0).i32(10)),
        Ok((10, DEFAULT_REWRITE_FILTERS))
    );
    assert_eq!(limits(metric(1.0).i32(-1).i32(0)), Ok((usize::MAX, 0)));
    assert_eq!(limits(metric(1.0).i32(10).i32(5000)), Ok((10, 5000)));
    for input in [
        metric(-1.0),
        metric(f64::NAN),
        metric(1.0).i32(10).u8(0),
        metric(1.0).i32(10).i32(-1),
        metric(1.0).i32(10).i32(3000).u8(0),
    ] {
        assert!(matches!(
            decode_tree(&input.0),
            Err(Status::InvalidArgument)
        ));
    }
}

#[test]
fn terms_order_and_unsupported_script_and_top_hits_options() {
    for (wire, order) in [(1, TermsOrder::CountAsc), (3, TermsOrder::KeyDesc)] {
        assert_eq!(terms_order(&mut Cursor::new(&[wire])).unwrap(), order);
    }
    for (input, message) in [
        (&[1, AGG_SCRIPT_VALUES, 3][..], "script values mode 3"),
        (&[1, AGG_SCRIPT_METRIC, 255], "metric needs 0xff"),
        (&[1, AGG_TOP_HITS, 1, 0, 0, 0, 2], "top_hits sorted 2"),
    ] {
        assert!(matches!(decode_tree(input), Err(Status::InvalidArgument)));
        assert!(crate::status::last_error().contains(message));
    }
}
