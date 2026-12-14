# Build a node dashboard

To see how much query work ran on the accelerated path in the last minute, sample the same node twice, a minute apart. Its counters accumulate from startup. Subtract the first reading from the second. If the node restarted between readings, start a new interval.

```http
GET /_plugins/accelerated/stats
```

```http
GET /_nodes/stats/jvm,breaker,indices,fs
```

| View | Signals | How to read them |
|---|---|---|
| Coverage | Deltas of `accelerated_queries` and `fallbacks` by reason | Compare like request mixes and count shard work separately from client calls |
| Failures | `accelerated_errors`, node logs, 429s | Investigate failed native work separately from unsupported requests |
| Readers | `open_accelerated_readers`, refresh rate, retained contexts | Short peaks can follow refresh. A persistent rise deserves investigation |
| Fetch | `accelerated_fetches`, `fetch_nanos` and source sizes | Split retrieval cost from matching cost |
| Memory | `off_heap_memory`, JVM occupancy, page cache, breaker trips | Compare with concurrent request counts |
| Vectors | `knn_recall`, application recall and storage reads | Check sample volume and explicit overrides |

A rise of 900 accelerated queries and 100 classified fallbacks corresponds to 90% of those counted attempts. This is a diagnostic share, not a percentage of end-user HTTP calls. One request can touch many shards. Use application histograms for p95 or p99. A cumulative time divided by a count gives a mean only. [Counter definitions](../reference/operations.md#stats).

If latency rises, [separate a change in traffic from a slowdown in one request](diagnostics.md).
