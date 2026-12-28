//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "build_fixtures.rs"]
mod build_fixtures;
#[path = "edge_cases.rs"]
mod edge_cases;
#[path = "field_and_codec.rs"]
mod field_and_codec;
#[path = "format_fixtures.rs"]
mod format_fixtures;
#[path = "kmeans_export.rs"]
mod kmeans_export;
#[path = "pq.rs"]
mod pq;
#[path = "search_fixtures.rs"]
mod search_fixtures;
#[path = "sq8.rs"]
mod sq8;
#[path = "templates.rs"]
mod templates;
