//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "drill_down_fixtures.rs"]
mod drill_down_fixtures;
#[path = "facet_counts_fixtures.rs"]
mod facet_counts_fixtures;
#[path = "facets_fixtures.rs"]
mod facets_fixtures;
#[path = "sortedset_facets_fixtures.rs"]
mod sortedset_facets_fixtures;
#[path = "taxonomy_fixtures.rs"]
mod taxonomy_fixtures;
#[path = "taxonomy_utils_fixtures.rs"]
mod taxonomy_utils_fixtures;
#[path = "value_facets_fixtures.rs"]
mod value_facets_fixtures;
