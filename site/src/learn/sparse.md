# Sparse scores and Seismic

A term filter asks whether a token is present. A sparse embedding also records how important each selected token is. Search can use the tokens shared by a query and a document to calculate their similarity.

![Query tokens → Cluster summaries → Forward vectors](../img/flow-sparse.svg)

A sparse vector stores token weights. If the query weights wind at 1.2 and turbine at 0.9, a document containing those tokens at 0.5 and 0.8 contributes 1.2 × 0.5 + 0.9 × 0.8 = 1.32 to the dot product before quantization. A missing token contributes zero.

Seismic groups a token's postings into clusters. A compact summary helps decide whether to visit a cluster. The forward index provides the stored token weights for visited documents. Seismic scores quantized document and query weights, so the observed score can differ from the floating-point example. The implementation reads cluster metadata in place and prefetches upcoming forward vectors. Skipping a cluster can cost recall.

## Compare with exact retrieval

Follow the [sparse mapping](../guides/neural-and-sparse.md#sparse-retrieval-and-seismic). Keep the token vocabulary and query weights fixed. Below the default threshold of one million documents per segment the ordinary path remains exact. Verify a clustered segment exists before attributing speed to pruning.

Vary `top_n` first to test query truncation. Increase `heap_factor` to skip less aggressively. Rebuilding with a larger `summary_prune_ratio` retains more of the summary. Measure common and rare tokens separately. The [200k benchmark](../reference/benchmarks/seismic.md) explicitly exercised a clustered segment and does not establish that defaults trigger clustering at 200k.
