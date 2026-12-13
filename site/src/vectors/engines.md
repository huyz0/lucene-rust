# Choose an engine

A graph search discovers its next read as it follows links. An inverted file (IVF) can choose whole lists of vectors up front. If each read involves a trip to disk, the order of those reads can matter as much as the number of vectors scored.

![Choose a graph or inverted lists based on the access pattern](../img/vector-choice.svg)

Start with the file compatibility requirement. If standard Lucene must open the index, choose [Lucene HNSW](lucene.md) and verify the specific encoding. If you need Faiss behaviour, compare [Faiss graph](faiss-graph.md) with [Faiss lists](faiss-lists.md).

For an accelerated-only workload, compare [compressed graph traversal](graph.md) against [IVF](ivf.md) on your filters. If the graph exceeds memory, benchmark [Disk HNSW](disk.md) with the actual cache budget. On high-latency storage, a handful of large cluster reads can cost less than a sequence of dependent graph reads.

## What to hold constant

Keep the corpus, query vectors, similarity, live documents, filters and k identical. Tune each method to the same measured recall before comparing latency. Report steady-state throughput separately from first-touch latency. Include the bulk ingest, refresh and merge costs if the corpus changes regularly.

Use the [mapping builder](builder.md) for a starting configuration. Each child page uses the same field name and dimension so the query can be reused on a fresh index.
