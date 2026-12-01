# Benchmark reports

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
| [Arrow and SQL](benchmarks/arrow-sql.md) | Columnar export and scans | 1 report; SQL is summarised in the guide |
| [Defaults](benchmarks/defaults.md) | The evidence behind each default setting | 1 report |

Three areas have no report of their own: the hot tier's update coalescing, the SQL endpoint against
stock `_plugins/_sql`, and direct search. Their figures are in the guides
([Hot rows](guides/hot-rows.md), [SQL](guides/sql.md), [Direct search](guides/direct-search.md)).
For SQL the repository holds the script that measures it (`opensearch-plugin/e2e/bench_stock_sql.py`)
but not a report of its results, so the 4 to 15 times in the SQL guide is not archived anywhere you can check.
