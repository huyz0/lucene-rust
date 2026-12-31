# Measure and tune recall

A faster approximate search can miss results that matter. **Recall** measures how many of the true nearest neighbours it finds. Use it to decide whether to [search more lists or follow more graph links](engines.md) before changing the index.

Build an exact top-k reference on the same live documents with the same filter and similarity. For each query divide the number of matching IDs by the number of exact hits up to k. Report empty-reference queries separately. Average across queries and also report each tenant or selectivity band. A mean of 95% can hide very poor results for a small group.

## Two control loops

[Writer calibration](auto.md) chooses segment codes and initial IVF depths. Live tuning checks a sample of real queries against exact scans. It can change depth without re-encoding the segment.

```http
PUT /vector-lab/_settings
{"index.knn.target_recall":0.95}
```

Inspect `knn_recall` in `GET /_plugins/accelerated/stats`. The sample rate defaults to 0.01 and the check budget to 0.05 of search time. A large field may exhaust this budget well before one query in a hundred. Faiss has its own depth controls. Queries with explicit `ef_search` or `nprobes` bypass tuning. Set the target to 0 to disable it.

## Diagnose a miss

1. Compare a high probe count with the default at fixed rerank settings. An improvement implicates routing.
2. Increase the candidate budget at a fixed probe count. Check how many vectors were actually fetched.
3. Compare the original and rerank encodings on an identical shortlist. For near-ties, even small score changes can swap the last hit.
4. Repeat after merge, with cold and warm reads and under production concurrency. Record p50, p95, throughput and bytes read.

## Searches per request

A top-k `knn` query searches each shard once per request. The fetch phase, `matched_queries` (`_name`), `explain`, nested inner hits and scroll pages reuse the query phase's hits. Stock searches again for a named `knn` query and once per hit for nested inner hits. A radial `knn` (`min_score`, `max_distance`) is searched again by Lucene when `_name`, `explain` or inner hits need it, as on stock. An unfiltered radial `knn` on a `faiss` HNSW field runs Faiss's range search, as stock does: one graph walk of `ef_search` 100 that returns the matches it reaches, so a wide radius can miss a few (recall 0.997 against an exact scan in our test, stock 0.993). A filtered `knn` on a `faiss` HNSW field scans the vectors the filter passes, exactly, when that costs less than walking the graph with the beam the filter needs: on 500k GloVe vectors that is below about a 15% filter, so a 5% filter returns the exact top 10 in 1.9 ms where the walk took 4.1 ms at recall 0.93. A filtered `faiss` IVF search skips a vector the filter rejects before scoring it, as Faiss does. A named `neural_sparse` query is matched natively once per request, also over the unrefreshed documents of an index with realtime search enabled. `knn_hits` in `GET /_plugins/accelerated/stats` counts the searches (`searched`) and the reuses (`reused`).

[Recall experiments](../reference/benchmarks/recall-target.md) · [Filter measured runs](results.md)

Once recall meets your target, [compare latency under concurrent traffic](workloads.md) with the same filters.
