# Extended Disk HNSW

Graph traversal follows links whose destinations depend on earlier scores. Page-aligned records keep the information needed for a step close together. The extra layout costs another copy of the vectors. Budget for the whole index and temporary merge space.

The default is `bbq`. All fixed [extended IVF codes](codes.md) are eligible, including PQ4. Do not specify `mode` or `auto`. The method itself selects the disk graph.

Compare `index.store.read_mode` values `mmap` and `page_cache_vectors` with a representative working set. Check page faults and refaults along with p95 latency. When dependent I/O dominates, compare IVF at the same recall. See [storage and encryption](../reference/pluggable-storage.md).

## Try it

Create a fresh index on the [accelerated installation](../get-started.md). `m` accepts 1 to 512 and defaults to 16. `ef_construction` accepts 1 to 3,200 and defaults to 100. Keep them fixed for the first sweep.

```http
PUT /lab-disk
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"extended","name":"disk_hnsw","space_type":"l2","parameters":{"m":16,"ef_construction":100,"quantizer":"bbq"}}
  }}}
}
```

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-disk/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-disk/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"ef_search":100}
}}}}
```

Repeat the same query set with a cold cache and again after warming it. Record the cache budget and how you established each state. A warm average can hide the cost of the first graph walk.

[Benchmark and methodology](../reference/benchmarks/disk-hnsw.md) · [Compare methods](support.md)
