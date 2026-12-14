# What the plugin runs natively

The plugin can run a search natively even when OpenSearch manages the index. It can also write the index while OpenSearch handles a particular query. Both capabilities are enabled by default. To check a specific request, [identify its execution path](learn/learn-eligible.md).

| Half | What it replaces |
|---|---|
| **Native search** | the shard's query phase (queries, sorting, aggregations, `post_filter`, `min_score`, `terminate_after`, scroll) and stored-field reads in fetch and get |
| **Accelerated engine** | the shard's indexing engine: writes, refresh, flush, merges, soft deletes, replication |

## Highlights

- **Search** ([settings](settings.md#switches)): `match`, `multi_match`, `query_string`, `term(s)`, `bool`, phrases, prefix, wildcard,
  regexp, fuzzy, ranges on every numeric type, `date` and `ip`, geo queries, `nested`, `has_child`,
  `has_parent`, spans and intervals, `function_score`, `more_like_this`, scripts, every standard
  similarity.
- **Aggregations**: metrics, percentiles, `terms`, histograms, ranges, `filter(s)`, `composite`,
  `top_hits`, `significant_terms`, `cardinality`, pipeline aggregations, `nested`; an opt-in cache
  that makes a repeated dashboard collect only the segments added since
  ([settings](settings.md#aggregation-cache)). Plain searches on a single-shard index can skip
  OpenSearch's request path: [Direct search](guides/direct-search.md).
- **Indexing** ([settings](settings.md#doc-values-codecs-and-merges)): bulk indexing 1.3x to 1.5x faster than stock on warm log, text and nested documents ([Performance](performance.md#indexing)), refresh that does not stop writers, merges on the
  engine's own threads, document and segment replication, peer recovery, mixed clusters.
  Rows updated often are coalesced ([Hot rows](guides/hot-rows.md)), numeric columns are stored
  adaptively ([Columnar doc values](guides/doc-values.md)), and a tenant's documents can be kept
  together ([Partitions](guides/partitions.md)).
- **Vectors** ([guide](guides/vector-search.md), [settings](settings.md#vectors)): the k-NN API, HNSW with quantization, opt-in IVF and disk HNSW, filtered search
  with a cost-based planner, nested k-NN, multi-vector (`max_sim`), recall targeting.
- **Neural and sparse search** ([guide](guides/neural-and-sparse.md)): the neural-search queries and ingest processors, hybrid search,
  semantic fields, Seismic sparse retrieval.
- **ml-commons** ([what is ported](guides/native-ports.md#ml-commons)): local ONNX and TorchScript models, remote connectors, agents, memory and MCP.
- **Storage** ([disk-based text search](guides/disk-based-search.md), [settings](settings.md#memory-and-storage)): a demand pager with one memory budget, an object-store reader with an NVMe cache,
  per-file AES-256-GCM encryption with a FIPS 140-3 build.
- **Logs** ([Logs preset](reference/logs-preset.md)): a preset of component templates for log indices, columnar doc values, trace-id and
  substring field types.
- **Realtime search** (opt-in; [guide](guides/realtime.md), [settings](settings.md#realtime-search)): searches can see buffered writes before refresh. The shared view can lag by up to 20 ms by default.

The [feature matrix](reference/feature-matrix.md) lists every query, request feature, aggregation and
indexing feature, with what falls back and why. [Which searches run natively](reference/accelerated-queries.md)
names the exact shapes.

- **SQL** ([guide](guides/sql.md)): a read-only SQL endpoint next to the stock one.
- **Scripts and security** ([guide](guides/scripts-and-security.md)): Painless that runs natively after a
  static check, opt-in JavaScript, field level security and masking.

Every setting a feature adds is in the [settings reference](settings.md), grouped the same way, and each
group links back to its guide. What each stock plugin's feature maps to is in
[What replaces which stock plugin](guides/native-ports.md).

## What is not supported

- Remote-backed storage and searchable snapshots.
- Windows and macOS.
- Lucene 8 and earlier segments, and other codecs than the default family and zstd.
- Installing next to another plugin that registers a `QueryPhaseSearcher`.

Details and the reasons are at the end of the [feature matrix](reference/feature-matrix.md#not-supported).
