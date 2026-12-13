# Neural, sparse and hybrid search

A user searching for “replace a lost key” might need a page titled “Recover access”. A dense model can match the meaning of the two phrases. A sparse model assigns weights to individual tokens. Hybrid search combines rankings, which helps when the wording also matters, as with an exact product name.

The plugin runs neural-search queries, fields and processors using k-NN and [ML Commons](../reference/ml-commons-remote.md). A registered model can embed text both when documents arrive and when a user searches. Remove the stock `opensearch-neural-search`
plugin: OpenSearch allows one query phase searcher per node. Parity per feature:
[What replaces which stock plugin](native-ports.md#neural-search). Settings:
[Vectors](../settings.md#vectors).

## Model-backed pipelines

Use `ml_inference` in ingest, search request and search response pipelines.
In `input_map`, each key names a model parameter and its value selects an
input field. In `output_map`, each key names the destination and its value
selects a model output. Set `one_to_one` on the response processor to
predict separately for each hit.

The `agentic_query_translator` request processor sends an `agentic` query to
an agent. Add `agentic_context` with `dsl_query` enabled to inspect the
translated query. The `retrieval_augmented_generation` response processor
uses `context_field_list` and `ext.generative_qa_parameters` to generate
an answer. See the [release checks](https://github.com/huyz0/lucene-rust/blob/main/docs/plugin-parity.md)
for the tested configurations and remaining limitations.

## Dense: `neural` and `semantic`

A `neural` query runs as the `knn` query it wraps, natively, with every option in
[Vector search](vector-search.md) (the `extended` engine, filters, recall targeting).

```json
{ "query": { "neural": { "emb": { "query_text": "wind turbines", "model_id": "<id>", "k": 10 } } } }
```

A `semantic` field wraps the model and the vector in one mapping, with the ingest and search processors
created for you. A `dense_embedding_config` that names no `engine` is stored with `engine: faiss`, as in
stock, where the compatible `faiss` engine can serve the vector field, and with `engine: lucene` where it
cannot (see [The faiss engine](vector-search.md#the-faiss-engine)). Name `extended` explicitly to use IVF or
disk HNSW.

## Sparse retrieval and Seismic

`neural_sparse` queries take `query_text` with a model, or `query_tokens` you computed. Exact
evaluation of a sparse field walks every posting of every query token; **Seismic** instead clusters each
token's postings and skips clusters whose summary cannot reach the top results, which is approximate and
much faster on large collections. To use it:

```json
PUT /passages
{ "settings": { "index.sparse": true, "index.engine.accelerated": true },
  "mappings": { "properties": { "tok": { "type": "sparse_vector",
    "method": { "name": "seismic", "engine": "lucene",
                "parameters": { "n_postings": 4000, "cluster_ratio": 0.1, "summary_prune_ratio": 0.4 } } } } } }
```

```json
{ "query": { "neural_sparse": { "tok": { "query_tokens": { "wind": 1.2, "turbine": 0.9 },
    "method_parameters": { "top_n": 10, "k": 10, "heap_factor": 1.0 } } } } }
```

| Mapping parameter | Default | Effect |
|---|---|---|
| `n_postings` | `-1` | Postings kept per token; `-1` is stock's default sizing |
| `cluster_ratio` | `0.1` | Clusters per token as a share of its postings |
| `summary_prune_ratio` | `0.4` | How much of each cluster summary is kept; smaller is faster and less exact |
| `approximate_threshold` | `1000000` | Documents from which clusters are built, as in stock |

The mapping also accepts stock's `forward_index`, `clustering_batch_size` and the two
`quantization_ceiling_*` parameters with their stock defaults.

Query parameters: `top_n` (query tokens kept, default 10), `k` (hits wanted, default 10), `heap_factor`
(default `1.0`; raise it to stop skipping so aggressively), and a `filter`. `index.sparse` is fixed at
creation. Only the `lucene` sparse engine is served; the `native` one is refused. A single segment of
200,000 documents with 16-token queries answers in about 0.2 ms ([Seismic report](../reference/benchmarks/seismic.md));
segments below `approximate_threshold` are searched exactly, so results there are exact.

## Hybrid

The `hybrid` query, its normalization and combination search pipeline, and its filtering, aggregations,
sorting, `post_filter`, `terminate_after`, collapse and `search_after` all run natively in the shard
phase, with neural-search's semantics: each sub-query is scored over 4,096-document windows and results
are combined by the pipeline as before. Joins under a hybrid query run in Java.

## Re-ranking

The `rerank` search extension (`ml_opensearch` and `by_field`) and the two-phase processor are served.
`ml_opensearch` calls a cross-encoder through ml-commons; in the benchmark a rerank request took 11.4
ms against stock's 17.7 ms.
