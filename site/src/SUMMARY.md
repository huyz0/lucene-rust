# Summary

[Overview](introduction.md)

# Getting started

- [All features](guides.md)
  - [Choose an integration](integrations.md)
  - [Install the plugin](get-started.md)

# Architecture

- [What the engine is](engine.md)
  - [Architecture](architecture.md)
    - [Follow a shard request](learn/execution.md)
    - [Parallelism and SIMD](learn/concurrency.md)
    - [Segments and reader lifetimes](learn/lifecycle.md)

# Indexing

- [Index your first documents](learn/indexing.md)
  - [From input to index files](learn/fields.md)
  - [Bulk writes and merge pressure](learn/bulk.md)
  - [Hot rows](guides/hot-rows.md)
    - [Trace a repeated update](learn/updates.md)
  - [Columnar doc values](guides/doc-values.md)
    - [How adaptive blocks work](learn/columns.md)
  - [Logs preset](reference/logs-preset.md)

# Search and visibility

- [Search the sample index](learn/search.md)
  - [Postings, phrases and BM25](learn/scoring.md)
  - [Prefixes, wildcards and ranges](learn/patterns.md)
  - [Top hits, sorting and highlighting](learn/fetch.md)
  - [Disk-based text search](guides/disk-based-search.md)
  - [Scripts and field security](guides/scripts-and-security.md)
- [Realtime search](guides/realtime.md)
  - [Visibility and consistency](learn/visibility.md)
  - [Realtime internals](reference/realtime-search.md)
- [Partitions and sorted indices](guides/partitions.md)
  - [Choose a tenant layout](learn/skew.md)

# Neural and hybrid search

- [Neural, sparse and hybrid search](guides/neural-and-sparse.md)
  - [Model-backed retrieval](learn/dense.md)
  - [Sparse search and token weights](learn/sparse.md)
    - [Seismic and clustered postings](learn/seismic.md)
  - [Fuse lexical and semantic results](learn/hybrid.md)
  - [Rerank and assemble context](learn/rag.md)

# Analytics and SQL

- [Aggregation and column reads](learn/analytics.md)
  - [Cache dashboard aggregations](learn/cache.md)
  - [SQL](guides/sql.md)
    - [Compare SQL and search](learn/plans.md)

# Vector search

- [Vector search](guides/vector-search.md)
  - [Index and query a vector](vectors/start.md)
  - [Types, scores and support](vectors/support.md)
  - [Choose an engine](vectors/engines.md)
    - [Lucene HNSW](vectors/lucene.md)
    - [Faiss HNSW](vectors/faiss-graph.md)
    - [Faiss IVF](vectors/faiss-lists.md)
    - [Faiss product quantization](vectors/faiss-pq.md)
    - [Shared Faiss models](vectors/faiss-models.md)
    - [Extended HNSW](vectors/graph.md)
    - [Extended Disk HNSW](vectors/disk.md)
    - [Extended IVF](vectors/ivf.md)
  - [Quantization and reranking](vectors/codes.md)
    - [BBQ and optimized scalar codes](vectors/scalar.md)
    - [RaBitQ and Extended RaBitQ](vectors/rotation.md)
    - [PQ4 codebooks and profiles](vectors/pq4.md)
    - [Automatic selection and cold reads](vectors/auto.md)
    - [Bounded reranking](vectors/bounds.md)
  - [Mapping builder](vectors/builder.md)
  - [Storage calculator](vectors/capacity.md)
  - [Measure and tune recall](vectors/tuning.md)
    - [Cold-read benchmark explorer](vectors/results.md)
  - [Production recipes](vectors/workloads.md)
    - [Pages, permissions and groups](vectors/pages.md)
    - [Multi-vector and MaxSim](vectors/tokens.md)

# Storage and memory

- [Choose a storage path](learn/storage.md)
  - [Tune local page residency](learn/pager.md)
  - [Size memory and disk](learn/memory.md)
  - [Read versioned objects](learn/objects.md)
  - [Operate encrypted shards](learn/encryption.md)
  - [Storage formats and encryption](reference/pluggable-storage.md)

# Integrations

- [Arrow, Python and Spark](guides/arrow.md)
  - [Read a committed snapshot](learn/batches.md)
  - [The index as an Arrow source](reference/arrow-source.md)

# OpenSearch plugin

- [About the plugin](using.md)
  - [Identify the execution path](learn/learn-eligible.md)
  - [What the plugin runs natively](features.md)
  - [Direct search](guides/direct-search.md)
  - [The accelerated engine](reference/opensearch-engine.md)
  - [Replication and recovery](learn/replication.md)
  - [Models and connectors](reference/ml-commons-remote.md)

# Production and operations

- [Deploy and verify](learn/production.md)
  - [Build a node dashboard](learn/monitor.md)
  - [Diagnose latency and failures](learn/diagnostics.md)
  - [Migrate and roll back](learn/migration.md)
  - [Operator reference](reference/operations.md)

# Configuration and compatibility

- [Choose the setting scope](learn/configuration.md)
  - [Plugin settings](settings.md)
  - [Engine settings](engine-settings.md)
- [Feature matrix](reference/feature-matrix.md)
  - [Which searches run natively](reference/accelerated-queries.md)
  - [Running beside stock OpenSearch](guides/stock-compatibility.md)
  - [Compatibility with stock OpenSearch](reference/compatibility.md)
  - [What replaces each stock plugin](guides/native-ports.md)
- [Forked code and its upstream](reference/upstream-forks.md)
- [Licences and attribution](reference/licences.md)

# Benchmarks

- [Performance](performance.md)
- [Benchmark reports](benchmarks.md)
  - [Plan a fair comparison](learn/experiments.md)
  - [How to read these reports](benchmarks/how-to-read.md)
    - [Environment](reference/benchmarks/environment.md)
  - [Overview against stock](benchmarks/overview.md)
    - [Against stock OpenSearch, 1M documents](reference/benchmarks/opensearch-1m.md)
    - [Stock Lucene, OpenSearch, plugin and core engine](reference/benchmarks/stock-comparison.md)
  - [Search](benchmarks/search.md)
    - [Aggregations, sort and fetch](reference/benchmarks/agg-sweep.md)
    - [Aggregation segment cache](reference/benchmarks/agg-segment-cache.md)
    - [Filtered sort](reference/benchmarks/filtered-sort.md)
    - [Newest-N queries](reference/benchmarks/newest-n.md)
    - [Text search with AVX-512](reference/benchmarks/fts-avx512.md)
    - [Substring field](reference/benchmarks/substring-field.md)
  - [Indexing, storage and partitions](benchmarks/indexing.md)
    - [Write path on log documents](reference/benchmarks/logs-write.md)
    - [Lean sequence numbers](reference/benchmarks/lean-seq-no.md)
    - [Partitioned text search](reference/benchmarks/fts-partition.md)
    - [Partition write cost](reference/benchmarks/partition-cost.md)
  - [Memory and garbage collection](benchmarks/memory.md)
    - [Garbage collection](reference/benchmarks/gc-pressure.md)
  - [Vectors and sparse search](benchmarks/vectors.md)
    - [HNSW](reference/benchmarks/hnsw.md)
    - [Quantized HNSW](reference/benchmarks/hnsw-quantized.md)
    - [HNSW refresh time](reference/benchmarks/hnsw-refresh.md)
    - [IVF](reference/benchmarks/ivf.md)
    - [Disk HNSW](reference/benchmarks/disk-hnsw.md)
    - [Faiss-compatible indexes](reference/benchmarks/faiss.md)
    - [Recall targeting](reference/benchmarks/recall-target.md)
    - [Grouped k-NN](reference/benchmarks/knn-grouped.md)
    - [Seismic sparse search](reference/benchmarks/seismic.md)
  - [Arrow and SQL](benchmarks/arrow-sql.md)
    - [Arrow source](reference/benchmarks/arrow-source.md)
    - [SQL against stock](reference/benchmarks/sql.md)
  - [Defaults](benchmarks/defaults.md)
    - [Settings defaults review](reference/benchmarks/settings-defaults.md)

# Build and contribute

- [Start here](develop.md)
  - [Trace a feature to its tests](learn/trace.md)
  - [Maintain this handbook](learn/writing.md)
  - [Build from source](building.md)
  - [Contributing](contributing.md)
  - [Testing without Docker](contributing/gates/testing-without-docker.md)
  - [CI](contributing/gates/ci.md)
  - [Mechanical gates](contributing/gates/mechanical-gates.md)
  - [Arithmetic gate](contributing/gates/arithmetic-gate.md)
  - [Porting workflow](contributing/gates/porting-workflow.md)
  - [Lucene port anchor](contributing/gates/lucene-port-anchor.md)
