//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "seismic_fixtures.rs"]
mod seismic_fixtures;
#[path = "seismic_writer.rs"]
mod seismic_writer;
