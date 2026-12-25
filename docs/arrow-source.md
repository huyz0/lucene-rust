# The index as an Arrow source

An index can be read by pyarrow, Polars, DuckDB and Spark without going through
OpenSearch: the library hands them Arrow record batches over the Arrow C stream
interface, so a batch crosses from the index into the tool without a copy or a
serialisation step. Column pruning, comparisons and a row limit run inside the
index scan, over the doc values, so the tool only decodes what it asked for.

The table is declared once (an index does not say which of its fields are keys,
keywords or text) and is read as of the commit it was opened at.

Each column is declared with a *kind*, which says how the field was indexed and so how it can be read:

| Column kind | Declare it for | Arrow type | How it is read |
|---|---|---|---|
| `long` | a numeric, `date` or `boolean` field with doc values (the per-document column store Lucene keeps for sorting and aggregations) | `Int64` | doc values, decoded straight into the Arrow buffer |
| `keyword` | a `keyword` field with doc values and a modest number of distinct values (host names, status labels) | `Dictionary(Int32, Utf8)`, or `Utf8` with `dictionary=False` | sorted doc values: one dictionary of the distinct strings for the scan and an integer key per row |
| `key` | a unique id that is stored but has no doc values, such as `_id` or a request id | `Utf8` | stored field (one stored-fields read per row; slow for a full scan, fine for a filtered one) |
| `text`, `vector` | analysed text and vectors | not readable as columns | searched by `match_text` and `knn` in SQL |

For an index with `ts` (date), `status` (integer), `host` (keyword) and `id` (stored id), the
declaration is `{"id": "key", "ts": "long", "status": "long", "host": "keyword"}`.

## What a column can hold

- A column holds one value per document. A field with several values reads as
  its smallest value (a keyword's first term in order), so an array shows one
  element. A filter on such a field is refused with a "multi-valued" error,
  because it would test one value of several; a segment whose documents all
  have one value filters fine, so this depends on the data.
- A `long` declared over a field with string doc values is refused when the
  table opens, but a field the index does not have reads as all `NULL`. A
  `long` declared over a `double` field returns the sortable-long bits, not
  the number. Dates arrive as epoch milliseconds in `Int64`, booleans as 0 and 1.
- `batch_rows` is capped at 16,777,216, a column may be listed once, and
  `limit` applies to each partition, so `partitions` readers return up to
  `partitions * limit` rows.
- Opening a table reads every term of every `keyword` column into memory:
  about 80 bytes per distinct term (5 million distinct 24-byte ids: about 400 MB
  more resident, 0.6 s to open). Declare a high-cardinality column as `key` or leave it out.
- The scan reads the files in the directory: it applies no document or field
  security, so point it only at copies the reader may see in full.

## From Python

```python
import lucene_arrow as la

t = la.Table("/data/index", "logs", {"id": "key", "ts": "long", "status": "long",
                                     "host": "keyword", "level": "keyword"})

reader = t.scan(columns=["ts", "host"],
                filters=[("status", ">=", 500), ("host", "in", ["web-1", "web-2"])],
                limit=1000)
table = reader.read_all()                      # a pyarrow.Table

import duckdb, polars as pl
duckdb.sql("SELECT host, count(*) FROM reader GROUP BY host")   # the stream, as is
lf = t.polars()                                # a LazyFrame; filters and projections reach the scan
lf.filter((pl.col("status") == 500) & (pl.col("ts") > 1_700_000_000_000)).select("host").collect()
rows = t.sql("SELECT level, count(*) FROM logs GROUP BY level").read_all()   # read-only SQL
```

Filters are `=`, `!=`, `<`, `<=`, `>`, `>=`, `in` and `is_null` over `long` and
`keyword` columns, and `=`/`in` over a `key` column (a term lookup). A `NULL`
never satisfies a comparison, as in SQL. Whatever the scan does not take (an
`OR`, a function) the consumer applies to the batches it gets; the Polars
adapter does this itself.

`dictionary=False` returns keywords as plain strings. `threads` is how many
threads decode one stream (default: one per core, at most 8; batches still
arrive in document order). `partition`/`partitions` read a share of the
segments, for a consumer that reads several streams at once.

The library is `liblucene_ffi` built with `--features arrow-sql` (or `arrow`
without SQL); `lucene_arrow.py` (in `crates/lucene-ffi/python`, installable with `pip install`
from that directory, which bundles the library) finds it through `LUCENE_ARROW_LIB`, else the bundled copy. The entry points are `ffi_arrow_table_open`,
`ffi_arrow_scan` and `ffi_arrow_sql`; the scan is described by a JSON request,
documented in `crates/lucene-ffi/src/arrow_source.rs`.

## From Spark

`connectors/spark` is a DataSource V2 source (Spark 4.0, Java 17+) that reads
the same streams through Arrow Java's C data interface:

```python
df = (spark.read.format("lucene").option("path", "/data/index").option("table", "logs")
      .option("columns", "id:key,ts:long,status:long,host:keyword").load())
df.filter("status = 500 and host in ('web-1','web-2')").groupBy("host").count()
```

Required columns, `=`/`<`/... / `IN` / `IS [NOT] NULL` filters and `LIMIT` are
pushed into the scan; the other filters stay in Spark. Each Spark partition
reads a group of segments. The native library is `liblucene_ffi` built with
`--features spark`, found through `-Dlucene.native.library` or
`LUCENE_NATIVE_LIBRARY`.

## How fast

Ten million log rows, the same data as one Parquet file (zstd, 1M-row groups,
136 MB; the index is 216 MB), 4 cores, warm cache. Parquet → index:

| Question | pyarrow | Polars | DuckDB |
|---|---|---|---|
| 2 long columns | 66 → 41 ms | 55 → 36 ms | 97 → 61 ms |
| 2 keyword columns | 118 → 25 ms | 24 → 44 ms | 125 → 142 ms |
| 7 columns | 314 → 118 ms | 135 → 132 ms | 416 → 317 ms |
| `status = 500 and bytes > 90000` | 211 → 18 ms | 84 → 22 ms | 109 → 25 ms |
| `host = 'host-0042'` (1 in 1000) | 168 → 13 ms | 73 → 18 ms | 95 → 18 ms |
| `LIMIT 100` | 89 → 2 ms | 3.0 → 2.5 ms | 9.6 → 2.7 ms |

Filtered reads are 4 to 13 times faster than Parquet's, because the comparison
runs on doc values and a window no row survives is not decoded for the other
columns. Plain column scans are level or better except for keyword columns in
Polars and DuckDB, where their Parquet readers hand back dictionary pages
directly. An index written with adaptive doc values has zone statistics, and a
range on a sorted column skips whole windows. Method and the Spark numbers:
[Arrow source](benchmarks/arrow-source.md).

## Over the network: Flight SQL

The [Flight SQL service](../site/src/guides/flight.md) binds to the secure
OpenSearch gRPC listener. Its local action acquires an authorized searcher.
The native SQL engine returns one guarded IPC fragment at a time.

The [Python Flight loopback measurements](benchmarks/arrow-source.md#flight-over-loopback)
use a different server and exclude OpenSearch authorization and the node action.
They do not measure this service.

Guide: [Arrow, Python and Spark](../site/src/guides/arrow.md); [all features](../site/src/guides.md).
