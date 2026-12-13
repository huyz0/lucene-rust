# Production recipes

Choose the row closest to the requests your application serves. Keep a set of exact results for the same queries and filters so you can tell what a faster configuration misses.

| Workload | Starting point | Validation |
|---|---|---|
| Small semantic catalogue | [Lucene HNSW](lucene.md) | Compare against an exhaustive scan before tuning |
| High query concurrency | [Extended HNSW](graph.md) and [IVF](ivf.md) | Sweep clients and measure queue time as well as search time |
| Working set larger than RAM | [Disk-aware IVF](auto.md) | Compare cold p95 and total bytes at equal recall |
| High-latency object storage (library only) | IVF with larger ranges | Count sequential requests and round trips |
| High recall | Float rerank baseline, wider codes and deeper search | Use [held-out exact neighbours](tuning.md) |
| Knowledge base | [Permission filters and grouping](pages.md) | Evaluate distinct accessible pages |
| Token-level matching | [MaxSim](tokens.md) | Compare pooled retrieval with exhaustive scoring |

## Batch and concurrent tests

Start with one outstanding query. Increase clients in powers of two until throughput levels off. Hold the query set, filters and shard layout fixed. For multi-search, report both requests per second and queries per second. A batch of 16 finishing in 80 ms has 80 ms response time for its caller, even if it processes 200 queries per second. Include time waiting to form the batch.

Watch memory per simultaneous request and storage queue depth. If the cold workload slows while warm throughput scales, compare the number of rerank reads per second before adding CPU. Repeat while indexing and during merges.
