# RaBitQ and Extended RaBitQ

A vector dominated by a few large coordinates can waste the available levels. A seeded orthogonal transform spreads that energy across coordinates. Rotating both operands preserves their inner product before quantization.

The `rabitq` mapping rotates input before the one-bit optimized scalar encoder. Extended RaBitQ (`erq2` through `erq8`) rotates the residual relative to a centroid and searches for a scaled, rounded vector whose direction closely matches it. The scorer combines a packed inner product with scale and norm information. Padding and these additional terms affect the physical size.

## Pick a width

Start at `erq2` for extended HNSW. Hold `ef_search` constant and try `erq4`. If recall improves, the estimate was affecting which nodes the graph explored. Repeat the sweep at equal recall to decide whether narrower codes justify a deeper walk. For IVF, hold the cluster probes constant and compare rerank counts instead.

Query preparation and rotation have a fixed cost. Tiny candidate sets may benefit little from a faster packed scan. Compare filtered and unfiltered queries separately.

[Quantized HNSW measurements](../reference/benchmarks/hnsw-quantized.md) · [Estimator and padding](https://github.com/huyz0/lucene-rust/blob/main/crates/lucene-vector-quant/src/rabitq.rs)
