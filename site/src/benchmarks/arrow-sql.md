# Arrow and SQL

Columnar export of an index, and SQL against stock. The SQL endpoint is 2.4x to 7x faster than stock's `_plugins/_sql` on text, point and group-by statements, and no faster on a filtered group-by or a range count. The [SQL guide](../guides/sql.md#how-fast) summarizes the report.

| Report | What it measures |
|---|---|
| [Arrow source](../reference/benchmarks/arrow-source.md) | scan throughput against Parquet |
| [SQL against stock](../reference/benchmarks/sql.md) | latency and CPU of the accelerated SQL endpoint against stock `_plugins/_sql` and `_plugins/_ppl`, five statement shapes |
