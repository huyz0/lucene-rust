# Cache dashboard aggregations

A refresh publishes a new reader, so OpenSearch's whole-shard request cache misses even when most segments are unchanged. The segment cache keeps each committed segment's partial aggregation and recollects only new segments; partial states are still reduced on every request. Measured shapes and gains are in the [cache report](../reference/benchmarks/agg-segment-cache.md).

```http
PUT /my-index/_settings
{"index.search.aggregation_segment_cache.enabled":true}
```

- Opt-in and dynamic per index. The node budget `indices.aggregation_segment_cache.size` defaults to 256 MB (`0` turns it off).
- A cold request pays for lookup and population: some shapes run at 0.8 to 0.85 times without reuse.
- After a merge the replacement segments have no cached state, so the first request pays again.
- A moving time boundary changes which documents qualify and defeats reuse; align dashboards to fixed windows where you can.
