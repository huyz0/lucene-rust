//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "common/mod.rs"]
mod common;

#[path = "bounded.rs"]
mod bounded;
#[path = "exactness.rs"]
mod exactness;
#[path = "export.rs"]
mod export;
#[path = "export_multi.rs"]
mod export_multi;
#[path = "gaps.rs"]
mod gaps;
#[path = "group_rule.rs"]
mod group_rule;
#[path = "paths.rs"]
mod paths;
#[path = "plan_cache.rs"]
mod plan_cache;
#[path = "ranges.rs"]
mod ranges;
#[path = "router_filters.rs"]
mod router_filters;
#[path = "router_translate.rs"]
mod router_translate;
#[path = "scope.rs"]
mod scope;
#[path = "sorted_numeric.rs"]
mod sorted_numeric;
