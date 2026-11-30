# Guides

How-to pages on one capability each, with the settings that control it. Every guide links to its
entries in the [settings reference](settings.md), and the settings reference links back to its guide.

## Start here

| Page | What you will find |
|---|---|
| [What replaces which stock plugin](guides/native-ports.md) | per stock plugin (k-NN, neural-search, ml-commons, SQL, scripting, joins, security, CCR): what is served, what is the same, what differs, what is opt-in and what is not provided |

## Features

| Page | What you will find | Settings |
|---|---|---|
| [Vector search](guides/vector-search.md) | choosing HNSW, IVF, disk IVF or disk HNSW, quantizers, filtering, recall targeting, grouping, multi-vector | [Vectors](settings.md#vectors) |
| [Neural, sparse and hybrid search](guides/neural-and-sparse.md) | `neural`, `semantic`, Seismic sparse retrieval, hybrid, rerank | [Vectors](settings.md#vectors) |
| [Realtime search](guides/realtime.md) | documents searchable at their acknowledgement: setting, staleness, cost, limits | [Realtime](settings.md#realtime-search) |
| [Direct search](guides/direct-search.md) | answering plain searches from the REST layer: when it applies and what it skips | [Direct search](settings.md#direct-search) |
| [Partitions and sorted indices](guides/partitions.md) | keeping a tenant or time bucket together on disk, and what each layout costs | [Partitions](settings.md#partitions-and-index-sorting) |
| [Hot rows](guides/hot-rows.md) | coalescing updates of rows that change often | [Hot rows](settings.md#hot-rows) |
| [Columnar doc values](guides/doc-values.md) | the automatic adaptive format, and how to keep indices stock-readable | [Doc values](settings.md#doc-values-codecs-and-merges) |
| [Disk-based text search](guides/disk-based-search.md) | searching a text index larger than memory: what stays in memory, read modes, memory bounds, smaller files, what is not provided | [Memory and storage](settings.md#memory-and-storage) |
| [SQL](guides/sql.md) | the read-only SQL endpoint: what it accepts, limits, security | [SQL](settings.md#sql) |
| [Scripts and field security](guides/scripts-and-security.md) | native Painless, JavaScript, field level security and masking | [Scripts](settings.md#scripts) |

## Reference pages

| Page | What you will find |
|---|---|
| [Which searches run natively](reference/accelerated-queries.md) | the exact request shapes the native query phase takes, and what makes one fall back |
| [The accelerated engine](reference/opensearch-engine.md) | what the indexing engine is, partitions, index sorting, derived source, leaner sequence numbers, what it refuses and how it is verified |
| [Realtime search internals](reference/realtime-search.md) | where each piece of search data lives and what it costs |
| [Storage and encryption](reference/pluggable-storage.md) | the demand pager, reading an object store through a page cache with an NVMe tier, the `encrypted` store, and the FIPS build |
| [Logs preset](reference/logs-preset.md) | the component templates for log indices and what they set |
| [The index as an Arrow source](reference/arrow-source.md) | reading an index from Python, DuckDB, Polars and Spark without a server |
| [ml-commons models and connectors](reference/ml-commons-remote.md) | how remote connectors and local models are served, compared with stock |
