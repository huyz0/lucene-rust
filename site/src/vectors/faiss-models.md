# Shared Faiss models

Suppose you create a new index each week for the same collection of pages. The first few pages may be a poor sample of the collection. You can train a Faiss model on several weeks of embeddings, then give each new field the same `model_id`. Every segment uses the same list centres or codebooks from its first write.

A k-NN model describes how to index vectors. Your embedding model still turns text into vectors. Use the same embedding model and preprocessing for the training sample, the indexed pages and the queries.

## What the model stores

| Method | Learned once | Built for each segment |
|---|---|---|
| [IVF](faiss-lists.md) with flat vectors | List centres | List membership and float vectors |
| IVF with [product quantization](faiss-pq.md) (PQ) | List centres and codebooks for the differences from those centres | List membership and packed labels |
| [HNSW](faiss-graph.md) with PQ | Codebooks for groups of coordinates | Packed labels and graph links |

The model is an empty, trained Faiss index. Training on a page does not add that page to any search result. At flush, the writer assigns each new vector to the saved centres and patterns. At merge, it repeats the assignment for live documents using the same model.

```mermaid
flowchart TD
    sample["Sample embeddings"] --> train["Train once"]
    train --> model["pages-v1 · centres and codebooks"]
    model --> a["Week 1 · segment A"]
    model --> b["Week 1 · segment B"]
    model --> c["Week 2 · segment C"]
    a --> merged["Week 1 · merged segment"]
    b --> merged
    model --> merged
```

A [direct Faiss mapping](faiss-pq.md#map-a-graph-or-inverted-lists) is simpler when your collection changes quickly. It learns from each segment and trains again at merge. A shared model saves training work but can lose recall as the collection changes. Each segment also stores the information it needs to rebuild its search index, so sharing training does not eliminate per-segment storage.

## Train on a representative sample

The example assumes that `pages-sample` already holds 768-dimensional float `knn_vector` values in `emb`, readable through `_source`. Include the languages and page types you expect to search. The training request reads up to the specified count in batches. Prepare a representative sample before sending the request, since the count limit alone cannot randomise the order.

```http
POST /_plugins/_knn/models/pages-v1/_train
{
  "training_index": "pages-sample",
  "training_field": "emb",
  "dimension": 768,
  "description": "Page embeddings version 1",
  "max_training_vector_count": 10000,
  "search_size": 500,
  "method": {
    "engine": "faiss",
    "name": "ivf",
    "space_type": "l2",
    "parameters": {
      "nlist": 64,
      "encoder": {"name": "pq", "parameters": {"m": 96, "code_size": 4}}
    }
  }
}
```

Here, 64 lists need at least 64 examples. Four-bit PQ needs at least 16 examples per codebook. Both use the same sample, so 64 vectors meet the minimum. Use a larger sample to learn useful patterns. For IVF Flat, omit `encoder`. For HNSW PQ, change the method to `hnsw`, replace `nlist` with the graph degree `m` and set the encoder’s `code_size` to 8. HNSW PQ needs at least 256 training vectors. OpenSearch 3.9 also checks that the graph degree divides the dimension during training. For 768 dimensions, a graph degree of 16 and 96 encoder groups meet both checks.

Training runs in the background. The response names the model. To have OpenSearch assign an ID, post to `/_plugins/_knn/models/_train` and use the returned `model_id` in the following requests.

```http
GET /_plugins/_knn/models/pages-v1?filter_path=model_id,state,error,dimension,space_type,model_definition
```

Wait for `state` to become `created`. If the state is `failed`, read `error`, correct the sample or parameters and delete the failed model before reusing its ID.

## Map a field by ID

The model supplies the dimension, space, method and encoder. Only the field type and model ID belong in the mapping. The [mapping builder](builder.md) generates the same body.

```http
PUT /pages-week-1
{
  "settings": {"index.knn": true, "index.engine.accelerated": true},
  "mappings": {
    "properties": {
      "emb": {"type": "knn_vector", "model_id": "pages-v1"}
    }
  }
}
```

Repeat the request with `pages-week-2` to share the model. Index your page embeddings and run a [k-NN query](../guides/vector-search.md) as usual. Compare recall on recent pages with an exact scan and [tune the number of lists to probe](tuning.md).

## Replace or remove a model

When the embedding model changes, train a new ID and build a new index. Switch readers after checking recall. Deletion is blocked while an index references the old model. Once those indexes have been retired, remove its training document.

```http
DELETE /_plugins/_knn/models/pages-v1
```

## Moving between OpenSearch installations

The accelerated plugin follows the [OpenSearch k-NN model API](https://docs.opensearch.org/latest/vector-search/api/knn/) for explicit float Faiss IVF Flat, IVF PQ and HNSW PQ. Stock OpenSearch uses its own engine settings, so omit `index.engine.accelerated` there. Keep the model index `.opensearch-knn-models` and its metadata with any model-backed indexes. A copy of a field’s Faiss file alone cannot resolve an ID.

The accelerated training endpoint accepts one job at a time per node. The packed training sample must fit in the smaller of 256 MiB and one eighth of the JVM heap. Reduce `max_training_vector_count` if the sample exceeds that limit. Use an explicit method with float vectors. Training from `mode` or `compression_level` alone, scalar quantization and binary training are outside this workflow.

With the security plugin, the model APIs check the stock k-NN cluster permissions (the `knn_read_access` and `knn_full_access` roles). Callers need no permission on `.opensearch-knn-models`, which is a system index, and training reads the training index with the caller's own permissions: it needs only `read` there (no scroll permission), and document- and field-level rules apply to the sample, where stock reads every document.
