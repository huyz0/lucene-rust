# Faiss product quantization

A Faiss graph or inverted list normally holds full float vectors for search. If those copies take too much memory, the `pq` encoder replaces them with short codes. The accelerated engine keeps the original vectors on disk to score the finalists. You save space in the search index and spend extra time training the codes when a segment is written.

**Product quantization (PQ)** splits a vector into equal groups of coordinates. Each group has a table of representative patterns called a codebook. The writer stores the number of the closest pattern for each group. To search, the engine compares the query with patterns and adds up the distances for the labels in each candidate.

## Choose the code size

For a 768-dimensional embedding, `m: 96` gives 96 groups of eight coordinates. The encoder’s `code_size` determines how many bits each group gets. The code takes `ceil(m × code_size / 8)` bytes per vector.

| Encoder | Labels per group | Code for 96 groups | Methods |
|---|---:|---:|---|
| 8 bits | 256 | 96 bytes | HNSW or IVF |
| 4 bits | 16 | 48 bytes | IVF |

These numbers exclude codebooks, IDs, graph links, list metadata and the original 3,072-byte float vector. More groups or more bits give the search more detail and increase code size. The default group count is 1. Set it explicitly for high-dimensional embeddings. It must divide the dimension evenly and be between 1 and 1,024. The default width is 8 bits.

## Map a graph or inverted lists

In [Faiss HNSW](faiss-graph.md), the outer `m` controls graph connectivity. The inner `m` controls compression. HNSW takes eight-bit labels. Each query builds a distance table once and reuses it as it follows the graph.

```http
PUT /manual-graph
{
  "settings": {"index.knn": true, "index.engine.accelerated": true},
  "mappings": {"properties": {"emb": {
    "type": "knn_vector", "dimension": 768,
    "method": {"engine": "faiss", "name": "hnsw", "space_type": "l2",
      "parameters": {"m": 16, "ef_construction": 100,
        "encoder": {"name": "pq", "parameters": {"m": 96, "code_size": 8}}}}
  }}}
}
```

[Faiss IVF](faiss-lists.md) accepts one to eight bits per group. Here the writer assigns each vector to a list and encodes the difference from that list’s centre. This difference is called the **residual**. Nearby vectors often have similar residuals, so the code can describe finer distinctions within a list.

```http
PUT /manual-lists
{
  "settings": {"index.knn": true, "index.engine.accelerated": true},
  "mappings": {"properties": {"emb": {
    "type": "knn_vector", "dimension": 768,
    "method": {"engine": "faiss", "name": "ivf", "space_type": "l2",
      "parameters": {"nlist": 64,
        "encoder": {"name": "pq", "parameters": {"m": 96, "code_size": 4}}}}
  }}}
}
```

Use the [mapping builder](builder.md) to change the dimension and group count. Omit the encoder to compare against the default flat search on the same documents.

## Training and search

The writer trains the codebooks on each segment at flush or merge. It scans the original vectors exactly when the field has fewer than `max(16, 2^code_size)` vectors in that segment. For example, two segments with 192 vectors each use exact search with eight-bit labels. Merging them gives the writer 384 vectors, enough to train. Measure recall again after merges.

If you have a representative sample, [train a shared Faiss model](faiss-models.md) and put its `model_id` in the mapping. This follows the [OpenSearch training workflow](https://docs.opensearch.org/latest/mappings/supported-field-types/knn-methods-engines/). Even a small segment can use the saved codebooks. A [compatible Faiss file](../guides/vector-search.md#the-faiss-engine) contains a search index. A model-backed mapping also needs its model catalogue and training document.

At query time, keep using `knn`. Increase `ef_search` for graph exploration or `nprobes` for list coverage. The accelerated search rescoring step reads the original vectors for the candidates it found. It can correct their order, but it cannot recover a missing neighbour. [Measure recall](tuning.md) against exact results before choosing the code width.

The `extended` engine takes the same `encoder` block on IVF, HNSW and Disk HNSW, with every `code_size` on graphs too ([Faiss-style PQ on the extended engine](pq4.md#faiss-style-pq-on-the-extended-engine)). Its codebooks are shared across lists instead of encoding differences from list centres, 4-bit labels are scored by SIMD kernels, and its IVF can also [choose a code automatically](auto.md). For measured search costs, see the [Faiss PQ timings](../reference/benchmarks/faiss.md#product-code-search).
