# Sparse search and token weights

A page about wind forecasts and a page about servicing turbines both contain “wind”. For a maintenance query, matching “turbine” as well can make the second page much more useful. Sparse retrieval gives the search a way to express how much each token matters.

The idea of representing documents and queries as weighted terms goes back to work such as [Salton, Wong and Yang's vector space model](https://doi.org/10.1145/361219.361220) in 1975. A modern learned sparse model such as [SPLADE](https://arxiv.org/abs/2107.05720) can also assign weight to related words absent from the text. A query for “wind generator” might therefore include the token “turbine”.

## What makes a vector sparse?

Imagine a coordinate for every token in a vocabulary of 30,000. If a page has only 64 nonzero weights, you can store 64 token and weight pairs and treat the other entries as zero. A [dense embedding](dense.md) instead uses a fixed set of numerical features shared by every page. Its coordinates generally have no individual word labels.

Sparse search can use a familiar text index structure. For each token, keep a list of the documents that have a weight for it. Each entry is a **posting**. A query can go straight to the lists for its tokens, leaving all other lists untouched.

## Calculate one score

Suppose a query gives “wind” a weight of 1.2 and “turbine” a weight of 0.9. For each shared token, multiply the query weight by the page weight. Add the products to get the **dot product**. Follow page A through both lists.

![Page A contributes 0.60 from wind and 0.72 from turbine. Its total 1.32 beats B at 0.96 and C at 0.63.](../img/flow-sparse.svg)

Page B has the highest weight for “wind”, but page A wins because both tokens contribute. A page containing only “generator” would have no overlap with this particular query vector. Whether that page matches depends on which tokens the model or analyser supplied.

## Try it without a model

Use an [installed plugin](../get-started.md) and a disposable index. Supplying the weights directly makes the retrieval step easy to check before adding inference.

```http
PUT /sparse-lab
{"settings":{"number_of_shards":1,"number_of_replicas":0},
 "mappings":{"properties":{"terms":{"type":"rank_features"}}}}
```

```http
POST /sparse-lab/_bulk?refresh=true
{"index":{"_id":"A"}}
{"terms":{"wind":0.5,"turbine":0.8}}
{"index":{"_id":"B"}}
{"terms":{"wind":0.8}}
{"index":{"_id":"C"}}
{"terms":{"turbine":0.7}}

```

Keep the final newline in the bulk body and check that `errors` is false.

```http
GET /sparse-lab/_search
{"size":3,"query":{"neural_sparse":{"terms":{"query_tokens":{"wind":1.2,"turbine":0.9}}}}}
```

Expect A, B, C. The stored feature weights have limited precision, so check the ordering before comparing decimal scores. Remove “turbine” from the query and B should lead A. C no longer shares a token.

To learn the weights from text, use a `sparse_encoding` ingest processor and a compatible query model. Keep their token vocabularies aligned. Use a keyword filter for a mandatory part number, since a learned weight can drop to zero.

## Compare with exact retrieval

Ordinary sparse search is a useful starting point for short lists and for checking a model's output. The cost grows when common tokens lead to long posting lists. [Seismic](seismic.md) groups entries within those lists so the search can skip work. It needs its own field mapping, so keep the ordinary field as a reference while testing.

If the model assigns no shared tokens to relevant paraphrases, searching longer lists will not help. Compare a [dense query](dense.md) on those examples, then check whether [combining rankings](hybrid.md) recovers more relevant pages.
