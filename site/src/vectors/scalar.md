# BBQ and optimized scalar codes

For an IVF cluster, subtract its centroid from each vector. The optimized scalar quantizer fits an interval to that vector's residual. A narrow interval improves precision near the centre but clips extremes. A wide one spends more levels on outliers.

| Code | Document bits per coordinate | Ideal 768D packed payload |
|---|---:|---:|
| `bbq` | 1 | 96 B |
| `osq2` | 2 | 192 B |
| `osq4` | 4 | 384 B |
| `osq7` | 7 | 672 B |

These are bit counts divided by eight. The actual layout can pad dimensions or lanes and records a lower and upper interval, a correction and a component sum. For example, a nominal one-bit code still needs these four 32-bit values. A 32-fold reduction in coordinate bits does not translate to a 32-fold reduction in the index.

BBQ uses a higher-precision query representation. The scorer combines packed comparisons with correction terms to estimate similarity. If the top candidates are nearly tied, a short code can move a true neighbour outside the shortlist. Compare a wider code before paying for more random reads.

[IVF benchmark](../reference/benchmarks/ivf.md) · [Implementation](https://github.com/huyz0/lucene-rust/blob/main/crates/lucene-vector-quant/src/osq.rs)
