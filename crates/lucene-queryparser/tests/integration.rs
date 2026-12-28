//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "memory_index_parsed_queries.rs"]
mod memory_index_parsed_queries;
#[path = "queryparser_classic_fixtures.rs"]
mod queryparser_classic_fixtures;
#[path = "queryparser_complexphrase_fixtures.rs"]
mod queryparser_complexphrase_fixtures;
#[path = "queryparser_ext_fixtures.rs"]
mod queryparser_ext_fixtures;
#[path = "queryparser_flexible_fixtures.rs"]
mod queryparser_flexible_fixtures;
#[path = "queryparser_simple_fixtures.rs"]
mod queryparser_simple_fixtures;
#[path = "queryparser_surround_fixtures.rs"]
mod queryparser_surround_fixtures;
#[path = "queryparser_xml_fixtures.rs"]
mod queryparser_xml_fixtures;
