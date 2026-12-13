# Faiss IVF

A segment assigns vectors to lists. At search time the query ranks list centroids and compares vectors in the selected lists. Within each list the vectors use flat storage. The approximation comes from the lists left unvisited.

`nlist` defaults to 4 and accepts 1 through 20,000. A query visits one list by default. With four lists, compare one, two and four probes. When increasing `nlist` on a larger field, retune the probe count. In the linked GloVe experiment with 512 lists, recall@10 rose from 0.50 at one probe to 0.99 at 64.

The plugin builds each segment locally without a model training request. Small segments below 16 vectors use exact scanning. The extended engine's cluster size, code selection and adaptive recall settings do not apply here.

## Try it

Create a fresh index on the [accelerated installation](../get-started.md).
```http
PUT /lab-faiss-lists
{
  "settings": {"index.knn":true,"index.engine.accelerated":true},
  "mappings":{"properties":{"emb":{
    "type":"knn_vector","dimension":3,
    "method":{"engine":"faiss","name":"ivf","space_type":"l2","parameters":{"nlist":4}}
  }}}
}
```

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-faiss-lists/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-faiss-lists/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"nprobes":2}
}}}}
```

On a larger field, compare the missed IDs at one probe with those at all lists. If an ID still disappears when every list is visited, check the filter and distance metric before increasing `nlist`.

[Benchmark and methodology](../reference/benchmarks/faiss.md) · [Compare methods](support.md)
