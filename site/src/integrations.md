# Integrations

You can [search the same index](introduction.md) through OpenSearch or read it directly from a library. Use the plugin when clients already send requests to OpenSearch. For offline analysis, a Python process or Spark executor can read a committed index directly through Arrow.

| Integration | What it gives you | Settings |
|---|---|---|
| [OpenSearch plugin](using.md) (`accelerated-search`) | Search, aggregations, indexing, k-NN, neural and sparse search, ml-commons and an SQL endpoint inside OpenSearch 3.9.0. Unsupported search shapes can fall back to standard OpenSearch. | [Plugin settings](settings.md) |
| [SQL](guides/sql.md) | Read-only SQL over one index: `POST /_plugins/accelerated/sql` in OpenSearch, `Table.sql` from Python. | [SQL settings](settings.md#sql), [engine defaults](engine-settings.md#sql-engine) |
| [Arrow, Python and Spark](guides/arrow.md) | An index as Arrow record batches for pyarrow, Polars, DuckDB and Spark 4.0, with filters and projections inside the index scan. | [Arrow options](engine-settings.md#arrow-source-options) |
| [Arrow Flight SQL](guides/flight.md) | Experimental OpenSearch gRPC service to one managed shard with an authenticated reader. | [Node settings](settings.md#sql) |
| Library (no JVM) | The engine as a set of libraries, with no JVM and no OpenSearch. | [Engine settings](engine-settings.md) |

For a running cluster, [install the plugin](get-started.md). If your data is already in a committed index, [read it in Python](guides/arrow.md).
