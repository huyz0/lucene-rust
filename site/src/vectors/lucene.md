# Lucene HNSW

Choose this method when another compatible Lucene reader needs to open the graph. It uses the [Lucene HNSW format](https://lucene.apache.org/core/10_5_0/core/org/apache/lucene/codecs/lucene99/Lucene99HnswVectorsFormat.html). The [layered walk](graph.md#follow-a-query) follows sparse links first, then explores a local neighbourhood. The choice of reader affects how long each step takes, even when the links are identical.

## Overlap the reads

The graph file (`.vex`) identifies the neighbours to score. Their vectors may be scattered across the vector file. Waiting for each vector to reach the CPU before requesting the next one leaves the processor idle.

The accelerated reader starts loading the cache lines for a batch of candidate vectors before scoring the first one. While it scores the current neighbours, it also requests the next candidate's neighbour list. Both optimisations leave the files unchanged.

In a [single-thread GloVe test](../reference/benchmarks/hnsw.md), both readers searched the same float graph at depth 100 and returned 89.3% recall@10. Mean latency was 518 µs with Java Lucene 10.5 and 271–307 µs with the optimised reader. If the main delays come from disk misses rather than CPU cache misses, compare the [page layout](disk.md) before expecting the same gain.

## Scalar encoding

A scalar encoder rounds each coordinate separately. The [Lucene 10.4 scalar format](https://lucene.apache.org/core/10_5_2/core/org/apache/lucene/codecs/lucene104/Lucene104ScalarQuantizedVectorsFormat.html) supports several levels of precision. A one-bit code offers two levels per coordinate, while four bits offer 16. A wider code can help the graph distinguish close neighbours but takes more space. The [scalar guide](scalar.md) explains how the encoder chooses the levels.

Use the Lucene settings below when file compatibility matters. The `quantizer` names and automatic selection in the [comparison](codes.md) belong to the extended engine.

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
