# Direct search

A cheap search spends most of its time in OpenSearch's request path, not in the search itself: about
0.3 ms of REST and netty and 0.6 ms in the search action (index resolution, shard iterators, the hand
off to the search pool, the fetch phase, the response objects). Direct search answers eligible
requests in the REST layer: OpenSearch's own code parses and builds the query, the native engine runs it
and reads the hits' `_id` and `_source`, and the response is written as JSON.

On the sweep's cheap shapes (term, keyword, range, ids, wildcard, prefix, exists, filters) it takes the
plugin from 1.0 to 1.4 times stock's speed to 2 to 3 times; on 1M documents a frequent term went from
6.7 ms (stock) to 1.6-1.9 ms and a range on a long from 1.9 to 0.5 ms. Ids, scores, totals and sources
are the same. It is on by default.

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
  (`size`, `from`, `track_total_hits`, `_source*`, `preference`, `routing`, `typed_keys` and similar).

The exact list is under [Direct search in Operating it](../reference/operations.md#direct-search).

## What it skips

A direct search does not go through request authorization, the task manager (no cancel, no task
listing), the index's search statistics (`query_total` does not move) or the request circuit breaker. It
does write the query slow log at the index's thresholds. **It is never used when the security plugin is
installed.** `GET /_plugins/accelerated/stats` counts them as `direct_searches`.

Turn it off (`search.accelerated.direct.enabled: false` in `opensearch.yml`, then restart) if you depend
on the tasks API, `query_total` or the request breaker for these requests. The same limits apply to
the [SQL endpoint's](sql.md) direct mode.
