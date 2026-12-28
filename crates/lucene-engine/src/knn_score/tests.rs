#![cfg(test)]
use super::*;

#[test]
fn hamming_bit_aligns_at_the_low_end() {
    // BigInteger(1, {1, 0xff}) xor BigInteger(1, {0xff}): 0x01 and 0x00 high byte, 0xff ^ 0xff.
    assert_eq!(hamming_bit_bytes(&[1, 0xff], &[0xff]), 1);
    assert_eq!(hamming_bit_bytes(&[0xff], &[1, 0xff]), 1);
    assert_eq!(hamming_bit_bytes(&[0xf0, 0x0f], &[0x0f, 0xf0]), 16);
    assert_eq!(hamming_bit_bytes(&[], &[0xff, 0x01]), 9);
}

#[test]
fn first_binary_value_reads_the_custom_encoding() {
    // count 2, then (len 2, "ab"), (len 1, "z").
    let raw = [2u8, 2, b'a', b'b', 1, b'z'];
    assert_eq!(first_binary_value(&raw), Some(&b"ab"[..]));
    assert_eq!(first_binary_value(&[0]), None);
    assert_eq!(first_binary_value(&[1, 5, 1]), None);
    assert_eq!(first_binary_value(&[]), None);
}
use crate::query_blob::test_support::Blob;

fn node(space: u8, data_type: u8, target: Blob) -> Blob {
    Blob::default()
        .u8(NODE_KNN_SCORE)
        .term("f", "x")
        .str("v")
        .u8(space)
        .u8(data_type)
        .u8(0)
        .raw(&target)
        .u8(0)
}

fn decoded(blob: &Blob) -> std::result::Result<Clause, Status> {
    let mut c = Cursor::new(&blob.0);
    let mut nodes = 0;
    crate::query_blob::decode_node(&mut c, 0, &mut nodes)
}

fn source(space: Space, half_cosine: bool, target: Target) -> KnnScoreSource {
    let norm = match &target {
        Target::Floats(q) => q.iter().fold(0.0f32, |n, x| n + x * x),
        Target::Bytes(_) => 0.0,
    };
    KnnScoreSource {
        field: "v".into(),
        space,
        data_type: DataType::Float,
        half_cosine,
        target,
        norm,
        painless: None,
    }
}

#[test]
fn decodes_and_refuses_bad_nodes() {
    let floats = Blob::default().u8(0).i32(2).f32(0.5).f32(1.0);
    let bytes = Blob::default().u8(1).bytes(&[1, 2]);
    assert!(decoded(&node(0, 0, floats.clone())).is_ok());
    assert!(decoded(&node(5, 1, bytes.clone())).is_ok());
    let long = Blob::default().u8(1).bytes(&[0, 0, 0, 0, 0, 0, 0, 5]);
    assert!(
        decoded(&node(6, 3, long.clone())).is_ok(),
        "hammingbit over a long"
    );
    assert!(
        decoded(&node(6, 1, bytes.clone())).is_ok(),
        "hammingbit over binary"
    );
    assert!(
        decoded(&node(6, 3, bytes.clone())).is_err(),
        "a long target is 8 bytes"
    );
    assert!(decoded(&node(6, 0, floats.clone())).is_err(), "space");
    assert!(decoded(&node(0, 3, floats.clone())).is_err(), "data type");
    assert!(
        decoded(&node(0, 1, floats.clone())).is_err(),
        "floats for a byte field"
    );
    assert!(
        decoded(&node(0, 0, bytes.clone())).is_err(),
        "bytes for a float field"
    );
    assert!(
        decoded(&node(5, 0, floats.clone())).is_err(),
        "hamming over floats"
    );
    assert!(
        decoded(&node(0, 1, Blob::default().u8(2))).is_err(),
        "target kind"
    );
    let with = |data_type: u8, target: &Blob, formula: Blob| {
        let mut b = node(0, data_type, target.clone());
        b.0.pop();
        decoded(&b.raw(&formula))
    };
    let program = |function: u8| Blob::default().u8(1).u8(function).f32(1.0).i32(1).u8(2);
    assert!(with(0, &floats, program(0)).is_ok(), "painless");
    assert!(with(1, &bytes, program(4)).is_ok(), "painless over bytes");
    assert!(
        with(1, &bytes, program(5)).is_err(),
        "a norm over a byte field"
    );
    assert!(with(0, &floats, Blob::default().u8(2)).is_err(), "formula");
}

#[test]
fn float_spaces_score_as_the_script() {
    let q = vec![1.0f32, -2.0, 0.5];
    let v = [0.5f32, 1.0, -1.5];
    let s =
        |space, half| source(space, half, Target::Floats(q.clone().into())).score_floats(&q, &v);
    // Squared distance 0.25 + 9 + 4 = 13.25; l1 0.5 + 3 + 2 = 5.5; linf 3.
    assert_eq!(s(Space::L2, false), 1.0 / 14.25);
    assert_eq!(s(Space::L1, false), 1.0 / 6.5);
    assert_eq!(s(Space::LInf, false), 1.0 / 4.0);
    // Inner product 0.5 - 2 - 0.75 = -2.25 scales to 1 / 3.25.
    assert_eq!(s(Space::InnerProduct, false), 1.0 / 3.25);
    let cos = (-2.25f64 / (5.25f64 * 3.5).sqrt()) as f32;
    assert_eq!(s(Space::Cosine, false), 1.0 + cos);
    assert_eq!(s(Space::Cosine, true), ((1.0 + cos) / 2.0).max(0.0));
    // A positive inner product scales to ip + 1.
    assert_eq!(
        source(Space::InnerProduct, false, Target::Floats(q.clone().into())).score_floats(&q, &q),
        5.25 + 1.0
    );
}

#[test]
fn byte_spaces_score_as_the_script() {
    let q = vec![3u8, 0xFE, 1];
    let v = [1u8, 2, 0xFF];
    let s = |space| source(space, false, Target::Bytes(q.clone().into())).score_bytes(&q, &v);
    // Signed: q = (3, -2, 1), v = (1, 2, -1).
    assert_eq!(s(Space::L2), 1.0 / (1.0 + 4.0 + 16.0 + 4.0));
    assert_eq!(s(Space::L1), 1.0 / (1.0 + 8.0));
    assert_eq!(s(Space::LInf), 1.0 / 5.0);
    assert_eq!(
        s(Space::InnerProduct),
        scale_max_inner_product_score(3.0 - 4.0 - 1.0)
    );
    // Hamming over the raw bits: 3^1 = 2 (1 bit), 0xFE^2 = 0xFC (6), 1^0xFF = 0xFE (7).
    assert_eq!(s(Space::Hamming), 1.0 / 15.0);
}

#[test]
fn equality_names_the_target_and_zero_byte_cosine_is_nan() {
    let a = source(Space::L2, false, Target::Floats(vec![1.0, 2.0].into()));
    let b = source(Space::L2, false, Target::Floats(vec![1.0, 3.0].into()));
    assert!(!lucene_search::values_source::same_values(&a, &b));
    assert!(lucene_search::values_source::same_values(&a, &a.clone()));
    let c = source(Space::Cosine, false, Target::Bytes(vec![1, 2].into()));
    assert!(c.score_bytes(&[1, 2], &[0, 0]).is_nan());
}

#[test]
fn decoder_checks_space_type_and_cosine_before_scoring() {
    let target = Blob::default().u8(0).i32(1).f32(1.0);
    for space in 1..=4 {
        assert!(decoded(&node(space, 2, target.clone())).is_ok());
    }
    for (space, kind, half) in [(7, 0, 0), (0, 4, 0), (1, 0, 2)] {
        let blob = Blob::default()
            .u8(NODE_KNN_SCORE)
            .term("f", "x")
            .str("v")
            .u8(space)
            .u8(kind)
            .u8(half)
            .raw(&target)
            .u8(0);
        assert!(matches!(decoded(&blob), Err(Status::InvalidArgument)));
    }
}

fn vector_index() -> lucene_search::directory_reader::DirectoryReader {
    use lucene_index::document::{
        BinaryDocValuesField, Document, KnnByteVectorField, KnnFloatVectorField,
        SortedNumericDocValuesField, VectorSimilarityFunction,
    };
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = lucene_index::index_writer::IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        lucene_index::merge_policy::upgrade::LATEST,
    )
    .unwrap();
    for x in 1..=3u8 {
        let mut doc = Document::new();
        let similarity = VectorSimilarityFunction::Euclidean;
        doc.add(KnnFloatVectorField::new("dense", vec![f32::from(x)], similarity).unwrap());
        if x != 2 {
            doc.add(KnnFloatVectorField::new("v", vec![f32::from(x)], similarity).unwrap());
            doc.add(KnnByteVectorField::new("bytes", vec![x, 0xff], similarity).unwrap());
            doc.add(BinaryDocValuesField::new(
                "fp32",
                f32::from(x).to_be_bytes().to_vec(),
            ));
            doc.add(BinaryDocValuesField::new(
                "fp16",
                0xc000_u16.to_le_bytes().to_vec(),
            ));
            doc.add(BinaryDocValuesField::new("raw", vec![x, 0xff]));
            doc.add(BinaryDocValuesField::new("packed", vec![2, 1, x, 1, 0xff]));
            doc.add(SortedNumericDocValuesField::new("bits", 15));
            doc.add(SortedNumericDocValuesField::new("bits", i64::from(x)));
        }
        writer.add_fields_document(&doc).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    lucene_search::directory_reader::DirectoryReader::open(&dir).unwrap()
}

#[test]
fn sparse_vector_scores_follow_document_ids_even_in_reverse() {
    let reader = vector_index();
    let ctx = ValuesContext::for_reader(&reader.segment_readers()[0]);
    for (field, kind, target) in [
        ("v", DataType::Float, Target::Floats(vec![1.0].into())),
        ("bytes", DataType::Byte, Target::Bytes(vec![1, 0xff].into())),
    ] {
        let mut s = source(Space::L2, false, target);
        s.field = field.into();
        s.data_type = kind;
        assert!(!s.needs_scores());
        assert!(s.is_cacheable(&ctx, 0));
        assert!(s.describe().contains(field));
        let mut values = s.get_values(&ctx, 0, None).unwrap();
        assert!(values.advance_exact(2).unwrap());
        assert_eq!(values.double_value().unwrap(), f64::from(0.2f32));
        assert!(!values.advance_exact(1).unwrap());
        assert!(values.advance_exact(0).unwrap());
        assert_eq!(values.double_value().unwrap(), 1.0);

        let formula = Blob::default().u8(0).f32(0.0).i32(1).u8(2);
        let plain = s.clone();
        s.painless = Some(Arc::new(
            crate::knn_painless::decode(&mut Cursor::new(&formula.0)).unwrap(),
        ));
        assert!(!lucene_search::values_source::same_values(&plain, &s));
        let mut script = s.get_values(&ctx, 0, None).unwrap();
        assert!(script.advance_exact(2).unwrap());
        assert_eq!(script.double_value().unwrap(), 4.0);
        assert!(
            matches!(script.advance_exact(1), Err(Error::IllegalArgument(m)) if m.contains("document [1]") && m.contains(field))
        );
    }
}

#[test]
fn doc_values_preserve_endianness_and_use_the_first_packed_or_smallest_numeric_value() {
    let reader = vector_index();
    let ctx = ValuesContext::for_reader(&reader.segment_readers()[0]);
    for (field, kind, space, target, expected) in [
        (
            "fp32",
            DataType::Float,
            Space::L2,
            Target::Floats(vec![1.0].into()),
            1.0,
        ),
        (
            "fp16",
            DataType::HalfFloat,
            Space::L2,
            Target::Floats(vec![-1.0].into()),
            0.5,
        ),
        (
            "raw",
            DataType::Byte,
            Space::Hamming,
            Target::Bytes(vec![1, 0xfe].into()),
            0.5,
        ),
        (
            "packed",
            DataType::Byte,
            Space::HammingBit,
            Target::Bytes(vec![0, 1].into()),
            1.0,
        ),
        (
            "bits",
            DataType::Long,
            Space::HammingBit,
            Target::Bytes(1i64.to_be_bytes().into()),
            1.0,
        ),
    ] {
        let mut s = source(space, false, target);
        s.field = field.into();
        s.data_type = kind;
        let mut values = s.get_values(&ctx, 0, None).unwrap();
        assert!(values.advance_exact(0).unwrap(), "{field}");
        assert_eq!(values.double_value().unwrap(), expected, "{field}");
        assert!(!values.advance_exact(1).unwrap(), "{field}");
    }
}

#[test]
fn zero_norm_and_opposite_vectors_have_distinct_half_cosine_scores() {
    let reader = vector_index();
    let ctx = ValuesContext::for_reader(&reader.segment_readers()[0]);
    for (target, score) in [(0.0, 0.5), (-1.0, 0.0)] {
        let mut s = source(Space::Cosine, true, Target::Floats(vec![target].into()));
        s.field = "dense".into();
        let mut values = s.get_values(&ctx, 0, None).unwrap();
        assert!(values.advance_exact(1).unwrap());
        assert_eq!(values.double_value().unwrap(), score);
        s.field = "absent".into();
        assert!(!s
            .get_values(&ctx, 0, None)
            .unwrap()
            .advance_exact(1)
            .unwrap());
    }
    let mut s = source(Space::Cosine, false, Target::Bytes(vec![0, 0].into()));
    s.data_type = DataType::Byte;
    s.field = "bytes".into();
    let mut values = s.get_values(&ctx, 0, None).unwrap();
    assert!(
        matches!(values.advance_exact(0),Err(Error::IllegalArgument(m)) if m.contains("invalid score") && m.contains("doc [0]"))
    );
}
