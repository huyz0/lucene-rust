//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[path = "extended_grammar/mod.rs"]
mod extended_grammar;
#[path = "extended_support/mod.rs"]
mod extended_support;
#[path = "fixture_checks/mod.rs"]
mod fixture_checks;
#[allow(clippy::arithmetic_side_effects)]
#[path = "sorted_support/mod.rs"]
mod sorted_support;

#[path = "block_join_fixtures.rs"]
mod block_join_fixtures;
#[path = "block_join_merge_stress.rs"]
mod block_join_merge_stress;
#[path = "bm25_scoring_fixtures.rs"]
mod bm25_scoring_fixtures;
#[path = "boolean_query_fixtures.rs"]
mod boolean_query_fixtures;
#[path = "boolean_rewrites.rs"]
mod boolean_rewrites;
#[path = "bwc_fixtures.rs"]
mod bwc_fixtures;
#[path = "cold_postings_prefetch.rs"]
mod cold_postings_prefetch;
#[path = "commit_cleanup.rs"]
mod commit_cleanup;
#[path = "common_terms_fixtures.rs"]
mod common_terms_fixtures;
#[path = "composite_sort_runs.rs"]
mod composite_sort_runs;
#[path = "concurrent_vectors_custom_freqs.rs"]
mod concurrent_vectors_custom_freqs;
#[path = "delete_queries.rs"]
mod delete_queries;
#[path = "dense_range_bits.rs"]
mod dense_range_bits;
#[path = "dismax_query_fixtures.rs"]
mod dismax_query_fixtures;
#[path = "distance_feature_pruning_fixtures.rs"]
mod distance_feature_pruning_fixtures;
#[path = "doc_values_overlay_fixtures.rs"]
mod doc_values_overlay_fixtures;
#[path = "doc_values_updates_reader_fixtures.rs"]
mod doc_values_updates_reader_fixtures;
#[path = "document_fields_fixtures.rs"]
mod document_fields_fixtures;
#[path = "extended_query_fixtures.rs"]
mod extended_query_fixtures;
#[path = "extended_score_modes.rs"]
mod extended_score_modes;
#[path = "frequent_terms_span_rewrite.rs"]
mod frequent_terms_span_rewrite;
#[path = "fuzzy_query_fixtures.rs"]
mod fuzzy_query_fixtures;
#[path = "geo3d_objects_fixtures.rs"]
mod geo3d_objects_fixtures;
#[path = "geo3d_points_fixtures.rs"]
mod geo3d_points_fixtures;
#[path = "geo_points_fixtures.rs"]
mod geo_points_fixtures;
#[path = "geo_shapes_fixtures.rs"]
mod geo_shapes_fixtures;
#[path = "impacts_alignment.rs"]
mod impacts_alignment;
#[path = "impacts_soundness.rs"]
mod impacts_soundness;
#[path = "index_searcher_fixtures.rs"]
mod index_searcher_fixtures;
#[path = "index_writer_custom_freq_postings_fixtures.rs"]
mod index_writer_custom_freq_postings_fixtures;
#[path = "index_writer_postings_fixtures.rs"]
mod index_writer_postings_fixtures;
#[path = "index_writer_term_vectors_fixtures.rs"]
mod index_writer_term_vectors_fixtures;
#[path = "intervals_fixtures.rs"]
mod intervals_fixtures;
#[path = "keyword_sort_fixtures.rs"]
mod keyword_sort_fixtures;
#[path = "knn_faiss.rs"]
mod knn_faiss;
#[path = "knn_grouped.rs"]
mod knn_grouped;
#[path = "knn_half_float.rs"]
mod knn_half_float;
#[path = "knn_hamming.rs"]
mod knn_hamming;
#[path = "knn_hnsw_disk.rs"]
mod knn_hnsw_disk;
#[path = "knn_hnsw_quantized.rs"]
mod knn_hnsw_quantized;
#[path = "knn_ivf.rs"]
mod knn_ivf;
#[path = "knn_ivf_model.rs"]
mod knn_ivf_model;
#[path = "knn_ivf_nested.rs"]
mod knn_ivf_nested;
#[path = "knn_nested.rs"]
mod knn_nested;
#[path = "knn_recall.rs"]
mod knn_recall;
#[path = "knn_search_explicit.rs"]
mod knn_search_explicit;
#[path = "list_commits_fixtures.rs"]
mod list_commits_fixtures;
#[path = "local_binary.rs"]
mod local_binary;
#[path = "match_all_no_docs_fixtures.rs"]
mod match_all_no_docs_fixtures;
#[path = "matches_fixtures.rs"]
mod matches_fixtures;
#[path = "merge_reorder_fixtures.rs"]
mod merge_reorder_fixtures;
#[path = "merged_terms.rs"]
mod merged_terms;
#[path = "mixed_boolean_fixtures.rs"]
mod mixed_boolean_fixtures;
#[path = "mlt_fixtures.rs"]
mod mlt_fixtures;
#[path = "multi_bits.rs"]
mod multi_bits;
#[path = "multi_segment_fixtures.rs"]
mod multi_segment_fixtures;
#[path = "multi_segment_fuzzy_fixtures.rs"]
mod multi_segment_fuzzy_fixtures;
#[path = "multi_segment_scoring_fixtures.rs"]
mod multi_segment_scoring_fixtures;
#[path = "multi_terms_fixtures.rs"]
mod multi_terms_fixtures;
#[path = "multi_valued_phrase.rs"]
mod multi_valued_phrase;
#[path = "open_bundle.rs"]
mod open_bundle;
#[path = "opensearch_zstd_stored_fields.rs"]
mod opensearch_zstd_stored_fields;
#[path = "paging_sort_and_join_searches.rs"]
mod paging_sort_and_join_searches;
#[path = "per_field_formats_fixtures.rs"]
mod per_field_formats_fixtures;
#[path = "per_field_knn_vectors_reader_fixtures.rs"]
mod per_field_knn_vectors_reader_fixtures;
#[path = "phrase_query_fixtures.rs"]
mod phrase_query_fixtures;
#[path = "point_range_bits.rs"]
mod point_range_bits;
#[path = "postings_writer_round_trip.rs"]
mod postings_writer_round_trip;
#[path = "prefix_query_fixtures.rs"]
mod prefix_query_fixtures;
#[path = "query_auto_stop_fixtures.rs"]
mod query_auto_stop_fixtures;
#[path = "query_builder_fixtures.rs"]
mod query_builder_fixtures;
#[path = "query_construction_rules.rs"]
mod query_construction_rules;
#[path = "query_parser_fixtures.rs"]
mod query_parser_fixtures;
#[path = "query_time_join_fixtures.rs"]
mod query_time_join_fixtures;
#[path = "query_visitor_fixtures.rs"]
mod query_visitor_fixtures;
#[path = "reader_api_fixtures.rs"]
mod reader_api_fixtures;
#[path = "reader_manager.rs"]
mod reader_manager;
#[path = "reader_wide_rewrites.rs"]
mod reader_wide_rewrites;
#[path = "regexp_query_fixtures.rs"]
mod regexp_query_fixtures;
#[path = "req_excl_variants.rs"]
mod req_excl_variants;
#[path = "rescore_fixtures.rs"]
mod rescore_fixtures;
#[path = "scoring_fixtures.rs"]
mod scoring_fixtures;
#[path = "searcher_manager.rs"]
mod searcher_manager;
#[path = "segment_cacheable_fixtures.rs"]
mod segment_cacheable_fixtures;
#[path = "segment_order_fixtures.rs"]
mod segment_order_fixtures;
#[path = "similarities_fixtures.rs"]
mod similarities_fixtures;
#[path = "similarity_search_fixtures.rs"]
mod similarity_search_fixtures;
#[path = "simpletext_directory_reader_fixtures.rs"]
mod simpletext_directory_reader_fixtures;
#[path = "simpletext_search_fixtures.rs"]
mod simpletext_search_fixtures;
#[path = "simpletext_transcode.rs"]
mod simpletext_transcode;
#[path = "sort_val_fixtures.rs"]
mod sort_val_fixtures;
#[path = "sorted_search_fixtures.rs"]
mod sorted_search_fixtures;
#[path = "sorted_term_runs.rs"]
mod sorted_term_runs;
#[path = "span_extent_fixtures.rs"]
mod span_extent_fixtures;
#[path = "span_query_fixtures.rs"]
mod span_query_fixtures;
#[path = "spans_fixtures.rs"]
mod spans_fixtures;
#[path = "statistics_source.rs"]
mod statistics_source;
#[path = "substring_field.rs"]
mod substring_field;
#[path = "substring_reserve.rs"]
mod substring_reserve;
#[path = "term_filter_bits.rs"]
mod term_filter_bits;
#[path = "term_in_set_query_fixtures.rs"]
mod term_in_set_query_fixtures;
#[path = "term_query_fixtures.rs"]
mod term_query_fixtures;
#[path = "terminate_after_fixtures.rs"]
mod terminate_after_fixtures;
#[path = "terminate_unreachable.rs"]
mod terminate_unreachable;
#[path = "terms_dictionary_write_path.rs"]
mod terms_dictionary_write_path;
#[path = "top_docs_fixtures.rs"]
mod top_docs_fixtures;
#[path = "top_k_collect_fixtures.rs"]
mod top_k_collect_fixtures;
#[path = "vector_layout.rs"]
mod vector_layout;
#[path = "vector_query_fixtures.rs"]
mod vector_query_fixtures;
#[path = "vector_warm_ranges.rs"]
mod vector_warm_ranges;
#[path = "weight_count_fixtures.rs"]
mod weight_count_fixtures;
#[path = "wildcard_query_fixtures.rs"]
mod wildcard_query_fixtures;
#[path = "word2vec_fixtures.rs"]
mod word2vec_fixtures;
#[path = "zstd_paged_aligned.rs"]
mod zstd_paged_aligned;
