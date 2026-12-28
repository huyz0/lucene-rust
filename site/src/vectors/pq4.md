# PQ4 codebooks and profiles

**PQ4** is the `extended` engine's implementation of product quantization (PQ) with four-bit labels. Choose it as an alternative to [BBQ](scalar.md) when you want smaller vector codes in memory and on disk while keeping recall high and queries fast.

BBQ uses one bit per coordinate. Balanced PQ4 uses one four-bit label for six coordinates, or **0.67 bits per coordinate**. For a 768-dimensional vector, that shrinks the labels from 96 bytes to 64. This is what *sub-bit* means here. The vectors kept for reranking take up the same space with either code.

Our [in-memory IVF benchmark](#what-the-benchmark-found) used 16,384 vectors of 384 dimensions. Balanced PQ4 used 0.7 MB of pinned memory versus 1.3 MB for BBQ. When each reranked 128 candidates, both averaged **47 µs per query** and exceeded 96% recall@10. With automatic reranking, BBQ was faster.

## How six numbers become one label

The idea behind [product quantization](https://doi.org/10.1109/TPAMI.2010.57), described by Jégou, Douze and Schmid, is to learn common patterns in groups of coordinates. A four-bit label can identify one of 16 patterns.

Imagine looking at the first six coordinates of every vector in a collection of pages. Some sets of six numbers are close together. We can represent each such cluster by its centre. The writer keeps 16 of these representative patterns in a table called a **codebook**.

Suppose entry 5 is the closest pattern to the first six numbers of a new page. The writer stores the label `5` (binary `0101`). It then looks up the next six numbers in a **different** codebook, trained for that position. If the next label is `2`, both labels fit in one byte.

Each position can choose any of its 16 entries independently. Combining the choices gives a whole approximate vector. The set of possible combinations is the *product* in product quantization.

For a 768-dimensional embedding, balanced PQ4 makes 128 groups of six. The original 768 single-precision numbers take 3,072 bytes. The 128 labels take **64 bytes**. Follow those labels from the top row of the diagram to the query in the bottom row.

![Balanced PQ4 packs pairs of labels into bytes. A query scores each pattern once and adds the scores selected by the labels.](../img/vector-pq.svg)

## A query through the scorer

The query uses the same groups as the indexed vectors. For each position, the scorer compares the query's group with all 16 patterns once. It records squared distances for L2 or dot products for the other supported numeric spaces.

Our page starts with labels `5` and `2`. To score it, the search looks up entry `5` in the first row of the query table and entry `2` in the second, then continues through the remaining rows. Within the segment, every candidate reuses the same table. The search can rank pages without reconstructing 768 floats for each one.

The [PQ4 implementation](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-vector-quant/src/pq4.rs) keeps the table small by subtracting each row's minimum and rounding the differences to 16-bit integers with a common scale. It stores each entry as a high and a low byte and scans the codes once per byte table, then restores the scale and offsets. An earlier version rounded to a single byte. On fastText (300 dimensions, L2) that rounding error across 150 groups cut recall@10 at 100 reranks from 0.982 to 0.796. IVF arranges codes in blocks of 32 so SIMD instructions can score several candidates together on supported CPUs.

## How to keep the right neighbours

Two pages can receive the same label even though one is closer to the query. Rounding the score table introduces another small error. If a true neighbour slips from tenth place to twelfth, returning the first ten approximate matches loses it. Keeping twenty candidates and scoring them again with more precise vectors gives it another chance.

This second pass is called **reranking**. It can correct the order inside the shortlist. It cannot recover a page in an IVF list the search never visited, or a graph node the search never reached.

Three decisions affect how often the right pages survive.

- **Training data.** The writer takes up to 4,096 vectors spread across the supplied sample. This gives later rows a chance to contribute even when documents are sorted by tenant. For each group position, it uses k-means to alternate between assigning groups to nearby centres and updating those centres. With 16 or fewer training vectors, it fills the table directly from the available examples, repeating them as needed.
- **Group width.** Narrower groups give the same 16 patterns fewer numbers to approximate. This often improves the ranking, at the cost of more labels and lookups per candidate.
- **Search depth.** Compare results with [exact neighbours](tuning.md). If a missing page never reached the scan, try more IVF lists (`nprobes`) or a wider graph search (`ef_search`). If it was scanned but missed the shortlist, try reranking more candidates before rebuilding the index.

## Choose a profile

All three profiles use four bits per group. Only the balanced and compact profiles average less than one bit per coordinate for complete groups.

| Profile | Coordinates per group | Bits per coordinate | Groups at 768 dimensions | Packed bytes per vector |
|---|---:|---:|---:|---:|
| `pq4_quality` | 4 | 1 | 192 | 96 |
| `pq4` | 6 | 0.67 | 128 | 64 |
| `pq4_compact` | 8 | 0.5 | 96 | 48 |

The final group can be shorter. Round the number of groups up, then round the number of label pairs up to get whole bytes. For example, 129 groups need 65 bytes.

Set `method.parameters.quantizer` on an `extended` field using [IVF](ivf.md), [HNSW](graph.md) or [Disk HNSW](disk.md). [IVF auto](auto.md) can compare all three profiles, and PQ4 with two coordinates per group, with other codes when it writes a segment. Use the [mapping builder](builder.md) to try a fixed profile. Changing an existing field's profile requires reindexing.

## How PQ4 compares with Faiss PQ

Both learn representative patterns for groups of coordinates. The difference starts with who chooses the groups and trains the codebooks.

In [OpenSearch's stock Faiss encoder](https://docs.opensearch.org/latest/mappings/supported-field-types/knn-methods-engines/), you choose the number of groups (`m`) and bits per label (`code_size`) and train a model before indexing. The vector dimension must be divisible by `m`. With `extended`, you choose a profile or let IVF choose automatically. The writer learns codebooks for each field in each segment, so you can index directly without a separate training request.

For a 768-dimensional vector split into 128 groups, each group holds six coordinates. The label width determines how many patterns each group can represent.

| Implementation | Bits per label | Patterns per group | Code per vector |
|---|---:|---:|---:|
| Stock OpenSearch Faiss HNSW with PQ | 8 (required) | 256 | 128 bytes |
| Stock OpenSearch Faiss IVF with PQ | 4 (example) | 16 | 64 bytes |
| Extended HNSW, disk HNSW or IVF with balanced PQ4 | 4 | 16 | 64 bytes |
| Extended with `encoder` `pq` | 1 to 8 | 2 to 256 | m × code_size / 8 bytes |

Four-bit labels leave fewer patterns to choose from. Extended search uses the codes to select candidates, then scores the shortlist again with higher precision. Reranking can correct the order of those candidates, but it cannot recover a neighbour missing from the shortlist.

The accelerated plugin also lets you [configure Faiss PQ directly](faiss-pq.md). Direct mappings train per segment. A [shared Faiss model](faiss-models.md) trains once on a sample. Faiss IVF encodes differences from list centres, while extended PQ4 uses one set of patterns across lists and can participate in automatic selection. Even when the codes have the same length, each index needs its own codebooks and file format.

## Faiss-style PQ on the extended engine

An `extended` field also takes stock's encoder in place of `quantizer`, with every label width on all three methods:

```json
{ "type": "knn_vector", "dimension": 300,
  "method": { "name": "ivf", "engine": "extended",
    "parameters": { "encoder": { "name": "pq", "parameters": { "m": 150, "code_size": 4 } } } } }
```

`m` (default 1, at most 1,024) must divide the dimension. `code_size` takes 1 to 8 bits per label and defaults to 8. Unlike stock Faiss HNSW, `hnsw` and `disk_hnsw` accept every width. Each segment trains the codebooks as the profiles do, with no model, from up to 256 vectors per pattern. The codebooks are global, as in PQ4, so one query table serves every IVF list and the graph methods use the same codes. With `code_size` 4 the codes are PQ4 codes of `dimension / m` coordinates per group, scored by the SIMD kernel. Other widths use one table lookup per label.

On fastText (989,999 vectors of 300 dimensions, L2, calibrated probes, 100 reranks):

| Encoder | Bytes per vector | Recall@10 | Mean latency |
|---|---:|---:|---:|
| `m` 150, `code_size` 4 | 75 | 0.982 | 1,748 µs |
| `m` 75, `code_size` 8 | 75 | 0.983 | 6,107 µs |
| `m` 100, `code_size` 4 | 50 | 0.954 | 1,431 µs |
| `m` 50, `code_size` 8 | 50 | 0.961 | 4,053 µs |

At equal bytes, 4-bit labels came within 0.01 of 8-bit recall and searched 2.5 to 3.5 times faster. Prefer `code_size` 4 with the `m` your recall needs. Use 8 bits when the bytes per vector are fixed and must be as small as possible, or to match a Faiss configuration. On GloVe (100 dimensions) with calibrated reranking, 4-bit labels also won at 25 and 50 bytes: 0.970 at 347 µs against 0.959 at 1,490 µs for 25 bytes. With a fixed 100 reranks at 25 bytes, 8-bit labels recalled 0.935 against 0.913 but took five times as long. The fixed profiles put too many coordinates in each group there: `pq4` reached 0.73 where `m` 50 reached 0.97 with 500 reranks.

## What fits in memory and what stays on disk

The 64-byte example covers one candidate code. The codebooks are shared across vectors in the field and segment, including across IVF lists. At 768 dimensions their representative values occupy 16 × 768 × 4 bytes, or **48 KiB**. Many small segments repeat that cost. Also budget for IDs, IVF block padding or graph links, and the vectors used for reranking.

For example, extended IVF normally keeps a half-precision rerank copy. At 768 dimensions that adds **1,536 bytes per vector**. Switching from balanced to compact saves 16 bytes on the code while leaving those 1,536 bytes unchanged. If disk capacity is the constraint, compare [rerank encodings](codes.md#rerank-precision) in the [storage calculator](capacity.md). Test the effect on final scores separately.

## What the benchmark found

In [one in-memory IVF trial](https://github.com/zeroio/lucene-rust/blob/main/benchmarks/ivf/README.md#four-bit-product-quantization), 256 queries searched 16,384 vectors of **384 dimensions**. Each query visited 16 of 65 lists and reranked 128 candidates. Recall@10 is the average fraction of the ten exact neighbours returned.

| Code | Recall@10 | Mean latency | Pinned memory |
|---|---:|---:|---:|
| BBQ | 96.88% | 47 µs | 1.3 MB |
| PQ4 quality | 96.80% | 51 µs | 1.0 MB |
| PQ4 balanced | 96.29% | 47 µs | 0.7 MB |
| PQ4 compact | 94.45% | 44 µs | 0.6 MB |

For a 95% recall target, balanced used the least pinned memory among the runs that qualified. Compact saved another 0.1 MB but fell below the target. Every row used an additional 12.7 MB for reranking.

With automatic reranking, each code used its own calibrated budget. BBQ can also skip candidates using [score margins](bounds.md). BBQ then read 37 candidates on average and took 29 µs. Balanced PQ4 read 60 and took 34 µs. The two codes had tied at 47 µs with a fixed budget. Allowing the amount of work to vary changed the outcome.

On cold storage, a shorter code can still lead to a slower query if it takes more scattered reads to recover the same neighbours. Compare [cold reads at your target recall](results.md) before choosing a profile for disk.

## How this relates to NanoQuant

[NanoQuant](https://proceedings.mlr.press/v306/chong26a.html) also describes compression below one bit per value. It represents a language model's weight matrices with smaller binary factors and scales. PQ4 compresses indexed embeddings using shared patterns and labels. You can use PQ4 with embeddings from an unchanged model.
