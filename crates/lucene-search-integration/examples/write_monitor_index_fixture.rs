//! Writes a persisted monitor query index for `VerifyMonitorIndex.java`: the
//! 41 queries of `fixtures/corpus/monitor-queries.txt` registered as `q0..q40`
//! in a monitor whose index lives at the given directory, in the layout
//! Lucene's `WritableQueryIndex` writes. Lucene's own `Monitor` must open it,
//! count the same queries and pieces, and match the same documents.
//!
//! Run from the repository root: `write_monitor_index_fixture <dir>`.

use std::collections::BTreeMap;
use std::sync::Arc;

use lucene_analysis::{Analyzer, StandardAnalyzer};
use lucene_monitor::config::MonitorConfiguration;
use lucene_monitor::facade::Monitor;
use lucene_monitor::index::MonitorQuery;
use lucene_monitor::presearcher::TermFilteredPresearcher;
use lucene_monitor::serializer::MonitorQuerySerializer;
use lucene_queryparser::classic::QueryParser;

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: write_monitor_index_fixture <dir>");
    let analyzer = Arc::new(Analyzer::new(StandardAnalyzer::new()));
    let parser = Arc::new(QueryParser::new("body", Arc::clone(&analyzer)));
    let serializer = {
        let parser = Arc::clone(&parser);
        MonitorQuerySerializer::from_parser(Arc::new(move |t: &str| {
            parser
                .parse(t)
                .map(|p| p.to_clause(1))
                .map_err(|e| e.message)
        }))
    };
    let config = MonitorConfiguration::default().set_index_path(&out, serializer);
    let open = || {
        Monitor::with_configuration(
            Arc::clone(&analyzer),
            TermFilteredPresearcher::default(),
            Vec::new(),
            &config,
        )
        .expect("open the monitor")
    };
    let mut monitor = open();
    let corpus = std::fs::read_to_string("fixtures/corpus/monitor-queries.txt")
        .expect("run from the repository root");
    let mut by_id = BTreeMap::new();
    let queries: Vec<MonitorQuery> = corpus
        .lines()
        .enumerate()
        .map(|(i, q)| {
            let id = format!("q{i}");
            by_id.insert(id.clone(), q);
            MonitorQuery::new(
                id,
                parser.parse(q).expect("a corpus query").to_clause(1),
                Some(q.to_string()),
                BTreeMap::new(),
            )
            .expect("a monitor query")
        })
        .collect();
    monitor.register(queries).expect("register");
    let ids = monitor.query_ids();
    drop(monitor);

    // Rebuild the query cache from disk. A query that decomposes into zero
    // pieces has no stored document, so compare the IDs that were indexed.
    let reopened = open();
    let expected = std::fs::read_to_string("fixtures/data/monitor/persisted.txt")
        .expect("read Java monitor counts");
    assert_eq!(
        format!("{} {}", reopened.query_count(), reopened.disjunct_count()),
        expected.trim()
    );
    assert_eq!(reopened.query_ids(), ids);
    for id in ids {
        let query = reopened
            .get_query(&id)
            .expect("indexed query must be readable");
        assert_eq!(query.query_string.as_deref(), Some(by_id[&id]), "{id}");
    }
}
