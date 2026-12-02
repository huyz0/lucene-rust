# Integrations

The engine is used through these. Each page says what the integration needs, what it configures and
where its settings are.

| Integration | What it gives you | Settings |
|---|---|---|
| [OpenSearch plugin](using.md) (`accelerated-search`) | Search, aggregations, indexing, k-NN, neural and sparse search, ml-commons and an SQL endpoint inside OpenSearch 3.9.0, with a fallback to stock for anything it does not handle. | [Plugin settings](settings.md) |
| [SQL](guides/sql.md) | Read-only SQL over one index: `POST /_plugins/accelerated/sql` in OpenSearch, `Table.sql` from Python. | [SQL settings](settings.md#sql), [engine defaults](engine-settings.md#sql-engine) |
| [Arrow, Python and Spark](guides/arrow.md) | An index as Arrow record batches for pyarrow, Polars, DuckDB and Spark 4.0, with filters and projections inside the index scan. Flight SQL for remote readers is designed, not built. | [Arrow options](engine-settings.md#arrow-source-options) |
| Library (no JVM) | The engine as a set of libraries, with no JVM and no OpenSearch. | [Engine settings](engine-settings.md) |
