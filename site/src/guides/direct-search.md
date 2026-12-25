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

For example, on a single-shard accelerated index this request is answered directly:

```http
GET /orders/_search
{"query": {"term": {"status": "paid"}}, "size": 10, "sort": [{"created": "desc"}], "_source": ["id", "total"]}
```

Adding `"highlight": {"fields": {"note": {}}}` sends it to OpenSearch's search action instead, where the
query still runs natively but highlighting and the response go through OpenSearch's phases.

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
  nested), with `from + size` at most 100, and `aggs` of any type.
  - A `size: 0` request whose aggregations are top-level `min`, `max`, `sum`, `avg`, `value_count`, `stats`
    or `extended_stats` on numeric or date fields and `terms` on keyword fields is answered by one native
    pass. Under concurrent segment search (OpenSearch searching a shard's segments on several threads at once; `mode: auto`, the default) this needs one segment and a query of
    `match_all`, or `track_total_hits: false`.
  - Every other request with aggregations runs the shard's own query and fetch phases in process, then
    OpenSearch's reduce and response. It skips only the search action's coordination. Concurrent segment
    search, the shard request cache, `terminated_early` and the slow log are as on the search action. On 1M
    documents this measured 1.01-1.46x faster than the search action on 22 aggregation shapes (0.3-1 ms
    less per request). A request that fails there (for example `too_many_buckets_exception`) runs again on the
    search action, which reports the error.
- No `post_filter`, highlighting, script fields, `track_scores`, `terminate_after`, `timeout`, rescore or
  collapse, and the query string holds only the parameters that cannot change one shard's answer
  (`size`, `from`, `track_total_hits`, `_source*`, `preference`, `routing`, `typed_keys`, `request_cache` and similar).
  Both `allow_partial_search_results=false` and `allow_partial_search_results=true` qualify.
  A direct response always includes the single shard. OpenSearch handles invalid values.

With `track_total_hits: false`, the response omits `hits.total`. Numeric zero keeps it.
For `track_total_hits: 0`, the value is zero and the relation is `gte` when there are matches
or when `size` is zero. An empty result with positive `size` reports `eq`.

The exact list is under [Direct search in Operating it](../reference/operations.md#direct-search).

## Several shards, several nodes and the security plugin

A request that the REST shortcut cannot take because the index has several shards, or because the security
plugin is installed, is answered directly one step later: inside the search action, after every action filter
has run. The security plugin has then authenticated the user, checked their index privileges and written its
audit events as for any search, and the request is a task you can list and cancel. Each shard is searched natively
on the node that holds the chosen copy: local shards in parallel on the search pool, and one transport request per other
node, which returns that node's top `from + size` hits already fetched (one round trip instead of the query and fetch
phases' two). The coordinating node merges hits, totals and `max_score` as the search action does, including its
shard order for a primary field sort, so ties between equal sort values across shards come back in the same order.

A user with document-level security is answered directly too: for a search the security plugin leaves the reader's
documents alone and adds the role's query to the search's query in its shard phases, so this path adds the same query
the same way (a required clause, which adds its constant score of 1 to every hit's score as there). A role whose query
looks up terms in another index goes through the search action. Field-level security, field masking or compliance read history for the index make that user's request go
through the search action unchanged: returning hits through the security plugin's field filter measured slower than
the search action. A role with only index and cluster permissions is answered directly. Without the security plugin a
single-shard request still takes the REST shortcut, which is about 0.2 ms faster.

The body and index rules are the ones above, except that aggregations, `docvalue_fields` and `stored_fields` are
left to the search action on this path, and `_shards.skipped` is always 0 (the search action's can-match phase may
report shards it skipped). Measured on 500,000 documents (geometric mean of 20 shapes' medians over two rounds, node pinned to 3 cores; two nodes on 2 + 1 cores):

| Setup | Search action | Direct | Speedup |
|---|---|---|---|
| 1 shard, no security plugin (REST shortcut, for comparison) | 1.99 ms | 1.25 ms | 1.59x |
| 1 shard, security plugin, role-only user | 2.42 ms | 1.77 ms | 1.37x |
| 2 shards, no security plugin | 2.06 ms | 1.34 ms | 1.54x |
| 2 shards, security plugin | 2.98 ms | 1.87 ms | 1.59x |
| 2 nodes, one shard each, no security plugin | 3.22 ms | 1.99 ms | 1.62x |
| 2 nodes, one shard each, security plugin (TLS transport) | 6.82 ms | 3.46 ms | 1.97x |
| 2 nodes, one shard each, security plugin, document-level security user | 3.27 ms | 2.62 ms | 1.25x |

## What it skips

A search answered at the REST layer does not go through request authorization, so it is never used when the security
plugin is installed. It writes the query slow log at the index's thresholds. A search answered inside the search action
keeps authorization and audit, and skips the slow log. Both count in the index's search statistics
(`query_total`, `fetch_total` and their times; not in `groups`). `GET /_plugins/accelerated/stats` counts both as `direct_searches`.

The same endpoint reports `direct_fallbacks` by reason. The action filter counts one decision
when it hands a search back to OpenSearch. For example, `window` counts unsupported pages,
`shard_declined` counts a shard opting out, and `shard_failure` counts failed shard work.
For a single concrete stock-engine index, the filter reports `index` before checking request
shape or preference. OpenSearch still handles the request through its normal search action.
A REST request that succeeds through the direct action filter counts only as a direct search.
Cancellation and breaker failures end the request without a retry.

Both keep the search action's guards:

- **Tasks.** The search is an `indices:data/read/search` task while it waits and runs. `_tasks/<id>/_cancel`, search
  backpressure and a client that closes its connection cancel it. The native search stops at its next scoring window,
  as OpenSearch's cancellable scorer does: windows grow from 4,096 documents to about a million, so a costly
  per-document script can run on for seconds (a 10 s scripted search stopped 4 s after the cancel, as on the search
  action). It fails with `task_cancelled_exception`; it does not run again on the search action.
- **Request circuit breaker.** What the native search allocates and the documents it fetches are charged to the
  request breaker. A refusal is a 429 `circuit_breaking_exception`, as on the search action.
- **Timeouts.** A body `timeout` goes to the search action, and so does every search while the cluster sets
  `search.default_search_timeout` or `search.cancel_after_time_interval`.

A direct `size: 0` aggregation request goes through OpenSearch's shard request cache like any other: the same
`index.requests.cache.enable` and `request_cache` rules, no caching of a request that uses `now`, the same statistics
and `_cache/clear`, the same drop at a refresh. A repeated dashboard request is answered from it in about 1 ms
instead of running again (4 ms for a terms aggregation under a query on 300,000 documents). Plain counts and searches with hits are not cached:
the native pass is cheaper than the lookup.

The [SQL endpoint's](sql.md) direct mode is a cancellable `indices:data/read/accelerated_sql` task under the request
breaker in the same way.
