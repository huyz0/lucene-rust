use super::*;

#[test]
fn source_visitor_stops_after_the_first_binary_source_only() {
    let mut source = SourceOnly {
        number: 7,
        value: None,
    };
    assert!(matches!(source.needs_field(3).unwrap(), VisitStatus::No));
    assert!(matches!(source.needs_field(7).unwrap(), VisitStatus::Yes));
    source.string_field(7, "unrelated").unwrap();
    source.int_field(7, 1).unwrap();
    source.long_field(7, 2).unwrap();
    source.float_field(7, 3.0).unwrap();
    source.double_field(7, 4.0).unwrap();
    assert!(source.value.is_none());
    assert!(matches!(source.needs_field(7).unwrap(), VisitStatus::Yes));
    source.binary_field(7, br#"{"x":1}"#).unwrap();
    assert!(matches!(source.needs_field(7).unwrap(), VisitStatus::Stop));
    assert_eq!(source.value.unwrap(), br#"{"x":1}"#);
}

#[test]
fn deferred_source_emits_only_a_marker_and_preserves_the_next_ordinal() {
    let mut visitor = Blob {
        out: Vec::new(),
        count: 0,
        derived_source: Some(2),
        skip: Some(1),
        ordinal: -1,
        source_filter: None,
    };
    assert!(matches!(visitor.needs_field(1).unwrap(), VisitStatus::No));
    assert!(matches!(visitor.needs_field(2).unwrap(), VisitStatus::Yes));
    visitor.deferred_field(2, false, DEFER_BYTES).unwrap();
    assert!(matches!(visitor.needs_field(3).unwrap(), VisitStatus::Yes));
    visitor.deferred_field(3, true, DEFER_BYTES).unwrap();
    assert_eq!(visitor.count, 2);
    let mut c = crate::query_blob::Cursor::new(&visitor.out);
    assert_eq!(c.i32().unwrap(), 2);
    assert_eq!(c.u8().unwrap(), DERIVED_SOURCE);
    assert_eq!(c.i32().unwrap(), 3);
    assert_eq!(c.u8().unwrap(), DEFERRED);
    assert_eq!(c.u8().unwrap(), STRING);
    assert_eq!(c.length().unwrap(), DEFER_BYTES);
    assert_eq!(c.i32().unwrap(), 2);
    assert_eq!(c.remaining(), 0);
}

#[test]
fn derived_source_does_not_leak_across_documents_in_a_segment() {
    use lucene_codecs::field_infos::{FieldInfo, VectorEncoding, VectorSimilarityFunction};
    use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
    use lucene_index::index_writer::{DocumentVector, IndexWriter};
    use lucene_search::derived_source::{FIELD_ATTRIBUTE, SOURCE_FIELD};
    use lucene_store::{ByteBuffersDirectory, Directory};

    let dir = ByteBuffersDirectory::new();
    let fields = vec![
        FieldInfo::new(SOURCE_FIELD, 0),
        FieldInfo::new("v", 1)
            .with_vectors(
                2,
                VectorEncoding::Float32,
                VectorSimilarityFunction::Euclidean,
            )
            .with_attributes(vec![(FIELD_ATTRIBUTE.into(), "true".into())]),
    ];
    let mut writer = IndexWriter::open(&dir, fields, "Lucene104", crate::writer::VERSION).unwrap();
    writer.set_vector_field(Some("v")).unwrap();
    let masked = br#"{"v":1}"#;
    let stored = Document {
        fields: vec![StoredField {
            field_number: 0,
            value: FieldValue::Binary(masked.to_vec()),
        }],
    };
    for doc in [stored, Document::default()] {
        writer
            .add_document_with_vectors(doc, vec![DocumentVector::float32("v", vec![1., 2.])])
            .unwrap();
    }
    let generation = writer.commit().unwrap().generation;
    let file = format!("segments_{}", lucene_util::base36::to_base36(generation));
    let bytes = dir.open(&file).unwrap();
    let reader = crate::reader_handle::open_reader(
        "memory",
        &dir,
        &bytes,
        generation,
        None,
        &[2],
        None,
        &[],
    )
    .unwrap();
    assert_eq!(source_blob(&reader, 0, 0, false).unwrap(), masked);
    assert_eq!(
        source_blob(&reader, 0, 0, true).unwrap(),
        br#"{"v":[1.0,2.0]}"#
    );
    for inject in [false, true] {
        assert_eq!(source_blob(&reader, 0, 1, inject), Err(Status::Decode));
        assert!(crate::status::last_error().contains("document 1 stores no _source"));
    }
}
