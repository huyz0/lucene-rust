# Multi-vector and MaxSim

A single embedding summarises the document. A multi-vector field preserves a vector per token. For each query token MaxSim takes its best match among the document tokens, then sums the best scores. For example, two rows of similarities [0.7, 0.1] and [0.2, 0.8] give 0.7 + 0.8 = 1.5.

```json
{"properties":{"colbert":{"type":"multi_vector","dimension":3,"encoding":"float16","pooled":true}}}
```

```json
{"query":{"max_sim":{"colbert":{"query_vectors":[[1,0,0],[0,1,0]],"candidates":100}}}}
```

`float16` is the default. The other choices are `float` and `int8`. Pooling indexes a mean vector in a hidden graph so a query can shortlist documents. A strong token match may disappear in the mean. Compare with the same query without the candidate restriction. Measure recall separately for long documents and rare terms.

For a lexical first pass, compare the top BM25 window against pooled candidates. Holding the window fixed helps distinguish shortlist quality from the cost of scoring token pairs. See the [retrieval experiment](https://github.com/zeroio/lucene-rust/blob/main/scripts/bench-tensor-beir.py) and [hybrid retrieval](../guides/neural-and-sparse.md).
