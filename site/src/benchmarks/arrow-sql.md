# Arrow and SQL

For a local analysis job, compare how many rows the reader can scan per second. For a SQL client, compare the time and CPU needed to return the same result. Against stock SQL, the largest p50 gains came from a keyword group-by and a point lookup. A filtered group-by and a range count gained little, and equivalent `_search` requests were faster for both. The [SQL guide](../guides/sql.md#how-fast) summarizes the report.

| Report | What it measures |
|---|---|
| [Flight SQL](../reference/benchmarks/arrow-flight.md) | ADBC latency and indexing impact with TLS, access restrictions and encrypted storage |
| [Arrow source](../reference/benchmarks/arrow-source.md) | scan throughput against Parquet |
| [SQL against stock](../reference/benchmarks/sql.md) | latency and CPU of the accelerated SQL endpoint against stock `_plugins/_sql` and `_plugins/_ppl`, five statement shapes |
