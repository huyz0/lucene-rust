# Extended IVF

![Centroid routing, code scan and rerank reads](../img/vector-ivf.svg)

At flush, the writer clusters vectors and writes contiguous posting lists. Each entry carries a candidate code. A query ranks centroids, scans the selected lists and fetches the rerank copy for promising entries. The three files separate metadata (`.ivm`), postings (`.ivp`) and rerank vectors (`.ivv`). Check the [storage budget](capacity.md) before choosing a profile.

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

Load the [three sample documents](start.md) using `/lab-ivf/_bulk?refresh=true`. Run the following request and look for `a` ahead of `c`. To evaluate nprobes, repeat with a representative corpus and compare the same queries against exact neighbours.

```http
GET /lab-ivf/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"nprobes":2}
}}}}
```

[Benchmark and methodology](../reference/benchmarks/ivf.md) · [Compare methods](support.md)
