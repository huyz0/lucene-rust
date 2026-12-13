# Extended HNSW

The graph walk estimates similarity from compact codes. The search then revisits promising candidates using the original vectors. This reduces the working set during traversal but still requires access to the vectors for reranking.

Choose `rabitq`, `erq2` through `erq8`, or a [PQ4 profile](pq4.md). The default is `erq2`. Use a fixed code here. Automatic selection depends on IVF cluster calibration and is rejected for graphs.

If the top hits are accurately scored but incomplete, raise `ef_search` before rebuilding. If query latency rises sharply with little recall improvement, compare a wider code on a separate index. Reranking cannot rescue a neighbour the walk never discovered.

## Try it

Create a fresh index on the [accelerated installation](../get-started.md). `m` accepts 1 to 512 and defaults to 16. `ef_construction` accepts 1 to 3,200 and defaults to 100. Keep them fixed for the first sweep.

```http
PUT /lab-graph
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"extended","name":"hnsw","space_type":"l2","parameters":{"m":16,"ef_construction":100,"quantizer":"erq2"}}
  }}}
}
```

Load the [three sample documents](start.md) using `/lab-graph/_bulk?refresh=true`. Run the following request and look for `a` ahead of `c`. To evaluate ef_search, repeat with a representative corpus and compare the same queries against exact neighbours.

```http
GET /lab-graph/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"ef_search":100}
}}}}
```

[Benchmark and methodology](../reference/benchmarks/hnsw-quantized.md) · [Compare methods](support.md)
