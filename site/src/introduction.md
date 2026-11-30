# lucene-rust

**lucene-rust is a reimplementation of Apache Lucene in native code, extended with features Lucene
does not have, and several ways to run it.** The engine reads and writes Lucene's own index formats
(pinned at Lucene 10.6.0; it writes the 10.5 format by default, which OpenSearch 3.9.0 reads, and
10.6's on request), so an index it writes opens in stock Lucene and an index stock Lucene wrote opens in
it. What it adds on top is documented in [Features beyond Lucene](guides.md).

The engine is the project. Everything else is a way to use it:

| Way to use it | What it is |
|---|---|
| **[OpenSearch plugin](using.md)** (`accelerated-search`) | Runs a shard's search, aggregations, indexing and merging on the engine inside OpenSearch 3.9.0, as a drop-in for stock k-NN, neural-search, sparse-search and ml-commons. Anything it does not handle runs on OpenSearch as before. |
| **[SQL](guides/sql.md)** | Read-only SQL over an index: a fast route for common shapes and a general query engine for the rest. In OpenSearch it is `POST /_plugins/accelerated/sql`; the same engine runs in the library. |
| **[Arrow, Python and Spark](guides/arrow.md)** | An index as an Arrow source for pyarrow, Polars, DuckDB and Spark 4.0, with filters and projections pushed into the index scan. A Flight SQL service for remote readers is designed, not built. |
| **The Rust crates** | A Cargo workspace with one crate per Lucene module boundary, usable as a library with no JVM and no OpenSearch. This is how the "core engine" numbers in [Performance](performance.md) are measured. |

## What the engine covers

- **Lucene, ported by on-disk format**: codecs, index writing and merging, searching, aggregations,
  facets, grouping, highlighting, query parsing, spatial, suggesters and the analysis modules. What of
  Lucene is ported, file by file, is the [parity ledger](https://github.com/huyz0/lucene-rust/blob/main/docs/parity.md); the port is verified against real Lucene on the same bytes.
  See [The engine](engine.md).
- **Beyond Lucene**: realtime search, IVF and disk HNSW vector indexes, columnar doc values, native
  aggregations with a per-segment cache, Seismic sparse retrieval, a demand pager with encrypted storage, hot rows,
  partitions, SQL and an Arrow source. See [Features beyond Lucene](guides.md) for each one with its measured gain.

## Where to go next

| If you want to… | Read |
|---|---|
| understand what the engine is and how it stays compatible with Lucene | [The engine](engine.md) and [Architecture](architecture.md) |
| see what it can do that Lucene cannot | [Features beyond Lucene](guides.md) |
| run SQL over an index | [SQL](guides/sql.md) |
| read an index from Python, DuckDB, Polars or Spark | [Arrow, Python and Spark](guides/arrow.md) |
| run it inside OpenSearch | [OpenSearch plugin](using.md), then [Get started](get-started.md) |
| check what stays identical to stock OpenSearch | [Compatibility](reference/compatibility.md) |
| tune it | [Plugin settings](settings.md) and [Operating it](reference/operations.md) |
| see the numbers | [Performance](performance.md) and [Benchmark reports](benchmarks.md) |
| build or change it | [Build from source](building.md) and [Contributing](contributing.md) |

## What it is not

It is not a different query language or file format: queries, mappings and index files are Lucene's,
and inside OpenSearch they are OpenSearch's. Where behaviour differs from stock Lucene or OpenSearch, the
difference is listed in [Compatibility](reference/compatibility.md) with its reason and measured cost.
There is no published release and no standalone server yet; the library and the plugin are built from
source ([Build from source](building.md)).

Source code and issues: <https://github.com/huyz0/lucene-rust>. Licensed under Apache-2.0.
