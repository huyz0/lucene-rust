# Cache dashboard aggregations

A dashboard asks for the same totals every few seconds while new orders arrive. Each refresh changes the result, but most of the underlying data may be identical. Which parts of the calculation can the next request reuse?

![Reader after refresh → Collect → Reduce](../img/flow-cache.svg)

A refresh publishes a new reader. A whole-shard request cache may miss even if most documents are unchanged. The segment cache can reuse partial aggregation results from unchanged segments for eligible requests. The remaining segments still need collection and the partial states still need reduction.

```http
PUT /manual-lab/_settings
{"index.search.aggregation_segment_cache.enabled":true}
```

The index switch is dynamic and off by default. `indices.aggregation_segment_cache.size` is a shared node budget, default 256 MB. A cold request pays lookup and population overhead.

## Run a controlled comparison

Use a larger copy of the [aggregation exercise](analytics.md). Execute a fixed dashboard twice, ingest a small batch, refresh and repeat. Compare disabled and enabled runs under the same shard request-cache policy. Record first-run cost separately. Repeat after a merge, when replacement segments cannot reuse the old partial states.

A moving time boundary changes which documents qualify. Compare fixed and moving windows. Check the [cache experiment](../reference/benchmarks/agg-segment-cache.md) for the measured shapes before estimating savings.

When a cache hit still leaves the dashboard slow, [time the sort and fetch separately](fetch.md).
