#![cfg(test)]
// Tests index and count freely: the gate is about values read off disk.
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use crate::jvm_reader::tests::open;
use lucene_codecs::stored_fields::FieldValue;
use lucene_codecs::stored_fields::{StoredFieldVisitor, VisitStatus};
use lucene_engine::fetch::{Blob, DEFERRED, DEFER_BYTES, DERIVED_SOURCE};
use lucene_engine::fetch::{
    BINARY, DOUBLE, DV_NONE, DV_SORTED_NUMERIC, DV_SORTED_SET, FLOAT, INT, LONG, STRING,
};

fn i32_at(b: &[u8], at: &mut usize) -> i32 {
    let v = i32::from_le_bytes(b[*at..*at + 4].try_into().unwrap());
    *at += 4;
    v
}

#[test]
fn a_document_comes_back_with_its_stored_fields() {
    let h = open();
    // The fixture's documents store no fields: each answers an empty list
    // (the next test reads a fixture that stores them).
    for segment in 0..2 {
        for doc in 0..4 {
            assert!(decode(&document_blob(h, segment, doc).unwrap()).is_empty());
        }
    }
    // Out of range, and through the C entry point with a small buffer.
    assert_eq!(
        document_blob(h, 9, 0).err(),
        Some(FfiStatus::InvalidArgument)
    );
    assert_eq!(
        document_blob(h, 0, 99).err(),
        Some(FfiStatus::InvalidArgument)
    );
    assert_eq!(
        document_blob(h, 0, -1).err(),
        Some(FfiStatus::InvalidArgument)
    );
    let mut len = 0usize;
    let rc = unsafe { ffi_jvm_reader_document(h, 0, 0, std::ptr::null_mut(), 0, &mut len) };
    assert_eq!(rc, FfiStatus::BufferTooSmall.code());
    let mut buf = vec![0u8; len];
    let rc = unsafe { ffi_jvm_reader_document(h, 0, 0, buf.as_mut_ptr(), len, &mut len) };
    assert_eq!(rc, 0);
    assert_eq!(buf, document_blob(h, 0, 0).unwrap());
    let rc = unsafe { ffi_jvm_reader_document(h, 0, 0, std::ptr::null_mut(), 8, &mut len) };
    assert_eq!(rc, FfiStatus::NullPointer.code());
    crate::jvm_reader::ffi_close_jvm_reader(h);
    assert!(document_blob(h, 0, 0).is_err());
}

#[test]
fn a_documents_doc_values_come_back_as_its_leaf_reads_them() {
    use lucene_codecs::field_infos::DocValuesType;
    use lucene_search::reader::LeafReader;
    let h = crate::jvm_reader::tests::open_bwc("10.4.0");
    let held = jvm_reader::lookup(h, "test").unwrap();
    let mut seen = [0usize; 3];
    for (segment, reader) in held.reader.segment_readers().iter().enumerate() {
        let segment = i32::try_from(segment).unwrap();
        let infos = reader.field_infos();
        // Every field, and a number no field has.
        let mut fields: Vec<i32> = infos.fields.iter().map(|f| f.number).collect();
        fields.push(9999);
        for doc in 0..reader.max_doc {
            let blob = doc_values_blob(h, segment, doc, &fields).unwrap();
            let mut at = 0;
            assert_eq!(i32_at(&blob, &mut at), i32::try_from(fields.len()).unwrap());
            for &number in &fields {
                assert_eq!(i32_at(&blob, &mut at), number);
                let kind = blob[at];
                at += 1;
                seen[usize::from(kind)] += 1;
                let info = infos.field_by_number(number);
                match kind {
                    DV_NONE => {
                        let has = match info.map(|i| i.doc_values_type) {
                            Some(DocValuesType::SortedNumeric) => reader
                                .sorted_numeric_doc_values(&info.unwrap().name)
                                .unwrap()
                                .unwrap()
                                .advance_exact(doc)
                                .unwrap(),
                            Some(DocValuesType::SortedSet) => reader
                                .sorted_set_doc_values(&info.unwrap().name)
                                .unwrap()
                                .unwrap()
                                .advance_exact(doc)
                                .unwrap(),
                            _ => false,
                        };
                        assert!(!has, "field {number} doc {doc}");
                    }
                    DV_SORTED_NUMERIC => {
                        let mut dv = reader
                            .sorted_numeric_doc_values(&info.unwrap().name)
                            .unwrap()
                            .unwrap();
                        assert!(dv.advance_exact(doc).unwrap());
                        let n = i32_at(&blob, &mut at);
                        assert_eq!(n, dv.doc_value_count());
                        for _ in 0..n {
                            let v = i64::from_le_bytes(blob[at..at + 8].try_into().unwrap());
                            at += 8;
                            assert_eq!(v, dv.next_value().unwrap());
                        }
                    }
                    DV_SORTED_SET => {
                        let mut dv = reader
                            .sorted_set_doc_values(&info.unwrap().name)
                            .unwrap()
                            .unwrap();
                        assert!(dv.advance_exact(doc).unwrap());
                        let n = i32_at(&blob, &mut at);
                        assert_eq!(n, dv.doc_value_count());
                        for _ in 0..n {
                            let ord = i64::from_le_bytes(blob[at..at + 8].try_into().unwrap());
                            at += 8;
                            assert_eq!(ord, dv.next_ord().unwrap());
                            let len = usize::try_from(i32_at(&blob, &mut at)).unwrap();
                            assert_eq!(blob[at..at + len], dv.lookup_ord(ord).unwrap()[..]);
                            at += len;
                        }
                    }
                    other => panic!("kind {other}"),
                }
            }
            assert_eq!(at, blob.len());
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "every kind read: {seen:?}");
    assert_eq!(
        doc_values_blob(h, 0, -1, &[]).err(),
        Some(FfiStatus::InvalidArgument)
    );
    assert_eq!(
        doc_values_blob(h, 99, 0, &[]).err(),
        Some(FfiStatus::InvalidArgument)
    );
    drop(held);
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

/// A blob decoded back into `(number, value)`s.
fn decode(blob: &[u8]) -> Vec<(i32, FieldValue)> {
    let mut at = 0;
    let n = i32_at(blob, &mut at);
    let mut fields = Vec::new();
    for _ in 0..n {
        let number = i32_at(blob, &mut at);
        let ty = blob[at];
        at += 1;
        let (value, len) = match ty {
            DERIVED_SOURCE => (FieldValue::Binary(b"derived".to_vec()), 0),
            STRING | BINARY => {
                let len = i32_at(blob, &mut at) as usize;
                let b = blob[at..at + len].to_vec();
                if ty == STRING {
                    (FieldValue::String(String::from_utf8(b).unwrap()), len)
                } else {
                    (FieldValue::Binary(b), len)
                }
            }
            INT => (FieldValue::Int(i32_at(blob, &mut at)), 0),
            FLOAT => (
                FieldValue::Float(f32::from_bits(i32_at(blob, &mut at) as u32)),
                0,
            ),
            // LONG or DOUBLE: every other type is a writer bug.
            _ => {
                assert!(ty == LONG || ty == DOUBLE, "type {ty}");
                let v = u64::from_le_bytes(blob[at..at + 8].try_into().unwrap());
                let value = if ty == LONG {
                    FieldValue::Long(v as i64)
                } else {
                    FieldValue::Double(f64::from_bits(v))
                };
                (value, 8)
            }
        };
        at += len;
        fields.push((number, value));
    }
    assert_eq!(at, blob.len());
    fields
}

#[test]
fn prefetching_documents_checks_its_arguments_and_reads_the_same_documents() {
    let (_tmp, h) = open_copy(|_, _| {});
    let before = document_blob(h, 0, 0).unwrap();
    let docs = [0, 1, 2];
    // SAFETY: `docs` holds three `i32`s.
    let rc = unsafe { ffi_jvm_reader_prefetch_documents(h, 0, docs.as_ptr(), docs.len()) };
    assert_eq!(rc, 0);
    assert_eq!(document_blob(h, 0, 0).unwrap(), before);
    // SAFETY: a null pointer with no documents is allowed.
    assert_eq!(
        unsafe { ffi_jvm_reader_prefetch_documents(h, 0, std::ptr::null(), 0) },
        0
    );
    // SAFETY: as above; the null with a count is refused.
    let rc = unsafe { ffi_jvm_reader_prefetch_documents(h, 0, std::ptr::null(), 1) };
    assert_eq!(rc, FfiStatus::NullPointer.code());
    assert!(prefetch_documents(h, 9, &docs).is_err());
    assert!(prefetch_documents(u64::MAX, 0, &docs).is_err());
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

#[test]
fn stored_documents_come_back_as_the_segment_reader_reads_them() {
    // A Lucene-written index whose documents store strings, binaries and
    // every numeric type (`fixtures/src/GenStoredFields.java`).
    let (tmp, h) = open_copy(|_, _| {});
    let reader = lucene_search::directory_reader::DirectoryReader::open(
        &lucene_store::directory::FsDirectory::open(tmp.path_str()),
    )
    .unwrap();
    let seg = &reader.segment_readers()[0];
    let mut types = std::collections::HashSet::new();
    for doc in 0..seg.max_doc {
        let got = decode(&document_blob(h, 0, doc).unwrap());
        let want: Vec<_> = seg
            .stored_document(doc)
            .unwrap()
            .unwrap()
            .fields
            .into_iter()
            .map(|f| (f.field_number, f.value))
            .collect();
        assert_eq!(got, want, "document {doc}");
        types.extend(got.iter().map(|(_, v)| std::mem::discriminant(v)));
    }
    assert!(types.len() >= 2, "the fixture stores several field types");
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

/// A copy of the stored-fields fixture, changed by `mutate` (given the
/// copy's path and the segment's id), opened as a handle.
fn open_copy(
    mutate: impl FnOnce(&std::path::Path, [u8; 16]),
) -> (lucene_util::test_support::TempDir, u64) {
    let src = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/stored_fields_index"
    );
    let tmp = lucene_util::test_support::TempDir::new("jvm-fetch");
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), tmp.path().join(e.file_name())).unwrap();
    }
    let dir = tmp.path_str().to_string();
    let reader = lucene_search::directory_reader::DirectoryReader::open(
        &lucene_store::directory::FsDirectory::open(&dir),
    )
    .unwrap();
    let seg = &reader.segment_readers()[0];
    let max_docs = [seg.max_doc];
    mutate(tmp.path(), seg.segment_id());
    let infos = std::fs::read(format!("{dir}/segments_1")).unwrap();
    let counts = [0usize];
    let mut h = 0u64;
    let rc = unsafe {
        crate::jvm_reader::ffi_open_jvm_reader(
            dir.as_ptr().cast(),
            dir.len(),
            infos.as_ptr(),
            infos.len(),
            1,
            0,
            max_docs.as_ptr(),
            1,
            std::ptr::null(),
            counts.as_ptr(),
            &mut h,
        )
    };
    assert_eq!(rc, 0, "{}", crate::error::last_error());
    (tmp, h)
}

#[test]
fn large_values_are_deferred_and_read_on_their_own() {
    use lucene_codecs::stored_fields::{Document, Mode, StoredField, StoredFieldsWriter};
    let big = |n: usize, seed: u8| {
        (0..n)
            .map(|i| (i as u8).wrapping_mul(seed))
            .collect::<Vec<u8>>()
    };
    let mut docs = Vec::new();
    // The fixture's stored-fields files rewritten: the segment's document count, each
    // document with small values around a large binary and a large string.
    let (_tmp, h) = open_copy(|dir, id| {
        let max_doc = lucene_search::directory_reader::DirectoryReader::open(
            &lucene_store::directory::FsDirectory::open(dir.to_str().unwrap()),
        )
        .unwrap()
        .segment_readers()[0]
            .max_doc;
        let mut w = StoredFieldsWriter::new(Mode::BestSpeed, &id, "");
        for d in 0..max_doc {
            let doc = Document {
                fields: vec![
                    StoredField {
                        field_number: 0,
                        value: FieldValue::String(format!("id-{d}")),
                    },
                    StoredField {
                        field_number: 1,
                        value: FieldValue::Binary(big(DEFER_BYTES + d as usize, 7)),
                    },
                    StoredField {
                        field_number: 2,
                        value: FieldValue::Long(i64::from(d)),
                    },
                    StoredField {
                        field_number: 3,
                        value: FieldValue::String("x".repeat(DEFER_BYTES + 3)),
                    },
                    StoredField {
                        field_number: 4,
                        value: FieldValue::Binary(big(DEFER_BYTES - 1, 3)),
                    },
                ],
            };
            w.add_document(&doc);
            docs.push(doc);
        }
        let (fdt, fdx, fdm) = w.finish();
        std::fs::write(dir.join("_0.fdt"), fdt).unwrap();
        std::fs::write(dir.join("_0.fdx"), fdx).unwrap();
        std::fs::write(dir.join("_0.fdm"), fdm).unwrap();
    });
    let doc = 1;
    let blob = document_blob(h, 0, doc).unwrap();
    // count, then: id string, deferred binary, long, deferred string, inline binary.
    let mut at = 0;
    assert_eq!(i32_at(&blob, &mut at), 5);
    assert_eq!(i32_at(&blob, &mut at), 0);
    assert_eq!(blob[at], STRING);
    at += 1;
    let len = i32_at(&blob, &mut at) as usize;
    assert_eq!(&blob[at..at + len], b"id-1");
    at += len;
    assert_eq!(i32_at(&blob, &mut at), 1);
    assert_eq!(&blob[at..at + 2], &[DEFERRED, BINARY]);
    at += 2;
    assert_eq!(i32_at(&blob, &mut at) as usize, DEFER_BYTES + 1);
    assert_eq!(i32_at(&blob, &mut at), 1);
    assert_eq!(i32_at(&blob, &mut at), 2);
    assert_eq!(blob[at], LONG);
    at += 1 + 8;
    assert_eq!(i32_at(&blob, &mut at), 3);
    assert_eq!(&blob[at..at + 2], &[DEFERRED, STRING]);
    at += 2;
    assert_eq!(i32_at(&blob, &mut at) as usize, DEFER_BYTES + 3);
    assert_eq!(i32_at(&blob, &mut at), 3);
    assert_eq!(i32_at(&blob, &mut at), 4);
    assert_eq!(blob[at], BINARY);
    at += 1;
    assert_eq!(i32_at(&blob, &mut at) as usize, DEFER_BYTES - 1);
    at += DEFER_BYTES - 1;
    assert_eq!(at, blob.len(), "the large values stay out of the blob");
    // Each deferred value on its own, as stored.
    let FieldValue::Binary(want) = &docs[doc as usize].fields[1].value else {
        unreachable!()
    };
    assert_eq!(&stored_value(h, 0, doc, 1).unwrap(), want);
    assert_eq!(
        stored_value(h, 0, doc, 3).unwrap(),
        "x".repeat(DEFER_BYTES + 3).into_bytes()
    );
    // A numeric field, or a position past the document, has no such value.
    assert_eq!(
        stored_value(h, 0, doc, 2).err(),
        Some(FfiStatus::InvalidArgument)
    );
    assert_eq!(
        stored_value(h, 0, doc, 9).err(),
        Some(FfiStatus::InvalidArgument)
    );
    assert_eq!(
        stored_value(h, 0, -1, 1).err(),
        Some(FfiStatus::InvalidArgument)
    );
    let (mut ptr, mut len) = (std::ptr::null_mut(), 0usize);
    let rc = unsafe {
        crate::ffm_bridge::ffi_jvm_reader_stored_value_alloc(h, 0, doc, 1, &mut ptr, &mut len)
    };
    assert_eq!(rc, 0);
    assert_eq!(len, want.len());
    unsafe { crate::ffm_bridge::ffi_jvm_free_bytes(ptr, len) };
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

#[test]
fn a_document_that_does_not_decode_is_a_decode_error() {
    // The first chunk claims to start at document 127: no document of
    // the segment is in it.
    let (_tmp, h) = open_copy(|dir, _| {
        let fdt = dir.join("_0.fdt");
        let mut bytes = std::fs::read(&fdt).unwrap();
        // The index header (magic, `Lucene90StoredFieldsFastData`,
        // version, id, empty suffix) is 54 bytes; the chunk's `docBase`
        // vint follows.
        assert_eq!(&bytes[5..33], b"Lucene90StoredFieldsFastData");
        assert_eq!(bytes[54], 0, "the first chunk starts at document 0");
        bytes[54] = 127;
        std::fs::write(&fdt, bytes).unwrap();
    });
    assert_eq!(document_blob(h, 0, 0).err(), Some(FfiStatus::Decode));
    assert!(crate::error::last_error().contains("reading stored fields"));
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

#[test]
fn a_segment_without_stored_fields_files_is_refused_not_empty() {
    // The segment's `.si` no longer lists `.fdt`/`.fdx`/`.fdm`: the
    // plugin must read the document with Lucene, not replay nothing.
    let (_tmp, h) = open_copy(|dir, id| {
        let si_path = dir.join("_0.si");
        let mut si =
            lucene_index::segment_info::parse(&std::fs::read(&si_path).unwrap(), &id).unwrap();
        si.files.retain(|f| !f.contains(".fd"));
        std::fs::write(&si_path, lucene_index::segment_info::write(&si, "")).unwrap();
    });
    assert_eq!(document_blob(h, 0, 0).err(), Some(FfiStatus::Decode));
    assert!(crate::error::last_error().contains("no stored-fields files"));
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

#[test]
fn a_document_with_more_fields_than_an_i32_counts_is_refused() {
    let mut b = Blob {
        out: Vec::new(),
        count: i32::MAX,
        derived_source: None,
        skip: None,
        ordinal: -1,
        source_filter: None,
    };
    let e = b.int_field(1, 1).unwrap_err();
    assert!(e.to_string().contains("too large for the JVM"), "{e}");
}

#[test]
fn every_value_type_encodes_as_documented() {
    let mut b = Blob {
        out: 0i32.to_le_bytes().to_vec(),
        count: 0,
        derived_source: Some(7),
        skip: None,
        ordinal: -1,
        source_filter: None,
    };
    assert_eq!(b.needs_field(3).unwrap(), VisitStatus::Yes);
    b.string_field(1, "héllo").unwrap();
    b.binary_field(2, &[0, 255]).unwrap();
    b.int_field(3, -7).unwrap();
    b.long_field(4, i64::MIN).unwrap();
    b.float_field(5, -0.5).unwrap();
    b.double_field(6, f64::MAX).unwrap();
    // A derived `_source` leaves its value out; one that is not content stays inline, and
    // one in another content type is refused, so the plugin reads the document with Lucene.
    b.binary_field(7, br#" {"v":1}"#).unwrap();
    b.binary_field(7, b"").unwrap();
    assert!(b.binary_field(7, b"---\nv: 1").is_err());
    let Blob { mut out, count, .. } = b;
    out[..4].copy_from_slice(&count.to_le_bytes());
    assert_eq!(
        decode(&out),
        vec![
            (1, FieldValue::String("héllo".into())),
            (2, FieldValue::Binary(vec![0, 255])),
            (3, FieldValue::Int(-7)),
            (4, FieldValue::Long(i64::MIN)),
            (5, FieldValue::Float(-0.5)),
            (6, FieldValue::Double(f64::MAX)),
            (7, FieldValue::Binary(b"derived".to_vec())),
            (7, FieldValue::Binary(Vec::new())),
        ]
    );
}

#[test]
fn a_filtered_source_leaves_out_what_the_filter_drops() {
    let filter = lucene_engine::source_filter::SourceFilter::new(&["a"], &[]).unwrap();
    let mut b = Blob {
        out: 0i32.to_le_bytes().to_vec(),
        count: 0,
        derived_source: None,
        skip: None,
        ordinal: -1,
        source_filter: Some((7, std::sync::Arc::new(filter))),
    };
    b.binary_field(7, br#"{"a":1,"b":2}"#).unwrap();
    b.binary_field(8, br#"{"a":1,"b":2}"#).unwrap();
    b.binary_field(7, b"not json").unwrap();
    b.derived_source = Some(7);
    b.binary_field(7, br#"{"a":1,"b":2}"#).unwrap();
    let Blob { mut out, count, .. } = b;
    out[..4].copy_from_slice(&count.to_le_bytes());
    assert_eq!(
        decode(&out),
        vec![
            (7, FieldValue::Binary(br#"{"a":1}"#.to_vec())),
            (8, FieldValue::Binary(br#"{"a":1,"b":2}"#.to_vec())),
            (7, FieldValue::Binary(b"not json".to_vec())),
            // A derived `_source` is read later, whole: the marker, not filtered.
            (7, FieldValue::Binary(b"derived".to_vec())),
        ]
    );
}

#[test]
fn batch_matches_single_documents_and_publishes_only_complete_frames() {
    let h = crate::jvm_reader::tests::open_bwc("10.4.0");
    let docs = [0, 0];
    let one = document_blob(h, 0, 0).unwrap();
    let frame = one.len() + 4;
    let mut out = vec![0xff; 4 + 2 * frame];
    let run = |id, docs: &[i32], out: &mut [u8]| {
        // SAFETY: disjoint borrowed slices span the supplied lengths.
        unsafe {
            ffi_jvm_reader_documents(
                id,
                0,
                docs.as_ptr(),
                docs.len(),
                0,
                std::ptr::null(),
                0,
                out.as_mut_ptr(),
                out.len(),
            )
        }
    };
    for (cap, n) in [(4, 0), (3 + frame, 0), (4 + frame, 1), (4 + 2 * frame, 2)] {
        assert_eq!(run(h, &docs, &mut out[..cap]), 0);
        let mut pos = 0;
        assert_eq!(i32_at(&out, &mut pos), n);
        for _ in 0..n {
            assert_eq!(i32_at(&out, &mut pos) as usize, one.len());
            assert_eq!(&out[pos..pos + one.len()], one.as_slice());
            pos += one.len();
        }
    }
    for invalid in [&[][..], &[0; 33], &[0, -1]] {
        assert_eq!(run(h, invalid, &mut out), FfiStatus::InvalidArgument.code());
    }
    assert_eq!(
        run(h, &docs, &mut out[..3]),
        FfiStatus::InvalidArgument.code()
    );
    // SAFETY: null input is rejected before any reads.
    assert_eq!(
        unsafe {
            ffi_jvm_reader_documents(
                h,
                0,
                std::ptr::null(),
                1,
                0,
                std::ptr::null(),
                0,
                out.as_mut_ptr(),
                out.len(),
            )
        },
        FfiStatus::NullPointer.code()
    );
    // A filter: one this segment has no `_source` for changes nothing; a malformed one is refused.
    let filter = |bytes: &[u8], out: &mut [u8]| {
        // SAFETY: disjoint borrowed slices span the supplied lengths.
        unsafe {
            ffi_jvm_reader_documents(
                h,
                0,
                docs.as_ptr(),
                docs.len(),
                0,
                bytes.as_ptr(),
                bytes.len(),
                out.as_mut_ptr(),
                out.len(),
            )
        }
    };
    let mut want = vec![0u8; out.len()];
    assert_eq!(run(h, &docs, &mut want), 0);
    let mut got = vec![0u8; out.len()];
    assert_eq!(
        filter(&[1, 0, 0, 0, 1, 0, 0, 0, b'a', 0, 0, 0, 0], &mut got),
        0
    );
    assert_eq!(got, want);
    assert_eq!(
        filter(&[1, 0, 0, 0], &mut got),
        FfiStatus::InvalidArgument.code()
    );
    // SAFETY: a null filter with a length is rejected before any reads.
    assert_eq!(
        unsafe {
            ffi_jvm_reader_documents(
                h,
                0,
                docs.as_ptr(),
                docs.len(),
                0,
                std::ptr::null(),
                4,
                out.as_mut_ptr(),
                out.len(),
            )
        },
        FfiStatus::NullPointer.code()
    );
    // Cancellation must abort the batch before publishing even the first frame.
    let token = 0x4645544348;
    let label = b"batch";
    // SAFETY: the label is live for the call.
    assert_eq!(
        unsafe { crate::memory::ffi_memory_scope_begin(token, 0, label.as_ptr(), label.len()) },
        0
    );
    assert_eq!(crate::memory::ffi_memory_scope_cancel(token), 0);
    out.fill(0xaa);
    let status = run(h, &docs, &mut out);
    // SAFETY: no output requested.
    assert_eq!(
        unsafe { crate::memory::ffi_memory_scope_end(std::ptr::null_mut(), 0) },
        0
    );
    assert_eq!(status, FfiStatus::Cancelled.code());
    assert!(out.iter().all(|b| *b == 0xaa));
    crate::jvm_reader::ffi_close_jvm_reader(h);
    assert_ne!(run(h, &docs, &mut out), 0);
}

#[test]
fn a_skipped_field_is_left_out_of_the_blob_and_the_others_keep_their_order() {
    let (tmp, h) = open_copy(|_, _| {});
    let reader = lucene_search::directory_reader::DirectoryReader::open(
        &lucene_store::directory::FsDirectory::open(tmp.path_str()),
    )
    .unwrap();
    let seg = &reader.segment_readers()[0];
    let skipped = seg.field_infos().field_by_name("bin").unwrap().number;
    for doc in 0..seg.max_doc {
        let mut blob = lucene_engine::fetch::Blob {
            out: 0i32.to_le_bytes().to_vec(),
            count: 0,
            derived_source: None,
            skip: Some(skipped),
            ordinal: -1,
            source_filter: None,
        };
        assert!(seg.visit_stored_document(doc, &mut blob).unwrap());
        let n = blob.count;
        let mut out = blob.out;
        out[..4].copy_from_slice(&n.to_le_bytes());
        let want: Vec<_> = decode(&document_blob(h, 0, doc).unwrap())
            .into_iter()
            .filter(|(number, _)| *number != skipped)
            .collect();
        assert_eq!(decode(&out), want, "document {doc}");
        assert!(want.len() < decode(&document_blob(h, 0, doc).unwrap()).len());
    }
    // The flag names `_source`, which this segment does not have: nothing is left out.
    for doc in 0..seg.max_doc {
        let flagged =
            crate::jvm_fetch::document_blob_with(h, 0, doc, lucene_engine::fetch::SKIP_SOURCE);
        assert_eq!(flagged.unwrap(), document_blob(h, 0, doc).unwrap());
    }
    crate::jvm_reader::ffi_close_jvm_reader(h);
}

#[test]
fn prefilter_drops_members_or_keeps_the_source() {
    let mut filter = Vec::new();
    for side in [&["a"][..], &[][..]] {
        filter.extend_from_slice(&(side.len() as u32).to_le_bytes());
        for p in side {
            filter.extend_from_slice(&(p.len() as u32).to_le_bytes());
            filter.extend_from_slice(p.as_bytes());
        }
    }
    let run = |filter: &[u8], source: &[u8], cap: usize| -> (i32, Vec<u8>, u64) {
        let mut out = vec![0u8; cap];
        let mut len = 0u64;
        // SAFETY: each pointer spans its length; out is disjoint.
        let rc = unsafe {
            ffi_source_prefilter(
                filter.as_ptr(),
                filter.len(),
                source.as_ptr(),
                source.len(),
                out.as_mut_ptr(),
                out.len(),
                &mut len,
            )
        };
        (rc, out, len)
    };
    let src = br#"{"a":1,"b":[1,2]}"#;
    let (rc, out, len) = run(&filter, src, src.len());
    assert_eq!(rc, 0);
    assert_eq!(&out[..len as usize], br#"{"a":1}"#);
    let (rc, _, len) = run(&filter, b"[1]", 3);
    assert_eq!((rc, len), (0, u64::MAX));
    assert_eq!(
        run(&filter, src, src.len() - 1).0,
        FfiStatus::InvalidArgument.code()
    );
    assert_eq!(
        run(&filter[..3], src, src.len()).0,
        FfiStatus::InvalidArgument.code()
    );
    let mut len = 0u64;
    // SAFETY: null filter is rejected before any reads.
    let rc = unsafe {
        ffi_source_prefilter(
            std::ptr::null(),
            0,
            src.as_ptr(),
            src.len(),
            std::ptr::null_mut(),
            0,
            &mut len,
        )
    };
    assert_eq!(rc, FfiStatus::NullPointer.code());
}
