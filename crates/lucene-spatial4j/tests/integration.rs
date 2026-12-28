//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "spatial4j_fixtures.rs"]
mod spatial4j_fixtures;
#[path = "spatial_prefix_tree_fixtures.rs"]
mod spatial_prefix_tree_fixtures;
