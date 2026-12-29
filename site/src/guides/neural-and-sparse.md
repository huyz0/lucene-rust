# Neural, sparse and hybrid search

`neural`, `neural_sparse`, `semantic` fields, hybrid queries and ml-commons model deployment keep stock OpenSearch's APIs and defaults ([what replaces each stock plugin](native-ports.md)). This page covers what the plugin adds: faster collection, Seismic approximate sparse retrieval and where the model call dominates.

| Retrieval | Use the plugin's addition when |
|---|---|
| Dense (`knn_vector`, `neural`, `semantic`) | You want the [extended engines](../vectors/engines.md) (IVF, disk HNSW, quantized codes) instead of stock HNSW |
| Learned sparse | Common tokens make posting lists long: [Seismic](../learn/seismic.md) skips groups of documents (opt-in, approximate) |
| Hybrid | You need less collection work per branch: [collector design](../learn/hybrid.md) |

Index growth to budget for: a dense field of 768 floats is 3,072 bytes per vector before compression, plus its graph or lists; a sparse field grows with nonzero weights and the length of their posting lists; Seismic adds cluster summaries and a document-to-token forward index.

To separate approximation error from model quality, compare each index with an exhaustive search over its own representation: that measures the index, not whether the model understood the query.

## Compare quality and cost

The [OpenSearch comparison](../reference/benchmarks/stock-comparison.md) used 4,000 documents and 300 queries per request type with small local models. These are the better of two median timings in milliseconds.

| Request | Stock OpenSearch | Accelerated plugin |
|---|---:|---:|
| Dense k-NN with the query vector supplied, k = 10 | 2.86 | 0.90 |
| Dense `neural` including query embedding | 6.24 | 5.44 |
| `neural_sparse` using a model | 13.62 | 11.75 |
| `neural_sparse` using an analyser | 3.52 | 1.70 |
| Hybrid text + supplied dense vector, min-max | 6.57 | 3.72 |
| Hybrid text + supplied dense vector, reciprocal rank fusion | 6.34 | 3.65 |

The dense example cost 0.90 ms with a supplied vector and 5.44 ms when the request included embedding. Measure model time separately before changing the index. The analyser and model can also produce different sparse tokens, so compare their relevance alongside latency. For a large clustered segment see the [separate Seismic experiment](../reference/benchmarks/seismic.md).

## Set up the plugin

The plugin provides the neural-search queries and processors alongside k-NN and [ML Commons](../reference/ml-commons-remote.md). Remove the stock `opensearch-neural-search` plugin before installing the accelerated plugin on a node. OpenSearch allows one query phase searcher per node. Check [plugin replacements](native-ports.md#neural-search) and [vector settings](../settings.md#vectors) before deploying.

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
an answer. See the [release checks](https://github.com/zeroio/lucene-rust/blob/main/docs/plugin-parity.md)
for the tested configurations and remaining limitations.

During a rolling replacement, semantic highlighting can run on a different node from the search coordinator. A remote highlighting connector must accept a question and context for individual passages and an `inputs` array for batches. The mixed-node test checks both forms through replacement and rollback.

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

Supply `query_tokens` yourself to check a ranking by hand, or send `query_text` with the model for inference. Once long token lists dominate latency, use [Seismic](../learn/seismic.md) to search selected clusters of those lists.

The mapping below enables the sparse codec at index creation. The example keeps up to 4,000 postings per token. The field still uses the default clustering threshold of one million documents per segment.

```http
PUT /passages
{ "settings": { "index.sparse": true, "index.engine.accelerated": true },
  "mappings": { "properties": { "tok": { "type": "sparse_vector",
    "method": { "name": "seismic", "engine": "lucene",
                "parameters": { "n_postings": 4000, "cluster_ratio": 0.1, "summary_prune_ratio": 0.4 } } } } } }
```

After indexing documents with weights in `tok`, request a clustered search with `method_parameters`. A segment below the threshold uses ordinary sparse search.

```http
GET /passages/_search
{ "query": { "neural_sparse": { "tok": { "query_tokens": { "wind": 1.2, "turbine": 0.9 },
    "method_parameters": { "top_n": 10, "k": 10, "heap_factor": 1.0 } } } } }
```

| Mapping parameter | Default | Effect |
|---|---|---|
| `n_postings` | `-1` | Maximum postings kept per token. At `-1` the limit is `max(160, floor(0.0005 × maxDoc))`, or 500 for a segment with one million documents. |
| `cluster_ratio` | `0.1` | Clusters per token as a share of its postings |
| `summary_prune_ratio` | `0.4` | Target share of summary weight to retain. Smaller values can skip more relevant clusters. |
| `approximate_threshold` | `1000000` | Minimum segment size for clustered postings |

The default sparse engine is `lucene`. For `method.engine: native`, enable `plugins.neural_search.sparse.native_engine_enabled` on the cluster. Each node also needs `plugins.neural_search.sparse.native_engine_feature_enabled` and `node.store.allow_mmap`, both enabled by default. Turning the cluster setting off blocks new native mappings, indexing and searches on native fields.

Below `approximate_threshold`, a native field uses exact inverted lists. Larger segments use 8-bit weights with a shared or per-block forward index. The accelerated reader caches decoded vectors on the segment core, so measure resident memory before adopting the per-block layout for large fields. The mapping also accepts `forward_index`, `clustering_batch_size` and the two `quantization_ceiling_*` parameters. See [how the query chooses clusters](../learn/seismic.md#which-clusters-can-the-search-skip) before changing the search settings.

## Hybrid

Hybrid queries and the min-max and RRF pipelines work as in OpenSearch; [how the plugin collects candidates](../learn/hybrid.md).

## Re-ranking

Fusion combines existing results. A reranker can examine the query and each shortlisted passage together to produce a new score. Keep the shortlist small enough to fit the latency budget and check that it already includes the passages you need.

The plugin supports the `rerank` extension (`ml_opensearch` and `by_field`) and the two-phase processor. The `ml_opensearch` option calls a cross-encoder through ML Commons. In the [ten-hit comparison](../reference/benchmarks/stock-comparison.md), this took 11.82 ms against 20.75 ms on stock.

