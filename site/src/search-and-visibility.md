# Search and visibility

Queries, scoring, analysis, aggregations and the search API behave as in stock OpenSearch, so request bodies and clients do not change. [Which searches run natively](reference/accelerated-queries.md) lists what the engine executes itself and what falls back. This section covers the extras for how fresh results are, how large an index can be on disk, and who can see what.

## What is different

| Area | What you get | Detail |
|---|---|---|
| **Realtime search** | Searches can include writes still in memory, vectors included. Write-to-visible p50 is **4.5 ms instead of 535-558 ms** with a 1 s refresh, at the same recall and indexing CPU. A search can lag the latest write by `max_staleness` (20 ms default; `0` removes the lag). Opt-in, fixed at index creation. | [Realtime search](guides/realtime.md), [internals](reference/realtime-search.md) |
| **Text search beyond memory** | An index larger than RAM is read from disk through memory mapping as in stock. Extras: a page cache with one hard memory budget, BP document reordering, zstd term blocks, paged zstd stored fields, and native memory charged to the request breaker. Reading from an object store is a library feature, not available in the plugin. | [Disk-based text search](guides/disk-based-search.md) |
| **Scripts** | Painless runs natively with a static check before it starts, and a refused script runs on OpenSearch's classes instead. JavaScript is opt-in. | [Scripts and field security](guides/scripts-and-security.md) |
| **Field and document security** | Native stored-field reads sit beneath the security plugin, which still filters and masks what is returned. | [Scripts and field security](guides/scripts-and-security.md) |
| **Locality** | Index sort or `index.segment_partition.field` keeps a tenant or time bucket together so a filter skips other tenants' documents. Indexing 18% slower and refresh about 3 times longer for the sort on 1,000 tenants. | [Partitions and sorted indices](guides/partitions.md) |

## Related search features elsewhere

- Aggregations, sort and fetch run natively with bounded memory: median 1.23x faster than stock over 20 shapes, up to 2.14x. See [Overview against stock](benchmarks/overview.md) and [Aggregations, sort and fetch](reference/benchmarks/agg-sweep.md).
- Repeated dashboards reuse per-segment state: [Cache dashboard aggregations](learn/cache.md).
- Vector, neural, sparse and hybrid search have their own sections: [Vector search](guides/vector-search.md), [Neural, sparse and hybrid search](guides/neural-and-sparse.md).
- A single-shard shortcut that skips the OpenSearch search layer: [Direct search](guides/direct-search.md).
