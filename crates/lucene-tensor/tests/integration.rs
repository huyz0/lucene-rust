//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "golden.rs"]
mod golden;
#[path = "lucene_fixture.rs"]
mod lucene_fixture;
#[path = "rescore.rs"]
mod rescore;
