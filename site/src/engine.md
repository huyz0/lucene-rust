# Lucene-RS architecture

Lucene-RS has two main components:

1. **A set of Rust crates** that implement Lucene's features and more. They read and write the stock Lucene file format, so Lucene opens what they write and they open what Lucene wrote. They run with no JVM, as a library, through [Arrow, Python and Spark](guides/arrow.md), or through [SQL](guides/sql.md).
2. **An OpenSearch plugin** (`accelerated-search`, OpenSearch 3.9.0) that wires those crates into OpenSearch through its extension points. The plugin is Java glue plus one native library (`liblucene_ffi`); the engine itself stays in Rust.

For one request end to end see [Layers and crates](architecture.md). For optional formats and capabilities see [Features beyond Lucene](guides.md).

## The plugin's extension points

Each row is something `AcceleratedSearchPlugin` registers. Where a stock plugin (k-NN, ml-commons) is installed, the plugin stands down for that part, so rows marked * are conditional.

| OpenSearch extension point | What the plugin plugs in |
|---|---|
| `EnginePlugin` engine factory | The accelerated writer, merges, refresh, realtime search and translog. Term vectors follow each field's mapping even when added to a live index. Stock follower engine for CCR. |
| `EnginePlugin` codec service | k-NN and sparse codecs per index setting. |
| `SearchPlugin` query phase searcher | Encodes the request for native execution; falls back to Lucene and counts the reason. |
| `SearchPlugin` queries, search exts, highlighters, collector contexts, concurrent-search decider | `neural_sparse`, `max_sim`, native joins, `hybrid`, and `knn`, `neural`, `agentic_search`\*; `ext.rerank`; native `unified`, `plain` and `fvh` highlighters; k-NN's concurrent decider\*. |
| `MapperPlugin` | `sparse_vector`, `multi_vector`, `pattern_text`, `semantic`, `hex_id`, `compact_wildcard`, `knn_vector`\*, and a mapping transformer. |
| `ActionPlugin` actions, REST handlers, action filters, REST handler wrapper | The SQL endpoint, neural stats, sparse warm-up and cache clear, k-NN and ml-commons APIs\*; filters for realtime primary routing, hybrid and join requests; the direct search path. |
| `SearchPipelinePlugin` | Hybrid normalisation and combination, rerank, inference and RAG processors, agentic context. |
| `IngestPlugin` | neural-search's model-backed processors and `text_chunking`; ml inference\*. |
| `ScriptPlugin` | The `knn` script language (`knn_score`)\*. |
| `AnalysisPlugin` | Accelerated analyzers; `bert-uncased` and `mbert-uncased` analyzers and tokenizers\*. |
| `IndexStorePlugin` | The `encrypted` directory type. |
| `IndexModule` hooks | Reader wrapper and search listeners for native fetch and highlight, derived source listener, direct search and SQL tracking. |
| `CircuitBreakerPlugin` | `breaker.indexing_buffers`, which accounts the native writer buffers and page cache. |
| `ClusterPlugin` | An allocation decider that keeps plugin-only indices off nodes without the plugin. |
| `SystemIndexPlugin`, node roles, executor builders, settings | ml-commons system indices and the `ml` role\*; thread pools for hybrid, sparse, training and ML; plugin settings; default index settings (adaptive doc values, k-NN merge policy). |

[Settings](settings.md) lists everything the plugin adds, and [The accelerated engine](reference/opensearch-engine.md) covers when an index uses it.

## Compatible with Lucene by construction

Completion fields use Lucene's `Completion104` format, including suggestions added through later mapping updates.

The port follows Lucene's **on-disk formats**, not its class hierarchy. The files the engine writes
are the files Lucene reads, and the other way round.

| | |
|---|---|
| **Pinned Lucene** | 10.6.1. The index format written is 10.5's by default and 10.6's on request, so a node whose Lucene is older can still open new segments. |
| **Incremental doc values** | The Rust directory reader resolves Lucene 10.6 numeric, binary and sorted numeric overlays into a single column in memory. Opening a field can cost memory proportional to its full contents. Rust updates replace the entire affected column. |
| **What is ported** | Codecs, index writing and merging, searching, aggregations, facets, grouping, highlighting, query parsing, spatial, suggesters, the join, misc and sandbox modules, and the analysis modules with their language dictionaries. Every class of every 10.6.0 module is `ported` or `not-needed` with a reason in the [parity ledger](https://github.com/zeroio/lucene-rust/blob/main/docs/parity.md); rows marked partial name their gaps. |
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

## Hosts

| | |
|---|---|
| [OpenSearch plugin](using.md) | The engine behind a shard's search, aggregations and indexing, in OpenSearch 3.9.0. |
| [SQL](guides/sql.md) and [Arrow, Python and Spark](guides/arrow.md) | Reading an index with SQL, pyarrow, Polars, DuckDB or Spark. |
| Library (no JVM) | `lucene-engine` and the crates below it as a library with no JVM. The experimental [Flight SQL service](guides/flight.md) runs in the OpenSearch JVM. |

How the engine is configured outside OpenSearch: [Engine settings](engine-settings.md).
