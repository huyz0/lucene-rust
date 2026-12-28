//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "support/mod.rs"]
mod support;

#[path = "analysis_classic_fixtures.rs"]
mod analysis_classic_fixtures;
#[path = "analysis_common_fixtures.rs"]
mod analysis_common_fixtures;
#[path = "analysis_compound_fixtures.rs"]
mod analysis_compound_fixtures;
#[path = "analysis_factory_fixtures.rs"]
mod analysis_factory_fixtures;
#[path = "analysis_fixtures.rs"]
mod analysis_fixtures;
#[path = "analysis_lang_fixtures.rs"]
mod analysis_lang_fixtures;
#[path = "analysis_misc_fixtures.rs"]
mod analysis_misc_fixtures;
#[path = "analysis_segmenting_fixtures.rs"]
mod analysis_segmenting_fixtures;
#[path = "analysis_synonym_fixtures.rs"]
mod analysis_synonym_fixtures;
#[path = "code_point_fixtures.rs"]
mod code_point_fixtures;
#[path = "date_locale_fixtures.rs"]
mod date_locale_fixtures;
#[path = "hunspell_fixtures.rs"]
mod hunspell_fixtures;
#[path = "java_regex_fixtures.rs"]
mod java_regex_fixtures;
#[path = "snowball_fixtures.rs"]
mod snowball_fixtures;
#[path = "snowball_vocabulary.rs"]
mod snowball_vocabulary;
#[path = "standard_tokenizer_corpus.rs"]
mod standard_tokenizer_corpus;
#[path = "standard_tokenizer_fixtures.rs"]
mod standard_tokenizer_fixtures;
