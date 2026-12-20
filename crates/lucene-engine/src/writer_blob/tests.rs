#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
use super::test_support::Blob;
use super::*;

#[test]
fn vector_axes_are_independent_of_postings() {
    let blob = |flags, norm| {
        Blob::default()
            .i32(7)
            .u8(3)
            .u8(flags)
            .i32(2)
            .bytes(b"z")
            .i32(1)
            .u8(7)
            .i32(0)
            .i32(1)
            .i32(2)
            .bytes(b"payload")
            .bytes(b"a")
            .i32(1)
            .u8(3)
            .i32(1)
            .i32(3)
            .i32(4)
            .u8(norm)
            .i32(2)
            .bytes(b"z")
            .i32(1)
            .u8(0)
            .bytes(b"a")
            .i32(1)
            .u8(0)
    };
    for flags in [0, 1, 2, 3, 5, 7] {
        let b = blob(flags, 0);
        let mut vectors = Vec::new();
        let mut c = Cursor::new(&b.0);
        let inv = inverted_field(&mut c, &mut vectors).unwrap();
        assert!(inv
            .terms
            .iter()
            .all(|t| t.positions.is_empty() && t.offsets.is_empty()));
        assert_eq!(c.remaining(), 0);
        let tv = &vectors[0];
        assert_eq!(tv.field_number, 7);
        assert_eq!(tv.terms[0].term, b"a");
        assert_eq!(tv.terms[0].positions, (flags & 1 != 0).then_some(vec![1]));
        assert_eq!(
            tv.terms[1].start_offsets,
            (flags & 2 != 0).then_some(vec![1])
        );
        assert_eq!(tv.terms[1].end_offsets, (flags & 2 != 0).then_some(vec![2]));
        assert_eq!(
            tv.terms[0].payloads,
            (flags & 4 != 0).then_some(vec![vec![]])
        );
        assert_eq!(
            tv.terms[1].payloads,
            (flags & 4 != 0).then_some(vec![b"payload".to_vec()])
        );
    }
    for bad in [blob(4, 0), blob(8, 0), blob(1, 2)] {
        assert!(inverted_field(&mut Cursor::new(&bad.0), &mut Vec::new()).is_err());
    }
    let good = blob(7, 0);
    for end in 0..good.0.len() {
        assert!(inverted_field(&mut Cursor::new(&good.0[..end]), &mut Vec::new()).is_err());
    }
}

#[test]
fn every_value_kind_decodes() {
    let d = Blob::default()
        .i32(6)
        .i32(0)
        .u8(0)
        .bytes(b"s")
        .i32(0)
        .u8(1)
        .bytes(&[1, 2])
        .i32(0)
        .u8(2)
        .bytes(&7i32.to_le_bytes())
        .i32(0)
        .u8(3)
        .bytes(&7i64.to_le_bytes())
        .i32(0)
        .u8(4)
        .bytes(&1.5f32.to_le_bytes())
        .i32(0)
        .u8(5)
        .bytes(&1.5f64.to_le_bytes())
        .i32(0)
        .i32(2)
        .i32(1)
        .u8(0)
        .i64(7)
        .i32(1)
        .u8(1)
        .bytes(&[9])
        .i32(1)
        .i32(2)
        .bytes(&[0, 1, 2, 3]);
    let op = decode_op(
        &Blob::default()
            .u8(OP_ADD)
            .i32(1)
            .0
            .into_iter()
            .chain(d.0)
            .collect::<Vec<_>>(),
    );
    let Ok(Op::Add { docs, .. }) = op else {
        panic!("decoded");
    };
    let doc = &docs[0];
    assert_eq!(doc.stored.len(), 6);
    assert!(matches!(doc.stored[5].value, FieldValue::Double(v) if v == 1.5));
    assert!(matches!(doc.fields.doc_values[1].value, FieldValue::Binary(ref b) if b == &[9]));
    assert_eq!(doc.fields.points.len(), 1);
    for bad in [
        Blob::default()
            .i32(1)
            .i32(0)
            .u8(9)
            .bytes(b"x")
            .i32(0)
            .i32(0)
            .i32(0),
        Blob::default()
            .i32(1)
            .i32(0)
            .u8(2)
            .bytes(b"x")
            .i32(0)
            .i32(0)
            .i32(0),
        Blob::default()
            .i32(1)
            .i32(0)
            .u8(0)
            .bytes(&[0xff])
            .i32(0)
            .i32(0)
            .i32(0),
        Blob::default()
            .i32(0)
            .i32(1)
            .i32(0)
            .u8(3)
            .i32(0)
            .i32(0)
            .i32(0),
        Blob::default().i32(0).i32(0).i32(1).i32(0).u8(9).i32(0),
        Blob::default().i32(-1),
    ] {
        let blob: Vec<u8> = Blob::default()
            .u8(OP_ADD)
            .i32(1)
            .0
            .into_iter()
            .chain(bad.0)
            .collect();
        assert!(matches!(decode_op(&blob), Err(Status::Decode)));
    }
    // A freq whose positions or offsets cannot fit.
    let short = Blob::default()
        .i32(0)
        .i32(1)
        .i32(0)
        .u8(0)
        .i32(1)
        .bytes(b"t")
        .i32(1000)
        .u8(1);
    let blob: Vec<u8> = Blob::default()
        .u8(OP_ADD)
        .i32(1)
        .0
        .into_iter()
        .chain(short.0)
        .collect();
    assert!(matches!(decode_op(&blob), Err(Status::Decode)));
    let short = Blob::default()
        .i32(0)
        .i32(1)
        .i32(0)
        .u8(0)
        .i32(1)
        .bytes(b"t")
        .i32(1000)
        .u8(2);
    let blob: Vec<u8> = Blob::default()
        .u8(OP_ADD)
        .i32(1)
        .0
        .into_iter()
        .chain(short.0)
        .collect();
    assert!(matches!(decode_op(&blob), Err(Status::Decode)));
    let vector = Blob::default()
        .bytes(b"v")
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0)
        .i32(0)
        .i32(0)
        .i32(0)
        .i32(4)
        // float32, cosine, Lucene104HnswScalarQuantizedVectorsFormat(7 bits, 16, 100)
        .u8(0)
        .u8(2)
        .u8(2)
        .i32(16)
        .i32(100)
        .u8(2)
        .u8(0);
    let attributed = vector.clone().i32(1).bytes(b"k").bytes(b"v");
    assert_eq!(
        decode_field(&attributed.0).unwrap().0.attributes,
        vec![("k".to_string(), "v".to_string())]
    );
    assert!(decode_field(&vector.clone().i32(1).bytes(b"k").0).is_err());
    let vector = vector.i32(0);
    let (info, format) = decode_field(&vector.0).unwrap();
    assert_eq!(info.vector_dimension, 4);
    assert_eq!(info.vector_encoding, VectorEncoding::Float32);
    assert_eq!(
        info.vector_similarity_function,
        VectorSimilarityFunction::Cosine
    );
    assert_eq!(
        format,
        Some(KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::SevenBit, 16, 100).unwrap())
    );
    // A byte field is never quantized; a graph's bounds are Lucene's.
    let schema = |encoding: u8, kind: u8, m: i32| {
        let b = Blob::default()
            .bytes(b"v")
            .u8(0)
            .u8(0)
            .u8(0)
            .u8(0)
            .u8(0)
            .u8(0)
            .i32(0)
            .i32(0)
            .i32(0)
            .i32(4)
            .u8(encoding)
            .u8(0)
            .u8(kind);
        let b = match kind {
            1 | 4 | 5 => b.i32(m).i32(100),
            2 => b.i32(m).i32(100).u8(2),
            3 => b.u8(2),
            // `m` is the cluster size, the rerank encoding f16, the
            // quantizer bbq.
            6 => b.i32(m).u8(1).u8(0),
            // The quantizer erq2.
            7 | 8 => b.i32(m).i32(100).u8(4),
            _ => b,
        };
        b.u8(0).i32(0).0
    };
    // IVF: any field (a byte one keeps its raw vectors alone), a checked
    // cluster size.
    for encoding in [0, 1] {
        assert_eq!(
            decode_field(&schema(encoding, 6, 384)).unwrap().1,
            Some(KnnVectorsFormat::ivf(384, 1).unwrap())
        );
    }
    assert!(decode_field(&schema(0, 6, 8)).is_err());
    // Quantized HNSW: any field (a byte one gets the graph alone).
    for encoding in [0, 1] {
        assert_eq!(
            decode_field(&schema(encoding, 7, 16)).unwrap().1,
            Some(KnnVectorsFormat::hnsw_quantized(4, 16, 100).unwrap())
        );
    }
    assert!(decode_field(&schema(0, 7, 0)).is_err());
    // Disk HNSW likewise.
    for encoding in [0, 1] {
        assert_eq!(
            decode_field(&schema(encoding, 8, 16)).unwrap().1,
            Some(KnnVectorsFormat::hnsw_disk(4, 16, 100).unwrap())
        );
    }
    assert!(decode_field(&schema(0, 8, 0)).is_err());
    assert!(decode_field(&schema(0, 6, -1)).is_err());
    assert!(decode_field(&schema(1, 2, 16)).is_err());
    assert!(decode_field(&schema(1, 3, 16)).is_err());
    assert!(decode_field(&schema(1, 1, 16)).is_ok());
    // Hamming scoring is for byte (packed bit) fields only.
    assert_eq!(
        decode_field(&schema(1, 4, 16)).unwrap().1,
        Some(KnnVectorsFormat::hnsw_hamming(16, 100).unwrap())
    );
    assert!(decode_field(&schema(0, 4, 16)).is_err());
    // Half floats are for float fields only.
    assert_eq!(
        decode_field(&schema(0, 5, 16)).unwrap().1,
        Some(KnnVectorsFormat::hnsw_half_float(16, 100).unwrap())
    );
    assert!(decode_field(&schema(1, 5, 16)).is_err());
    assert!(decode_field(&schema(0, 1, 0)).is_err());
    assert!(decode_field(&schema(0, 1, 513)).is_err());
    assert_eq!(decode_field(&schema(0, 0, 0)).unwrap().1, None);
    assert!(decode_field(&schema(0, 9, 0)).is_err());
    assert_eq!(
        parse_vectors_format("hnsw:16:100"),
        Some(KnnVectorsFormat::hnsw(16, 100).unwrap())
    );
    assert_eq!(
        parse_vectors_format("hnsw_sq:3:32:200"),
        Some(
            KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::SingleBitQueryNibble, 32, 200)
                .unwrap()
        )
    );
    assert_eq!(
        parse_vectors_format("hnsw_hamming:8:64"),
        Some(KnnVectorsFormat::hnsw_hamming(8, 64).unwrap())
    );
    assert_eq!(
        parse_vectors_format("hnsw_half:8:64"),
        Some(KnnVectorsFormat::hnsw_half_float(8, 64).unwrap())
    );
    assert_eq!(
        parse_vectors_format("ivf:384:1"),
        Some(KnnVectorsFormat::ivf(384, 1).unwrap())
    );
    assert_eq!(
        parse_vectors_format("ivf:384:1:6"),
        Some(KnnVectorsFormat::ivf_quantized(384, 1, 6).unwrap())
    );
    assert_eq!(
        parse_vectors_format("hnsw_rq:11:16:100"),
        Some(KnnVectorsFormat::hnsw_quantized(11, 16, 100).unwrap())
    );
    assert_eq!(
        parse_vectors_format("hnsw_disk:0:16:100"),
        Some(KnnVectorsFormat::hnsw_disk(0, 16, 100).unwrap())
    );
    assert_eq!(
        parse_vectors_format("faiss:hnsw:16:100"),
        Some(KnnVectorsFormat::faiss(false, 16, 100).unwrap())
    );
    assert_eq!(
        parse_vectors_format("faiss:ivf:128:0"),
        Some(KnnVectorsFormat::faiss(true, 128, 0).unwrap())
    );
    assert_eq!(
        parse_vectors_format("sq:1"),
        Some(KnnVectorsFormat::scalar_quantized(
            ScalarEncoding::PackedNibble
        ))
    );
    for bad in [
        "",
        "hnsw",
        "hnsw:0:100",
        "hnsw_sq:9:16:100",
        "flat:1",
        "hnsw:a:b",
        "ivf:8:0",
        "ivf:384:4",
        "ivf:384",
        "ivf:384:1:13",
        "ivf:384:1:x",
        "hnsw_rq:12:16:100",
        "hnsw_rq:4:0:100",
        "hnsw_rq:4:16",
        "hnsw_disk:12:16:100",
        "hnsw_disk:0:0:100",
        "hnsw_disk:0:16",
        "faiss:hnsw:0:100",
        "faiss:ivf:0:0",
        "faiss:ivf:70000:0",
        "faiss:flat:16:100",
    ] {
        assert_eq!(parse_vectors_format(bad), None, "{bad}");
    }
    assert!(decode_user_data(&Blob::default().i32(0).u8(0).0).is_err());
}

#[test]
fn faiss_pq_schema_matches_reopened_attributes() {
    for (kind, ivf, bits, attr) in [
        (11, 0, 8, "faiss:hnsw:16:100:pq:4:8"),
        (12, 1, 5, "faiss_stock:ivf:16:0:pq:4:5"),
    ] {
        let beam = if ivf == 1 { 0 } else { 100 };
        let bytes = Blob::default()
            .u8(0)
            .u8(0)
            .u8(kind)
            .i32(16)
            .i32(beam)
            .u8(ivf)
            .i32(4)
            .u8(bits)
            .0;
        let (_, _, format) = decode_vector_schema(&mut Cursor::new(&bytes)).unwrap();
        assert_eq!(format, parse_vectors_format(attr));
        assert_eq!(format.unwrap().faiss_encoder(), Some((4, bits)));
        assert!(decode_vector_schema(&mut Cursor::new(&bytes[..bytes.len() - 1])).is_err());
    }
    for attr in [
        "faiss:hnsw:16:100:pq:4:4",
        "faiss_stock:ivf:4:0:pq:1025:8",
        "faiss:ivf:4:0:pq:4:0",
    ] {
        assert!(parse_vectors_format(attr).is_none());
    }
}

#[test]
fn extended_product_schema_matches_reopened_attributes() {
    let ivf = KnnVectorsFormat::ivf(384, 1)
        .unwrap()
        .with_product(12, 6)
        .unwrap();
    let rq = KnnVectorsFormat::hnsw_quantized(0, 16, 100)
        .unwrap()
        .with_product(4, 8)
        .unwrap();
    let disk = KnnVectorsFormat::hnsw_disk(0, 16, 100)
        .unwrap()
        .with_product(8, 1)
        .unwrap();
    let cases = [
        (
            Blob::default()
                .u8(0)
                .u8(0)
                .u8(6)
                .i32(384)
                .u8(1)
                .u8(19)
                .i32(12)
                .u8(6)
                .0,
            ivf,
            "ivf:384:1:19:pq:12:6",
        ),
        (
            Blob::default()
                .u8(0)
                .u8(0)
                .u8(7)
                .i32(16)
                .i32(100)
                .u8(19)
                .i32(4)
                .u8(8)
                .0,
            rq,
            "hnsw_rq:19:16:100:pq:4:8",
        ),
        (
            Blob::default()
                .u8(0)
                .u8(0)
                .u8(8)
                .i32(16)
                .i32(100)
                .u8(19)
                .i32(8)
                .u8(1)
                .0,
            disk,
            "hnsw_disk:19:16:100:pq:8:1",
        ),
    ];
    for (bytes, want, attr) in cases {
        let (_, _, format) = decode_vector_schema(&mut Cursor::new(&bytes)).unwrap();
        assert_eq!(format, Some(want));
        assert_eq!(parse_vectors_format(attr), Some(want));
        assert!(decode_vector_schema(&mut Cursor::new(&bytes[..bytes.len() - 1])).is_err());
    }
    let bad_bits = Blob::default()
        .u8(0)
        .u8(0)
        .u8(6)
        .i32(384)
        .u8(1)
        .u8(19)
        .i32(12)
        .u8(9)
        .0;
    assert!(decode_vector_schema(&mut Cursor::new(&bad_bits)).is_err());
    let bad_m = Blob::default()
        .u8(0)
        .u8(0)
        .u8(7)
        .i32(16)
        .i32(100)
        .u8(19)
        .i32(-1)
        .u8(8)
        .0;
    assert!(decode_vector_schema(&mut Cursor::new(&bad_m)).is_err());
    for attr in [
        "ivf:384:1:19",
        "ivf:384:1:4:pq:12:8",
        "ivf:384:1:19:pq:0:8",
        "ivf:384:1:19:pq:12:9",
        "hnsw_rq:19:16:100",
        "hnsw_rq:4:16:100:pq:4:8",
        "hnsw_disk:19:16:100:pq:2000:8",
        "hnsw_disk:19:0:100:pq:4:8",
    ] {
        assert_eq!(parse_vectors_format(attr), None, "{attr}");
    }
}

fn analyzed_operation(filter: &str, options: u8, norm: u8, text: &[u8]) -> Vec<u8> {
    let spec = crate::analysis::test_support::spec(&[], ("whitespace", &[]), &[(filter, &[])], &[]);
    let registration = Blob::default().bytes(&spec).bytes(b"BM25").0;
    let id = crate::analysis::register(&registration).unwrap();
    Blob::default()
        .u8(OP_ADD)
        .i32(1)
        .i32(0)
        .i32(1)
        .i32(7)
        .u8(2)
        .i32(i32::try_from(id).unwrap())
        .u8(options)
        .u8(norm)
        .bytes(b"body")
        .i32(2)
        .bytes(text)
        .bytes(b"fox")
        .i32(0)
        .i32(0)
        .0
}

#[test]
fn analyzed_instances_preserve_frequency_positions_offsets_and_norm_mode() {
    for (options, norm) in [(1, 0), (2, 1), (3, 2), (4, 1)] {
        let blob = analyzed_operation("lowercase", options, norm, b"Fox FOX");
        let Op::Add { docs, .. } = decode_op(&blob).unwrap() else {
            panic!("expected an add")
        };
        let field = &docs[0].fields.inverted[0];
        assert_eq!(field.field_number, 7);
        assert_eq!(field.norm, (norm != 0).then_some(3));
        assert_eq!(field.terms.len(), 1);
        let term = field.terms.get(0);
        assert_eq!(term.term, b"fox");
        assert_eq!(term.freq, if options == 1 { 1 } else { 3 });
        assert_eq!(
            term.positions,
            if options >= 3 { &[0, 1, 102][..] } else { &[] }
        );
        assert_eq!(
            term.offsets,
            if options == 4 {
                &[(0, 3), (4, 7), (8, 11)][..]
            } else {
                &[]
            }
        );
    }
}

#[test]
fn analyzed_fields_refuse_bad_metadata_and_incompatible_term_frequencies() {
    for (options, norm, text) in [(0, 0, b"x" as &[u8]), (4, 3, b"x"), (4, 1, b"\xff")] {
        let blob = analyzed_operation("lowercase", options, norm, text);
        assert!(matches!(decode_op(&blob), Err(Status::Decode)));
    }
    for options in [1, 3] {
        let blob = analyzed_operation("delimitedTermFrequency", options, 1, b"fox fox|3");
        assert!(matches!(decode_op(&blob), Err(Status::InvalidArgument)));
        assert!(crate::status::last_error().contains("TermFrequencyAttribute"));
    }
}

#[test]
fn faiss_schemas_keep_similarity_and_reject_byte_vectors() {
    for (kind, similarity, expected) in [
        (9, 1, VectorSimilarityFunction::DotProduct),
        (10, 3, VectorSimilarityFunction::MaximumInnerProduct),
    ] {
        let schema = |encoding| {
            Blob::default()
                .u8(encoding)
                .u8(similarity)
                .u8(kind)
                .i32(16)
                .i32(100)
                .u8(0)
        };
        let (encoding, sim, format) = decode_vector_schema(&mut Cursor::new(&schema(0).0)).unwrap();
        assert_eq!(encoding, VectorEncoding::Float32);
        assert_eq!(sim, expected);
        let format = format.unwrap();
        assert_eq!(format.faiss_params(), Some((false, 16, 100)));
        assert_eq!(format.faiss_is_stock(), kind == 10);
        assert_eq!(
            decode_vector_schema(&mut Cursor::new(&schema(1).0)),
            Err(Status::InvalidArgument)
        );
        assert!(crate::status::last_error().contains("float vectors only"));
    }
    for bad in [[2, 0, 0], [0, 4, 0], [0, 0, 255]] {
        assert_eq!(
            decode_vector_schema(&mut Cursor::new(&bad)),
            Err(Status::Decode)
        );
    }
}
