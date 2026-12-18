use super::{index, open};
use crate::join::resolve;
use crate::queries::{NODE_JOIN, NODE_POINT_RANGE_OR_DV};
use crate::query_blob::{
    decode_query, JvmQuery, NODE_BOOLEAN, NODE_BOOST, NODE_CONSTANT_SCORE, NODE_DISMAX, QUERY_TREE,
};
use crate::status::Status;
use crate::writer_blob::test_support::Blob;
use lucene_search::similarities::{Bm25Similarity, PerFieldSimilarity};
use lucene_store::{DataOutput, Directory};

// Only A has a child in [0,15]. Wrap the join to exercise the traversal that
// gathers point and term dependencies before resolving the two query sides.
fn request() -> JvmQuery {
    let blob = Blob::default()
        .u8(QUERY_TREE)
        .u8(NODE_DISMAX)
        .f32(0.0)
        .i32(2)
        .u8(NODE_CONSTANT_SCORE)
        .f32(1.0)
        .u8(NODE_BOOST)
        .f32(2.0)
        .u8(NODE_JOIN)
        .bytes(b"family")
        .u8(2)
        .i32(1)
        .i32(1)
        .u8(0)
        .bytes(b"kind")
        .bytes(b"parent")
        .u8(NODE_BOOLEAN)
        .i32(0)
        .i32(2)
        .u8(0)
        .u8(0)
        .bytes(b"kind")
        .bytes(b"child")
        .u8(1)
        .u8(NODE_POINT_RANGE_OR_DV)
        .bytes(b"price")
        .i64(0)
        .i64(15)
        .u8(0)
        .bytes(b"kind")
        .bytes(b"absent");
    decode_query(&blob.0).unwrap()
}

#[test]
fn parent_join_resolves_a_filtered_child_across_leaf_ordinals() {
    let (dir, generation) = index(true);
    let h = open(&dir, generation, &[2, 2]);
    let sim = PerFieldSimilarity::new(std::sync::Arc::new(Bm25Similarity::default()));
    let q = resolve(&h, request(), Some(&sim)).unwrap();
    let JvmQuery::Boolean(b) = &q else {
        panic!("expected a boolean join")
    };
    assert!(!lucene_search::join::has_late_joins(b));
    let (hits, total, lower) = crate::reader_search::search(&h, &q, 4, 10, Some(&sim)).unwrap();
    assert_eq!((total, lower), (1, false));
    assert_eq!(hits[0].doc_id, 3);
}

#[test]
fn join_reports_the_input_that_failed_to_open() {
    for (suffix, what) in [(".doc", "postings"), (".kdi", "points")] {
        let (dir, generation) = index(false);
        let file = dir
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap();
        let mut bytes = dir.open(&file).unwrap().to_vec();
        bytes[0] ^= 1;
        dir.delete_file(&file).unwrap();
        let mut output = dir.create_output(&file).unwrap();
        output.write_bytes(&bytes);
        output.close().unwrap();
        let h = open(&dir, generation, &[4]);
        assert!(
            matches!(resolve(&h, request(), None), Err(Status::Decode)),
            "{file}"
        );
        assert!(crate::status::last_error().contains(what));
    }
}
