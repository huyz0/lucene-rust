# Extended Disk HNSW

On a graph, finding the next page to visit depends on the links you just read. When those links and vectors live on different cold pages, one step can trigger several waits for storage. Disk HNSW changes what the engine can learn from each read.

The [DiskANN paper by Subramanya and colleagues](https://papers.nips.cc/paper/2019/hash/09853c7fb1d3f8ee67a61b6bf4a7f8e6-Abstract.html) showed how to search a graph efficiently from SSD. This implementation borrows its approach to grouping data and fetching several promising nodes together. The graph comes from the [HNSW builder](graph.md#how-the-graph-grows), so it retains the upper layers and the links between nodes.

## What fits in a read?

In [Lucene's layout](lucene.md) a node's links and its vector live in separate files. The [disk writer](https://github.com/zeroio/lucene-rust/tree/main/crates/lucene-disk-hnsw) adds fixed-size records. Each contains the document ID, original vector and base-layer neighbours. A record fits entirely inside a storage page. Several small records can share that page.

The writer numbers nodes in breadth-first order from the graph entry so that nearby steps have a better chance of hitting a page already in the cache. This extra layout duplicates vector data. Include both copies and space for merges when sizing disk.

## Follow a batch of reads

The engine loads the upper layers and their compact codes from `.dhm` at open. After descending those layers, it uses codes from `.dhc` to rank the next nodes to visit. Suppose D and E look most promising. The search can request both records from `.dhn` before waiting for either one.

![The search requests D and E together, scores their original vectors and uses the new links to consider F, G and H.](../img/disk-beam.svg)

This batch is called a **beam**. The plugin's [search path](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-search/src/vector_query/disk_hnsw_leaf.rs) requests up to eight nodes at a time. The storage layer can overlap the reads. As each record arrives, the search scores its vector at full precision and adds newly discovered neighbours to the candidates. It returns the best scores from the nodes it expanded, so this path needs no separate reranking pass.

A large `ef_search` lets the walk keep more candidates across batches. It does not set the batch width. A selective filter can also make scanning the eligible vectors cheaper than walking the graph.

## When the cache changes the choice

The [GloVe simulation](../reference/benchmarks/disk-hnsw.md) compared the same graph under different memory budgets. A round trip represented a missed read or a batch of prefetched ranges. The simulation charged 500 µs per round trip. For each layout it selected the fastest configuration reaching at least 85% recall@10. The table shows average round trips per query.

| Total budget | Disk HNSW | Lucene BBQ layout | Lucene with graph and codes pinned | Extended IVF |
|---|---:|---:|---:|---:|
| 16 MiB | 63.9 | 542 | Does not fit | 2.0 |
| 64 MiB | 60.5 | 48 | 1.0 | 1.7 |

At 16 MiB, grouping links and vectors saved many trips compared with the Lucene layout. At 64 MiB, keeping Lucene's graph and codes resident changed the outcome. Round trips explain only part of latency. At 64 MiB the pinned Lucene variant needed fewer trips than IVF, but its modelled query took 2.3 ms against 0.95 ms for IVF once CPU time was included. The methods reached different recalls above the cutoff. Repeat the comparison at your required recall on the actual device before choosing a layout.

## Configure the field

The default is `bbq`. All fixed [extended IVF codes](codes.md) are eligible, including PQ4 and the `encoder` `pq` with any `code_size` from 1 to 8 ([Faiss-style PQ](pq4.md#faiss-style-pq-on-the-extended-engine)). Do not specify `mode` or `auto`. The method itself selects the disk graph.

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
