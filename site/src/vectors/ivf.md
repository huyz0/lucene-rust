# Extended IVF

A text index can jump from a word to the documents containing it. A vector query has no exact word to look up, but it can find a group of similar vectors and read the documents assigned to that group. This is the **inverted file (IVF)** idea.

[Faiss traces its use of inverted files](https://faiss.ai/index.html) to [Sivic and Zisserman's 2003 work on video retrieval](https://www.robots.ox.ac.uk/~vgg/publications/2003/Sivic03/). They used a vocabulary of visual features to find matching video frames. Here the items are page embeddings, and each group has a representative vector called its **centroid**.

## Why search more than one list?

Imagine a query about account recovery near the boundary between two groups of pages. Its nearest centre is in group 1, but the single closest page, G, belongs to group 2. Searching just the first group misses it. Asking for two groups lets the engine consider G as well.

![The query selects lists 1 and 2, scans their codes and reranks the shortlist to return G and E. List 3 is skipped.](../img/ivf-probes.svg)

The number of lists the query visits is `nprobes`. With two probes in this example, the search can request both lists up front. A [graph search](graph.md#follow-a-query) discovers the next links as it goes. This difference matters when a trip to storage costs more than comparing many vectors in sequence.

## Building the lists

A simple way to build the index is to alternate between assigning vectors to their nearest centre and updating each centre from its members. This is **k-means**. Comparing every vector with thousands of centres on every round can make indexing expensive.

The [extended writer](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-ivf/src/kmeans.rs) starts with smaller problems. It splits large groups recursively until the lists are near the target size. An early split can send a page to the wrong side of a boundary, so the writer refines assignments against nearby groups and can finish with comparisons across all centres. When one input dominates a merge, the engine can reuse and rebalance its clusters.

## From a list to the final two pages

The plugin's [Faiss IVF](faiss-lists.md) compares full vectors inside each selected list. Extended IVF can scan a much smaller representation first. Follow the three files in the order a query uses them.

![The engine ranks centres from the metadata, scans codes in selected lists and reads rerank vectors for the finalists.](../img/vector-ivf.svg)

1. **Route the query.** The metadata (`.ivm`) describes the centres and where to find their lists.
2. **Scan candidate codes.** Each list in `.ivp` stores compact representations together. The scorer can compare many codes in one pass. It keeps a shortlist of the most promising pages.
3. **Rerank the shortlist.** For each finalist the search reads a more precise copy from `.ivv`. Some scorers can [skip reads using score margins](bounds.md). A candidate code and a rerank copy have [separate storage costs](capacity.md).

## Memory and disk

Extended IVF is disk-based in every configuration. When a segment opens, the engine reads only `.ivm`: the centroids and where each list starts. The codes in `.ivp` and the rerank vectors in `.ivv` stay on storage and are read by byte range. A query asks for all its probed lists together, so a cold query waits for about two rounds of reads, one for the lists and one for the shortlist, instead of one per step. The same files run from memory when the page cache holds them, so there is nothing to switch when a field outgrows memory.

In the [memory budget study](../reference/benchmarks/disk-hnsw.md#memory-as-a-share-of-the-index-and-blob-store-requests) on GloVe, IVF took 0.37 ms with everything in memory and stayed within 0.25 ms of that with only 5% of its files cached. Size the cache for each query's working set, the probed lists plus the reranked vectors (about 2 MB per query there), times the number of concurrent searches. Below that, prefetched pages are evicted before they are read. [Disk HNSW](disk.md) is the graph alternative for the same situation.

These stages explain two different misses. If group 2 was skipped, increase the number of probes. If G was scanned but ranked just outside the shortlist, try a more accurate code or a deeper rerank. Visiting every list still leaves that second source of error.

## Choose a starting configuration

`target_cluster_size` accepts 16 through 65,536, default 384. Larger clusters generally mean fewer distinct reads but more candidates per list. The default `quantizer` is `bbq`. Fixed codes include the PQ4 profiles and, in place of `quantizer`, stock's `encoder` `pq` with `m` and `code_size` ([Faiss-style PQ](pq4.md#faiss-style-pq-on-the-extended-engine)). The example opts into [automatic selection](auto.md). With `quantizer: auto` you can add `"mode":"on_disk"` alongside `type` on the field when rerank reads usually miss the cache: the writer then [favours codes that need fewer scattered reads](auto.md#how-the-engine-compares-costs). The mode changes that choice only, not the files or how they are read. With fixed codes omit mode.

Try the calibrated default first by removing `method_parameters` from the example query. Setting `nprobes` explicitly overrides automatic probe selection.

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
