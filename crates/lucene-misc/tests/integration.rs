//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "misc_bp_blocks.rs"]
mod misc_bp_blocks;
#[path = "misc_bp_fixtures.rs"]
mod misc_bp_fixtures;
#[path = "misc_bp_merge_fixtures.rs"]
mod misc_bp_merge_fixtures;
#[path = "misc_fixtures.rs"]
mod misc_fixtures;
#[path = "misc_fst_fixtures.rs"]
mod misc_fst_fixtures;
#[path = "misc_index_splitter_fixtures.rs"]
mod misc_index_splitter_fixtures;
#[path = "misc_lazy_fixtures.rs"]
mod misc_lazy_fixtures;
#[path = "misc_rearrange_fixtures.rs"]
mod misc_rearrange_fixtures;
#[path = "misc_search_fixtures.rs"]
mod misc_search_fixtures;
#[path = "misc_split_fixtures.rs"]
mod misc_split_fixtures;
