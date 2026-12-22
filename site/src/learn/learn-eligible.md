# Identify the execution path

Search and indexing work as in stock OpenSearch; this page is only about telling which of three independent choices handled a request. A request can use the accelerated writer and still run its query phase on the standard path, so read the counter that matches the question before changing any setting.

| Layer | Question | Evidence |
|---|---|---|
| Engine | Who owns the shard? | `engines` counts in `GET /_plugins/accelerated/stats` and `index.engine.accelerated` |
| Query and fetch | Which work ran natively? | Deltas of `accelerated_queries`, `accelerated_fetches` and `fallbacks` by reason |
| Direct search | Did the request skip the search action? | [Eligibility conditions](../guides/direct-search.md) |

- Measure on a quiet node: read the counters, send one request, read them again. A 200 response proves nothing about the path.
- Fetch is separate from the query phase. `index.fetch.accelerated` controls native stored-field and `_source` reads, so a request can run its query natively and fetch through Lucene, or the reverse.
- A fallback reason explains eligibility ([supported combinations](../reference/accelerated-queries.md)). A rise in `accelerated_errors` means a native attempt failed and needs the logs. A write error is a shard problem, not a fallback: check shard and recovery state before retrying ingestion ([failure signatures](../reference/operations.md#failure-signatures)).
- With Security installed, the standard writable engine can fetch stored fields natively under the security reader. Check `accelerated_fetches` even when `index.engine.accelerated` is `false`.
- The path of one call, from the Java encoders through `lucene-ffi` to `lucene-engine`, is in [Architecture](../architecture.md#one-search-call).
