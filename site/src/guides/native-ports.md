# What replaces which stock plugin

The `accelerated-search` plugin does not only speed up Lucene. On a node that runs it, it also
serves the features of several OpenSearch plugins itself, with the same REST API, query DSL, mapping
parameters, setting names and error messages, so existing clients, mappings and dashboards keep
working. This page lists, per stock plugin, what the plugin covers, where it differs, what is opt-in
and what is out of scope. The per-row evidence is in the
[parity ledger](https://github.com/huyz0/lucene-rust/blob/main/docs/parity.md); the settings are in
the [settings reference](../settings.md).

**One rule applies to all of them.** OpenSearch allows one `QueryPhaseSearcher` per node and k-NN,
neural-search and ml-commons are served by this plugin, so install the plugin **instead of** the
stock `opensearch-knn`, `opensearch-neural-search` and `opensearch-ml` plugins on a node. A node that
has the stock k-NN or ml-commons plugin installed beside it keeps that plugin's mapper and query;
neural-search cannot run beside it
([Compatibility](../reference/compatibility.md#42-rest-and-plugin-apis)).

## Overview

| Stock plugin or module | Served by this plugin | Same as stock | Differences and opt-ins | Not provided |
|---|---|---|---|---|
| [k-NN](#k-nn) | mapping, `knn` query, k-NN stats and settings, derived source | names, DSL, `lucene` engine options, settings | `extended` engine (IVF, disk IVF, disk HNSW, quantizers) is opt-in; recall targeting, grouped k-NN, filtered planner added | `faiss` and `nmslib` engines, product quantization |
| [neural-search](#neural-search) | `neural`, `neural_sparse`, hybrid, `semantic` field, ingest and search processors, rerank | requests and responses | Seismic sparse retrieval needs `index.sparse` | `neural-search` plugin itself (cannot coexist) |
| [ml-commons](#ml-commons) | models, local inference, connectors, agents, memory, MCP | REST API, setting keys, index mappings | see the table below | a few tools and memory containers |
| [SQL](#sql) | read-only `/_plugins/accelerated/sql` | response shape of the SQL plugin | one single-shard index per statement | writes, joins, `WITH`, several tables |
| [Painless and scripting](#painless-and-scripting) | Painless runs natively where a static check passes | script semantics | `lang: js` is opt-in | falls back to OpenSearch for what the check refuses |
| [Parent-join and nested](#joins-and-nested) | `has_child`, `has_parent`, `nested`, `inner_hits` | request shapes | a join under some wrappers still runs in Java | |
| [Security plugin](#security-plugin) | document and field level security, field masking in native search | what a user sees | native fetch reads beneath the plugin's wrapper | direct search and direct SQL are off |
| [Cross-cluster replication](#cross-cluster-replication) | leader side | | opt-in accelerated follower | requires an explicitly accelerated leader index |

## k-NN

Guide: [Vector search](vector-search.md). Settings: [Vectors](../settings.md#vectors).

| Stock feature | Here | Notes |
|---|---|---|
| `knn_vector` mapping, `knn` query, `k`, `filter`, `min_score`, `max_distance`, `method_parameters`, `rescore`, `expand_nested_docs` | same | A stock mapping behaves as stock; nothing is remapped silently. |
| `lucene` engine: HNSW with `m`, `ef_construction`, `ef_search`, `encoder: sq`, `mode`, `compression_level`, `byte` and `half_float` data types, `derived_source` | same | Files are readable both ways: segments written here open in stock Lucene, and `lucene`-engine segments written by stock open here. |
| `index.knn*`, `knn.*` and the circuit breaker settings | same names, defaults and scopes | Equal to stock's `KNNSettings`. |
| k-NN stats, warmup and clear-cache | same endpoints | |
| MMR re-ranking (`ext.mmr`) and the default `_source` excludes | same | |
| Filtered search | cost-based planner chooses exact scan or graph search | Same results as stock; the choice is faster on selective filters. |
| `faiss` engine | **compatible implementation**, stock's default engine | `engine: faiss` with `method` `hnsw` or `ivf`, space types `l2`, `cosinesimil` and `innerproduct`, float vectors, in an index with `index.engine.accelerated: true`. It is a native implementation of the stock engine's behaviour and of Lucene's sandbox Faiss file format (`.faissm` and `.faissd`); the Faiss library is not used or loaded. As in stock, a mapping that names no engine gets `faiss`, with `hnsw` unless the mapping asks for `ivf`. Where this engine cannot serve the mapping (byte, binary or half-float vectors, `mode`, `compression_level`, other space types or encoders, an index not on the accelerated engine) the mapping gets `lucene`, as it did before; name `engine: lucene` to keep it explicitly. Indexes whose mapping was already stored keep the engine stored in it. `ivf` needs no training step and no model: its `nlist` lists (at most 20000, as in stock) are built per segment. Not provided: product quantization and the `sq` and `pq` encoders, `ef_search` and `nprobes` in a mapping (set them in the query's `method_parameters` or `index.knn.algo_param.ef_search`), `mode`, `compression_level`, byte, binary and half-float vectors, trained models. Segments the stock k-NN plugin wrote with its own `.faiss` files are not read here; they are served by OpenSearch's own path, so such an index is reindexed to use this engine. |
| `nmslib` engine | not provided by the plugin | Deprecated in stock; rejected at mapping time as stock rejects it for new indexes. |
| Product quantization, training models (`_plugins/_knn/models`) | not provided by the plugin | The engine has a product quantizer and shared IVF models, not yet reachable from a mapping. The `lucene` engine's `ivf` needs a trained model and is refused with a pointer to the `extended` and `faiss` engines, whose `ivf` needs none. |
| `extended` engine: `ivf`, `hnsw` over quantized codes, `disk_hnsw` | **added, opt-in** | Chosen per field, never by remapping an engine name. Own file formats; they read and can write stock Lucene's vector files only for the `lucene` engine. |
| Recall targeting, `group_by` and `group_size`, multi-vector `max_sim` | **added** | See the guide. |

## neural-search

Guide: [Neural, sparse and hybrid search](neural-and-sparse.md).

| Stock feature | Here | Notes |
|---|---|---|
| `neural` query (dense), `neural_sparse` by `query_text` or `query_tokens` | same | A `neural` query runs as the `knn` query it wraps, natively. |
| Hybrid query and its normalization and combination processors | same | The whole shard phase runs natively, including aggregations, sorting, `post_filter`, `terminate_after` and collapse. |
| `semantic` field and its ingest and search processors | same | A `dense_embedding_config` with no `engine` is stored with `faiss`, as in stock, where the compatible `faiss` engine can serve the field, and with `lucene` where it cannot. |
| `sparse_vector` field, Seismic approximate retrieval (`method`, `method_parameters`) | same, needs `index.sparse: true` | Seismic parameters keep stock's names: `n_postings`, `cluster_ratio`, `summary_prune_ratio`, `top_n`, `heap_factor`. Only the `lucene` sparse engine is served; `native` is refused. |
| Rerank (`ml_opensearch`, `by_field`), two-phase processor, and the text embedding and sparse encoding ingest processors | same | |
| `neural_search` circuit breaker | not registered | An OpenSearch plugin may register one breaker, and the plugin's slot is used by the engine's own accounting. |

## ml-commons

Guide: [ml-commons models and connectors](../reference/ml-commons-remote.md). The ledger
[`parity/ml-commons.md`](https://github.com/huyz0/lucene-rust/blob/main/docs/parity/ml-commons.md)
has every row.

| Area | Here | Notes |
|---|---|---|
| Local models | ONNX text embedding, sparse encoding, text similarity (cross-encoder) and the sentence-highlighting `QUESTION_ANSWERING` model; TorchScript models on libtorch | Same tokenizers and runtime as stock. Embeddings equal stock's to 1e-8. In process, a query-sized embedding is about 3 times faster than stock's (1.55 ms against 5.4 ms on a MiniLM-shaped model). Not ported: a standard extractive question answering model. |
| Pretrained models, register, update, deploy, profile, stats, model groups | same API | Memory protection: register, deploy and predict fail with a 429 and stock's message when the heap is over `jvm_heap_memory_threshold`, and `max_model_on_node` applies. The disk breaker is not ported. |
| Remote models and connectors | HTTP, AWS SigV4 and Google (Vertex) connectors; provider blueprints for OpenAI, Azure OpenAI, Bedrock, Anthropic, Cohere, Gemini, DeepSeek and Mistral | Credentials are stored as stock stores them. Not yet: `skip_ssl_verification`, mutual TLS and `max_connection`. |
| Agents and tools | `flow`, `conversational_flow`, `conversational` (ReAct), `plan_execute_and_reflect`, AG-UI; list-index, index-mapping, search-index, model, connector, agent and scratchpad tools | Conversational agents cover the OpenAI, Bedrock Claude and Gemini function-calling interfaces. Not yet: the query-planning, index-insight and visualization tools (they answer 501), other `_llm_interface` values, token tracking. |
| Model controllers | Create, read, update and delete per-user prediction limits | Distributed throttling during worker changes still needs validation. |
| Conversation memory | memory, messages and traces REST API with per-user ownership checks | Memory containers with a model still need verification. |
| MCP | connectors to MCP servers | `mcp_sse` and `mcp_streamable_http` connectors are accepted at create and refused at deploy; the MCP server OpenSearch hosts is not ported. |

## SQL

Guide: [SQL](sql.md). The stock SQL plugin keeps `/_plugins/_sql` and can run beside this one; the
accelerated endpoint is a separate path with the same response format (`jdbc`, `json`). It covers
a read-only subset, measured 2.4x to 7x faster than the stock endpoint on text, point and group-by
statements at 3x to 10x less CPU, and no faster on a filtered group-by or a range count
([SQL report](../reference/benchmarks/sql.md)).

## Painless and scripting

Guide: [Scripts and field security](scripts-and-security.md). Painless runs in the library with
Painless's own front end and runtime semantics (`def` dispatch, casts, the allow-listed classes). It
is checked before it runs: a script runs natively throughout or not at all, and a script the check
refuses runs on OpenSearch's own classes, counted by reason. A script that fails at run time is not
rerun; the error names the document and is the one Painless raises. `lang: js` is added and opt-in
(`script.js.enabled`). Lucene expressions run natively.

## Joins and nested

`nested`, `has_child`, `has_parent`, `inner_hits` and the parent-join mapping run natively with any
`score_mode`, `min_children` and `max_children`. A join under `nested`, `function_score` or `hybrid`,
a realtime view or a profiled search runs in Java. Details:
[Which searches run natively](../reference/accelerated-queries.md).

## Security plugin

Document-level and field-level security apply to native searches: each user's view of the index is
keyed by what the wrapper hides, two users never share a handle, and **field masking** runs natively
(bucket keys, sort values, top hits and scripts see masked values, queries and ordering use the raw
ones). Fetch reads stored bytes natively beneath the plugin's own wrapper. Direct search and direct
SQL are never used with the security plugin installed.

## Cross-cluster replication

On OpenSearch 3.9.0, stock CCR can replicate an accelerated leader to a Java
follower with compatible mappings. To write accelerated segments on the follower
and replicate `extended` k-NN fields, set `index.engine.accelerated: true` on
the leader index and `indices.engine.accelerated.ccr_followers: true` on every
follower node. Both clusters use the official CCR plugin.

## Disk-based search

Stock serves a shard from memory-mapped files (`mmapfs`, `hybridfs`), and so does this plugin by
default. It adds an opt-in demand pager with one memory budget, bounded native memory and smaller
formats; remote-backed storage is not provided. See [Disk-based text search](disk-based-search.md).

## Out of scope

Product quantization, the `nmslib` engine, remote-backed storage and searchable
snapshots, Windows and macOS, and Lucene 8 and earlier segments. The feature matrix has the
full list and the reasons: [Feature matrix](../reference/feature-matrix.md#not-supported).
