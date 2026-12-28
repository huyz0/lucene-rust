//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "kuromoji_fixtures.rs"]
mod kuromoji_fixtures;
#[path = "kuromoji_hostile.rs"]
mod kuromoji_hostile;
