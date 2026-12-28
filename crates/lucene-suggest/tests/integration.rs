//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "support/mod.rs"]
mod support;

#[path = "completion_lookup_fixtures.rs"]
mod completion_lookup_fixtures;
#[path = "completion_query_errors.rs"]
mod completion_query_errors;
#[path = "completion_query_fixtures.rs"]
mod completion_query_fixtures;
#[path = "completion_write_path.rs"]
mod completion_write_path;
#[path = "spell_checker_fixtures.rs"]
mod spell_checker_fixtures;
#[path = "spell_checker_index_fixtures.rs"]
mod spell_checker_index_fixtures;
#[path = "spell_distance_fixtures.rs"]
mod spell_distance_fixtures;
#[path = "spell_word_break_fixtures.rs"]
mod spell_word_break_fixtures;
#[path = "suggest_analyzing_edges.rs"]
mod suggest_analyzing_edges;
#[path = "suggest_analyzing_fixtures.rs"]
mod suggest_analyzing_fixtures;
#[path = "suggest_fixtures.rs"]
mod suggest_fixtures;
#[path = "suggest_freetext_edges.rs"]
mod suggest_freetext_edges;
#[path = "suggest_freetext_fixtures.rs"]
mod suggest_freetext_fixtures;
#[path = "suggest_fst_edges.rs"]
mod suggest_fst_edges;
#[path = "suggest_fst_fixtures.rs"]
mod suggest_fst_fixtures;
#[path = "suggest_infix_edges.rs"]
mod suggest_infix_edges;
#[path = "suggest_infix_fixtures.rs"]
mod suggest_infix_fixtures;
