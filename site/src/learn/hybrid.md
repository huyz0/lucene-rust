# Fuse lexical and semantic results

A search for a product code rewards an exact text match. A description of the same product in different words may be easier to find by meaning. A hybrid query brings both lists together, but a score of 1 in one list can mean something quite different in the other.

![Lexical and vector → Normalise → Combine](../img/flow-hybrid.svg)

BM25 scores and vector scores have different ranges. A hybrid search pipeline can normalise each result list before combining them. This example expects an index with `title` text and an `emb` vector of dimension three.

```http
PUT /_search/pipeline/manual-fusion
{"phase_results_processors":[{"normalization-processor":{
  "normalization":{"technique":"min_max"},
  "combination":{"technique":"arithmetic_mean"}
}}]}
```

```http
GET /passage-lab/_search?search_pipeline=manual-fusion
{"size":5,"query":{"hybrid":{"queries":[
  {"match":{"title":"river crossing"}},
  {"knn":{"emb":{"vector":[1,0,0],"k":20}}}
]}}}
```

For a subquery with scores from 2 to 10, min-max maps 6 to 0.5. If the same document has a normalised semantic score of 0.9, their equal-weight mean is 0.7. Adding a new extreme score can change other normalised values. Compare reciprocal rank fusion when rank order is more stable than magnitudes.

Keep authorisation consistent across both branches. Test each branch independently, then the combined result. Inspect the union before changing weights. A missing passage in both lists cannot be recovered by fusion. See the [pipeline cases](https://github.com/huyz0/lucene-rust/blob/main/scripts/check-hybrid.py).
