---
slug: /
---

# Lucene-RS

Lucene-RS is a Rust implementation of Apache Lucene. You can run it inside OpenSearch to index documents and answer queries, or open an index directly for analysis in Python or Spark.

If you already have a Lucene index, start with its file format. Lucene-RS reads and writes standard Lucene formats. It writes the 10.5 format by default for OpenSearch 3.9.0 and can write the 10.6 format on request. Some [optional features](guides.md) change what a reader needs, so [check compatibility](learn/migration.md) before moving a shard.

## Find your starting point

If you’re deciding where to run the engine, [compare the OpenSearch plugin, Arrow and the library](integrations.md).

- [Install the plugin](get-started.md), then see [what differs from stock](reference/compatibility.md). Indexing, mappings, analysis, the query DSL, scoring and aggregations work as in OpenSearch.
- [Compare engines](vectors/engines.md) and [try a vector search](vectors/start.md).
- [Follow a request](architecture.md#one-search-call).
- [Operate it](reference/operations.md) or [check measured performance](performance.md).
- Look up a term in the [glossary](glossary.md).

## Why use it

Inside OpenSearch 3.9.0, the plugin answers searches faster and indexes with less CPU. On a 1M-document index on
one 4-core machine, 195 search request shapes ran at a geometric mean of **1.76x** stock's speed, with 1.83x
less CPU per request. Bulk indexing was **1.3x to 1.5x** faster on log, text and nested documents. On a
4.6M-document log index with columnar doc values, aggregations over numeric fields ran **3.6x to 9x** faster
with matching answers.

The same two-keyword `composite` request measured 0.79x and 1.25x stock's speed in two entries in the sweep.
An interleaved 1M-document rerun measured 1.18x. Of the 20 requests that fell back in
November, all 20 now use native query and aggregation collection on the merged benchmark indices. The machines, data and
method are in [Performance](performance.md) and the [benchmark reports](benchmarks.md). Rerun them on your
hardware before you rely on a ratio.

## Try it in 60 seconds

There is no published release yet, so both paths start from a source build ([Build from source](building.md)).
Each build takes a while the first time; the commands after it take seconds.

**You run OpenSearch.** Build the plugin zip, install it on a 3.9.0 node, and read the node's counters.

```sh
scripts/lr build                      # writes opensearch-plugin/build/distributions/accelerated-search-<version>.zip
bin/opensearch-plugin install file://$PWD/opensearch-plugin/build/distributions/accelerated-search-<version>.zip
echo '--enable-native-access=ALL-UNNAMED' > config/jvm.options.d/accelerated-search.options
# restart the node, run a few searches, then:
curl -s localhost:9200/_plugins/accelerated/stats
```

`accelerated_queries` counts the searches the plugin served; every other search is listed under the reason
it went back to OpenSearch. [Get started](get-started.md) has the requirements and how to switch parts off.

**You use Python.** Build the library, point `lucene_arrow` at it, and run SQL over an index directory.

```python
import lucene_arrow as la

t = la.Table("/data/index", "logs", {"id": "key", "ts": "long", "level": "keyword"})
print(t.sql("SELECT level, count(*) FROM logs GROUP BY level").read_all())
```

[Arrow, Python and Spark](guides/arrow.md#set-up-python) has the build command and the two environment
variables the module needs.

## Ways to use it

The engine is the project. Everything else is a way to use it:

| Way to use it | What it is |
|---|---|
| **[OpenSearch plugin](using.md)** (`accelerated-search`) | Runs a shard's search, aggregations, indexing and merging on the engine inside OpenSearch 3.9.0, as a drop-in for stock k-NN, neural-search, sparse-search and ml-commons. Anything it does not handle runs on OpenSearch as before. |
| **[SQL](guides/sql.md)** | Read-only SQL over an index: a fast route for common shapes and a general query engine for the rest. In OpenSearch it is `POST /_plugins/accelerated/sql`; the same engine runs in the library. |
| **[Arrow, Python and Spark](guides/arrow.md)** | An index as an Arrow source for pyarrow, Polars, DuckDB and Spark 4.0, with filters and projections pushed into the index scan. [Flight SQL](guides/flight.md) provides an experimental gRPC service to a managed shard. |
| **Library (no JVM)** | A Cargo workspace with one crate per Lucene module boundary, usable with no JVM and no OpenSearch. This is how the "core engine" numbers in [Performance](performance.md) are measured. |

## What the engine covers

- **Lucene, ported by on-disk format.** Codecs, index writing and merging, searching, aggregations, facets,
  grouping, highlighting, query parsing, spatial, suggesters and the analysis modules. The
  [parity ledger](https://github.com/huyz0/lucene-rust/blob/main/docs/parity.md) lists what is ported, file by
  file, and each port is checked against real Lucene on the same bytes. See [The engine](engine.md).
- **Beyond Lucene.** Realtime search, IVF and disk HNSW vector indexes, columnar doc values, native
  aggregations with a per-segment cache, Seismic sparse retrieval, a demand pager with encrypted storage,
  hot rows, partitions, SQL and an Arrow source. [Features beyond Lucene](guides.md) shows each with its
  measured gain.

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

It does not add a query language or a file format. Queries, mappings and index files are Lucene's, and inside
OpenSearch they are OpenSearch's. Where behaviour differs from stock, [Compatibility](reference/compatibility.md)
lists the difference with its reason and measured cost. There is no standalone server yet.

To change the engine or the documentation, [start with the contributor guide](develop.md).

Source code and issues: <https://github.com/huyz0/lucene-rust>. Licensed under Apache-2.0.
