# Top hits, sorting and highlighting

A [search](search.md) that returns ten hits may have to rank thousands of matches, load documents and highlight text. To find where the time goes, measure ranking and fetching separately.

Each shard keeps its best hits, then the coordinator merges the shard results. A request with a deep offset can require each shard to retain the offset plus page size. For deep traversal use a stable sort with a unique keyword tie-breaker and carry forward the last hit's complete sort values with `search_after`. Use a point in time if the view must stay stable across writes.

## Isolate query and fetch cost

1. Run the same filter with `size: 0` to establish a count or aggregation baseline. Collection work changes too, so this is a diagnostic comparison.
2. Request the first page with `_source: false`. Add selected source fields, then full source.
3. Add highlighting last. Check the exact highlighter, field storage and offsets against [highlighter support](../reference/accelerated-queries.md#suggesters-and-highlighters).
4. Compare the fallback counters after each change. A different route can explain a latency jump even with identical matching documents.

Use doc values for supported scalar sort keys. A missing value policy and deterministic tie-breaker matter more than raw speed when verifying pagination. [Filtered sort report](../reference/benchmarks/filtered-sort.md).

For a query that sorts by timestamp, [compare the newest matching documents across segments](../reference/benchmarks/newest-n.md).
