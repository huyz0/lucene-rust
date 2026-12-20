use super::*;
use std::sync::LazyLock;

#[test]
fn only_completion_postings_select_the_suggestion_writer() {
    use lucene_codecs::field_infos::FieldInfo;
    use lucene_codecs::per_field_postings::{PER_FIELD_FORMAT_KEY, PER_FIELD_SUFFIX_KEY};
    for (key, value, expected) in [
        (PER_FIELD_FORMAT_KEY, "Completion90", true),
        (PER_FIELD_FORMAT_KEY, "Completion99", true),
        (PER_FIELD_FORMAT_KEY, "Completion912", true),
        (PER_FIELD_FORMAT_KEY, "Completion101", true),
        (PER_FIELD_FORMAT_KEY, "Completion104", true),
        (PER_FIELD_FORMAT_KEY, "Lucene104", false),
        (PER_FIELD_SUFFIX_KEY, "Completion104", false),
    ] {
        let field = FieldInfo::new("suggest", 3).with_attributes(vec![(key.into(), value.into())]);
        assert_eq!(completion_field(&field), expected);
    }
}

#[test]
fn live_buffers_reject_index_sort_but_accept_an_empty_sort_descriptor() {
    assert!(parse_open_sort(&[0], OPEN_LIVE_SEARCH).unwrap().is_none());
    assert!(matches!(
        parse_open_sort(&[1], 0),
        Err(Status::InvalidArgument)
    ));
    assert!(crate::status::last_error().contains("index sort"));
    // One ascending LONG SortField with no missing-value override.
    let sort = b"\x01\x09SortField\x05price\x04LONG\0\0\0\0\0\0\0\0";
    assert_eq!(parse_open_sort(sort, 0).unwrap().unwrap().len(), 1);
    assert!(matches!(
        parse_open_sort(sort, OPEN_LIVE_SEARCH),
        Err(Status::InvalidArgument)
    ));
    assert!(crate::status::last_error().contains("search of the buffers"));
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

#[test]
fn invalid_scheduler_refresh_leaves_limits_and_throttling_unchanged() {
    static DIR: LazyLock<lucene_store::ByteBuffersDirectory> =
        LazyLock::new(lucene_store::ByteBuffersDirectory::new);
    let (writer, merges) = open_writer(
        &*DIR,
        &OpenParams {
            ram_buffer_mb: 16.0,
            flags: 0,
            index_sort: None,
            parent_field: "",
            max_docs: 1000,
            stored_fields: STORED_FIELDS_BEST_SPEED,
            compression_level: 0,
        },
    )
    .unwrap();
    let w = EngineWriter::new(Box::new(Parts { writer, merges }), 0);
    set_merge_scheduler(&w, 4, 2, false, 32.0).unwrap();
    assert_eq!(
        set_merge_scheduler(&w, 1, 2, true, 64.0),
        Err(Status::InvalidArgument)
    );
    assert!(crate::status::last_error().contains("maxThreadCount"));
    let scheduler = w.merges();
    assert_eq!(scheduler.max_merge_count(), 4);
    assert_eq!(scheduler.max_thread_count(), 2);
    assert!(!scheduler.auto_io_throttle());
    assert_eq!(scheduler.force_merge_mb_per_sec(), 32.0);
    set_merge_scheduler(&w, 4, 2, true, 64.0).unwrap();
    assert!(scheduler.auto_io_throttle());
    assert_eq!(scheduler.force_merge_mb_per_sec(), 64.0);
    let generation = w.generation();
    assert_eq!(upgrade(&w, VERSION, false).unwrap(), (generation, 0));
    close(&w);
}
