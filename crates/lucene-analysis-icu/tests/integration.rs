//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[allow(clippy::arithmetic_side_effects)]
#[path = "../../lucene-analysis/tests/support/mod.rs"]
mod support;

#[path = "icu_breaks_fixtures.rs"]
mod icu_breaks_fixtures;
#[path = "icu_coll_hostile.rs"]
mod icu_coll_hostile;
#[path = "icu_collation_fixtures.rs"]
mod icu_collation_fixtures;
#[path = "icu_fixtures.rs"]
mod icu_fixtures;
#[path = "icu_hostile.rs"]
mod icu_hostile;
#[path = "icu_rule_compiler_fixtures.rs"]
mod icu_rule_compiler_fixtures;
#[path = "icu_rulefiles_fixtures.rs"]
mod icu_rulefiles_fixtures;
#[path = "icu_transform_fixtures.rs"]
mod icu_transform_fixtures;
#[path = "icu_tries_fixtures.rs"]
mod icu_tries_fixtures;
