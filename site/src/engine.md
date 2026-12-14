# The engine

A search through the OpenSearch plugin and a [Python scan](guides/arrow.md) of a stable, committed copy can read the same documents. Both use the same [Rust implementation of Lucene](introduction.md). The host decides how a request reaches the engine, while the file formats determine which data it can open.

The implementation is a Cargo workspace organised around Lucene module boundaries. For a tour of one request see [Architecture](architecture.md). For optional formats and capabilities see [Features beyond Lucene](guides.md).

## Compatible with Lucene by construction

The port follows Lucene's **on-disk formats**, not its class hierarchy. The files the engine writes
are the files Lucene reads, and the other way round.

| | |
|---|---|
| **Pinned Lucene** | 10.6.1. The index format written is 10.5's by default and 10.6's on request, so a node whose Lucene is older can still open new segments. |
| **What is ported** | Codecs, index writing and merging, searching, aggregations, facets, grouping, highlighting, query parsing, spatial, suggesters, the join, misc and sandbox modules, and the analysis modules with their language dictionaries. Every class of every 10.6.0 module is `ported` or `not-needed` with a reason in the [parity ledger](https://github.com/huyz0/lucene-rust/blob/main/docs/parity.md); rows marked partial name their gaps. |
| **Old segments** | Segments written by older Lucene majors are read and can be rewritten; Lucene 8 and earlier are not supported. |
| **Upstream** | [Lucene port anchor](contributing/gates/lucene-port-anchor.md) says which Lucene state the port is based on and how to list what landed upstream since. |
| **How it is verified** | Differential tests against real Lucene: Java programs write fixtures the engine must decode and Java programs open what the engine wrote. Each ported area is also benchmarked against Lucene on the same bytes ([Porting workflow](contributing/gates/porting-workflow.md)). |

## How it is layered

Dependencies only point downward, and the build checks it: Lucene's `util`, `store`, `codecs`,
`index` and `search` at the bottom, the feature crates (aggregations, facets, grouping, highlighting,
sparse, vectors, SQL) above them, then `lucene-engine`, which decides what a request means, and
`lucene-ffi`, the one crate with a C ABI. [Architecture](architecture.md) has the picture and one
request end to end; [Storage and encryption](reference/pluggable-storage.md) covers the demand
pager, object stores and encrypted files.

## What it adds to Lucene

Realtime search, IVF and disk HNSW, columnar doc values, an aggregation segment cache, Seismic sparse
retrieval, hot rows, partitions, SQL and an Arrow source, among others. Each has a guide and a
measured gain on [Features beyond Lucene](guides.md), and [Performance](performance.md) compares the engine
with stock Lucene. The plugin's [native Faiss implementation](guides/vector-search.md#the-faiss-engine) reads and writes the stock k-NN file layout by default and also supports Lucene's sandbox Faiss codec.

## Ways to run it

| | |
|---|---|
| [OpenSearch plugin](using.md) | The engine behind a shard's search, aggregations and indexing, in OpenSearch 3.9.0. |
| [SQL](guides/sql.md) and [Arrow, Python and Spark](guides/arrow.md) | Reading an index with SQL, pyarrow, Polars, DuckDB or Spark. |
| Library (no JVM) | `lucene-engine` and the crates below it as a library with no JVM. A standalone server is not built; the design for serving Arrow over the network (Flight SQL) is in [the Arrow source reference](reference/arrow-source.md#over-the-network-flight-sql-design). |

How the engine is configured outside OpenSearch: [Engine settings](engine-settings.md).
