use super::*;
use crate::query_blob::test_support::Blob;
use crate::writer::{WriterParts, OPEN_LIVE_SEARCH, STORED_FIELDS_BEST_SPEED};
use crate::writer_ops::{self, OpenParams};
use lucene_codecs::field_infos::FieldInfo;
use lucene_index::concurrent_writer::ConcurrentIndexWriter;
use lucene_index::merge_scheduler::ConcurrentMergeScheduler;

#[test]
fn closed_views_reject_cached_handles_and_failed_views_only_serve_existing_reads() {
    let mut whole = Whole {
        handles: vec![(2, Some(vec![1]), 7)],
        failed: Some("buffer flushed".into()),
        closed: false,
    };
    assert_eq!(whole.find(2, Some(&[1])), Ok(Some(7)));
    assert_eq!(whole.find(2, None), Err(Status::InvalidArgument));
    assert_eq!(crate::status::last_error(), "buffer flushed");
    whole.closed = true;
    assert_eq!(whole.find(2, Some(&[1])), Err(Status::InvalidHandle));
}

#[test]
fn repeated_requests_must_still_be_recent_to_be_prepared() {
    let warmer = Warmer::default();
    warmer.note_reader(1, None, None, None, None);
    let record = |i| {
        warmer.note_plain(&[i]);
        warmer.note_reader(1, None, Some(&[i]), None, None);
    };
    record(0);
    record(0);
    assert_eq!(warmer.recent_plain(), [vec![0]]);
    assert_eq!(warmer.recent_readers().len(), 1);
    for i in 1..=RECENT_PLAIN as u8 {
        record(i);
    }
    assert!(warmer.recent_plain().is_empty());
    assert!(warmer.recent_readers().is_empty());
    warmer.note_reader(2, Some(5), Some(&[1]), None, None);
    let recent = warmer.recent_readers();
    assert_eq!(recent.len(), 1);
    assert_eq!((recent[0].handle, recent[0].commit), (2, Some(5)));
}

#[test]
fn overlay_distinguishes_bad_lengths_from_unsupported_queries() {
    let main = Blob::tree().term("body", "rust");
    for extra in [vec![1], vec![1, 0, 0, 0], vec![255; 4]] {
        assert!(matches!(
            overlay_request(&main.0, None, Some(&extra)),
            Err(Status::Decode)
        ));
    }
    let unsupported = Blob::default().bytes(&[0xff]);
    assert!(overlay_request(&main.0, None, Some(&unsupported.0))
        .unwrap()
        .is_none());
    let mut out = vec![1];
    assert_eq!(put_len(&mut out, usize::MAX), Err(Status::Decode));
    assert_eq!(out, [1]);
    assert_eq!(len_i32(usize::MAX), Err(Status::InvalidArgument));
}

#[test]
fn buffered_doc_values_keep_keyword_ordinals_local_to_each_field() {
    use crate::fetch::{DV_NONE, DV_SORTED_SET};
    use crate::writer_blob::test_support::Blob as Expected;
    use lucene_index::concurrent_writer::LiveDocValue;
    let values = [
        (4, LiveDocValue::Bytes(vec![vec![255]])),
        (2, LiveDocValue::Bytes(vec![vec![], vec![0, 1]])),
    ];
    let expected = Expected::default()
        .i32(3)
        .i32(2)
        .u8(DV_SORTED_SET)
        .i32(2)
        .i64(0)
        .bytes(&[])
        .i64(1)
        .bytes(&[0, 1])
        .i32(3)
        .u8(DV_NONE)
        .i32(4)
        .u8(DV_SORTED_SET)
        .i32(1)
        .i64(0)
        .bytes(&[255]);
    assert_eq!(
        encode_live_doc_values(&[2, 3, 4], &values).unwrap(),
        expected.0
    );
}

#[test]
fn buffered_child_vectors_keep_matching_children_in_document_order() {
    use lucene_index::concurrent_writer::LiveDocumentVectors;
    use lucene_index::index_writer::DocumentVector;
    use lucene_search::derived_source::VectorSource;
    let names = HashMap::from([(1, "float".into()), (2, "byte".into())]);
    let vectors = LiveDocumentVectors {
        own: vec![DocumentVector::byte("byte", vec![255])],
        children: vec![
            vec![DocumentVector::float32("float", vec![1.0])],
            vec![],
            vec![
                DocumentVector::byte("byte", vec![0]),
                DocumentVector::float32("float", vec![2.0]),
            ],
            vec![DocumentVector::byte("byte", vec![254])],
        ],
    };
    let mut source = BufferVectors {
        names: &names,
        vectors: &vectors,
    };
    assert_eq!(source.byte_vector(2).unwrap(), Some(vec![255]));
    assert!(source.float_vector(2).unwrap().is_none());
    assert!(source.byte_vector(3).unwrap().is_none());
    assert_eq!(
        source.child_float_vectors(1).unwrap(),
        [vec![1.0], vec![2.0]]
    );
    assert_eq!(source.child_byte_vectors(2).unwrap(), [vec![0], vec![254]]);
    assert!(source.child_byte_vectors(1).unwrap().is_empty());
}

struct Parts {
    writer: Arc<ConcurrentIndexWriter<'static>>,
    merges: ConcurrentMergeScheduler,
}

impl WriterParts for Parts {
    fn writer(&self) -> &Arc<ConcurrentIndexWriter<'static>> {
        &self.writer
    }
    fn merges(&self) -> &ConcurrentMergeScheduler {
        &self.merges
    }
}

struct OpenView {
    reader: u64,
    id: u64,
}
impl Drop for OpenView {
    fn drop(&mut self) {
        let entry = views().lock().unwrap().remove(&self.id);
        drop(entry);
        let _ = crate::registry::close_jvm_reader(self.reader);
    }
}

fn live_writer(dir: &'static lucene_store::ByteBuffersDirectory, flags: u8) -> Arc<EngineWriter> {
    let (writer, merges) = writer_ops::open_writer(
        dir,
        &OpenParams {
            ram_buffer_mb: 16.0,
            flags,
            index_sort: None,
            parent_field: "",
            max_docs: 1000,
            stored_fields: STORED_FIELDS_BEST_SPEED,
            compression_level: 0,
        },
    )
    .unwrap();
    Arc::new(EngineWriter::new(Box::new(Parts { writer, merges }), flags))
}

#[test]
fn view_fetch_and_search_preserve_buffer_values_and_committed_doc_bases() {
    use crate::query_blob::{Cursor, NODE_MATCH_ALL};
    use crate::writer_blob::test_support::Blob as Expected;
    use lucene_codecs::stored_fields::StoredField;
    use lucene_index::index_writer::ExplicitDocument;
    use std::sync::LazyLock;
    static DIR: LazyLock<lucene_store::ByteBuffersDirectory> =
        LazyLock::new(lucene_store::ByteBuffersDirectory::new);
    let engine = live_writer(&DIR, OPEN_LIVE_SEARCH);
    let w = engine.writer();
    let field = w.register_field(FieldInfo::new("stored", 0)).unwrap();
    let point = w
        .register_field(FieldInfo::new("price", 0).with_points(1, 1, 2))
        .unwrap();
    let stored = |value| StoredField {
        field_number: field,
        value,
    };
    let seed = ExplicitDocument {
        stored: vec![stored(FieldValue::Int(1))],
        ..Default::default()
    };
    w.add_explicit_documents(vec![seed]).unwrap();
    let (bytes, hold, generation) = writer_ops::nrt_snapshot(&engine).unwrap();
    let base = crate::reader_handle::open_reader(
        "memory",
        &*DIR,
        &bytes,
        generation,
        None,
        &[1],
        None,
        &[],
    )
    .unwrap();

    let mut doc = ExplicitDocument {
        stored: vec![
            stored(FieldValue::String("🦀".into())),
            stored(FieldValue::Shared("東京".into())),
            stored(FieldValue::Int(-7)),
            stored(FieldValue::Long(i64::MIN)),
            stored(FieldValue::Float(-0.0)),
            stored(FieldValue::Double(0.125)),
        ],
        ..Default::default()
    };
    for value in [[3, 1], [1, 2]] {
        doc.fields.points.push(StoredField {
            field_number: point,
            value: FieldValue::Binary(value.to_vec()),
        });
    }
    w.add_explicit_documents(vec![doc]).unwrap();
    let v = open_view(&engine, None, false).unwrap();
    let id = NEXT_VIEW.fetch_add(1, Ordering::Relaxed);
    let reader = crate::registry::lock_recovering(crate::registry::jvm_readers())
        .insert_checked(Arc::new(base))
        .unwrap();
    views().lock().unwrap().insert(id, (Arc::clone(&v), 1));
    let open = OpenView { reader, id };
    let expected = Expected::default()
        .i32(6)
        .i32(field)
        .u8(STRING)
        .bytes("🦀".as_bytes())
        .i32(field)
        .u8(STRING)
        .bytes("東京".as_bytes())
        .i32(field)
        .u8(INT)
        .i32(-7)
        .i32(field)
        .u8(LONG)
        .i64(i64::MIN)
        .i32(field)
        .u8(FLOAT)
        .f32(-0.0)
        .i32(field)
        .u8(DOUBLE)
        .i64(0.125f64.to_bits() as i64);
    assert_eq!(live_document_blob(id, 0, 0).unwrap(), expected.0);
    assert!(matches!(
        live_document_blob(id, 1, 0),
        Err(Status::InvalidArgument)
    ));
    assert_eq!(
        live_point_bounds_blob(id, 0, point).unwrap(),
        [2, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 1]
    );
    let query = Blob::tree().u8(NODE_MATCH_ALL);
    let (hits, total, lower) = search_live(reader, id, &query.0, 2, 0).unwrap().unwrap();
    assert_eq!((total, lower), (-1, false));
    assert_eq!(hits.iter().map(|h| h.doc_id).collect::<Vec<_>>(), [0, 1]);
    let leaf = view_reader(reader, &v, None, None).unwrap();
    check_view_reader_numbering(leaf, id).unwrap();
    let files = view_lucene(reader, id, 0).unwrap();
    let mut c = Cursor::new(&files);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i32().unwrap(), -1);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.u8().unwrap(), 0);
    assert!(check_view_reader_numbering(reader, id)
        .unwrap_err()
        .contains("leaves"));
    let with_min = Blob::default()
        .u8(crate::query_blob::QUERY_MIN_SCORE)
        .f32(0.5)
        .raw(&query);
    assert!(search_live(reader, id, &with_min.0, 1, 1)
        .unwrap()
        .is_none());
    let grouped = Blob::default()
        .str("absent")
        .u8(crate::queries::KNN_TARGET_FLOAT)
        .i32(1)
        .f32(1.0)
        .i32(2)
        .i32(2)
        .u8(0)
        .u8(0)
        .i32(0)
        .u8(0)
        .u8(1)
        .str("category")
        .u8(1)
        .i32(1);
    assert!(matches!(
        live_knn(reader, id, &grouped.0, 1),
        Err(Status::BufferTooSmall)
    ));
    assert!(live_knn(reader, id, &grouped.0, 2).unwrap().is_empty());
    idle_warmer(&engine);
    drop(open);
    assert!(matches!(
        search_live(reader, id, &query.0, 2, 0),
        Err(Status::InvalidHandle)
    ));
    assert!(crate::status::last_error().contains("closed reader"));
    drop(v);
    writer_ops::release_hold(&engine, hold).unwrap();
    writer_ops::close(&engine);
}

#[test]
fn sharing_respects_commit_invalidation_expiry_and_preparation_budget() {
    use std::sync::LazyLock;
    static DIR: LazyLock<lucene_store::ByteBuffersDirectory> =
        LazyLock::new(lucene_store::ByteBuffersDirectory::new);
    let engine = live_writer(&DIR, OPEN_LIVE_SEARCH);
    let w = engine.live_warmer();
    let version = engine.writer().with_writer(|iw| iw.segment_infos().version);
    let view = open_view(&engine, Some(version), false).unwrap();
    assert!(!w.needs_view(&engine, Some(version)));
    w.max_staleness_ms.store(1000, Ordering::Relaxed);
    w.asked(Some(version));
    w.share_view(&view);
    assert!(w.needs_view(&engine, None));
    w.unshare_before(version.saturating_add(1));
    assert!(w.shared_handle().is_none());
    assert_eq!(*w.asked.lock().unwrap(), None);
    let term = Blob::tree().term("body", "test");
    for _ in 0..2 {
        w.note_plain(&term.0);
    }
    // Model a view older than its staleness bound without relying on sleeps.
    *view.opened.lock().unwrap() = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_secs(2))
        .unwrap();
    w.share_view(&view);
    prepare_ahead_of(w, &view);
    assert!(view.prepared.lock().unwrap().is_empty());
    let readers = Warmer::default();
    readers.max_staleness_ms.store(1000, Ordering::Relaxed);
    for _ in 0..2 {
        readers.note_reader(0, Some(version), Some(&term.0), None, None);
    }
    // A lookup of the closed handle would change this thread's error even
    // though prepare_ahead_of ignores the result and caches no handle.
    set_last_error("no lookup");
    prepare_ahead_of(&readers, &view);
    assert_eq!(crate::status::last_error(), "no lookup");
    assert_eq!(
        view_reader_of(0, &view, Some(&term.0), None, None),
        Err(Status::InvalidHandle)
    );
    assert!(crate::status::last_error().contains("closed reader"));
    assert!(w.shared_view(Some(version)).is_none());
    assert!(w.shared_handle().is_none());
    w.refresh_shared();
    w.share_view(&view);
    assert!(w.shared_handle().is_none());
    drop(view);
    writer_ops::close(&engine);
}

#[test]
fn derived_source_injection_rejects_malformed_json_and_leaves_other_formats_intact() {
    use lucene_codecs::field_infos::{VectorEncoding, VectorSimilarityFunction};
    use lucene_codecs::stored_fields::StoredField;
    use lucene_index::index_writer::ExplicitDocument;
    use std::sync::LazyLock;
    static DIR: LazyLock<lucene_store::ByteBuffersDirectory> =
        LazyLock::new(lucene_store::ByteBuffersDirectory::new);
    let engine = live_writer(&DIR, OPEN_LIVE_SEARCH);
    let w = engine.writer();
    let number = w.register_field(FieldInfo::new("_source", 0)).unwrap();
    for field in ["v", "other"] {
        w.register_field(
            FieldInfo::new(field, 0)
                .with_vectors(
                    1,
                    VectorEncoding::Float32,
                    VectorSimilarityFunction::Euclidean,
                )
                .with_attributes(vec![(
                    crate::writer_blob::DERIVED_SOURCE_ATTRIBUTE.into(),
                    "true".into(),
                )]),
        )
        .unwrap();
    }
    let field = |value| StoredField {
        field_number: number,
        value,
    };
    let doc = ExplicitDocument {
        stored: vec![field(FieldValue::Binary(b"{".to_vec()))],
        ..Default::default()
    };
    w.add_explicit_documents(vec![doc]).unwrap();
    let v = open_view(&engine, None, false).unwrap();
    let derived = engine.live_derived().unwrap();
    assert_eq!(derived.names.len(), 2);
    let mut fields = w.live_document(&v.view, 0, 0).unwrap();
    assert_eq!(
        derived.inject(&engine, &v.view, 0, 0, &mut fields),
        Err(Status::InvalidArgument)
    );
    assert!(crate::status::last_error().contains("derived _source of buffered document 0"));
    let mut fields = [
        field(FieldValue::Binary(b"---\nx: 1".to_vec())),
        field(FieldValue::String("plain".into())),
    ];
    let before = fields.clone();
    derived.inject(&engine, &v.view, 0, 0, &mut fields).unwrap();
    assert_eq!(fields, before);
    drop(v);
    writer_ops::close(&engine);
}

#[test]
fn partition_readers_reuse_whole_segments_after_the_overlay_budget() {
    use lucene_codecs::stored_fields::StoredField;
    use lucene_index::index_writer::ExplicitDocument;
    use std::sync::LazyLock;
    static DIR: LazyLock<lucene_store::ByteBuffersDirectory> =
        LazyLock::new(lucene_store::ByteBuffersDirectory::new);
    let engine = live_writer(&DIR, OPEN_LIVE_SEARCH | crate::writer::OPEN_PARTITIONED);
    let w = engine.writer();
    let field = w.register_field(FieldInfo::new("_id", 0)).unwrap();
    let (bytes, hold, generation) = writer_ops::nrt_snapshot(&engine).unwrap();
    let base = crate::reader_handle::open_reader(
        "memory",
        &*DIR,
        &bytes,
        generation,
        None,
        &[],
        None,
        &[],
    )
    .unwrap();
    let version = w.with_writer(|iw| iw.segment_infos().version);
    for name in ["alpha", "beta"] {
        let doc = ExplicitDocument {
            stored: vec![StoredField {
                field_number: field,
                value: FieldValue::String(name.into()),
            }],
            ..Default::default()
        };
        w.add_explicit_documents_in(Some(name.into()), vec![doc])
            .unwrap();
    }
    let v = open_view(&engine, None, false).unwrap();
    assert_eq!(v.view.buffers.len(), 2);
    let id = NEXT_VIEW.fetch_add(1, Ordering::Relaxed);
    let reader = crate::registry::lock_recovering(crate::registry::jvm_readers())
        .insert_checked(Arc::new(base))
        .unwrap();
    views().lock().unwrap().insert(id, (Arc::clone(&v), 1));
    let open = OpenView { reader, id };
    let all = view_reader(reader, &v, None, None).unwrap();
    check_view_reader_numbering(all, id).unwrap();
    let _ = phases::take();
    assert_eq!(phases::take(), [std::time::Duration::ZERO; 5]);
    for i in 0..=REQUEST_HANDLES {
        let q = Blob::tree().term("body", &format!("term{i}"));
        let handle = view_reader_of(reader, &v, Some(&q.0), None, None).unwrap();
        assert_eq!(handle == all, i == REQUEST_HANDLES);
        prepare_plain_blob(&v, &q.0).unwrap();
    }
    assert_eq!(prepared_reads(id), PREPARED);
    let plan = &v.plans[0];
    let parts = buffer_segments(&engine, &v.view.buffers[0], plan, false, false, None).unwrap();
    let cached = engine.live_chunks()[&(v.view.buffers[0].id, false)][0].clone();
    cached.keep_overlay(b"body", &parts[0].0);
    cached.keep_overlay(b"body", &parts[0].0);
    assert_eq!(cached.overlays.lock().unwrap().len(), 1);
    for i in 0..CHUNK_OVERLAYS {
        cached.keep_overlay(&i.to_le_bytes(), &parts[0].0);
    }
    assert!(cached.overlay(b"body").is_none());
    assert!(cached.overlay(&0usize.to_le_bytes()).is_some());
    assert_eq!(cached.overlays.lock().unwrap().len(), CHUNK_OVERLAYS);
    assert!(matches!(
        overlaid(parts.clone(), plan, vec![], None, None),
        Err(Status::Decode)
    ));
    assert!(matches!(
        overlaid(parts, plan, vec![None], None, None),
        Err(Status::Decode)
    ));
    let base = lookup_jvm_reader(reader, "base").unwrap();
    assert!(buffer_graphs(&v, &base, 0, "v").is_empty());
    let h = lookup_jvm_reader(all, "all").unwrap();
    assert!(buffer_graphs(&v, &h, 0, "missing").is_empty());
    idle_warmer(&engine);
    w.flush().unwrap();
    assert_eq!(check_published_numbering(id, field).unwrap(), 2);
    // A reader still on the earlier commit needs both published buffers.
    let published = open_view(&engine, Some(version), false).unwrap();
    assert_eq!(published.view.buffers.len(), 2);
    assert!(buffer_graphs(&published, &h, 0, "v").is_empty());
    let q = Blob::tree().u8(crate::query_blob::NODE_MATCH_ALL);
    prepare_plain_blob(&published, &q.0).unwrap();
    let new_view = open_view(&engine, None, false).unwrap();
    assert!(new_view.view.buffers.is_empty());
    assert!(buffer_graphs(&new_view, &h, 0, "v").is_empty());
    drop(new_view);
    drop(published);
    drop(open);
    drop(v);
    writer_ops::release_hold(&engine, hold).unwrap();
    writer_ops::close(&engine);
}

#[test]
fn incomplete_chunk_files_keep_the_segment_name_in_the_error() {
    let err = open_error(lucene_search::directory_reader::Error::PartialNormsFiles {
        segment: "_live3x6".into(),
    });
    assert_eq!(live_error(err), Status::InvalidArgument);
    let message = crate::status::last_error();
    assert!(message.contains("opening the buffered documents"));
    assert!(message.contains("_live3x6"));
    assert!(message.contains(".nvm"));
}
