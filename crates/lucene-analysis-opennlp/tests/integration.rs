//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[allow(clippy::arithmetic_side_effects)]
#[path = "../../lucene-analysis/tests/support/mod.rs"]
mod support;

#[path = "opennlp_fixtures.rs"]
mod opennlp_fixtures;
#[path = "opennlp_hostile.rs"]
mod opennlp_hostile;
#[path = "opennlp_ner_fixtures.rs"]
mod opennlp_ner_fixtures;
#[path = "opennlp_ner_hostile.rs"]
mod opennlp_ner_hostile;
