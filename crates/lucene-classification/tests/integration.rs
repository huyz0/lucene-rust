//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "classification_edges.rs"]
mod classification_edges;
#[path = "classification_fixtures.rs"]
mod classification_fixtures;
