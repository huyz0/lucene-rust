# Arrow, Python and Spark

An index can be read as a table by pyarrow, Polars, DuckDB and Spark without a server and without
OpenSearch: the library hands them Arrow record batches over the Arrow C stream interface, so a batch
crosses from the index into the tool without a copy or a serialisation step. Column pruning,
comparisons and a row limit run inside the index scan, over the doc values, so the tool decodes only
what it asked for. SQL runs over the same table ([SQL](sql.md)).

This is a feature of the library build, not of the OpenSearch plugin: the plugin's copy of the library does not include it. Build
`liblucene_ffi` with the `arrow` feature (`arrow-sql` adds SQL, `spark` adds the Spark connector); see
[Engine settings](../engine-settings.md#build-features).

## Set up Python

There is no published release and no package on PyPI yet. From a checkout, with a Rust toolchain on the path:

```sh
pip install ./crates/lucene-ffi/python
```

pip compiles `liblucene_ffi` with the `arrow-sql` feature and installs it next to the module, with `pyarrow`
as a dependency. `import lucene_arrow` then works from any directory. Polars and DuckDB are optional:
`pip install './crates/lucene-ffi/python[polars,duckdb]'`. The wheel is tagged for the platform it was built
on, so build it where you will run it.

The tests in `test_lucene_arrow.py` use both optional packages, so run `pip install duckdb polars` before
`python3 -m unittest -v test_lucene_arrow` (the header of that file lists the build steps).

To bundle a library you already built, set `LUCENE_ARROW_PREBUILT` to its path while you install. To use a
library without installing the package, build it and point the module at it:

```sh
cargo build --release -p lucene-ffi --no-default-features --features crypto,arrow-sql
pip install pyarrow                      # Polars and DuckDB are optional
export LUCENE_ARROW_LIB=$PWD/target/release/liblucene_ffi.so
export PYTHONPATH=$PWD/crates/lucene-ffi/python
```

`LUCENE_ARROW_LIB` also overrides the bundled copy. Without it and without a bundled copy, the module looks for
`liblucene_ffi.so` on the loader path. Use `--features crypto,arrow` for a build without SQL;
[Build from source](../building.md) lists what the build needs.

## Reading an index

The table is declared once, because an index does not say which of its fields are keys, keywords or
text, and is read as of the commit it was opened at.

```python
import lucene_arrow as la

t = la.Table("/data/index", "logs", {"id": "key", "ts": "long", "status": "long",
                                     "host": "keyword", "level": "keyword"})
reader = t.scan(columns=["ts", "host"],
                filters=[("status", ">=", 500), ("host", "in", ["web-1", "web-2"])],
                limit=1000)
table = reader.read_all()                 # a pyarrow.Table
lf = t.polars()                           # a Polars LazyFrame; filters and projections reach the scan
rows = t.sql("SELECT level, count(*) FROM logs GROUP BY level").read_all()
```

Column kinds, filter operators, the `dictionary`, `threads` and `partition` options and the types each
column kind maps to are in [The index as an Arrow source](../reference/arrow-source.md); the options are
listed with their defaults under [Engine settings](../engine-settings.md#arrow-source-options). There are no OpenSearch settings
for it.

## Spark

`connectors/spark` is a Spark 4.0 DataSource V2 source (Java 17+) that reads the same streams through
Arrow Java's C data interface. Required columns, comparisons, `IN`, `IS [NOT] NULL` and `LIMIT` are
pushed into the scan; Spark applies the rest.

```python
df = (spark.read.format("lucene").option("path", "/data/index").option("table", "logs")
      .option("columns", "id:key,ts:long,status:long,host:keyword").load())
```

## How fast

On ten million log rows against the same data as one zstd Parquet file, filtered reads are 4 to 13
times faster than Parquet's, because the comparison runs on doc values and a window no row survives is
not decoded for the other columns. Plain column scans are level or better except keyword columns in
Polars and DuckDB. Report: [Arrow source](../reference/benchmarks/arrow-source.md).

## Over the network: Flight SQL

The current reader runs inside the process that opens the index. If the data lives
on another machine, give the process access to a stable copy. There is no Flight SQL
endpoint to connect to today. The [proposed service](../reference/arrow-source.md#over-the-network-flight-sql-design)
would stream Arrow IPC batches from segment groups once authentication and TLS are available.

To see which rows and columns actually cross into Python, [trace a filtered snapshot scan](../learn/batches.md).
