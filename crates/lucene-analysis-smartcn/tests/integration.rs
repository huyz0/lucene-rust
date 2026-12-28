//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "smartcn_fixtures.rs"]
mod smartcn_fixtures;
#[path = "smartcn_hostile.rs"]
mod smartcn_hostile;
