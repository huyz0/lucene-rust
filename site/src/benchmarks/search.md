# Search

If a dashboard is slow, isolate whether the expensive step is matching documents, ordering the best hits or calculating bucket totals. Pick the report that exercises that step. For the settings behind these, see [Search execution and upgrades](../guides/direct-search.md) and [Which searches run natively](../reference/accelerated-queries.md).

| Report | What it measures |
|---|---|
| [Aggregation sweep](../reference/benchmarks/agg-sweep.md) | 22 aggregation, sort and fetch request shapes over REST |
| [Aggregation segment cache](../reference/benchmarks/agg-segment-cache.md) | dashboards repeated across refreshes: stock, the plugin, and the plugin with the cache |
| [Filtered sort](../reference/benchmarks/filtered-sort.md) | sorted, filtered searches on merged segments against Lucene |
| [Newest-N queries](../reference/benchmarks/newest-n.md) | top N by a time field |
| [Text search with AVX-512](../reference/benchmarks/fts-avx512.md) | the effect of the AVX-512 kernels on full-text queries |
| [Substring field](../reference/benchmarks/substring-field.md) | the substring doc-values field: size and hit parity against stock |
