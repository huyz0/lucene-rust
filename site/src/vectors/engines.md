# Choose an engine

Suppose you need the two pages closest to a search query. An exact search compares the query with every eligible page. On a large collection, you can save work by skipping most of those comparisons. The tradeoff is that you might skip a page you wanted.

**HNSW** follows links between nearby vectors. Each step reveals where to look next. **IVF** groups vectors into lists and picks several lists up front. **Disk HNSW** keeps the graph but changes how a search fetches the next group of neighbours when the graph is too large to keep hot in memory.

![Choose a graph or inverted lists based on the access pattern](../img/vector-choice.svg)

## Choose the files before tuning the search

In a `knn_vector` mapping, `engine` selects an implementation and `name` selects its search method. Two engines can both run HNSW and still write different files. If another node must open the shard, [check compatibility](../guides/vector-search.md#choose-an-engine-and-method) before comparing speed.

| Engine and method | What the query reads | When to start here |
|---|---|---|
| [Lucene HNSW](lucene.md) | Graph links and vectors or scalar codes in Lucene files | Another Lucene reader needs the segment, or you need byte or binary input. Check the encoding against the reader version. |
| [Faiss HNSW](faiss-graph.md) | An in-memory graph with full float vectors | You already use Faiss graph mappings and have room for the graph and vectors. |
| [Faiss IVF](faiss-lists.md) | Full vectors in the selected in-memory lists | You want to control the number of lists and isolate the effect of skipping lists. |
| [Extended HNSW](graph.md) | Short codes during the walk, original vectors for the finalists | The graph is hot but scoring scattered float vectors costs too much memory bandwidth. |
| [Extended Disk HNSW](disk.md) | Codes and upper layers, then records containing links and vectors | Your workload benefits from graph search but the lower layer has frequent page misses. Allow extra disk space. |
| [Extended IVF](ivf.md) | Contiguous runs of codes, then a shortlist of more precise vectors | You want fewer dependent reads, automatic code selection or separate control of rerank precision. |

The three extended methods take float input. For a fixed memory budget, compare [code sizes](codes.md) separately from graph links, list metadata and the copies kept for accurate scoring.

## Which methods run from disk

A method is disk-based when a query can be served with most of its files left on storage: it loads a small part at open and reads the rest by range, in few and predictable reads, through the operating system's page cache or the [demand pager](../guides/disk-based-search.md). Two extended methods are built that way. There is no separate "disk IVF" method: extended `ivf` is the disk-based IVF, in every mode.

| Engine and method | Held in memory | Read per query | Disk-based | How to enable |
|---|---|---|---|---|
| Lucene HNSW | Nothing pinned; files are memory-mapped | Graph links and vectors or scalar codes, one scattered read per visited node | No: works from disk, but each graph step can wait on a miss | `engine: lucene` |
| Faiss HNSW and IVF | The whole index, decoded into memory when the segment opens | Selected lists or graph nodes from memory; original vectors only when PQ candidates are rescored | No | `engine: faiss` |
| Extended HNSW | Nothing pinned; graph and codes are memory-mapped | Codes and links per visited node, then original vectors for the finalists | No: smaller than a float graph, but the walk is still scattered | `engine: extended`, `name: hnsw` |
| Extended Disk HNSW | Upper layers and their codes (`.dhm`) | Page-aligned records holding a node's vector and links (`.dhn`), fetched up to eight at a time | Yes | `engine: extended`, `name: disk_hnsw` |
| Extended IVF | Centroids and list metadata (`.ivm`) | One contiguous range per probed list (`.ivp`), prefetched together, then one range per reranked vector (`.ivv`) | Yes, in every mode | `engine: extended`, `name: ivf` |

For extended IVF, `"mode": "on_disk"` does not switch to another layout. It applies only with `quantizer: auto`, where it tells the writer that rerank reads are expensive so it [picks codes and probe depths for cold reads](auto.md#how-the-engine-compares-costs). The same files serve both modes. With `index.store.read_mode: page_cache_vectors`, the pager holds the vector files of every method (`.vec`, `.vex`, `.veq`, `.ivp`, `.ivv`, `.dhn`) within `indices.store.page_cache.size`, and leaves the rest of the shard on `mmap`. See [settings](../settings.md#memory-and-storage).

### Compared with stock OpenSearch

Stock k-NN has no disk layout for a graph or for lists. Its `faiss` engine loads each segment's index into native memory, and its `lucene` engine memory-maps the same Lucene files as above. Stock's `"mode": "on_disk"` is a compression setting: it keeps a quantized index in memory (32x by default for float) and rescores the candidates with full-precision vectors read from disk. On this node the `faiss` engine rejects `mode` and `compression_level`, so a mapping with `mode: on_disk` and no engine is served by the `lucene` engine with 1-bit scalar codes. That is the closest match to stock's behaviour and keeps the mapping portable. Choose extended IVF or Disk HNSW when the codes or graph themselves do not fit in memory.

## What the measurements tell us

The following experiments answer different questions. Each comparison uses its own dataset, search depth and timing method.

**Does the reader matter on identical Lucene files?** In the [Lucene-format graph benchmark](../reference/benchmarks/hnsw.md), Java Lucene 10.5 and the accelerated reader both recovered 95.3% of the exact top ten on GloVe at depth 320. Mean search time was 1,117 µs for Java and 786–818 µs for the accelerated reader. This comparison isolates search on a shared graph.

**What does compression buy over flat lists?** In the [Faiss comparison](../reference/benchmarks/faiss.md), the initial GloVe codec run with Faiss IVF-Flat in this port reached 97.5% recall with 64 probes in 1,111 µs. Python Faiss reached 97.5% in 993 µs. Extended IVF with four-bit scalar codes searched 128 lists and reranked 50 candidates, reaching 98.3% in 529 µs. It kept about 33 MB pinned versus 163 MB for the plugin's flat lists, with an additional 156 MB of vectors available for rescoring. These are single-thread measurements with different search budgets. A later run with [optimised distance kernels](faiss-lists.md) changed the timings for flat lists.

**What if most reads miss the cache?** The [disk simulation](disk.md#when-the-cache-changes-the-choice) shows where the graph layouts trade places as memory grows. For actual cold IVF timings see the [direct-read trials](results.md).

## What to hold constant

Keep the corpus, query vectors, similarity, live documents, filters and k identical. Tune each method to the same measured recall before comparing latency. Report steady-state throughput separately from first-touch latency. Include the bulk ingest, refresh and merge costs if the corpus changes regularly.

Use the [mapping builder](builder.md) for a starting configuration. Each child page uses the same field name and dimension so the query can be reused on a fresh index.
