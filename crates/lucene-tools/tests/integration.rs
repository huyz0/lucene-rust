//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "benchmark_fixtures.rs"]
mod benchmark_fixtures;
#[path = "binary.rs"]
mod binary;
#[path = "demo_fixtures.rs"]
mod demo_fixtures;
#[path = "luke_fixtures.rs"]
mod luke_fixtures;
#[path = "misc_fixtures.rs"]
mod misc_fixtures;
