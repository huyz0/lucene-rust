# Fuse lexical and semantic results

A search for “wind generator repair” can find a manual with the exact phrase and miss another titled “Wind turbine service”. A dense search may find that second manual and also return general maintenance advice. If the two result lists make different mistakes, combining them can help.

**Hybrid search** runs several queries and brings their results into one ranking. The idea comes from combining independent rankings in information retrieval. The [OpenSearch hybrid pipeline](https://docs.opensearch.org/latest/vector-search/ai-search/hybrid-search/index/) supports two useful starting points. You can compare scores after putting them on a common scale, or use the positions of pages in each list.

## Combine scores when the gaps matter

Suppose page A scores 6 in a text search whose results range from 2 to 10. A score of 0.95 in the dense branch looks smaller, but it is close to the best score there. Adding the raw numbers would give the text score most of the influence simply because it uses a larger scale.

**Min-max normalisation** subtracts the lowest score in a list and divides by the gap between its highest and lowest scores. Apply it to each list separately, then take the mean for page A.

![Page A has text score 6 in a range of 2 to 10 and dense score 0.95 in a range of 0.50 to 1.00. Their normalised values of 0.50 and 0.90 combine to 0.70.](../img/flow-hybrid.svg)

These are example scores for a page in both lists. A new outlier can change the range and therefore the influence of the other hits. If the top few pages stay in roughly the same order while their scores vary greatly, try combining ranks instead.

## Combine ranks when the scales vary

[Reciprocal rank fusion (RRF)](https://cormack.uwaterloo.ca/cormack/cormacksigir09-rrf.pdf), described by Cormack, Clarke and Büttcher in 2009, rewards pages that rank highly in several lists. A result at position `r`, starting at 1, contributes `1 / (rank_constant + r)`. A missing result contributes nothing from that branch.

With the default constant of 60, a page ranked second in both lists gets `1/62 + 1/62 ≈ 0.0323`. A page ranked first in only one gets `1/61 ≈ 0.0164`. Agreement wins in this example. A smaller constant gives the earliest positions more influence.

## Try both pipelines on the same pages

Use a disposable index on a node with the [plugin installed](../get-started.md). These three-dimensional vectors are chosen by hand to make the two rankings disagree. The experiment tests the pipeline without a model server.

```http
PUT /passage-lab
{"settings":{"index.knn":true,"number_of_shards":1,"number_of_replicas":0},
 "mappings":{"properties":{"title":{"type":"text"},
 "emb":{"type":"knn_vector","dimension":3,"method":{"engine":"lucene","name":"hnsw","space_type":"l2"}}}}}
```

```http
POST /passage-lab/_bulk?refresh=true
{"index":{"_id":"A"}}
{"title":"Wind turbine service","emb":[1,0,0]}
{"index":{"_id":"B"}}
{"title":"Wind generator repair","emb":[0.8,0.2,0]}
{"index":{"_id":"C"}}
{"title":"Wind forecast for coastal stations","emb":[0,1,0]}

```

Keep the final newline and check that the bulk response has `errors: false`. A text match for “wind generator repair” favours B. The query vector `[1,0,0]` matches A exactly. The following pipeline gives both branches equal weight after normalisation.

```http
PUT /_search/pipeline/manual-fusion
{"phase_results_processors":[{"normalization-processor":{
  "normalization":{"technique":"min_max"},
  "combination":{"technique":"arithmetic_mean"}
}}]}
```

```http
GET /passage-lab/_search?search_pipeline=manual-fusion
{"size":3,"query":{"hybrid":{"queries":[
  {"match":{"title":"wind generator repair"}},
  {"knn":{"emb":{"vector":[1,0,0],"k":3}}}
]}}}
```

Check that all three IDs appear. Run each entry of `queries` as the entire `query` on its own, without the search pipeline, to see where each branch places A and B. Now create the rank-based pipeline and repeat the hybrid request with `search_pipeline=manual-rrf`.

```http
PUT /_search/pipeline/manual-rrf
{"phase_results_processors":[{"score-ranker-processor":{
  "combination":{"technique":"rrf","rank_constant":60}
}}]}
```

With the default text analyser and BM25 scoring, expect B, A, C for text. A and C both match only “wind”, and A has the shorter title. The vector distances put A, B, C in that order. Swapping first and second place gives A and B the same RRF score. Min-max can still separate them because it preserves the relative gaps. Check scores as well as order when two pages tie.

## How the plugin collects candidates

On an eligible shard the [accelerated collector](https://github.com/huyz0/lucene-rust/blob/main/crates/lucene-engine/src/reader_search.rs) works through a segment in windows of 4,096 document IDs. It keeps a separate list of competitive hits for each branch on each search slice. Before a window starts, each branch has a score threshold. A page reaches the collector when at least one branch beats its threshold. This limits collection work while keeping the rankings separate for the pipeline.

The plugin passes these lists to the [OpenSearch-side merger](https://github.com/huyz0/lucene-rust/blob/main/opensearch-plugin/src/main/java/org/lucenerust/opensearch/NativeHybrid.java). Joins under a hybrid query run in Java. A post-filter narrows the hits collected for return, while aggregations still see the matches before that post-filter.

## Decide whether the second branch earns its cost

Start with [dense retrieval](dense.md) alone, then compare it with text or [sparse retrieval](sparse.md) alone. Use the same access rules and judged queries for every run. If the right page appears in neither list, improve candidate retrieval first. If one branch finds it but fusion buries it, compare RRF with min-max and then try changing the weights.

Measure end-to-end latency with the real query encoder. The [timing comparison](../guides/neural-and-sparse.md#compare-quality-and-cost) separates supplied vectors from model-backed requests. The [pipeline cases](https://github.com/huyz0/lucene-rust/blob/main/scripts/check-hybrid.py) cover additional combinations, sorting and filters.

For a question-answering application, [rerank the fused results and assemble context](rag.md) before passing passages to the model.
