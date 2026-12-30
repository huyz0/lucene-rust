use super::*;
use crate::directory_reader::DirectoryReader;
use crate::query::TermQuery;
use lucene_index::document::{Document, Store, StringField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Segment readers the search predicates opened.
pub(super) static OPENS: AtomicUsize = AtomicUsize::new(0);

/// `FrozenBufferedUpdates.applyQueryDeletes` searches each segment's one
/// pooled reader for every buffered query: a packet of many query deletes
/// opens each segment once, not once per query, and deletes exactly what
/// the queries match.
#[test]
fn many_query_deletes_open_each_segment_once() {
    const SEGMENTS: usize = 6;
    const PER_SEGMENT: usize = 40;
    const QUERIES: usize = 120;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let version = LuceneVersion {
        major: 10,
        minor: 6,
        bugfix: 1,
    };
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    for s in 0..SEGMENTS {
        for i in 0..PER_SEGMENT {
            let mut d = Document::new();
            d.add(StringField::new(
                "id",
                format!("{}", s * PER_SEGMENT + i),
                Store::No,
            ));
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    // Every other document of the first QUERIES ids, so each segment the
    // queries reach has matches and non-matches.
    let queries: Vec<_> = (0..QUERIES)
        .filter(|i| i % 2 == 0)
        .map(|i| boolean(BooleanQuery::new().with_must([TermQuery::new("id", i.to_string())])))
        .collect();
    let before = OPENS.load(Relaxed);
    w.delete_documents_by_query(&queries).unwrap();
    w.commit().unwrap();
    let opens = OPENS.load(Relaxed) - before;
    assert!(
        opens <= SEGMENTS,
        "{opens} segment opens for {} queries over {SEGMENTS} segments",
        queries.len()
    );
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(
        reader.num_docs() as usize,
        SEGMENTS * PER_SEGMENT - QUERIES / 2
    );
}
