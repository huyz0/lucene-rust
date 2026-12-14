# SQL

Use SQL to group, filter or sort documents in one index. The native endpoint `POST /_plugins/accelerated/sql` accepts read-only statements. It runs independently of the stock SQL plugin’s `/_plugins/_sql` endpoint. The two endpoints keep separate state, and the native endpoint returns an error for statements it cannot handle.

Settings: [SQL](../settings.md#sql). Comparison with stock: [What replaces which stock
plugin](native-ports.md#sql).

```json
POST /_plugins/accelerated/sql?format=jdbc
{ "query": "SELECT status, count(*) AS c, avg(bytes) AS b FROM \"logs-2026\" WHERE status = 'ok' GROUP BY status ORDER BY c DESC LIMIT 10" }
```

`format` is `jdbc` (the default) or `json`; the response has the stock SQL plugin's shape (`schema`,
`datarows`, `total`, `size`, `status`). `csv` and other formats are refused.

## What a statement can use

- **One table**, named in `FROM`: an index, or an alias that resolves to one unfiltered index. Quote a name
  that is not a plain identifier (`FROM "logs-2026"`). The index must have **one shard**; a multi-shard
  index, a filtered alias, a join, `WITH` or several tables is refused with a 400.
- **Columns** are the index's `keyword` fields (with doc values and an index), `long`, `integer`,
  `short`, `byte` and `date` fields (dates as epoch milliseconds, with doc values) and `text` fields.
  Floating point, boolean, `ip`, geo, vector and object fields are not columns, and neither are multi-fields.
- **Text search**: `match_text(column, 'words')` searches a text column and `ORDER BY _score DESC`
  ranks by relevance.
- Point lookups by key, `ORDER BY` with `LIMIT` and `OFFSET`, filtered group-by with `count`, `sum`,
  `min`, `max` and `avg`, filtered counts and global aggregates take a fast route in the engine; anything
  else a SQL engine handles over those columns runs on a general query engine over the same native
  searches.
- Writes (`INSERT`, `UPDATE`, `DELETE`), DDL and anything that is not a `SELECT` are refused.

## Limits

| Setting | Default | Effect |
|---|---|---|
| `plugins.accelerated.sql.max_rows` | `10000` | A statement that would return more fails; add a `LIMIT`. |
| `plugins.accelerated.sql.memory_limit` | `512mb` | What one table's sorts and aggregations may hold; also bounds group-by groups (256 bytes each), failing with a 429. |
| `plugins.accelerated.sql.timeout` | `30s` | A statement stops at its next checkpoint with a 408; `0` for no limit. |

Memory a statement allocates in the library is charged to the node's `request` circuit breaker while it
runs, as a search's is.

## Security

With the security plugin installed, a statement goes through a transport action named
`indices:data/read/accelerated_sql`, so the caller is authenticated and their index permissions are
checked as for a search, and the statement reads through the user's document and field level security
(masked fields show masked), or is refused when the native side cannot honour the wrapper. Without
the security plugin, `plugins.accelerated.sql.direct` (default `true`) answers from the REST layer when
the node holds the index, skipping the task manager, as [direct search](direct-search.md) does.

## SQL outside OpenSearch

The engine behind the endpoint is the `lucene-sql` crate: a router that answers the hot shapes from the
native searches, and DataFusion for the rest, over a table read from one index snapshot. It is also
available from the library: `Table.sql(...)` in the [Arrow source](arrow.md) returns the result as an
Arrow stream for pyarrow, Polars or DuckDB (build feature `arrow-sql`). There the engine runs with its
default limits, the ones in [Engine settings](../engine-settings.md#sql-engine); the timeout, security
and REST options above exist only in the plugin.

## How fast

Against the stock `/_plugins/_sql` on 1M documents, a group-by on a keyword ran 7x faster, a point read by id 4x to 6x faster and a text top-10 2.4x faster. CPU per request was 3x to 10x lower. The p50 ratios were smaller for a filtered group-by (1.1x to 1.3x) and a range count (1.0x to 1.1x). Both used the general SQL engine. Equivalent `_search` requests were faster for those two cases. The tables and method are in the [SQL report](../reference/benchmarks/sql.md).

To check that a report agrees with your existing search, [compare a SQL grouping with a search aggregation](../learn/plans.md) on three records.
