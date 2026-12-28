//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "function_fixtures.rs"]
mod function_fixtures;
#[path = "memory_index_fixtures.rs"]
mod memory_index_fixtures;
#[path = "word2vec_factory_fixtures.rs"]
mod word2vec_factory_fixtures;
