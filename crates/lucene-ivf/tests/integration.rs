//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "auto_quantizer.rs"]
mod auto_quantizer;
#[path = "dynamic_rerank.rs"]
mod dynamic_rerank;
#[path = "filtered_scan.rs"]
mod filtered_scan;
#[path = "grouped.rs"]
mod grouped;
#[path = "growing.rs"]
mod growing;
#[path = "ivf.rs"]
mod ivf;
#[path = "quantizer_measure.rs"]
mod quantizer_measure;
#[path = "recall_measure.rs"]
mod recall_measure;
#[path = "routing.rs"]
mod routing;
#[path = "shared_model.rs"]
mod shared_model;
