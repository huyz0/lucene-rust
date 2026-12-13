# Index and query a vector

Use a disposable index on a node with the [plugin installed](../get-started.md). These three-dimensional vectors make the distances easy to check. For real embeddings, use the dimension and distance metric the model expects.

```http
PUT /vector-lab
{
  "settings": {"index.knn":true,"index.engine.accelerated":true,"number_of_shards":1,"number_of_replicas":0},
  "mappings":{"properties":{
    "page":{"type":"keyword"},
    "emb":{"type":"knn_vector","dimension":3,
      "method":{"engine":"extended","name":"ivf","space_type":"l2",
        "parameters":{"quantizer":"auto","rerank_encoding":"float"}}}
  }}
}
```

## Load the sample documents

The query will ask for `[1,0,0]`. Document `a` matches exactly. Document `c` differs only in its last coordinate, while `b` differs in two. When using a different lab index, change the destination in the `POST` line and keep the six body lines together.

```http
POST /vector-lab/_bulk?refresh=true
{"index":{"_id":"a"}}
{"page":"install","emb":[1,0,0]}
{"index":{"_id":"b"}}
{"page":"upgrade","emb":[0,1,0]}
{"index":{"_id":"c"}}
{"page":"install","emb":[1,0,0.5]}

```

Keep the newline after the last bulk record. Check that `errors` is false before searching.

## Check the nearest neighbours

```http
GET /vector-lab/_search
{"size":2,"query":{"knn":{"emb":{"vector":[1,0,0],"k":2}}}}
```

Expect `a` then `c`. Their squared distances are 0 and 0.25, giving scores of 1 and 0.8. A dimension mismatch means the query and mapping disagree. An empty result after a successful bulk request often means the refresh has not completed.

This checks the API and score ordering. Three vectors exercise the small-field path. To observe selection, build a segment with at least 10,000 vectors in the same field and [measure recall](tuning.md).
