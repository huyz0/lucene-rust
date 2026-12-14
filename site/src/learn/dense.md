# Model-backed retrieval

“Repair a wind generator” and “Wind turbine service” can be close in meaning even if few words match. A dense encoder learns to place related passages and queries near each other in a shared space. Each position in the resulting vector is a learned numerical feature. You usually need many coordinates together to interpret similarity.

[Dense Passage Retrieval](https://aclanthology.org/2020.emnlp-main.550/), published by Karpukhin and colleagues in 2020, popularised using separate encoders for questions and passages. The practical advantage is that you can encode the pages once. When a new question arrives, only the question needs embedding.

![The document and query encoders map “Wind turbine service” and “Repair a wind generator” into the same space so the search can compare their vectors.](../img/flow-dense.svg)

The [vector index](../vectors/engines.md) then searches for nearby page vectors. A graph follows links between neighbours. An inverted file scans selected groups. Both can trade some recall for less work. A [sparse model](sparse.md) instead gives individual vocabulary tokens a score, which makes it easier to inspect why a technical term matched.

## Decide where to run the model

An explicit `knn_vector` field expects your pipeline to supply vectors. A `neural` query embeds a request and delegates retrieval to k-NN. A `semantic` field ties model configuration and vector storage to the mapping and creates the corresponding processors. Choose explicit vectors if you need to replay embeddings independently of model availability.

## Check the model contract

1. Verify that the embedding model is deployed and that a single prediction has the expected output shape. Check pooling, normalisation, maximum length and tokenizer version.
2. Write a known passage and an unrelated passage. Check bulk item status and the stored mapping. For a semantic field verify the resolved engine. Set `extended` explicitly when you require its IVF format.
3. Query with a paraphrase and compare with a direct vector request using the same embedding. A model error occurs before the ANN search. A ranking discrepancy with identical embeddings points towards retrieval settings or filtering.

```json
{"query":{"neural":{"emb":{"query_text":"install the plugin","model_id":"MODEL_ID","k":10}}}}
```

Substitute a deployed model ID and a compatible field. During a model change, backfill a separate field or index and evaluate both against the same judged queries. Matching dimensions alone do not make embedding spaces interchangeable.

[Model pipelines](../guides/neural-and-sparse.md#model-backed-pipelines) · [Remote connector limits](../reference/ml-commons-remote.md)
