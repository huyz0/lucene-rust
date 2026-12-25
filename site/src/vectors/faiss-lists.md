# Faiss IVF

The [inverted file method](ivf.md#why-search-more-than-one-list) saves work by visiting a few groups of similar vectors. In the plugin's [Faiss IVF-Flat](https://github.com/facebookresearch/faiss/wiki/Faiss-indexes) implementation, *flat* means the search compares the original float vectors inside each selected list. A page can be missed because its list was skipped. There is no compressed shortlist to tune.

Like stock Faiss, this engine decodes each segment's lists into memory when the segment opens, so size the heap and native memory for the whole field. For lists that stay on disk, use [extended IVF](ivf.md#memory-and-disk).

Use this method when you want a baseline for list selection or already have Faiss mappings. If reading the full vectors is expensive, try [Faiss PQ with residual codes](faiss-pq.md) or compare [extended IVF](ivf.md#from-a-list-to-the-final-two-pages) at the same recall.

`nlist` is the number of lists each segment's vectors are split into; it defaults to 4 and accepts 1 through 20,000. `nprobes`, set in the query's `method_parameters`, is how many of those lists a query visits, one by default. With 1,000,000 vectors and `nlist` 1,000, each list holds about 1,000 vectors, so `nprobes` 16 compares the query with about 16,000 of them. With four lists, compare one, two and four probes. When increasing `nlist` on a larger field, retune the probe count. In the linked GloVe experiment with 512 lists, recall@10 rose from 0.50 at one probe to 0.99 at 64.

A direct mapping builds each segment locally and scans fewer than 16 vectors exactly. To keep list centres fixed across segments and indexes, [train a shared model](faiss-models.md). The extended engine's cluster size, code selection and adaptive recall settings do not apply here.

## Training and scanning efficiently

To assign vectors to lists, the writer needs to compare them with many centres. It groups up to 256 vectors into a matrix and scores the group against the centres together. This reuses the same data across many comparisons. During search the engine uses SIMD distance calculations and avoids updating the result heap for a candidate that cannot enter the current top results.

In the [GloVe codec benchmark](../reference/benchmarks/faiss.md), the matrix-based implementation cut the port's IVF-Flat build time from 26 seconds to 9.5 seconds. Python Faiss took 7.5 seconds. With 64 probes, the port reached 97.4% recall@10 in 990 µs, compared with 1,102 µs for Python Faiss. These timings cover the codec rather than the full OpenSearch request.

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
