# Indexing, storage and partitions

Write throughput, index size and multi-tenant layouts. See also [Partitions](../guides/partitions.md), [Columnar doc values](../guides/doc-values.md) and [Hot rows](../guides/hot-rows.md).

| Report | What it measures |
|---|---|
| [Write path on log documents](../reference/benchmarks/logs-write.md) | indexing throughput and CPU on log-shaped documents against the stock writer |
| [Lean sequence numbers](../reference/benchmarks/lean-seq-no.md) | index size saved by the opt-in leaner sequence-number storage on a logs index |
| [Partitioned text search](../reference/benchmarks/fts-partition.md) | full-text search in a shard shared by many tenants |
| [Partition write cost](../reference/benchmarks/partition-cost.md) | what sorting a shard by tenant costs at indexing, refresh and merge |
