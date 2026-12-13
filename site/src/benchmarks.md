# Benchmark reports

If you want to predict what clients will see, start with the plugin running inside OpenSearch. To isolate the cost of a query or a file format, use an engine comparison. The baseline and the unit matter as much as the ratio.

[Read the measurement conventions](benchmarks/how-to-read.md) before you [plan a comparison](learn/experiments.md). For a worked example, [filter cold IVF trials by recall](vectors/results.md).

| Area | Questions it answers | Reports |
|---|---|---|
| [How to read these reports](benchmarks/how-to-read.md) | What do the ratios mean, on which machines, and how do I reproduce one? | method, environment |
| [Overview against stock](benchmarks/overview.md) | How much faster is the plugin than stock OpenSearch overall? | 1M documents, four-baseline comparison |
| [Search](benchmarks/search.md) | Queries, aggregations, sorting and top-N on text and structured data | 6 reports |
| [Indexing, storage and partitions](benchmarks/indexing.md) | Write throughput, index size, multi-tenant layouts | 4 reports |
| [Memory and garbage collection](benchmarks/memory.md) | Heap, GC pauses and tail latency | 1 report |
| [Vectors and sparse search](benchmarks/vectors.md) | HNSW, IVF, disk layouts, recall targeting, grouping, Seismic | 8 reports |
| [Arrow and SQL](benchmarks/arrow-sql.md) | Columnar export and scans | 2 reports |
| [Defaults](benchmarks/defaults.md) | The evidence behind each default setting | 1 report |

Two areas have no report of their own: the hot tier's update coalescing and direct search. Their figures
are in the guides ([Hot rows](guides/hot-rows.md), [Direct search](guides/direct-search.md)). The SQL
endpoint against stock `_plugins/_sql` is in [SQL against stock](reference/benchmarks/sql.md).
