//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "geo3d_fixtures.rs"]
mod geo3d_fixtures;
#[path = "geo3d_math_fixtures.rs"]
mod geo3d_math_fixtures;
