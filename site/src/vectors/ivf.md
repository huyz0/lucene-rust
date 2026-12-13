# Extended IVF

Imagine looking for similar pages in a collection too large to scan for every request. When the writer flushes a segment, it groups similar vectors together and stores each group as a contiguous list. The centre of each group is its centroid.

A query ranks the centroids, then scans compact codes in the closest lists. It reads a separate copy of each promising vector to refine the ranking. This last step is called reranking.

![Centroid routing, code scan and rerank reads](../img/vector-ivf.svg)

The three files separate metadata (`.ivm`), postings (`.ivp`) and rerank vectors (`.ivv`). Check the [storage budget](capacity.md) before choosing a profile.

`target_cluster_size` accepts 16 through 65,536, default 384. Larger clusters generally mean fewer distinct reads but more candidates per list. The default `quantizer` is `bbq`. The example opts into [automatic selection](auto.md). For cold random reads add `"mode":"on_disk"` alongside `type` on the field. With fixed codes omit mode.

Try the calibrated default first by removing `method_parameters` from the example query. Setting `nprobes` explicitly overrides automatic probe selection. Scanning every cluster can still miss neighbours if the rerank shortlist is too short.

## Try it

Create a fresh index on the [accelerated installation](../get-started.md).
```http
PUT /lab-ivf
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"extended","name":"ivf","space_type":"l2","parameters":{"target_cluster_size":384,"quantizer":"auto","rerank_encoding":"half_float"}}
  }}}
}
```

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-ivf/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-ivf/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"nprobes":2}
}}}}
```

This tiny segment uses [ERQ2, a two-bit code](rotation.md). To see `auto` compare codes, build a segment with at least 10,000 vectors in this field. Count per segment even when the index spans several shards.

[Benchmark and methodology](../reference/benchmarks/ivf.md) · [Compare methods](support.md)
