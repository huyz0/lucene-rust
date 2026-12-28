# Fuse lexical and semantic results

Hybrid queries, `min_max` normalisation with `arithmetic_mean`, and reciprocal rank fusion (`score-ranker-processor`, `rank_constant` default 60) work as in OpenSearch's neural-search pipelines. The plugin changes how candidates are collected, not what is fused.

## How the plugin collects candidates

On an eligible shard the [accelerated collector](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-engine/src/reader_search.rs) walks a segment in windows of 4,096 document IDs and keeps a separate list of competitive hits per branch and search slice. Each branch has a score threshold before a window starts, and a document reaches the collector only if some branch beats its threshold. That bounds collection work while the rankings stay separate for the pipeline.

The lists go to the [OpenSearch-side merger](https://github.com/zeroio/lucene-rust/blob/main/opensearch-plugin/src/main/java/org/lucenerust/opensearch/NativeHybrid.java). Joins under a hybrid query run in Java. A post-filter narrows the hits returned, while aggregations still see the matches before it.

## Cost

On 4,000 documents, a text plus supplied-vector hybrid ran in 3.7 ms against 6.6 ms for stock (min-max) and 3.65 ms against 6.3 ms (RRF); see the [timing table](../guides/neural-and-sparse.md#compare-quality-and-cost), which separates supplied vectors from model-backed queries. The pipeline cases that are checked (combinations, sorting, filters) are in [`check-hybrid.py`](https://github.com/zeroio/lucene-rust/blob/main/scripts/check-hybrid.py).
