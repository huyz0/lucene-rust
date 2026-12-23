use super::*;
use crate::query_blob::test_support::Blob;
use crate::writer_blob::test_support::Blob as Request;

#[test]
fn nested_geo_sort_retains_child_conversion_and_missing_distance() {
    let parents = Blob::tree().term("kind", "root");
    let children = Blob::tree().term("kind", "point");
    let geo = |comparator| {
        Blob::default()
            .str("coords")
            .f64(0.0)
            .u8(comparator)
            .i32(1)
            .f64(10.0)
            .f64(-45.0)
            .f64(1000.0)
            .bytes(&parents.0)
            .bytes(&children.0)
            .i32(3)
    };
    for (flags, selector) in [
        (0, Selector::Min),
        (SORT_MAX, Selector::Max),
        (SORT_MODE_SUM, Selector::Sum),
        (SORT_MODE_AVG, Selector::Avg),
    ] {
        let input = geo(2);
        let mut c = Cursor::new(&input.0);
        let (key, lucene) = decode_geo_sort(&mut c, SORT_NESTED | SORT_REVERSE | flags).unwrap();
        assert!(!lucene);
        assert_eq!(c.remaining(), 0);
        assert_eq!(key.field, "coords");
        assert_eq!(key.selector, selector);
        assert!(key.reverse);
        assert_eq!(
            key.missing,
            lucene_util::numeric_utils::double_to_sortable_long(f64::INFINITY)
        );
        let nested = key.nested.unwrap();
        assert_eq!(nested.max_children, 3);
        assert_ne!(nested.parents, nested.children);
        let ChildConvert::Geo(sort) = &nested.convert else {
            panic!("expected geo converter")
        };
        assert!(sort.plane);
        assert_eq!(sort.origins, [(10.0, -45.0)]);
        assert_eq!(sort.unit_meters, 1000.0);
    }
    for (flags, comparator) in [
        (SORT_NESTED, 0),
        (SORT_NESTED | SORT_MODE_MEDIAN, 1),
        (SORT_UNINVERTED, 1),
    ] {
        assert!(matches!(
            decode_geo_sort(&mut Cursor::new(&geo(comparator).0), flags),
            Err(Status::InvalidArgument)
        ));
    }
}

#[test]
fn comparator_sources_validate_missing_values_and_inverse_scale() {
    let field = |missing| Request::default().bytes(b"price").i64(missing);
    let decode = |b: Request, ty, flags| decode_opensearch_sort(&mut Cursor::new(&b.0), ty, flags);
    for key in [
        decode(field(0), SORT_HALF_FLOAT, SORT_REVERSE),
        decode(
            field(0).i64(0.01f64.to_bits() as i64),
            SORT_SCALED_FLOAT,
            SORT_REVERSE | SORT_MAX,
        ),
    ] {
        let key = key.unwrap();
        assert_eq!(key.field, "price");
        assert!(key.reverse);
        assert!(key.rewritten.is_some());
    }
    for err in [
        decode(field(i64::MAX), SORT_HALF_FLOAT, 0),
        decode(field(0).i64(0), SORT_SCALED_FLOAT, 0),
        decode(field(0), SORT_UNSIGNED_LONG, SORT_MAX | SORT_MODE_AVG),
        decode(field(0), SORT_UNSIGNED_LONG, SORT_NESTED),
    ] {
        assert!(matches!(err, Err(Status::InvalidArgument)));
    }
}

#[test]
fn sort_and_metric_blobs_reject_unsupported_options_and_trailing_data() {
    assert!(matches!(
        decode_sort(&[1, SORT_DOC, 0, 0, 0x80]),
        Err(Status::InvalidArgument)
    ));
    assert!(crate::status::last_error().contains("unknown options 0x80"));
    for blob in [
        &[1, SORT_SCRIPT, SORT_MAX][..],
        &[1, SORT_DOC, SORT_UNINVERTED],
        &[1, 255, 0],
        &[1, SORT_DOC, 0, 0, 0, 0, 0, 0, 0, 7],
    ] {
        assert!(matches!(decode_sort(blob), Err(Status::InvalidArgument)));
    }
    assert!(matches!(
        decode_metrics(&[u8::MAX]),
        Err(Status::InvalidArgument)
    ));
}

fn hybrid_reader() -> JvmReaderHandle {
    use lucene_index::document::{
        Document, NumericDocValuesField, SortedDocValuesField, Store, StringField,
    };
    use lucene_store::Directory;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = lucene_index::index_writer::IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        crate::writer::VERSION,
    )
    .unwrap();
    for (rank, label, visible) in [(30, "A", "yes"), (10, "B", "yes"), (5, "C", "no")] {
        let mut doc = Document::new();
        doc.add(StringField::new("kind", "all", Store::No));
        doc.add(StringField::new("visible", visible, Store::No));
        doc.add(NumericDocValuesField::new("rank", rank));
        doc.add(SortedDocValuesField::new(
            "label",
            label.as_bytes().to_vec(),
        ));
        writer.add_fields_document(&doc).unwrap();
    }
    let generation = writer.commit().unwrap().generation;
    let bytes = dir
        .open(&format!(
            "segments_{}",
            lucene_util::base36::to_base36(generation)
        ))
        .unwrap();
    crate::reader_handle::open_reader("memory", &dir, &bytes, generation, None, &[3], None, &[])
        .unwrap()
}

#[test]
fn hybrid_replacement_keeps_the_winning_group_and_all_aggregation_docs() {
    let reader = hybrid_reader();
    let sort = Request::default()
        .u8(1)
        .u8(SORT_LONG)
        .u8(0)
        .bytes(b"rank")
        .i64(0)
        .u8(0)
        .u8(0)
        .i32(0);
    let request = Request::default()
        .u8(1)
        .bytes(&Blob::tree().term("kind", "all").0)
        .i32(1)
        .i32(0)
        .u8(HYBRID_SORT | HYBRID_POST_FILTER | HYBRID_RETURN_DOCS | HYBRID_COLLAPSE)
        .bytes(&Blob::tree().term("visible", "yes").0)
        .i64(100)
        .bytes(&sort.0);
    for (field, kind) in [("label", COLLAPSE_KEYWORD), ("rank", COLLAPSE_NUMERIC)] {
        let input = request.clone().bytes(field.as_bytes()).u8(kind);
        let result = search_hybrid_blobs(&reader, &input.0).unwrap();
        let mut c = Cursor::new(&result);
        assert_eq!(c.i32().unwrap(), 1);
        assert_eq!(c.i64().unwrap(), 2);
        assert!(f32::from_bits(c.i32().unwrap() as u32) > 0.0);
        assert_eq!(c.u8().unwrap(), 0);
        assert_eq!(c.i32().unwrap(), 1);
        assert_eq!(c.i32().unwrap(), 1);
        assert!(f32::from_bits(c.i32().unwrap() as u32) > 0.0);
        assert_eq!(c.i64().unwrap(), 10);
        if kind == COLLAPSE_KEYWORD {
            assert_eq!(c.u8().unwrap(), COLLAPSE_VALUE_BYTES);
            assert_eq!(c.bytes().unwrap(), b"B");
        } else {
            assert_eq!(c.u8().unwrap(), COLLAPSE_VALUE_LONG);
            assert_eq!(c.i64().unwrap(), 10);
        }
        assert!(c.bytes().unwrap().is_empty());
        assert_eq!(c.i32().unwrap(), 2);
        assert_eq!(c.i32().unwrap(), 3);
        for id in 0..3 {
            assert_eq!(c.i32().unwrap(), id);
            assert!(f32::from_bits(c.i32().unwrap() as u32) > 0.0);
        }
        assert_eq!(c.remaining(), 0);
    }
    assert_eq!(
        search_hybrid_blobs(&reader, &request.bytes(b"label").u8(2).0),
        Err(Status::InvalidArgument)
    );
}

#[test]
fn hybrid_rejects_minimum_scores_and_collapse_without_sort() {
    let reader = hybrid_reader();
    let query = Blob::tree().term("kind", "all");
    let minimum = Blob::default()
        .u8(crate::query_blob::QUERY_MIN_SCORE)
        .f32(0.5)
        .raw(&query);
    let request = |q: &Blob| Request::default().u8(1).bytes(&q.0).i32(1).i32(0);
    let terminated = Blob::default()
        .u8(1)
        .u8(SORT_DOC)
        .u8(0)
        .u8(0)
        .u8(SORT_TERMINATE_AFTER)
        .i32(1)
        .i32(0);
    for (blob, message) in [
        (
            request(&query).u8(HYBRID_SORT).i64(10).bytes(&terminated.0),
            "sorted hybrid search with terminate_after",
        ),
        (request(&minimum).u8(0), "sub-query with min_score"),
        (
            request(&query).u8(HYBRID_POST_FILTER).bytes(&minimum.0),
            "post filter with min_score",
        ),
        (
            request(&query).u8(HYBRID_COLLAPSE),
            "collapse without its sort",
        ),
    ] {
        assert_eq!(
            search_hybrid_blobs(&reader, &blob.0),
            Err(Status::InvalidArgument)
        );
        assert!(crate::status::last_error().contains(message));
    }
}

#[test]
fn only_unlimited_hits_use_the_exhaustive_sentinel() {
    assert_eq!(hits_threshold(-1), 0);
    assert_eq!(hits_threshold(10_000), 10_000);
    assert_eq!(hits_threshold(i64::MAX - 1), i64::MAX as u64 - 1);
    assert_eq!(hits_threshold(i64::MAX), u64::MAX);
}
