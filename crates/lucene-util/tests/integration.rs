//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "automaton_fixtures.rs"]
mod automaton_fixtures;
#[path = "bytes_ref_hash_fixtures.rs"]
mod bytes_ref_hash_fixtures;
#[path = "geo_fixtures.rs"]
mod geo_fixtures;
#[path = "process_memory.rs"]
mod process_memory;
#[path = "util_primitives_fixtures.rs"]
mod util_primitives_fixtures;
