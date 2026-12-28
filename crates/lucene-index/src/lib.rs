#![forbid(unsafe_code)]
//! lucene-index.

// Every module below is audited against the arithmetic gate
// (`clippy::arithmetic_side_effects`, denied crate-wide via
// `[lints] workspace = true`) -- see `docs/arithmetic-gate.md`, where this
// crate's burn-down row reads "none". A new module is gated from its first
// line and needs nothing here; if one ever has to be exempted, the opt-out is
// a `#[allow(clippy::arithmetic_side_effects)] // TODO(arith-audit)` on its
// `mod` declaration, and `scripts/check-arith-allows.py` cross-checks the
// count against that table.
pub mod adaptive_auto;
pub mod buffered_updates;
pub mod check_index;
pub mod checksum_verify;
pub mod compound_reader;
pub mod concurrent_writer;
pub mod deletes;
pub mod deletion_policy;
pub mod disk_hnsw_vectors;
pub mod document;
pub mod faiss_vectors;
pub mod field_updates;
pub mod file_deleter;
pub mod flush_policy;
pub mod hnsw_quant_vectors;
pub mod hot_tier;
pub mod index_file_deleter;
pub mod index_sorter;
pub mod index_upgrader;
pub mod index_writer;
pub mod indexing_chain;
pub mod inverter;
pub mod ivf_vectors;
pub mod live_timing;
pub mod merge;
pub mod merge_policy;
pub mod merge_rate_limiter;
pub mod merge_scheduler;
pub mod nrt;
pub mod points_delete;
pub mod reader_pool;
pub mod segment_info;
pub mod segment_infos;
pub mod segment_writer;
pub mod similarity;
pub mod stall_control;
pub mod term_delete;
pub mod update_document;

/// Installed norms consumer orchestration.
pub(crate) mod norms_writer;

/// Codec output creation ownership.
pub(crate) mod created_outputs;
#[cfg(test)]
#[path = "hook_directory/tests.rs"]
pub(crate) mod hook_directory;
/// Installed points writer orchestration.
pub(crate) mod points_writer;
pub(crate) mod postings_writer;
pub(crate) mod term_vectors_writer;
