//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "sandbox_collector_fixtures.rs"]
mod sandbox_collector_fixtures;
#[path = "sandbox_document_fixtures.rs"]
mod sandbox_document_fixtures;
#[path = "sandbox_facet_fixtures.rs"]
mod sandbox_facet_fixtures;
#[path = "sandbox_payload_fixtures.rs"]
mod sandbox_payload_fixtures;
#[path = "sandbox_query_fixtures.rs"]
mod sandbox_query_fixtures;
