//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "codec_util_fixtures.rs"]
mod codec_util_fixtures;
#[path = "external_pager.rs"]
mod external_pager;
#[path = "java_fixtures.rs"]
mod java_fixtures;
#[path = "native_lock_interop.rs"]
mod native_lock_interop;
