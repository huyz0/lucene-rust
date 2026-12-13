# Summary

[Overview](introduction.md)

# The engine

- [What the engine is](engine.md)
  - [Architecture](architecture.md)

# Features beyond Lucene

- [All features](guides.md)
  - [Neural, sparse and hybrid search](guides/neural-and-sparse.md)
  - [Realtime search](guides/realtime.md)
  - [Realtime search internals](reference/realtime-search.md)
  - [Columnar doc values](guides/doc-values.md)
  - [Partitions and sorted indices](guides/partitions.md)
  - [Hot rows](guides/hot-rows.md)
  - [Disk-based text search](guides/disk-based-search.md)
  - [SQL](guides/sql.md)
  - [Scripts and field security](guides/scripts-and-security.md)
  - [Logs preset](reference/logs-preset.md)

# Vector search

- [Vector search](guides/vector-search.md)
  - [Index and query a vector](vectors/start.md)
  - [Types, scores and support](vectors/support.md)
  - [Choose an engine](vectors/engines.md)
    - [Lucene HNSW](vectors/lucene.md)
    - [Faiss HNSW](vectors/faiss-graph.md)
    - [Faiss IVF](vectors/faiss-lists.md)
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

# Integrations

- [Choosing an integration](integrations.md)
  - [Arrow, Python and Spark](guides/arrow.md)
    - [The index as an Arrow source](reference/arrow-source.md)

# OpenSearch plugin

- [About the plugin](using.md)
  - [Get started](get-started.md)
  - [What the plugin runs natively](features.md)
  - [Plugin settings](settings.md)
  - [Operating it](reference/operations.md)
  - [Feature matrix](reference/feature-matrix.md)
  - [Running beside stock OpenSearch](guides/stock-compatibility.md)
  - [Compatibility with stock OpenSearch](reference/compatibility.md)
  - [Which searches run natively](reference/accelerated-queries.md)
  - [Direct search](guides/direct-search.md)
  - [What replaces which stock plugin](guides/native-ports.md)
  - [The accelerated engine](reference/opensearch-engine.md)
  - [ml-commons models and connectors](reference/ml-commons-remote.md)

# Reference

- [Engine settings](engine-settings.md)
- [Storage and encryption](reference/pluggable-storage.md)
- [Forked code and its upstream](reference/upstream-forks.md)
- [Licences and attribution](reference/licences.md)

# Benchmarks

- [Performance](performance.md)
- [Benchmark reports](benchmarks.md)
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
  - [Build from source](building.md)
  - [Contributing](contributing.md)
  - [Testing without Docker](contributing/gates/testing-without-docker.md)
  - [CI](contributing/gates/ci.md)
  - [Mechanical gates](contributing/gates/mechanical-gates.md)
  - [Arithmetic gate](contributing/gates/arithmetic-gate.md)
  - [Porting workflow](contributing/gates/porting-workflow.md)
  - [Lucene port anchor](contributing/gates/lucene-port-anchor.md)
