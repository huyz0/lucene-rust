//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

#[path = "deletion_policies_fixtures.rs"]
mod deletion_policies_fixtures;
#[path = "directory_fixtures.rs"]
mod directory_fixtures;
#[path = "doc_values_updates_fixtures.rs"]
mod doc_values_updates_fixtures;
#[path = "hnsw_graph_reuse_during_merge.rs"]
mod hnsw_graph_reuse_during_merge;
#[path = "hot_tier_updates.rs"]
mod hot_tier_updates;
#[path = "index_sort_fixtures.rs"]
mod index_sort_fixtures;
#[path = "index_sort_wide_fixtures.rs"]
mod index_sort_wide_fixtures;
#[path = "lz4_hc_merge.rs"]
mod lz4_hc_merge;
#[path = "merge_on_commit_fixtures.rs"]
mod merge_on_commit_fixtures;
#[path = "merge_policies_fixtures.rs"]
mod merge_policies_fixtures;
#[path = "merge_policy_fixtures.rs"]
mod merge_policy_fixtures;
#[path = "merge_policy_to_merge_integration.rs"]
mod merge_policy_to_merge_integration;
#[path = "merge_rate_limit.rs"]
mod merge_rate_limit;
#[path = "multi_valued_fields.rs"]
mod multi_valued_fields;
#[path = "nrt_caching_writer.rs"]
mod nrt_caching_writer;
#[path = "per_field_doc_values_fixtures.rs"]
mod per_field_doc_values_fixtures;
#[path = "per_field_knn_vectors_fixtures.rs"]
mod per_field_knn_vectors_fixtures;
#[path = "per_field_postings_write_path.rs"]
mod per_field_postings_write_path;
#[path = "positions_write_path.rs"]
mod positions_write_path;
#[path = "sandbox_merge_on_flush_fixtures.rs"]
mod sandbox_merge_on_flush_fixtures;
#[path = "segment_info_fixtures.rs"]
mod segment_info_fixtures;
#[path = "segment_infos_fixtures.rs"]
mod segment_infos_fixtures;
#[path = "simpletext_index_sort_fixtures.rs"]
mod simpletext_index_sort_fixtures;
#[path = "sorted_doc_values_lz4_dict_fixtures.rs"]
mod sorted_doc_values_lz4_dict_fixtures;
#[path = "string_index_sort_fixtures.rs"]
mod string_index_sort_fixtures;
#[path = "taken_flush.rs"]
mod taken_flush;
#[path = "taken_merge.rs"]
mod taken_merge;
#[path = "token_attributes_fixtures.rs"]
mod token_attributes_fixtures;
#[path = "writer_merge_policies_fixtures.rs"]
mod writer_merge_policies_fixtures;
#[path = "zstd_paged_merge.rs"]
mod zstd_paged_merge;
#[path = "zstd_term_blocks_writer.rs"]
mod zstd_term_blocks_writer;
