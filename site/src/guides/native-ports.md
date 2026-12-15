# What replaces which stock plugin

Before installing `accelerated-search`, check which stock plugins already provide the APIs your application uses. The accelerated plugin implements several of those APIs itself. Use the section for each installed plugin to check which components can coexist and which behaviours change.

The per-row evidence is in the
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
| [k-NN](#k-nn) | mapping, `knn` query, k-NN stats and settings, derived source | names, DSL, `lucene` engine options, settings | `extended` engine (IVF, HNSW on codes, disk HNSW, quantizers) is opt-in; recall targeting, grouped k-NN, filtered planner added | `nmslib`, Faiss `sq` and implicit mode-based training |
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
| `faiss` engine | Native HNSW and IVF with stock file compatibility | Supported float fields use `l2`, `cosinesimil` or `innerproduct`. The plugin reads and writes stock per-field Faiss files by default. Check [file layouts, defaults and mapping limits](vector-search.md#the-faiss-engine) before moving a shard. Use [Faiss PQ](../vectors/faiss-pq.md) directly in the mapping. For shared codebooks, [train a Faiss model](../vectors/faiss-models.md) and map by ID. Faiss `sq` is unsupported. |
| `nmslib` engine | not provided by the plugin | Deprecated in stock; rejected at mapping time as stock rejects it for new indexes. |
| Product quantization and training models | [Faiss PQ](../vectors/faiss-pq.md), [extended PQ4](../vectors/pq4.md) or the [`pq` encoder on extended](../vectors/pq4.md#faiss-style-pq-on-the-extended-engine) | Shared IVF models remain library-only. The `lucene` engine's `ivf` needs a trained model and is refused with a pointer to the `extended` and `faiss` engines, whose `ivf` needs none. |
| `extended` engine: `ivf`, `hnsw` over quantized codes, `disk_hnsw` | **added, opt-in** | Chosen per field, never by remapping an engine name. Own file formats; they read and can write stock Lucene's vector files only for the `lucene` engine. |
| Recall targeting, `group_by` and `group_size`, multi-vector `max_sim` | **added** | See the guide. |

## neural-search

Guide: [Neural, sparse and hybrid search](neural-and-sparse.md).

| Stock feature | Here | Notes |
|---|---|---|
| `neural` query (dense), `neural_sparse` by `query_text` or `query_tokens` | same | A `neural` query runs as the `knn` query it wraps, natively. |
| `semantic` highlighter | Single-hit and remote batch inference | Set `options.model_id` on a semantic highlight field. For remote batches enable `semantic-highlighter` in `cluster.search.enabled_system_generated_factories` and send `ext.semantic_highlighting_batch: true`. |
| Hybrid query and its normalization and combination processors | REST and gRPC | The whole shard phase runs natively, including aggregations, sorting, `post_filter`, `terminate_after` and collapse. |
| `semantic` field and its ingest and search processors | same | A `dense_embedding_config` with no `engine` is stored with `faiss`, as in stock, where the compatible `faiss` engine can serve the field, and with `lucene` where it cannot. |
| `sparse_vector` field, Seismic approximate retrieval (`method`, `method_parameters`) | same, needs `index.sparse: true` | Seismic parameters keep stock's names: `n_postings`, `cluster_ratio`, `summary_prune_ratio`, `top_n`, `heap_factor`. Both `lucene` and opt-in `native` sparse engines are available. |
| Rerank (`ml_opensearch`, `by_field`), two-phase processor, and the text embedding and sparse encoding ingest processors | same | |
| `neural_search` circuit breaker | not registered | An OpenSearch plugin may register one breaker, and the plugin's slot is used by the engine's own accounting. |

## ml-commons

Guide: [ml-commons models and connectors](../reference/ml-commons-remote.md). The ledger
[`parity/ml-commons.md`](https://github.com/huyz0/lucene-rust/blob/main/docs/parity/ml-commons.md)
has every row.

| Area | Here | Notes |
|---|---|---|
| Local models | ONNX text embedding, sparse encoding, text similarity (cross-encoder) and the sentence-highlighting `QUESTION_ANSWERING` model; TorchScript models on libtorch | Same tokenizers and runtime as stock. Embeddings equal stock's to 1e-8. In process, a query-sized embedding is about 3 times faster than stock's (1.55 ms against 5.4 ms on a MiniLM-shaped model). Standard extractive question answering uses start and end logits on ONNX or TorchScript models. Local operations honor `plugins.ml_commons.disk_free_space_threshold`. |
| Pretrained models, register, update, deploy, profile, stats, model groups | same API | Memory protection: register, deploy and predict fail with a 429 and stock's message when the heap is over `jvm_heap_memory_threshold`, and `max_model_on_node` applies. The disk breaker checks free space on the first data path against `plugins.ml_commons.disk_free_space_threshold`. The per-node registration and deployment task limits apply separately. A loaded model and automatic remote deployment on first prediction need no deployment slot. Set `plugins.ml_commons.model_auto_deploy.enable` to false to require explicit deployment or set `deploy_setting.is_auto_deploy_enabled` to false when registering an individual remote model. |
| Remote models and connectors | HTTP, AWS SigV4 and Google (Vertex) connectors; provider blueprints for OpenAI, Azure OpenAI, Bedrock, Anthropic, Cohere, Gemini, DeepSeek and Mistral | Batch jobs use connector status mappings and provider-specific polling and cancellation requests. The optional batch `dlq` selects an S3 bucket and region for failure records. Credentials are stored as stock stores them. Set `max_connection` to limit concurrent provider requests. HTTP connectors support client certificates in PEM and PKCS12 format when `plugins.ml_commons.connector.mutual_tls_enabled` is enabled. Server verification stays enabled. |
| Agents and tools | Flow and conversational flow, conversational V1 and V2, plan and execute, AG-UI. Index, model, connector, agent, scratchpad, query planning, visualization and index insight tools. | V1 agents support prompt-only ReAct, OpenAI, Bedrock Converse (Claude and DeepSeek R1) and Gemini. V1 prompt agents retain question-and-answer pairs in local or remote agentic memory. V2 accepts video and documents for Bedrock and Gemini. OpenAI Chat Completions rejects both. V2 history follows the owner across stock and accelerated coordinators during replacement and rollback. Set `include_token_usage` for per-turn and per-model counts in V1 chat and planning. `verbose` returns intermediate steps. V2 reports aggregate usage in `metrics.total_usage`. |
| Model controllers | Create, read, update and delete per-user prediction limits | Distributed throttling during worker changes still needs validation. |
| Conversation memory | memory, messages and traces REST API with per-user ownership checks | Local and SigV4 mock memory sessions survive replacement and rollback. Paged orphan expiry and the hourly schedule have been tested after manager election. |
| MCP | Hosted tools and agent connectors | The stateless server uses the shared tool registry. Agents can call external tools through `mcp_sse` and `mcp_streamable_http` connectors. |

For agent calls to MCP tools, `plugins.ml_commons.mcp_header_passthrough_enabled`
defaults to false. Enabling it sends any of the following caller-supplied
headers to the agent's configured MCP service for that execution.

- `aws-access-key-id`, `aws-secret-access-key` and `aws-session-token`
- `aws-region` and `aws-service-name`
- `opensearch-url`

Enable this only for trusted connectors. The remote service receives
the supplied credentials. Keep the setting off if the agent does not
need them. The accelerated plugin requires the SSE message endpoint
to share the connector's origin.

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
