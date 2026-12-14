# Neural, sparse and hybrid search

A maintenance engineer searches for “repair a wind generator”. The relevant page is titled “Wind turbine service”. The two phrases share one word. A text search can find that word, but it may also return pages about wind forecasts.

A **dense** model represents each phrase as a fixed-length list of numbers. A **sparse** model picks a few tokens from a vocabulary and gives each one a weight. It can add a related token such as “turbine” even when the user wrote “generator”. **Hybrid** search gives several retrieval methods a chance to find the page, then combines their rankings.

## Choose a starting point

| If your users search for… | Start with | What to check |
|---|---|---|
| A known part number, error code or exact phrase | [Keyword filters or text search](../learn/search.md) | Preserve identifiers during analysis. Make a required match a filter. |
| A description that rarely uses the author's words | [Dense retrieval](../learn/dense.md) | Test paraphrases and near misses, such as replacing a part versus repairing it. |
| Technical terms whose importance depends on context | [Learned sparse retrieval](../learn/sparse.md) | Inspect which tokens get weight. Check that an expansion improves the ranking for your vocabulary. |
| The same sparse queries, but common tokens now match millions of pages | [Seismic](../learn/seismic.md) | Compare its top results with an ordinary sparse search before accepting the latency saving. |
| A mixture of identifiers, familiar terms and paraphrases | [Hybrid search](../learn/hybrid.md) | Look for relevant pages that only one branch finds. Running both branches adds work. |

Seismic speeds up sparse retrieval by skipping groups of documents. It uses the same kind of weighted tokens as ordinary sparse search. Hybrid search operates a step later, once each branch has produced candidates. A sparse branch and a dense branch can therefore participate in the same ranking.

## What grows with the collection?

A dense field with 768 single-precision coordinates needs 3,072 bytes per vector before compression. Its [graph or list index](../vectors/engines.md) also needs space. A sparse field grows with the number of nonzero token weights and the length of their posting lists. Seismic adds cluster summaries and a document-to-token lookup. A small vocabulary of common terms can give you long lists even when each page has very few weights.

A hybrid query over text and dense vectors needs both fields. If you already store the text for keyword search, measure the additional embedding and index costs, then include the cost of running both branches at peak traffic.

## Compare quality and cost

Start with a set of queries and pages people have judged relevant. Include exact names, paraphrases and queries that mix the two. Keep the document revisions, filters and number of returned hits fixed. Count how many queries put a useful page in the first ten, and record the rank of the first useful hit. For graded judgements, normalised discounted cumulative gain (nDCG@10) gives more credit to highly relevant pages near the top of the first ten.

To isolate approximation errors, compare each index with an exhaustive search **using its own representation**. Matching the exact dense neighbours measures how well the index searched those vectors. It cannot tell you whether the dense model understood “wind generator” better than the sparse model did.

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

For a first [sparse query](../learn/sparse.md), supply `query_tokens` yourself so you can check the ranking by hand. For model inference, send `query_text` with the model instead. Once long token lists dominate latency, use [Seismic](../learn/seismic.md) to search selected clusters of those lists.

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

The plugin supports the `lucene` sparse engine. A `native` sparse mapping is rejected. The mapping also accepts `forward_index`, `clustering_batch_size` and the two `quantization_ceiling_*` parameters. See [how the query chooses clusters](../learn/seismic.md#which-clusters-can-the-search-skip) before changing the search settings.

## Hybrid

If one search finds the right part number and another finds the best explanation, use a [hybrid query and search pipeline](../learn/hybrid.md) to combine the lists. The query selects the branches. The pipeline decides how much their scores or ranks count.

## Re-ranking

Fusion combines existing results. A reranker can examine the query and each shortlisted passage together to produce a new score. Keep the shortlist small enough to fit the latency budget and check that it already includes the passages you need.

The plugin supports the `rerank` extension (`ml_opensearch` and `by_field`) and the two-phase processor. The `ml_opensearch` option calls a cross-encoder through ML Commons. In the [ten-hit comparison](../reference/benchmarks/stock-comparison.md), this took 11.82 ms against 20.75 ms on stock.

If the results will feed a language model, [choose passages and keep their source references](../learn/rag.md).
