# Faiss HNSW

Use this method when your application already targets [Faiss HNSW](https://github.com/facebookresearch/faiss/wiki/Faiss-indexes) and the graph and float vectors fit in memory. The [HNSW walk](graph.md#follow-a-query) is the same idea across engines. By default each step compares full vectors. [Extended HNSW](graph.md) trades some of that precision for smaller codes during the walk.

Each segment builds an in-memory Faiss graph in addition to stored vectors. A segment with fewer than 16 vectors uses exact scanning. Refreshing many tiny batches can therefore produce very different timings from searching a merged index.

To reduce the memory used by graph search, [choose an eight-bit PQ encoder](faiss-pq.md). With a direct mapping, PQ needs at least 256 vectors per segment. Smaller segments use exact search. A [shared model](faiss-models.md) learns the codebooks in advance. Omit `compression_level` and `mode`. Increase `ef_search` to test whether traversal limits recall. A merge builds the graph again over live vectors, so include merge CPU and peak memory in capacity tests.

## Reducing the cost of a walk

The search marks which nodes it has visited to avoid exploring them twice. Clearing a large array before every query can itself cost time. This implementation reuses that array on each search thread and changes the marker for each new search. It also prefetches neighbour vectors and uses SIMD instructions to score several coordinates together.

In the [GloVe codec comparison](../reference/benchmarks/faiss.md), the initial port reached 93.5% recall@10 at depth 128 in 445 µs. Python Faiss reached 90.9% in 411 µs. In the later SIMD comparison, the port reached 93.3% in 233 µs and Python Faiss took 288 µs at that depth. The graphs were built separately. Tune each implementation to your target recall before comparing latency.

Before migration, distinguish the REST mapping from the physical files. Follow the [Faiss compatibility notes](../guides/vector-search.md#the-faiss-engine) for existing stock segments.

## Try it

Create a fresh index on the [accelerated installation](../get-started.md). `m` accepts 2 to 512 and defaults to 16. `ef_construction` accepts 1 to 3,200 and defaults to 100. Keep them fixed for the first sweep.

```http
PUT /lab-faiss-graph
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"faiss","name":"hnsw","space_type":"l2","parameters":{"m":16,"ef_construction":100}}
  }}}
}
```

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-faiss-graph/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-faiss-graph/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"ef_search":100}
}}}}
```

Changing `ef_search` on this sample cannot show the effect of graph traversal. Check that the segment has at least 16 vectors before comparing search depths against [exact results](tuning.md).

[Benchmark and methodology](../reference/benchmarks/faiss.md) · [Compare methods](support.md)
