# Model-backed retrieval

Before two pieces of text can be compared by meaning, a model must turn each into a list of numbers called an embedding. Decide where that happens for the documents you index and for the query a user types. Both paths need compatible models.

![Ingest → Document model → Index. Request → Query model → Retrieval](../img/flow-dense.svg)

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
