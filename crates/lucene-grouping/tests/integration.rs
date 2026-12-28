//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "grouping_fixtures.rs"]
mod grouping_fixtures;
#[path = "value_source_group_selector.rs"]
mod value_source_group_selector;
