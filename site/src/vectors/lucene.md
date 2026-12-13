# Lucene HNSW

The graph connects nearby vectors. Search descends from sparse upper layers to the base layer and keeps a frontier of promising nodes. Increasing `m` permits more connections. Increasing `ef_construction` considers more candidates while building those links. Both can increase build work. A larger `ef_search` spends more work at query time without rewriting the graph.

## Scalar encoding

For float input set `method.parameters.encoder` to `{"name":"sq","parameters":{"bits":4}}`. Supported widths are 1, 2, 4 and 7. Alternatively use field-level `compression_level`. The resolver maps `4x`, `8x`, `16x` and `32x` to 7, 4, 2 and 1 bits. `1x` and `2x` select no scalar encoding by themselves. Avoid combining settings with conflicting widths.

Byte and binary fields do not accept lossy compression levels. For `half_float` leave compression unset or use `1x`. This node rejects the half-float `16x` path, including the implicit choice for `on_disk`. Use [input and score rules](support.md) when choosing an encoding.

## Try it

Create a fresh index on the [accelerated installation](../get-started.md). `m` accepts 1 to 512 and defaults to 16. `ef_construction` accepts 1 to 3,200 and defaults to 100. Keep them fixed for the first sweep.

```http
PUT /lab-lucene
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"lucene","name":"hnsw","space_type":"l2","parameters":{"m":16,"ef_construction":100}}
  }}}
}
```

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-lucene/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-lucene/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"ef_search":100}
}}}}
```

On a larger graph, hold `m` fixed and increase `ef_search`. Compare the [recall](tuning.md) gained per extra millisecond before rebuilding with more links.

[Benchmark and methodology](../reference/benchmarks/hnsw.md) · [Compare methods](support.md)
