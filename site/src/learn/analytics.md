# Aggregation and column reads

The [sample index](indexing.md) has two records for `east` and one for `west`. To compare their average latencies, ask for one summary per tenant. Set `size` to zero to omit individual hits.

```http
GET /manual-lab/_search
{"size":0,"aggs":{"by_tenant":{"terms":{"field":"tenant"},"aggs":{"mean":{"avg":{"field":"latency"}}}}}}
```

Expect two documents for east with a mean of 30 and one for west with a mean of 50. To compute a global mean from partial results, combine sums and counts. Averaging 30 and 50 would weight the two tenants equally and give the wrong per-document result.

## Where the work goes

The query selects document IDs. The collector reads grouping keys and metrics from doc values, updates per-bucket state and returns partial results for reduction. More distinct keys and nested buckets can raise memory even when the final page is short. Compare a single metric, then one grouping, then the full dashboard.

The [adaptive column layout](columns.md) can reduce work for broad, clustered scans. A selective filter changes which windows can be summarised. Measure both cases before changing the codec.

[Aggregation measurements](../reference/benchmarks/agg-sweep.md) · [SQL](../guides/sql.md)
