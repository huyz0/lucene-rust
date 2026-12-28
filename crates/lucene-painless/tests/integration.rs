//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "corpus.rs"]
mod corpus;
#[path = "front_lower.rs"]
mod front_lower;
#[path = "front_parse.rs"]
mod front_parse;
#[path = "front_sites.rs"]
mod front_sites;
