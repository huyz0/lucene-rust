//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "expressions_batches.rs"]
mod expressions_batches;
#[path = "expressions_fixtures.rs"]
mod expressions_fixtures;
#[path = "expressions_index.rs"]
mod expressions_index;
#[path = "expressions_nesting.rs"]
mod expressions_nesting;
