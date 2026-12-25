# Glossary

Every term this handbook uses for something of its own, or uses in a narrower sense than Lucene and OpenSearch do, with an example and a link to where it is explained in full. Terms are grouped by topic, then alphabetical.

## The plugin and its paths

**Accelerated.** The plugin's own execution path: its writer, query phase, fetch and analysis. An index written by the accelerated engine has `index.engine.accelerated: true`; a search answered natively is counted in `accelerated_queries` in `GET /_plugins/accelerated/stats`. See [Operating it](reference/operations.md#vocabulary).

**Standard.** OpenSearch's own engine, when a whole index or node uses it. Example: a node with `indices.engine.accelerated.node_enabled: false` builds standard engines, counted as `engines.standard`.

**Fallback.** OpenSearch's path for one query or fetch that the accelerated path does not serve. The request still succeeds; only that piece runs in Java. Example: a `script_score` query falls back and is counted as `fallbacks.query_ScriptScoreQuery`. The reasons are listed in the [feature matrix](reference/feature-matrix.md#falls-back-and-why).

**Direct search.** Answering a plain search from the REST layer or the search action without OpenSearch's per-shard query and fetch machinery. A `GET /logs/_search` with a `match` query on a single-shard index is answered in one native call. See [Direct search](guides/direct-search.md).

**Query shape.** A query type together with the options that change how it runs: `terms` aggregation under `match_all`, sorted by count, is one shape; the same aggregation under a `range` filter is another. Benchmarks and `index.search.accelerated_shapes` work per shape.

**Native.** Run by the Rust library rather than in the JVM. "Runs natively" and "runs on the accelerated path" mean the same.

## Indexes and files

**Shard, segment.** A shard is one Lucene index; a segment is an immutable part of it written at a flush or a merge. A search reads every segment of the shard. Example: after three refreshes with new documents a shard has at least three segments until a merge combines them.

**Refresh, flush, commit.** A refresh makes buffered documents searchable by writing a segment; a flush or commit also makes it durable. By default OpenSearch refreshes every second, so a document is searchable up to one second after it is indexed. [Realtime search](guides/realtime.md) removes that wait.

**Doc values.** A per-field column store Lucene keeps for sorting, aggregations and scripts: for each document, its value. Example: sorting by `timestamp` reads the `timestamp` doc values. [Columnar doc values](guides/doc-values.md) is our encoding of them.

**Postings.** For each term, the list of documents containing it (and positions, for phrases). A `match` query on `error` reads the postings of `error`.

**Stored fields.** The per-document values returned in hits, mainly `_source`. Fetching ten hits reads ten documents' stored fields.

**Index format.** Which Lucene release's file layout segments are written in: `10.5` or `10.6`. A node running an older Lucene cannot open a newer format. Set with `index.codec.index_format`.

**Own format.** A file format only this plugin reads, such as page-aligned stored fields or adaptive doc values. A stock node cannot open a segment that uses one. Each setting that writes one says so.

**Partition.** A group of documents with the same value of `index.segment_partition.field`, kept in segments of its own. Example: with `region` as the field, documents with `region: eu` never share a segment with `region: us`. See [Partitions](guides/partitions.md).

**Hot row, hot tier.** A document id updated many times a second, and the small buffer that holds its latest version so only one version per refresh is indexed. See [Hot rows](guides/hot-rows.md).

**Realtime view.** A snapshot of documents still in the writer's memory that realtime searches read next to the segments. `index.search.realtime.max_staleness` says how old a view a search may reuse. See [Realtime search](guides/realtime.md).

## Memory and storage

**Page cache, demand pager.** The operating system keeps recently read file pages in memory (its page cache). The plugin's demand pager is its own bounded cache for shard files, used with `index.store.read_mode: page_cache`: it keeps at most `indices.store.page_cache.size` resident and evicts the least recently used pages. See [Disk-based text search](guides/disk-based-search.md).

**mmap.** Mapping a file into memory so reads become memory accesses and the operating system loads pages on first touch. Stock OpenSearch's default way to read shard files.

**Read advice.** A hint to the kernel about how a mapped file will be read (`normal`, `random`, `sequential`, `willneed`), which decides how far it reads ahead. Example: `random` on a vector file avoids reading 128 KiB to use 3 KiB. Set with `indices.store.mmap.read_advice`.

**Off-heap memory.** Memory the native library holds outside the Java heap, so the JVM's garbage collector and circuit breakers do not see it. Bounded by `indices.memory.off_heap.limit`.

**Data key, key provider.** In an encrypted index each file is encrypted with a data key; the key provider (for example AWS KMS) encrypts the data keys with your master key, so the master key never reaches the node. See [Plugin settings](settings.md#memory-and-storage).

## Vector search

**k-NN, `k`.** Finding the `k` vectors closest to a query vector. `"k": 10` asks for the ten nearest.

**Exact versus approximate search.** An exact search compares the query with every vector; an approximate one (HNSW, IVF) compares far fewer and can miss some true neighbours.

**Recall.** The share of the true `k` nearest neighbours an approximate search returns. Recall 0.95 at `k` 10 means 9.5 of the true ten on average. `index.knn.target_recall` tunes searches to a recall.

**HNSW.** A graph where each vector links to nearby vectors, with a few upper layers of long links. A search walks the links towards the query. `m` is the links per node, `ef_construction` how widely the builder looks for them, `ef_search` how many candidates a search keeps. See [Extended HNSW](vectors/graph.md).

**IVF, list, centroid, `nprobes`.** IVF groups vectors into lists of similar vectors; each list has a centre point, its centroid. A search compares the query with the centroids and opens the `nprobes` closest lists. See [Extended IVF](vectors/ivf.md).

**Disk-based.** A vector method that can answer a query with most of its files left on storage, in few and predictable reads. Extended IVF and Disk HNSW are; Lucene and Faiss HNSW are not. See [which methods run from disk](vectors/engines.md#which-methods-run-from-disk).

**Engine (`lucene`, `faiss`, `extended`).** In a vector mapping, the implementation and file format of the index: `lucene` writes Lucene HNSW files, `faiss` writes stock k-NN's Faiss files, `extended` adds our own disk-based and compressed methods. Not to be confused with the index engine (`index.engine.accelerated`), which writes the whole shard.

**Input type (`data_type`), space type (`space_type`).** What one coordinate is (`float`, `half_float`, `byte`, `binary`) and how two vectors are compared (`l2`, `cosinesimil`, `innerproduct`, `hamming`). Every value is explained in [Types, scores and support](vectors/support.md).

**Quantization, code, quantizer.** Replacing each vector with a smaller approximate copy, its code, that is faster to compare. `quantizer` names the method: `bbq` keeps one bit per coordinate, so a 768-dimension vector takes 112 bytes instead of 3,072. See [search codes](vectors/support.md#search-codes).

**Rerank, shortlist, rescore.** After scanning codes, the search keeps the best candidates (the shortlist) and scores them again with a precise copy to fix the order. `rescore.oversample_factor: 3` keeps three times `k` candidates for that step.

**Residual.** The difference between a vector and its list's centroid. IVF codes encode residuals, which are smaller and so lose less when compressed.

**Product quantization (PQ, PQ4).** Splitting a vector into groups of coordinates and replacing each group by the number of the closest of a small set of trained points. PQ4 uses 16 points (a 4-bit number) per group. See [PQ4](vectors/pq4.md).

**Rotation (RaBitQ).** Multiplying vectors by a fixed random rotation before compressing them, which spreads large coordinates over many and keeps distances unchanged. See [RaBitQ](vectors/rotation.md).

**Sparse vector, Seismic.** A vector stored as a map of a few weighted tokens, such as `{"reset": 1.2, "password": 0.9}`, produced by a sparse encoder model. Seismic stores their postings grouped by similar documents so a search can skip groups. See [Neural, sparse and hybrid search](guides/neural-and-sparse.md).

**Multi-vector, MaxSim.** A field holding one vector per token of a document (as ColBERT produces). A `max_sim` query scores a document by summing, for each query token, its best match among the document's tokens. See [Multi-vector and MaxSim](vectors/tokens.md).
