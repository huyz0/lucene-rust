# Indexing

Bulk, index, update, delete, refresh, merge and the translog behave as in stock OpenSearch and Lucene, and existing clients and templates work unchanged. This section covers what the engine changes underneath and the extras you can switch on.

## What is different

| Area | What you get | Detail |
|---|---|---|
| **Write path** | A concurrent writer with a buffer per thread, refresh that does not stop writers, merges on their own threads, zstd stored fields and leaner sequence numbers. On log documents: **226k docs/s against 125k** for the stock writer, 36 against 63 CPU seconds, same index size. On by default. | [Write path on log documents](reference/benchmarks/logs-write.md), [Lean sequence numbers](reference/benchmarks/lean-seq-no.md) |
| **Merge pressure** | Faster ingest moves the bottleneck to merging, so a rate that looks fine for one refresh can fall behind over several. How to read the symptoms and what to measure. | [Bulk writes and merge pressure](learn/bulk.md) |
| **Hot rows** | The latest version of rows updated more than about once a second is held in a bounded buffer (8 MiB per shard) and applied once per refresh, so the versions in between are never indexed. On by default, free when nothing is hot, and search results do not change. | [Hot rows](guides/hot-rows.md) |
| **Columnar doc values** | Numeric columns stored in blocks that aggregations fold without per-document work. `auto` picks the format per index from a sample, because stock OpenSearch cannot read it. On 4.6M log documents `stats` runs **9x** faster than stock and a taxi-trip index shrinks from 713 to 443 MiB. Opt-in. | [Columnar doc values](guides/doc-values.md) |
| **Logs preset** | Two component templates that set time sorting, zstd stored fields and term blocks, adaptive doc values and skip indexes for common log fields. Nothing changes until a template names them. | [Logs preset](reference/logs-preset.md) |

## Where else indexing is affected

- Index sort and segment partitions put a tenant or time bucket together on disk for faster filtered search, at a measurable write cost. See [Partitions and sorted indices](guides/partitions.md).
- [Realtime search](guides/realtime.md) makes buffered writes searchable before refresh, and the engine keeps its extra indexing cost small.
- Vector fields build their indexes on the write path. See [Vector search](guides/vector-search.md) for build times by method.
- Whole-run numbers, including heap and garbage collection while indexing, are in [Indexing, storage and partitions](benchmarks/indexing.md).
