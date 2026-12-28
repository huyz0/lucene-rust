//! The crate's integration tests, one module per file, in one test binary.
//! `scripts/check-test-targets.py` checks every file under tests/ is listed here
//! or is its own `[[test]]` target in Cargo.toml.

// Helper modules several test files share, compiled once.
#[macro_use]
#[path = "explanation_dsl/mod.rs"]
mod explanation_dsl;
#[path = "geo_point_case/mod.rs"]
mod geo_point_case;
#[path = "similarity_cases/mod.rs"]
mod similarity_cases;

#[path = "asserting_codec_fixtures.rs"]
mod asserting_codec_fixtures;
#[path = "asserting_codec_read_path.rs"]
mod asserting_codec_read_path;
#[path = "asserting_doc_values_fixtures.rs"]
mod asserting_doc_values_fixtures;
#[path = "asserting_doc_values_iterator_fixtures.rs"]
mod asserting_doc_values_iterator_fixtures;
#[path = "asserting_impacts_fixtures.rs"]
mod asserting_impacts_fixtures;
#[path = "asserting_knn_vectors_fixtures.rs"]
mod asserting_knn_vectors_fixtures;
#[path = "asserting_live_docs_fixtures.rs"]
mod asserting_live_docs_fixtures;
#[path = "asserting_norms_fixtures.rs"]
mod asserting_norms_fixtures;
#[path = "asserting_points_fixtures.rs"]
mod asserting_points_fixtures;
#[path = "asserting_postings_fixtures.rs"]
mod asserting_postings_fixtures;
#[path = "asserting_stored_fields_fixtures.rs"]
mod asserting_stored_fields_fixtures;
#[path = "asserting_term_vectors_fixtures.rs"]
mod asserting_term_vectors_fixtures;
#[path = "base_geo_point_fixtures.rs"]
mod base_geo_point_fixtures;
#[path = "base_xy_point_fixtures.rs"]
mod base_xy_point_fixtures;
#[path = "block_score_query_wrapper_fixtures.rs"]
mod block_score_query_wrapper_fixtures;
#[path = "bulk_scorer_wrapper_fixtures.rs"]
mod bulk_scorer_wrapper_fixtures;
#[path = "cheap_bastard_fixtures.rs"]
mod cheap_bastard_fixtures;
#[path = "check_random_data_all_analyzers.rs"]
mod check_random_data_all_analyzers;
#[path = "compressing_codec_fixtures.rs"]
mod compressing_codec_fixtures;
#[path = "compressing_codec_write_path.rs"]
mod compressing_codec_write_path;
#[path = "configurable_m_fixtures.rs"]
mod configurable_m_fixtures;
#[path = "corrupt_unknown_files_fixtures.rs"]
mod corrupt_unknown_files_fixtures;
#[path = "cranky_codec_fixtures.rs"]
mod cranky_codec_fixtures;
#[path = "cranky_compound_fixtures.rs"]
mod cranky_compound_fixtures;
#[path = "cranky_doc_values_fixtures.rs"]
mod cranky_doc_values_fixtures;
#[path = "cranky_field_infos_fixtures.rs"]
mod cranky_field_infos_fixtures;
#[path = "cranky_live_docs_fixtures.rs"]
mod cranky_live_docs_fixtures;
#[path = "cranky_norms_fixtures.rs"]
mod cranky_norms_fixtures;
#[path = "cranky_points_fixtures.rs"]
mod cranky_points_fixtures;
#[path = "cranky_postings_fixtures.rs"]
mod cranky_postings_fixtures;
#[path = "cranky_segment_info_fixtures.rs"]
mod cranky_segment_info_fixtures;
#[path = "cranky_stored_fields_fixtures.rs"]
mod cranky_stored_fields_fixtures;
#[path = "cranky_term_vectors_fixtures.rs"]
mod cranky_term_vectors_fixtures;
#[path = "cranky_write_path.rs"]
mod cranky_write_path;
#[path = "filter_codecs_write_path.rs"]
mod filter_codecs_write_path;
#[path = "fst_tester_lists_fixtures.rs"]
mod fst_tester_lists_fixtures;
#[path = "geo_contains_slowly_fixtures.rs"]
mod geo_contains_slowly_fixtures;
#[path = "geo_test_util_fixtures.rs"]
mod geo_test_util_fixtures;
#[path = "live_docs_writer_routing.rs"]
mod live_docs_writer_routing;
#[path = "live_docs_writer_routing_failures.rs"]
mod live_docs_writer_routing_failures;
#[path = "no_unreferenced_files_on_close_fixtures.rs"]
mod no_unreferenced_files_on_close_fixtures;
#[path = "norms_writer_routing.rs"]
mod norms_writer_routing;
#[path = "norms_writer_routing_failures.rs"]
mod norms_writer_routing_failures;
#[path = "points_writer_routing.rs"]
mod points_writer_routing;
#[path = "points_writer_routing_failures.rs"]
mod points_writer_routing_failures;
#[path = "postings_formats_write_path.rs"]
mod postings_formats_write_path;
#[path = "postings_writer_routing.rs"]
mod postings_writer_routing;
#[path = "postings_writer_routing_failures.rs"]
mod postings_writer_routing_failures;
#[path = "ramonly_write_path.rs"]
mod ramonly_write_path;
#[path = "random_codec_fixtures.rs"]
mod random_codec_fixtures;
#[path = "random_codec_write_path.rs"]
mod random_codec_write_path;
#[path = "scorer_index_searcher_fixtures.rs"]
mod scorer_index_searcher_fixtures;
#[path = "shape_test_util_fixtures.rs"]
mod shape_test_util_fixtures;
#[path = "stored_fields_writer_routing.rs"]
mod stored_fields_writer_routing;
#[path = "stored_fields_writer_routing_merge.rs"]
mod stored_fields_writer_routing_merge;
#[path = "string_mock_resource_loader_fixtures.rs"]
mod string_mock_resource_loader_fixtures;
#[path = "term_vectors_writer_routing_failures.rs"]
mod term_vectors_writer_routing_failures;
#[path = "term_vectors_writer_routing_fixtures.rs"]
mod term_vectors_writer_routing_fixtures;
#[path = "test_approximation_search_equivalence.rs"]
mod test_approximation_search_equivalence;
#[path = "test_asserting_leaf_reader.rs"]
mod test_asserting_leaf_reader;
#[path = "test_asserting_point_values.rs"]
mod test_asserting_point_values;
#[path = "test_blockterms_fixtures.rs"]
mod test_blockterms_fixtures;
#[path = "test_bloom_fixtures.rs"]
mod test_bloom_fixtures;
#[path = "test_check_hits.rs"]
mod test_check_hits;
#[path = "test_check_index.rs"]
mod test_check_index;
#[path = "test_check_reader.rs"]
mod test_check_reader;
#[path = "test_clone_document.rs"]
mod test_clone_document;
#[path = "test_complex_explanations.rs"]
mod test_complex_explanations;
#[path = "test_directories.rs"]
mod test_directories;
#[path = "test_disabling_bulk_scorer_query.rs"]
mod test_disabling_bulk_scorer_query;
#[path = "test_dummy_total_hit_count.rs"]
mod test_dummy_total_hit_count;
#[path = "test_ensure_sane_iwc.rs"]
mod test_ensure_sane_iwc;
#[path = "test_fixed_bit_set.rs"]
mod test_fixed_bit_set;
#[path = "test_framework_analysis_fixtures.rs"]
mod test_framework_analysis_fixtures;
#[path = "test_framework_index_fixtures.rs"]
mod test_framework_index_fixtures;
#[path = "test_framework_random_fixtures.rs"]
mod test_framework_random_fixtures;
#[path = "test_framework_search_fixtures.rs"]
mod test_framework_search_fixtures;
#[path = "test_index_helpers.rs"]
mod test_index_helpers;
#[path = "test_index_writer_delete.rs"]
mod test_index_writer_delete;
#[path = "test_index_writer_exceptions.rs"]
mod test_index_writer_exceptions;
#[path = "test_int_array_doc_id_set.rs"]
mod test_int_array_doc_id_set;
#[path = "test_knn_visits_fixtures.rs"]
mod test_knn_visits_fixtures;
#[path = "test_lat_lon_point_queries.rs"]
mod test_lat_lon_point_queries;
#[path = "test_lock_factories.rs"]
mod test_lock_factories;
#[path = "test_lookahead_token_filter.rs"]
mod test_lookahead_token_filter;
#[path = "test_lucene104_postings_format.rs"]
mod test_lucene104_postings_format;
#[path = "test_lucene90_compound_format.rs"]
mod test_lucene90_compound_format;
#[path = "test_lucene90_doc_values_format.rs"]
mod test_lucene90_doc_values_format;
#[path = "test_lucene90_live_docs_format.rs"]
mod test_lucene90_live_docs_format;
#[path = "test_lucene90_norms_format.rs"]
mod test_lucene90_norms_format;
#[path = "test_lucene90_points_format.rs"]
mod test_lucene90_points_format;
#[path = "test_lucene90_stored_fields_format.rs"]
mod test_lucene90_stored_fields_format;
#[path = "test_lucene90_term_vectors_format.rs"]
mod test_lucene90_term_vectors_format;
#[path = "test_lucene94_field_infos_format.rs"]
mod test_lucene94_field_infos_format;
#[path = "test_lucene99_hnsw_vectors_format.rs"]
mod test_lucene99_hnsw_vectors_format;
#[path = "test_lucene99_segment_info_format.rs"]
mod test_lucene99_segment_info_format;
#[path = "test_matches_base.rs"]
mod test_matches_base;
#[path = "test_merge_policies.rs"]
mod test_merge_policies;
#[path = "test_mock_analyzer.rs"]
mod test_mock_analyzer;
#[path = "test_mock_char_filter.rs"]
mod test_mock_char_filter;
#[path = "test_mock_directory_wrapper.rs"]
mod test_mock_directory_wrapper;
#[path = "test_mock_synonym_filter.rs"]
mod test_mock_synonym_filter;
#[path = "test_mockrandom_fixtures.rs"]
mod test_mockrandom_fixtures;
#[path = "test_new_field_fixtures.rs"]
mod test_new_field_fixtures;
#[path = "test_polygon2d.rs"]
mod test_polygon2d;
#[path = "test_query_utils.rs"]
mod test_query_utils;
#[path = "test_ramonly_fixtures.rs"]
mod test_ramonly_fixtures;
#[path = "test_random_index_writer.rs"]
mod test_random_index_writer;
#[path = "test_random_pattern_fixtures.rs"]
mod test_random_pattern_fixtures;
#[path = "test_range_field_queries.rs"]
mod test_range_field_queries;
#[path = "test_reader_wrappers.rs"]
mod test_reader_wrappers;
#[path = "test_reduce_open_files.rs"]
mod test_reduce_open_files;
#[path = "test_reg_exp_parsing.rs"]
mod test_reg_exp_parsing;
#[path = "test_roaring_doc_id_set.rs"]
mod test_roaring_doc_id_set;
#[path = "test_rot13_fixtures.rs"]
mod test_rot13_fixtures;
#[path = "test_shard_searching.rs"]
mod test_shard_searching;
#[path = "test_similarity_bases.rs"]
mod test_similarity_bases;
#[path = "test_simple_explanations.rs"]
mod test_simple_explanations;
#[path = "test_simple_search_equivalence.rs"]
mod test_simple_search_equivalence;
#[path = "test_soft_deletes_fixtures.rs"]
mod test_soft_deletes_fixtures;
#[path = "test_sparse_fixed_bit_set.rs"]
mod test_sparse_fixed_bit_set;
#[path = "test_term_state_fixtures.rs"]
mod test_term_state_fixtures;
#[path = "test_test_util_docs_fixtures.rs"]
mod test_test_util_docs_fixtures;
#[path = "test_threaded_indexing_and_searching.rs"]
mod test_threaded_indexing_and_searching;
#[path = "test_token.rs"]
mod test_token;
#[path = "test_util_codecs.rs"]
mod test_util_codecs;
#[path = "test_xy_point_queries.rs"]
mod test_xy_point_queries;
#[path = "test_zip_fixtures.rs"]
mod test_zip_fixtures;
