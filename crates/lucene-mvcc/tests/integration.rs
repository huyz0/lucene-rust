//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "announced.rs"]
mod announced;
#[path = "model.rs"]
mod model;
#[path = "ranges.rs"]
mod ranges;
