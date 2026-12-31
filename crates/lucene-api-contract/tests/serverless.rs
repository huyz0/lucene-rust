//! opensearch-serverless: the shard engine (`crates/shard-engine`), the writer's
//! takeover restore (`crates/writer`) and the search crate (`crates/search`).

use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::buffered_updates::{DocValuesUpdate, SeqNo, Term};
use lucene_index::index_writer::{ExplicitDocument, IndexWriter, InvertedField, InvertedTerm};
use lucene_index::segment_info::LuceneVersion;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

type IndexResult<T> = lucene_index::index_writer::Result<T>;

/// The shard engine's adds and soft updates (checked in every build).
#[test]
fn shard_engine_signatures() {
    // The writer's lifetime is early-bound, so the pointer types name it.
    #[allow(clippy::extra_unused_lifetimes)]
    fn pin<'d, 'u>() {
        let _: fn(&mut IndexWriter<'d>, Vec<ExplicitDocument>) -> IndexResult<SeqNo> =
            IndexWriter::add_explicit_documents;
        let _: fn(
            &mut IndexWriter<'d>,
            Term,
            Vec<ExplicitDocument>,
            &'u [DocValuesUpdate],
        ) -> IndexResult<SeqNo> = IndexWriter::soft_update_explicit_documents;
    }
    pin();
}

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

fn doc(id_field: i32, id: &str) -> ExplicitDocument {
    let mut d = ExplicitDocument::default();
    d.stored.push(StoredField {
        field_number: id_field,
        value: FieldValue::String(id.to_string()),
    });
    d.fields.inverted.push(InvertedField {
        field_number: id_field,
        terms: vec![InvertedTerm {
            term: id.as_bytes().to_vec(),
            freq: 1,
            positions: Vec::new(),
            offsets: Vec::new(),
            payloads: Vec::new(),
        }]
        .into(),
        norm: None,
    });
    d
}

/// An add, then a soft update of the same id, leaves one live document.
#[test]
fn shard_engine_add_then_soft_update() {
    let tmp = TempDir::new("api-contract-serverless");
    let dir = FsDirectory::open(tmp.path());
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    let id = w
        .register_field(
            FieldInfo::new("_id", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    w.register_field(
        FieldInfo::new("__soft_deletes", 0)
            .with_doc_values(
                lucene_codecs::field_infos::DocValuesType::Numeric,
                lucene_codecs::field_infos::DocValuesSkipIndexType::None,
                -1,
            )
            .with_soft_deletes_field(true),
    )
    .unwrap();
    w.add_explicit_documents(vec![doc(id, "a")]).unwrap();
    w.soft_update_explicit_documents(
        Term::new("_id", b"a".to_vec()),
        vec![doc(id, "a")],
        &[DocValuesUpdate::Numeric {
            term: Term::new("_id", b"a".to_vec()),
            field: "__soft_deletes".to_string(),
            value: Some(1),
        }],
    )
    .unwrap();
    w.commit().unwrap();
    drop(w);
    assert_eq!(live_docs(&dir), 1);
}

fn live_docs(dir: &FsDirectory) -> i64 {
    let infos = lucene_index::segment_infos::read_latest(dir).unwrap();
    infos
        .segments
        .iter()
        .map(|sci| {
            let si = lucene_index::segment_info::parse(
                &lucene_store::directory::Directory::open(dir, &format!("{}.si", sci.segment_name))
                    .unwrap(),
                &sci.segment_id,
            )
            .unwrap();
            i64::from(si.doc_count) - i64::from(sci.del_count) - i64::from(sci.soft_del_count)
        })
        .sum()
}
