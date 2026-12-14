# Bulk writes and merge pressure

Bulk semantics are stock OpenSearch. What differs is where the bottleneck moves: a batch can finish quickly while the node falls behind on merging, so judge a write rate over several refresh and merge cycles.

Size a bulk request by encoded bytes as well as item count. A batch of embeddings can be much larger than a batch of short log lines. Start with one producer and a representative distribution of document sizes. Increase the byte target until throughput flattens, then increase producers independently.

## Interpret the measurements

| Symptom | Check first | Next experiment |
|---|---|---|
| High throughput followed by a fall | Growing merge backlog and disk bandwidth | Hold the load through a full merge cycle |
| Many small segments | Frequent refreshes and partition fan-out | Compare a longer refresh interval on a test index |
| HTTP 429 | Breaker and indexing pressure counters | Reduce in-flight bytes and retry failed transient items with backoff |
| Successful request with missing records | Item failures, ID reuse, refresh state | Inspect bulk items and retrieve one ID |

Indexing a new version of an ID can leave an old version in segment files until merge. A delete hides the old document from later reader views. The [hot tier](../guides/hot-rows.md) reduces repeated indexing of frequently updated IDs. It cannot coalesce a stream of distinct IDs.

Avoid force-merging an actively written index as a routine throughput fix. Record steady-state write CPU, search p95, refresh time, merge bytes and free space. Compare with the [write benchmark](../reference/benchmarks/logs-write.md).
