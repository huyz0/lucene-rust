//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "adaptive_auto.rs"]
mod adaptive_auto;
#[path = "agg_reduce.rs"]
mod agg_reduce;
#[path = "agg_segment_cache.rs"]
mod agg_segment_cache;
#[path = "keyword_zones.rs"]
mod keyword_zones;
#[path = "masked_view.rs"]
mod masked_view;
#[path = "metric_aggs_fixtures.rs"]
mod metric_aggs_fixtures;
#[path = "metric_zones.rs"]
mod metric_zones;
#[path = "min_score_fixtures.rs"]
mod min_score_fixtures;
#[path = "region_zone_rounding.rs"]
mod region_zone_rounding;
#[path = "terms_aggs_fixtures.rs"]
mod terms_aggs_fixtures;
