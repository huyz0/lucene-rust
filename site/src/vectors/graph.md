# Extended HNSW

If a page about resetting a password is close to a page about restoring account access, a search could follow a link from one to the other. The harder problem is getting from an arbitrary starting page to that neighbourhood without visiting thousands of unrelated pages first.

**Hierarchical Navigable Small World (HNSW)** solves this by giving the search a few long hops before it explores local links. [Malkov and Yashunin introduced HNSW](https://arxiv.org/abs/1603.09320) in 2016. Lucene, Faiss and the extended engine all use this idea.

## How the graph grows

Each vector becomes a node on the bottom layer. A random choice promotes some nodes to higher layers. Fewer nodes survive at each level, so a link near the top can span a much larger part of the collection.

When the builder inserts a page, it searches the existing graph for neighbours. It keeps a limited set of links, favouring routes in different directions, and adds links back from neighbours. The mapping's `m` controls how many links the builder can keep. `ef_construction` controls how widely it looks for them. More links take space, while examining more possibilities costs indexing time.

## Follow a query

Suppose page G is the closest match. Start at A on the upper layer. D is closer to the query, so the search moves there. When no upper link improves the score, it drops to the same node on the next layer.

![A search moves from A to D on the upper layer, descends at D and follows E to the closest page G.](../img/hnsw-walk.svg)

At the base, the search keeps several promising nodes open. It can try E, discover G and still return to another route if needed. The blue arrows show one route through the graph. Grey links give the search alternatives.

The number of results you ask for (`k`) and the search effort (`ef_search`) serve different purposes. A search can explore a wide set of possibilities to return just two pages. A narrow search may discard E before discovering G.

## How the extended engine reduces reads

The extended writer builds a Lucene-style graph and stores a short [quantized code](codes.md) for each vector. During traversal the search can compare those codes instead of fetching every original vector. It then scores the finalists with the original vectors to put them in order. A better final score can fix a ranking error among the finalists, but it cannot discover a route the walk abandoned.

[Lucene HNSW](lucene.md) offers standard files and scalar encodings. The plugin's [Faiss HNSW](faiss-graph.md) keeps an in-memory graph with flat vectors. Choose extended HNSW when you want to test how much of the graph walk can use compressed data. If fetching the graph itself dominates, compare [Disk HNSW](disk.md).

## Tune the walk

Choose `rabitq`, `erq2` through `erq8`, or a [PQ4 profile](pq4.md) ([what each code is](support.md#search-codes)). In place of `quantizer` you can also give stock's `encoder` `pq` with `m` and a `code_size` from 1 to 8 ([Faiss-style PQ](pq4.md#faiss-style-pq-on-the-extended-engine)). Stock Faiss HNSW takes only 8-bit labels. The default is `erq2`. Use a fixed code here. Automatic selection depends on IVF cluster calibration and is rejected for graphs.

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

Send the [sample bulk body](start.md#load-the-sample-documents) to `/lab-graph/_bulk?refresh=true`. The search below should return `a` first and `c` second.

```http
GET /lab-graph/_search
{"size":2,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"method_parameters":{"ef_search":100}
}}}}
```

On a representative collection, compare two code widths at the same search depth. Measure how often an exact neighbour falls out of the candidate set. Reranking can only reorder the candidates that survived.

[Benchmark and methodology](../reference/benchmarks/hnsw-quantized.md) · [Compare methods](support.md)
