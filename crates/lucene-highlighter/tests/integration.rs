//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "highlight_fixtures.rs"]
mod highlight_fixtures;
#[path = "highlighter_offsets_fixtures.rs"]
mod highlighter_offsets_fixtures;
#[path = "highlighter_utf16_offsets_fixtures.rs"]
mod highlighter_utf16_offsets_fixtures;
#[path = "matchhighlight_api.rs"]
mod matchhighlight_api;
#[path = "matchhighlight_fixtures.rs"]
mod matchhighlight_fixtures;
#[path = "memory_vector_reader.rs"]
mod memory_vector_reader;
#[path = "uhighlight_api.rs"]
mod uhighlight_api;
#[path = "uhighlight_fixtures.rs"]
mod uhighlight_fixtures;
#[path = "vhighlight_api.rs"]
mod vhighlight_api;
#[path = "vhighlight_fixtures.rs"]
mod vhighlight_fixtures;
