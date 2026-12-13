# Benchmark reports

[Plan a fair comparison](learn/experiments.md) or [filter cold IVF measurements](vectors/results.md).

Start with the overview for the headline numbers, or go straight to the area you care about. Every report
states the machine, the data and the method, and names the script that reproduces it. A ratio above 1 means
the engine or plugin is faster than the baseline the report names.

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
