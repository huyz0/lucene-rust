# Vectors and sparse search

A faster search can simply be missing more neighbours. Choose an [engine](../guides/vector-search.md) or [sparse approach](../guides/neural-and-sparse.md), then compare latency at the same [recall](../vectors/tuning.md). Include build and refresh cost if you update the collection frequently.

## Graph indexes

| Report | What it measures |
|---|---|
| [HNSW](../reference/benchmarks/hnsw.md) | search and build against Lucene and hnswlib, including the filtered-search planner |
| [Quantized HNSW](../reference/benchmarks/hnsw-quantized.md) | HNSW walked on RaBitQ and Extended RaBitQ codes |
| [HNSW refresh time](../reference/benchmarks/hnsw-refresh.md) | how building the graph at add time shortens refresh |

## IVF and disk layouts

| Report | What it measures |
|---|---|
| [IVF](../reference/benchmarks/ivf.md) | recall, latency, build time and memory of IVF with its quantizers and Faiss-style PQ codes (4 against 8 bits), against HNSW and Faiss; partitions per tenant |
| [Disk HNSW](../reference/benchmarks/disk-hnsw.md) | recall, latency and I/O of the disk layouts under a memory budget |
| [Faiss-compatible indexes](../reference/benchmarks/faiss.md) | build cost and search latency at comparable recall for native Faiss, upstream Faiss and extended methods |

## Query features

| Report | What it measures |
|---|---|
| [Recall targeting](../reference/benchmarks/recall-target.md) | tuning search depth to a recall target from sampled queries |
| [Grouped k-NN](../reference/benchmarks/knn-grouped.md) | latency and results of `group_by` and `group_size` k-NN searches |

## Sparse

The [retrieval comparison](../guides/neural-and-sparse.md#compare-quality-and-cost) includes model inference and hybrid pipelines. The Seismic report isolates search after the sparse tokens are available.

| Report | What it measures |
|---|---|
| [Seismic sparse search](../reference/benchmarks/seismic.md) | single-thread latency of sparse approximate search |
