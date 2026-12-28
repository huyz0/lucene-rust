//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[allow(clippy::arithmetic_side_effects)]
#[path = "support/mod.rs"]
mod support;

#[path = "bkd_writer_fixtures.rs"]
mod bkd_writer_fixtures;
#[path = "blocktree_byte_identity_fixture.rs"]
mod blocktree_byte_identity_fixture;
#[path = "blocktree_compressed_fixture.rs"]
mod blocktree_compressed_fixture;
#[path = "blocktree_deep_nesting_fixture.rs"]
mod blocktree_deep_nesting_fixture;
#[path = "blocktree_fixtures.rs"]
mod blocktree_fixtures;
#[path = "blocktree_multilevel_fixture.rs"]
mod blocktree_multilevel_fixture;
#[path = "bwc_postings.rs"]
mod bwc_postings;
#[path = "codecs_bitvectors_fixtures.rs"]
mod codecs_bitvectors_fixtures;
#[path = "codecs_blockterms_fixtures.rs"]
mod codecs_blockterms_fixtures;
#[path = "codecs_blocktreeords_fixtures.rs"]
mod codecs_blocktreeords_fixtures;
#[path = "codecs_bloom_fixtures.rs"]
mod codecs_bloom_fixtures;
#[path = "codecs_memory_fixtures.rs"]
mod codecs_memory_fixtures;
#[path = "codecs_sharedterms_fixtures.rs"]
mod codecs_sharedterms_fixtures;
#[path = "codecs_sharedterms_merge_fixtures.rs"]
mod codecs_sharedterms_merge_fixtures;
#[path = "codecs_simpletext_codec_fixtures.rs"]
mod codecs_simpletext_codec_fixtures;
#[path = "codecs_simpletext_dv_tv_fixtures.rs"]
mod codecs_simpletext_dv_tv_fixtures;
#[path = "codecs_simpletext_fixtures.rs"]
mod codecs_simpletext_fixtures;
#[path = "codecs_simpletext_knn_fixtures.rs"]
mod codecs_simpletext_knn_fixtures;
#[path = "codecs_simpletext_points_fixtures.rs"]
mod codecs_simpletext_points_fixtures;
#[path = "codecs_uniformsplit_fixtures.rs"]
mod codecs_uniformsplit_fixtures;
#[path = "completion_fixtures.rs"]
mod completion_fixtures;
#[path = "compound_format_fixtures.rs"]
mod compound_format_fixtures;
#[path = "disi_jump_table_fixtures.rs"]
mod disi_jump_table_fixtures;
#[path = "doc_values_adaptive.rs"]
mod doc_values_adaptive;
#[path = "doc_values_fixtures.rs"]
mod doc_values_fixtures;
#[path = "doc_values_skip_index_fixtures.rs"]
mod doc_values_skip_index_fixtures;
#[path = "doc_values_varying_bpv_fixtures.rs"]
mod doc_values_varying_bpv_fixtures;
#[path = "field_infos_fixtures.rs"]
mod field_infos_fixtures;
#[path = "fst_binary_search_fixtures.rs"]
mod fst_binary_search_fixtures;
#[path = "fst_borrowed_seek_fixtures.rs"]
mod fst_borrowed_seek_fixtures;
#[path = "fst_byte_flip_sweep.rs"]
mod fst_byte_flip_sweep;
#[path = "fst_compiler_fixtures.rs"]
mod fst_compiler_fixtures;
#[path = "fst_continuous_fixtures.rs"]
mod fst_continuous_fixtures;
#[path = "fst_deep_trie_fixtures.rs"]
mod fst_deep_trie_fixtures;
#[path = "fst_direct_addressing_fixtures.rs"]
mod fst_direct_addressing_fixtures;
#[path = "fst_empty_key_fixtures.rs"]
mod fst_empty_key_fixtures;
#[path = "fst_fixtures.rs"]
mod fst_fixtures;
#[path = "fst_seek_fixtures.rs"]
mod fst_seek_fixtures;
#[path = "fst_util_fixtures.rs"]
mod fst_util_fixtures;
#[path = "fst_wide_input_types_fixtures.rs"]
mod fst_wide_input_types_fixtures;
#[path = "ints_ref_fst_enum_fixtures.rs"]
mod ints_ref_fst_enum_fixtures;
#[path = "live_docs_fixtures.rs"]
mod live_docs_fixtures;
#[path = "lowercase_ascii_fixtures.rs"]
mod lowercase_ascii_fixtures;
#[path = "lz4_fixtures.rs"]
mod lz4_fixtures;
#[path = "multi_valued_doc_values_fixtures.rs"]
mod multi_valued_doc_values_fixtures;
#[path = "norms_fixtures.rs"]
mod norms_fixtures;
#[path = "offline_sorter_fixtures.rs"]
mod offline_sorter_fixtures;
#[path = "packed_ints_fixtures.rs"]
mod packed_ints_fixtures;
#[path = "per_field_postings_fixture.rs"]
mod per_field_postings_fixture;
#[path = "points_fixtures.rs"]
mod points_fixtures;
#[path = "postings_flat_occurrences.rs"]
mod postings_flat_occurrences;
#[path = "postings_skip_fixture.rs"]
mod postings_skip_fixture;
#[path = "postings_skip_pointers.rs"]
mod postings_skip_pointers;
#[path = "postings_wanted_docs.rs"]
mod postings_wanted_docs;
#[path = "regexp_fixtures.rs"]
mod regexp_fixtures;
#[path = "regexp_intersect_fixtures.rs"]
mod regexp_intersect_fixtures;
#[path = "sandbox_idversion_fixtures.rs"]
mod sandbox_idversion_fixtures;
#[path = "sandbox_kmeans_fixtures.rs"]
mod sandbox_kmeans_fixtures;
#[path = "scalar_quantized_fixtures.rs"]
mod scalar_quantized_fixtures;
#[path = "sorted_doc_values_fixtures.rs"]
mod sorted_doc_values_fixtures;
#[path = "stored_fields_best_compression_fixtures.rs"]
mod stored_fields_best_compression_fixtures;
#[path = "stored_fields_fixtures.rs"]
mod stored_fields_fixtures;
#[path = "term_vectors_fixtures.rs"]
mod term_vectors_fixtures;
#[path = "test_bkd.rs"]
mod test_bkd;
#[path = "vectors_fixtures.rs"]
mod vectors_fixtures;
#[path = "zstd_term_blocks.rs"]
mod zstd_term_blocks;
