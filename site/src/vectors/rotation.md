# RaBitQ and Extended RaBitQ

Some embeddings carry much of their information in a few large coordinates. A one-bit encoder gives a large value the same two choices as a small one. What if we could spread that information across more coordinates before rounding?

That is the idea behind the random rotation in [RaBitQ, introduced by Gao and Long](https://arxiv.org/abs/2405.12497). The plugin's `rabitq` option combines this rotation with [Lucene-style BBQ](scalar.md). For two or more bits, the `erq` options use the multi-bit algorithm from the [Extended RaBitQ paper](https://arxiv.org/abs/2409.09913).

## What a rotation buys you

Picture an arrow pointing along one axis. Its coordinates might be (1, 0). Turn the axes by 45 degrees and both coordinates now have a magnitude of about 0.71. The arrow has the same length. Turn the axes for a second arrow in exactly the same way and the angle between them stays the same too.

The [rotation in this engine](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-vector-quant/src/rotation.rs) mixes coordinates with a seeded, randomised Hadamard transform. The seed lets the writer and searcher repeat the same transformation for documents, queries and cluster centres. Before rounding, distances and dot products are preserved. After rounding, spreading the information can reduce the effect of a single poorly represented coordinate.

For `rabitq`, the encoder pads with zeros to the next multiple of 64 coordinates, rotates, then applies BBQ. A 768-dimensional code still takes 96 bytes plus 16 bytes of corrections. Rotation adds computation, which can matter when a selective filter leaves only a few candidates.

## Extended RaBitQ

One bit can distinguish two levels. Two bits give four levels, but we still have to decide how far apart to put them. Extended RaBitQ looks for a spacing that keeps the encoded vector pointing in nearly the same direction as the original.

For IVF, the writer starts with the difference between the document and its cluster centre. It rotates this difference, tries several scales and rounds the coordinates at each scale. With `erq2`, for example, the four possible centred values are −1.5, −0.5, 0.5 and 1.5. The writer keeps the candidate with the closest direction among those it tries. At five bits and above it narrows the search for a scale to reduce indexing work.

The scorer needs the length as well as the direction. Each code carries three numbers used to restore scale, account for the shift to unsigned integers and correct the score for the distance metric. These add 12 bytes per vector.

## Pick a width

The [multi-bit scorer](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-vector-quant/src/rabitq.rs) pads dimensions above 32 to a multiple of 32. Smaller dimensions round up to a power of two, with a minimum of eight.

| Mapping | How the search scores it | Bytes at 768 dimensions, including corrections |
|---|---|---:|
| `erq2`, `erq3`, `erq4` | A six-bit query and one lookup pass per bit plane | 204, 300, 396 |
| `erq5`, `erq6` | The same lookup path with additional passes | 492, 588 |
| `erq7`, `erq8` | An eight-bit query and a byte dot product | 780 each |

A bit plane stores the same bit position from every coordinate together. With two bits, for instance, the search can add up contributions from the high bits, double that sum, then add the low-bit contributions. IVF batches these lookups across 32 vectors so SIMD instructions can work on many candidates at once.

## Does the extra precision improve recall?

In a [GloVe-100 experiment](../reference/benchmarks/hnsw-quantized.md#every-quantizer-on-one-graph), the benchmark walked the same graph with a search depth of 320. It measured the fraction of the exact top ten recovered before and after rescoring candidates with the original floats.

| Code | Bytes at 100 dimensions | Before reranking | After reranking |
|---|---:|---:|---:|
| BBQ | 32 | 32.4% | 87.3% |
| `rabitq` | 32 | 37.4% | 90.1% |
| `erq2` | 44 | 62.9% | 94.7% |
| `erq3` | 60 | 77.8% | 95.2% |
| `erq4` | 76 | 85.5% | 95.2% |

Rotation helped at the same code size in this run. Moving from three bits to four improved the initial ranking but left final recall unchanged at the precision shown. Reranking had already repaired many of the ordering errors. BBQ here is a benchmark baseline. The [extended HNSW mapping](graph.md) starts at `erq2` and accepts `rabitq` for one bit.

On a graph, hold `ef_search` steady while you compare widths. Then adjust depth to meet the same recall and compare latency. On IVF, hold the number of lists steady first. [IVF Auto](auto.md) considers `erq2`, `erq3` and `erq4` from this family. Choose a fixed code to test the other widths.
