# Vector search

We implement three vector search engines. You can choose one for each field based on which systems need to read the index and how much of it you can keep in memory.

- **`lucene`** provides core Lucene vector search and uses Lucene's file formats.
- **`faiss`** reads and writes the same vector files as stock OpenSearch for supported Faiss indexes.
- **`extended`** adds disk-based search and more ways to compress vectors when your collection outgrows memory.

[Try three documents](../vectors/start.md) to check the result by hand. If you already have embeddings, [check the field type and distance metric](../vectors/support.md) before you [build a mapping](../vectors/builder.md).

## Choose an engine and method

The **engine** selects the implementation and file format. The **method** determines how a query finds candidates. HNSW follows links between nearby vectors. IVF groups vectors into lists and searches the lists closest to the query. Both save comparisons over an exact scan and can miss neighbours.

Start with the file format you need, then [compare how each method reads the index](../vectors/engines.md).

| Engine | Method | Use it when | Memory and disk |
|---|---|---|---|
| `lucene` | `hnsw`, optionally with `encoder: sq` or `compression_level` | You need core Lucene vector support and files that Lucene can read and write | Graph and vectors are memory-mapped |
| `faiss` | `hnsw` | The mapping names no engine, or you moved from stock's `faiss` engine and want its `HNSW<m>` behaviour and defaults | In-memory graph with flat vectors or PQ codes, plus raw vectors |
| `faiss` | `ivf` | You want Faiss lists built per segment | In-memory lists of float vectors or residual PQ codes, plus the raw vectors |
| `extended` | `ivf` | You want list search that works from memory or from disk with the same files | Disk-based: only centroids are loaded; each probed list and each rerank vector is a range read through the page cache. Rerank vectors are a second copy |
| `extended` | `hnsw` | You want a graph but a smaller memory footprint through compact codes | Graph walked on quantized codes, candidates reranked on the full vectors |
| `extended` | `disk_hnsw` | The graph must run from disk or, in the library, a cached object store | Page-aligned graph records plus a second copy of the vectors |

Our `extended` engine adds two disk-based methods: [disk HNSW](../vectors/disk.md) and [IVF](../vectors/ivf.md). There is no separate "disk IVF" method: extended `ivf` always reads its lists and rerank vectors by range, so it runs from memory or from disk without a setting. [Which methods are disk-based](../vectors/engines.md#which-methods-run-from-disk) compares every method with stock. All three extended methods can score candidates using [PQ4](../vectors/pq4.md), which compresses groups of coordinates into four-bit labels. For IVF, [automatic selection](../vectors/auto.md) can choose a code per segment and account for the cost of disk reads with `mode: on_disk`.

Choose `engine: extended` explicitly on a float field and enable both `index.engine.accelerated: true` and `index.knn: true`. Only automatic IVF accepts `mode` on this engine, and there it tunes the code choice for cold reads rather than changing the layout. [Estimate storage](../vectors/capacity.md) and [test recall](../vectors/tuning.md) with [your filters](../vectors/workloads.md) before choosing a compression profile.

## How accelerated-search exposes the three engines

With `accelerated-search` installed, you can map a `knn_vector` field and send a `knn` query without installing the separate OpenSearch k-NN plugin (`opensearch-knn`). The plugin provides the k-NN mapping, query, settings and management APIs. Its Java layer connects those APIs to native indexing and search.

We ported k-NN for speed and to give applications access to new search methods through the same OpenSearch API. For example, a graph that fits in memory today may need to run from disk as your collection grows. The stock plugin controls which engines and parameters a mapping accepts. Supporting our disk graph through that plugin would require changing it or maintaining a fork. With `accelerated-search`, you can build a new index with `extended` and `disk_hnsw` and keep sending the same `knn` query.

If your distribution bundles `opensearch-knn`, [check the installation and migration requirements](native-ports.md) first. When both plugins are present, the stock plugin keeps the mapping and query. **The accelerated plugin does not support `nmslib`.**

## The faiss engine

Choose `faiss` when a stock OpenSearch node and an accelerated node need to open the same vector files. The plugin implements [HNSW](../vectors/faiss-graph.md) and [IVF](../vectors/faiss-lists.md) natively, without loading the Faiss library.

For supported fields, the accelerated node reads the per-field `.faiss` files that stock k-NN writes and uses the same layout by default (`.faissc` for compound segments). A stock replica can therefore open a segment written by an accelerated node. [Check the other settings and mappings](stock-compatibility.md#faiss-across-node-types) before moving the shard. A stock node must understand those too.

Setting `plugins.accelerated.knn.faiss.stock_layout: false` on a node selects Lucene's sandbox layout (`.faissm` and `.faissd`) for new writes. The accelerated reader supports both layouts. Switching back to the default leaves existing sandbox files in place until a merge rewrites them.

Both methods default to `flat`. To compress candidate vectors, [set the Faiss PQ encoder in the mapping](../vectors/faiss-pq.md). HNSW accepts eight-bit labels and IVF accepts one to eight bits. A direct mapping trains each segment independently. To reuse the same codebooks across indexes, [train once and map by `model_id`](../vectors/faiss-models.md).

As in stock, it is the default. A mapping that names no engine gets `faiss` (`hnsw`, or `ivf` if the mapping asks for it) in an index with `index.engine.accelerated: true`. The mapping gets `lucene` instead if the faiss engine can't serve it, or if the index is not on the accelerated engine. It can't serve byte, binary or half-float vectors, `mode`, `compression_level`, or unsupported space types and encoders. Name `engine: lucene` to get the Lucene HNSW format. A mapping that is already stored keeps its engine.

```json
PUT /docs
{
  "settings": { "index.knn": true, "index.engine.accelerated": true },
  "mappings": { "properties": { "emb": {
    "type": "knn_vector", "dimension": 768,
    "method": { "name": "hnsw", "engine": "faiss", "space_type": "l2",
      "parameters": { "m": 16, "ef_construction": 100 } }
  } } }
}
```

- `hnsw` takes `m` (default 16) and `ef_construction` (default 100) and builds `HNSW<m>` for each segment. `ivf` takes `nlist` (default 4, as stock; a mapping above 20000 is refused, as in stock) and by default builds `IVF<nlist>,Flat` for each segment, so it needs no training request and no model. Flat search scans segments with fewer than 16 vectors exactly. PQ also requires enough vectors to train its codebooks.
- `ef_search` and `nprobes` are query parameters: `method_parameters` in the `knn` query, or `index.knn.algo_param.ef_search` for the default. A query without `nprobes` scans one list, which is Faiss's default. A mapping that sets either is refused.
- Defaults are stock's, from k-NN 3.9: `space_type` `l2`, `hnsw` `m` 16, `ef_construction` 100, `ef_search` 100, `ivf` `nlist` 4, `nprobes` 1, encoder `flat`. They are kept even where recall is poor. `ivf` with the default `nprobes` of 1 scans one list and reached 0.50 recall@10 on glove100 at `nlist` 512, against 0.92 at `nprobes` 16 and 0.99 at 64. To reach your recall target, pass a larger `nprobes` in the query's `method_parameters`, and set a larger `nlist` in the mapping for a big field. The measurements are in the [faiss report](../reference/benchmarks/faiss.md).
- Scores equal the `lucene` engine's for the same space type. Filters and deleted documents are applied during the search; a filter that passes few documents is answered by an exact scan.
- Unsupported options include the Faiss `sq` encoder, `mode`, `compression_level`, byte, binary and half-float vectors, trained models and `target_recall` (which tunes this node's own indexes).
- A merge builds the index again over the merged vectors, so merges of a large `faiss` field take longer than the `lucene` engine's, which reuses its graph.

## IVF

```json
PUT /docs
{
  "settings": { "index.knn": true, "index.engine.accelerated": true },
  "mappings": { "properties": { "emb": {
    "type": "knn_vector", "dimension": 768,
    "method": { "name": "ivf", "engine": "extended", "space_type": "innerproduct",
      "parameters": { "target_cluster_size": 384, "quantizer": "bbq", "rerank_encoding": "half_float" } }
  } } }
}
```

IVF needs no training step: clusters are built at flush and reused by merges, so there is no model to
create or retire. Parameters:

| Parameter | Default | Meaning |
|---|---|---|
| `target_cluster_size` | `384` (16 to 65,536) | Vectors per cluster (a *cluster*, or list, is a group of nearby vectors stored together, with its centre point used to decide which lists a query opens). Larger clusters mean fewer, longer reads. |
| `quantizer` | `bbq` | The compressed code scanned to rank candidates before reranking: `bbq` (1 bit per coordinate), `osq2`, `osq4`, `osq7` (2, 4, 7 bits), `rabitq` (rotated, 1 bit), `erq2` to `erq8` (rotated, 2 to 8 bits), `pq4_quality`, `pq4`, `pq4_compact` (one 4-bit label per 4, 6 or 8 coordinates), or `auto`, which compares candidates on a sample of each segment. What each code is and its size: [search codes](../vectors/support.md#search-codes). |
| `encoder` | none | Stock's `{"name": "pq", "parameters": {"m": M, "code_size": B}}` in place of `quantizer`: Faiss-style product codes, `m` dividing the dimension, 1 to 8 bits per label. Also on `hnsw` and `disk_hnsw`. See [Faiss-style PQ](../vectors/pq4.md#faiss-style-pq-on-the-extended-engine). |
| `rerank_encoding` | `half_float` | How the copy used for reranking (scoring the shortlist precisely) is stored: `float` (32-bit), `half_float` (16-bit), `bfloat16` (16-bit with float's range) or `int8` (8-bit difference from the list centre). `half_float` measured no recall loss against `float` and about a quarter less disk. [Details](../vectors/support.md#reranking-copy-rerank_encoding). |

Search with `method_parameters.nprobes` (clusters visited). Leave it out to use the calibrated
default, or set `index.knn.target_recall` to let the shard choose it ([below](#target-a-recall)).

```json
{ "query": { "knn": { "emb": { "vector": [0.1, 0.2], "k": 10,
    "method_parameters": { "nprobes": 64 },
    "rescore": { "oversample_factor": 3.0 } } } } }
```

Measured on GloVe-100 (390,000 vectors, 4 vCPU, one thread, recall at 10; full tables in the
[IVF report](../reference/benchmarks/ivf.md)): IVF with 2-bit codes reached 0.951 recall at 213 µs
and built in 5.4 s. On one segment, HNSW at `ef` 100 reached 0.889 at 997 µs after a 174 s build,
and IVF reached 0.947 at 222 µs after 5.8 s. The price is disk: the rerank copy of the vectors is
stored next to the stock vectors, so the IVF index took 331 MB (253 MB with `half_float`) against
175 MB for HNSW.

## Choosing a PQ4 profile

[Product quantization (PQ)](../vectors/pq4.md) replaces each group of coordinates with a label. PQ4 uses four bits per label. Balanced PQ4 groups six coordinates together, so its candidate code averages about 0.67 bits per coordinate.

On an accelerated index set `method.parameters.quantizer` on an `extended`
field. Use `ivf` for local or disk-backed IVF. The same three profiles work
with `hnsw` and `disk_hnsw`. Upgrade all readers before creating fields
with these codes. Reindex to change profiles.

| Profile | Dimensions per four-bit code | Bytes per 768-dimensional vector |
|---|---:|---:|
| `pq4_quality` | 4 | 96 |
| `pq4` | 6 | 64 |
| `pq4_compact` | 8 | 48 |

Each segment trains codebooks on up to 4,096 sampled vectors. These sizes
exclude the codebooks (64 bytes per dimension), IVF block padding, graph,
IDs and rerank vectors. With disk-backed IVF, choose `rerank_encoding`
separately. For example, try `{"quantizer":"pq4","rerank_encoding":"half_float"}`
in the IVF parameters. Measure recall and reads on your workload. Compact
codes can require more candidates and more disk reads.

### Faiss-style PQ codes

The fixed profiles choose the group width for you. To choose it yourself, give
stock's encoder in place of `quantizer` on `ivf`, `hnsw` or `disk_hnsw`:
`"encoder": {"name": "pq", "parameters": {"m": 150, "code_size": 4}}`. `m`
must divide the dimension and `code_size` takes 1 to 8 bits. Prefer 4 bits
and raise `m` until recall is met: on fastText at 75 bytes per vector,
`m` 150 with 4 bits reached 0.982 recall@10 at 1.7 ms where `m` 75 with 8 bits
reached 0.983 at 6.1 ms. Use 8 bits only when the bytes per vector are fixed
and must be as small as possible, or to match a Faiss configuration. See
[Faiss-style PQ on the extended engine](../vectors/pq4.md#faiss-style-pq-on-the-extended-engine).

### Automatic IVF selection

Set `"quantizer": "auto"` to include all three PQ4 profiles automatically,
including on disk-backed IVF. Each flush or merge compares nine candidates,
the three profiles and PQ4 with two coordinates per group among them,
for fields with at least 10,000 vectors in that segment. Smaller fields
use `erq2`. The writer tests the same 128 sampled queries for each candidate,
then minimizes estimated scan and rerank cost among candidates meeting
the calibration goal. Scan bytes are weighted by how fast each code is
scored, so 8-bit product codes, about three times slower per byte, are
not candidates ([cost model](../vectors/auto.md#how-the-engine-compares-costs)). If none qualifies, the highest sampled recall wins.
The estimate does not guarantee recall or latency on your own queries.

Set `mode` on the field alongside `method`. Omit it or choose `in_memory` for
the existing policy (95% calibration target, 4 KiB minimum cost per rerank).
Choose `on_disk` when random reads of rerank vectors are expensive.

```json
{
  "type": "knn_vector",
  "dimension": 768,
  "mode": "on_disk",
  "method": { "engine": "extended", "name": "ivf", "parameters": { "quantizer": "auto" } }
}
```

Disk auto charges at least 16 KiB per rerank in the cost estimate and aims
for 97% sampled recall. When it reaches that target it tries one quarter
fewer probes, retaining the reduction only at 95% sampled recall or better.
It can scan more postings and use more space. Both modes consider the same
PQ4 profiles. The mode tunes writes and leaves the cache and vector encoding
alone: the files are read by range in both modes. Explicit query depths still apply. Upgrade all writers before using
the new mode.

Upgrade all readers before allowing an `auto` writer to flush or merge.
Existing segments keep their codes until rewritten. Comparing more candidates
costs build time. Use an explicit quantizer to pin the format or keep a
predictable build cost. HNSW and disk HNSW require explicit PQ4 selection.

## HNSW on quantized codes

`"name": "hnsw", "engine": "extended"` takes `m` (default 16), `ef_construction` (default 100) and
`quantizer` (`rabitq`, `erq2` to `erq8` or a PQ4 profile, default `erq2`), or `encoder` `pq` in its place. `ef_search` is set in the query, not the
mapping. See the [quantized HNSW report](../reference/benchmarks/hnsw-quantized.md).

## Disk HNSW

`"name": "disk_hnsw", "engine": "extended"` takes the same `m` and `ef_construction`, and a
`quantizer` from the IVF list except `auto` (default `bbq`), or `encoder` `pq`. The graph and its vectors are laid out in
page-aligned records so a search reads far fewer pages than a plain graph. It costs a second copy of
the vectors on disk. Pair it with `index.store.read_mode: page_cache` to bound resident memory
([Storage and encryption](../reference/pluggable-storage.md)). In the [disk HNSW report](../reference/benchmarks/disk-hnsw.md),
under an 8 MiB budget on GloVe-100 with 500 µs reads, IVF needed 2 round trips (1.1 ms) where stock's
quantized HNSW needed 637 (321 ms), so for storage that is not local, prefer IVF.

## Filtering and partitions

A filter on a `knn` query is applied during the search, not after it. A cost-based planner chooses
between an exact scan of the filtered documents and a graph or cluster search, so a selective filter
does not cost recall. With a [partitioned index](partitions.md) sorted by tenant, set
`index.knn.ivf.partition_min_vectors` so each tenant's vectors are clustered on their own: on 8
million vectors with 20,000 as the threshold, tenants of 400,000 and 1.5 million vectors searched
about 4 and 1.5 times faster at the same or higher recall, while unfiltered searches took 2.3 times
as long. It is fixed at creation and applies only to `ivf` fields of a sorted index.

## Target a recall

`index.knn.target_recall` (a value in `(0, 1]`, default `0` = off, dynamic) makes each shard tune a
field's search depth (HNSW candidates, IVF probes and rerank depth) to the shallowest that reaches
the target, by checking sampled queries against an exact scan on a thread of their own. On GloVe-100 a
0.95 target ran IVF 1.9 times faster than its calibrated default, and HNSW needed twice the default
candidates to reach it. Every target was met on held-out queries.

- A query that sets `ef_search` or `nprobes` is never tuned.
- The checks scan every vector of the field (about 20 ms for 390,000 vectors), so they are capped:
  `index.knn.target_recall_sample_rate` (default `0.01`) and `index.knn.target_recall_check_budget`
  (default `0.05` of the searches' time). On a large shard the budget decides how often one runs.
- Read what each tuner measured under `knn_recall` in `GET /_plugins/accelerated/stats`.
- It is useful when you know the recall you need and want the lowest latency at it. When you tune by
  hand, set `nprobes` or `ef_search` instead.

## Group results

`group_by` (a keyword or number field with doc values) and `group_size` on a `knn` query return the
best `group_size` documents of each of the best `k` groups, which is what a document-chunk index
wants: with one document per chunk of a PDF and `group_by: "file_id"`, `k: 5, group_size: 2` returns
the two best chunks of each of the five best files.

```json
{ "query": { "knn": { "emb": { "vector": [0.1, 0.2], "k": 5, "group_by": "file_id", "group_size": 2 } } } }
```
 Compared with a collapsed search or an oversampled search grouped by the client, it finds all
`k` groups at higher recall; see the [grouped k-NN report](../reference/benchmarks/knn-grouped.md).

## Multi-vector (late interaction)

A `multi_vector` field holds a document's token vectors, such as ColBERT's. The `max_sim` query scores
each document by the sum, over query tokens, of the best match among the document's tokens.

```json
"colbert": { "type": "multi_vector", "dimension": 96, "encoding": "float16", "pooled": true }
```

`encoding` is how each token vector is stored: `float16` (default, 2 bytes per coordinate, values within ±65,504), `float` (4 bytes, exact) or `int8` (1 byte per coordinate plus one scale per token, each coordinate rounded to a multiple of that scale). With `pooled: true` each document's mean token
is also indexed in a hidden HNSW field, so `max_sim`'s `candidates` can select the nearest documents
first instead of scoring every document. `query_vectors`, `filter` and `boost` work as in a `knn`
query.

## Realtime and replication

With [realtime search](realtime.md) a vector written after the last refresh is found by `hnsw`,
`ivf` and `hnsw` over codes. On GloVe-100, a write became visible after 4 to 5 ms instead of about
540 ms with a 1 s refresh, at the same indexing CPU and 0.1 to 0.7 ms more per search.
A cross-cluster replication follower can follow `lucene`-engine fields unchanged.
To follow `extended` fields with stock CCR, [enable accelerated writes on the follower](native-ports.md#cross-cluster-replication).
