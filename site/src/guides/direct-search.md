# Direct search

For a simple lookup, routing the request and preparing the response can take longer than finding the document. In the measured setup, REST and Netty took about 0.3 ms and the search action took another 0.6 ms, including index resolution, scheduling and fetch.

Direct search handles eligible requests in the REST layer. OpenSearch parses and builds the query. The native engine runs it and reads the hits' `_id` and `_source` before the plugin writes the JSON response.

Direct search is on by default. The speedup depends on the query and the index.
On 1M documents a frequent term took 6.7 ms on stock and 1.6–1.9 ms with direct search.
A range on a long took 1.9 ms and 0.5 ms respectively. On [10,000 documents during writes](../reference/realtime-search.md#realtime-off-with-direct-search),
a keyword query returning ten sources took 0.57 ms on stock and 0.46 ms with direct search
(medians). Throughput increased from 1,600 to 1,972 searches/s.

Settings: [Direct search](../settings.md#direct-search). `search.accelerated.direct.enabled` is a node
setting read at start; `false` turns it off.

## When a request is answered directly

All of these hold, otherwise the request goes to OpenSearch unchanged and nothing is reported as an
error:

- `/<index>/_search` on a concrete index, or an alias, wildcard or list that resolves to exactly one
  index with no filtered alias. Several indices, remote clusters and filtered aliases go to OpenSearch.
- The index is a **single-shard** accelerated-engine index with `index.search.accelerated` on, no
  realtime search, no derived source and no nested fields, no read block and no default search
  pipeline.
- The body holds only `query`, `size`, `from`, `track_total_hits`, `_source`, `min_score`, `search_after`,
  `docvalue_fields`, `stored_fields` and a `sort` of fields, `_score`, scripts or geo distance (not
  nested), with `from + size` at most 100. Or a `size: 0` request whose aggregations are top-level
  `min`, `max`, `sum`, `avg`, `value_count`, `stats` or `extended_stats` on numeric or date fields and
  `terms` on keyword fields, with concurrent segment search set to `mode: none`.
- No `post_filter`, highlighting, script fields, `track_scores`, `terminate_after`, `timeout`, rescore or
  collapse, and the query string holds only the parameters that cannot change one shard's answer
  (`size`, `from`, `track_total_hits`, `_source*`, `preference`, `routing`, `typed_keys`, `request_cache` and similar).
  Both `allow_partial_search_results=false` and `allow_partial_search_results=true` qualify.
  A direct response always includes the single shard. OpenSearch handles invalid values.

The exact list is under [Direct search in Operating it](../reference/operations.md#direct-search).

## What it skips

A direct search does not go through request authorization, the task manager (no cancel, no task
listing), the index's search statistics (`query_total` does not move) or the request circuit breaker. It
does write the query slow log at the index's thresholds. **It is never used when the security plugin is
installed.** `GET /_plugins/accelerated/stats` counts them as `direct_searches`.

A direct `size: 0` aggregation request goes through OpenSearch's shard request cache like any other: the same
`index.requests.cache.enable` and `request_cache` rules, no caching of a request that uses `now`, the same statistics
and `_cache/clear`, the same drop at a refresh. A repeated dashboard request is answered from it in about 1 ms
instead of running again (4 ms for a terms aggregation under a query on 300,000 documents). Plain counts and searches with hits are not cached:
the native pass is cheaper than the lookup.

Turn it off (`search.accelerated.direct.enabled: false` in `opensearch.yml`, then restart) if you depend
on the tasks API, `query_total` or the request breaker for these requests. The same limits apply to
the [SQL endpoint's](sql.md) direct mode.
