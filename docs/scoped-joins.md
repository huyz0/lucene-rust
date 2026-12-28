# Prefix-scoped joins

[OpenSearch #23229](https://github.com/opensearch-project/OpenSearch/issues/23229) describes group-local parent IDs. Set `LateJoinQuery.scope_prefix` to a nonempty byte prefix for both sides, or `None` for an ordinary join. The prefix applies to the shared key. Use a delimiter for overlapping group IDs and enforce access control separately.

`resolve_reader_joins` keeps one scoped map per reader, capped at 400,000 segment ordinals, 4,096 leaves and 4 KiB each for field and prefix. Larger scopes run uncached. Concurrent misses can build independently. Masked join keys are rejected. The callback resolver builds scoped maps without caching. Callers constructing the Rust struct must supply the new field.

Run `cargo test --release -p lucene-search --test integration query_time_join_fixtures::scoped_join_benchmark -- --ignored --nocapture` for a four-segment comparison with an equivalent filtered query. The array counter excludes leaf offsets, cache keys and transient buffers.
