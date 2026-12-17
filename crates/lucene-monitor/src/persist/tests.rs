#![cfg(test)]
use super::*;
use crate::config::{MonitorConfiguration, MonitorUpdateListener};
use crate::facade::Monitor;
use crate::index::MonitorQuery;
use crate::presearcher::TermFilteredPresearcher;
use crate::serializer::MonitorQuerySerializer;
use lucene_analysis::{Analyzer, StandardAnalyzer};
use lucene_search::query::{Clause, TermQuery};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn serializer() -> MonitorQuerySerializer {
    MonitorQuerySerializer::from_parser(Arc::new(|t: &str| {
        Ok(Clause::Term(TermQuery::new("f", t.as_bytes().to_vec())))
    }))
}

fn mq(id: &str, text: &str) -> MonitorQuery {
    let clause = Clause::Term(TermQuery::new("f", text.as_bytes().to_vec()));
    MonitorQuery::new(id, clause, Some(text.to_string()), BTreeMap::new()).unwrap()
}

fn open(path: &Path, read_only: bool) -> Result<Monitor> {
    let config = MonitorConfiguration::default().set_directory(path, serializer(), read_only);
    Monitor::with_configuration(
        Arc::new(Analyzer::new(StandardAnalyzer::new())),
        TermFilteredPresearcher::default(),
        Vec::new(),
        &config,
    )
}

#[test]
fn queries_survive_a_reopen_and_deletes_and_replacements_persist() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-persist");
    let path: &Path = &tmp;
    {
        let mut m = open(path, false).unwrap();
        m.register(vec![mq("a", "fox"), mq("b", "dog"), mq("c", "cat")])
            .unwrap();
        m.register(vec![mq("b", "wolf")]).unwrap();
        m.delete_by_id(&["c"]).unwrap();
    }
    let m = open(path, false).unwrap();
    assert_eq!(m.query_ids(), vec!["a".to_string(), "b".to_string()]);
    assert_eq!(
        m.get_query("b").unwrap().query_string.as_deref(),
        Some("wolf")
    );
    let hit = m.match_doc(&[("f", "the wolf")]).unwrap();
    assert_eq!(
        hit.matches
            .iter()
            .map(|x| x.query_id.as_str())
            .collect::<Vec<_>>(),
        vec!["b"]
    );
    drop(m);
    let mut m = open(path, false).unwrap();
    m.clear().unwrap();
    drop(m);
    let m = open(path, false).unwrap();
    assert_eq!(m.query_count(), 0);
    assert_eq!(PersistentStore::open(path).unwrap().num_docs().unwrap(), 0);
}

#[test]
fn a_query_without_text_and_an_index_without_a_serializer_are_refused() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-persist-refuse");
    let path: &Path = &tmp;
    let mut m = open(path, false).unwrap();
    let no_text = MonitorQuery::new(
        "x",
        Clause::Term(TermQuery::new("f", b"x".to_vec())),
        None,
        BTreeMap::new(),
    )
    .unwrap();
    let e = m.register(vec![no_text]).unwrap_err().to_string();
    assert!(e.contains("null string representation"), "{e}");
    m.register(vec![mq("a", "fox")]).unwrap();
    drop(m);
    let config = MonitorConfiguration {
        index_path: Some(path.to_path_buf()),
        ..MonitorConfiguration::default()
    };
    let e = Monitor::with_configuration(
        Arc::new(Analyzer::new(StandardAnalyzer::new())),
        TermFilteredPresearcher::default(),
        Vec::new(),
        &config,
    )
    .err()
    .unwrap()
    .to_string();
    assert!(e.contains("no MonitorQuerySerializer"), "{e}");
    // an unparsable stored query is reported, not skipped
    let bad = MonitorQuerySerializer::from_parser(Arc::new(|_| Err("boom".to_string())));
    let config = MonitorConfiguration::default().set_directory(path, bad, true);
    let e = Monitor::with_configuration(
        Arc::new(Analyzer::new(StandardAnalyzer::new())),
        TermFilteredPresearcher::default(),
        Vec::new(),
        &config,
    )
    .err()
    .unwrap()
    .to_string();
    assert!(
        e.contains("Couldn't parse some queries") && e.contains("boom"),
        "{e}"
    );
}

#[test]
fn listeners_hear_updates_deletes_and_clears() {
    #[derive(Default)]
    struct Log(Mutex<Vec<String>>);
    impl MonitorUpdateListener for Log {
        fn after_update(&self, updates: &[MonitorQuery]) {
            self.0
                .lock()
                .unwrap()
                .push(format!("update {}", updates.len()));
        }
        fn after_delete(&self, ids: &[String]) {
            self.0
                .lock()
                .unwrap()
                .push(format!("delete {}", ids.join(",")));
        }
        fn after_clear(&self) {
            self.0.lock().unwrap().push("clear".into());
        }
    }
    let log = Arc::new(Log::default());
    let mut m = Monitor::new(Arc::new(Analyzer::new(StandardAnalyzer::new())));
    m.add_query_index_update_listener(log.clone());
    m.register(vec![mq("a", "fox"), mq("b", "dog")]).unwrap();
    m.delete_by_id(&["a"]).unwrap();
    m.clear().unwrap();
    assert_eq!(
        *log.0.lock().unwrap(),
        vec!["update 2", "delete a", "clear"]
    );
}

#[test]
fn a_copy_of_lucenes_index_can_be_appended_to() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/monitor/index");
    let tmp = lucene_util::test_support::TempDir::new("monitor-persist-append");
    let path: &Path = &tmp;
    for f in std::fs::read_dir(&src).unwrap().flatten() {
        std::fs::copy(f.path(), path.join(f.file_name())).unwrap();
    }
    let parser = lucene_queryparser::classic::QueryParser::new(
        "body",
        Arc::new(Analyzer::new(StandardAnalyzer::new())),
    );
    let ser = MonitorQuerySerializer::from_parser(Arc::new(move |t: &str| {
        parser
            .parse(t)
            .map(|p| p.to_clause(1))
            .map_err(|e| e.message)
    }));
    let config = MonitorConfiguration::default().set_directory(path, ser.clone(), false);
    let analyzer = Arc::new(Analyzer::new(StandardAnalyzer::new()));
    let mut m = Monitor::with_configuration(
        Arc::clone(&analyzer),
        TermFilteredPresearcher::default(),
        Vec::new(),
        &config,
    )
    .unwrap();
    assert_eq!(m.query_count(), 40);
    let fox = ser
        .deserialize(&ser.serialize(&mq("new", "zebra")).unwrap())
        .unwrap();
    m.register(vec![fox]).unwrap();
    m.delete_by_id(&["q0"]).unwrap();
    drop(m);
    let m = Monitor::with_configuration(
        analyzer,
        TermFilteredPresearcher::default(),
        Vec::new(),
        &config,
    )
    .unwrap();
    assert_eq!(m.query_count(), 40);
    assert!(m.get_query("new").is_some() && m.get_query("q0").is_none());
    assert_eq!(m.match_doc(&[("body", "zebra")]).unwrap().match_count(), 1);
}

fn assert_only_wolf(m: &Monitor) {
    assert_eq!(m.query_ids(), ["q"]);
    assert_eq!(
        m.get_query("q").unwrap().query_string.as_deref(),
        Some("wolf")
    );
    assert_eq!(m.match_doc(&[("f", "wolf")]).unwrap().matches.len(), 1);
    assert!(m.match_doc(&[("f", "fox")]).unwrap().matches.is_empty());
}

#[test]
fn last_update_in_a_batch_survives_purge_and_reopen() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-duplicate");
    let mut m = open(&tmp, false).unwrap();
    m.register(vec![mq("q", "fox"), mq("q", "wolf")]).unwrap();
    assert_only_wolf(&m);
    m.purge_cache().unwrap();
    assert_only_wolf(&m);
    assert_only_wolf(&open(&tmp, true).unwrap());
    assert_eq!(PersistentStore::open(&*tmp).unwrap().num_docs().unwrap(), 1);
}

#[test]
fn directory_failures_leave_the_last_committed_queries_live() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-unavailable");
    let path = tmp.join("index");
    let saved = tmp.join("saved");
    let mut m = open(&path, false).unwrap();
    m.register(vec![mq("q", "wolf")]).unwrap();
    let store = PersistentStore::open(&path).unwrap();
    std::fs::rename(&path, &saved).unwrap();
    assert!(store.num_docs().is_err());
    assert!(m.purge_cache().is_err());
    assert_only_wolf(&m);
    std::fs::write(&path, b"unavailable").unwrap();
    assert!(m.register(vec![mq("q", "fox")]).is_err());
    assert_only_wolf(&m);
    assert!(m.delete_by_id(&["q"]).is_err());
    assert_only_wolf(&m);
    assert!(m.clear().is_err());
    assert_only_wolf(&m);
    assert_only_wolf(&open(&saved, true).unwrap());
}

#[test]
fn an_uncommitted_store_is_empty_even_with_unrelated_files() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-uncommitted");
    let store = PersistentStore::open(&*tmp).unwrap();
    std::fs::write(tmp.join("pending_segments_1"), b"unfinished").unwrap();
    assert_eq!(store.num_docs().unwrap(), 0);
    assert!(store.load().unwrap().is_empty());
    store.clear().unwrap();
    assert_eq!(
        std::fs::read(tmp.join("pending_segments_1")).unwrap(),
        b"unfinished"
    );
}

#[test]
fn filter_metadata_is_stored_and_still_selects_queries_after_reopen() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-filter");
    let open_filtered = |read_only| {
        let fields = vec!["language".to_string()];
        Monitor::with_configuration(
            Arc::new(Analyzer::new(StandardAnalyzer::new())),
            TermFilteredPresearcher::new(Default::default(), fields.clone()),
            fields,
            &MonitorConfiguration::default().set_directory(&*tmp, serializer(), read_only),
        )
        .unwrap()
    };
    let mut query = mq("q", "wolf");
    query.metadata.insert("language".into(), "de".into());
    query.metadata.insert("note".into(), "Über".into());
    open_filtered(false).register(vec![query.clone()]).unwrap();
    let directory = FsDirectory::open(&*tmp);
    let reader = DirectoryReader::open(&directory).unwrap();
    let segment = &reader.segment_readers()[0];
    let language = segment
        .field_infos()
        .field_by_name("language")
        .unwrap()
        .number;
    let doc = segment.stored_document(0).unwrap().unwrap();
    assert_eq!(
        doc.fields,
        [StoredField {
            field_number: language,
            value: FieldValue::String("de".into())
        }]
    );
    let m = open_filtered(true);
    assert_eq!(m.get_query("q"), Some(&query));
    for (language, count) in [("en", 0), ("de", 1)] {
        let hits = m
            .match_doc(&[("f", "wolf"), ("language", language)])
            .unwrap();
        assert_eq!(hits.queries_run, count);
        assert_eq!(hits.match_count(), count);
    }
}

#[test]
fn decomposed_documents_restore_one_query_without_prior_deletes() {
    let tmp = lucene_util::test_support::TempDir::new("monitor-pieces");
    let store = PersistentStore::open(&*tmp).unwrap();
    let bytes = serializer().serialize(&mq("q", "wolf")).unwrap();
    let docs = ["first", "second"].map(|cache_id| EntryDoc {
        query_id: "q".into(),
        cache_id: cache_id.into(),
        mq: bytes.clone(),
        fields: Vec::new(),
        metadata: Vec::new(),
    });
    store.commit(&[], &docs).unwrap();
    assert_eq!(store.num_docs().unwrap(), 2);
    assert_eq!(store.load().unwrap(), [("q".into(), bytes)]);
}
