# Index your first documents

Create a small index of three requests from two tenants. You will search their titles, filter by tenant and calculate mean latency from the same three records.

After [installing the plugin](../get-started.md), create a disposable single-shard index. Use a keyword for exact filters, text for analysis and a number for sorting and aggregation.

```http
PUT /manual-lab
{"settings":{"index.engine.accelerated":true,"number_of_shards":1,"number_of_replicas":0},
 "mappings":{"properties":{"title":{"type":"text"},"tenant":{"type":"keyword"},"latency":{"type":"long"}}}}
```

```http
POST /manual-lab/_bulk?refresh=wait_for
{"index":{"_id":"1"}}
{"title":"Blue river guide","tenant":"east","latency":20}
{"index":{"_id":"2"}}
{"title":"River crossing","tenant":"west","latency":50}
{"index":{"_id":"3"}}
{"title":"Blue river crossing","tenant":"east","latency":40}

```

Keep a final newline in NDJSON. The REST request can succeed with failed items, so check `errors` and the status of each operation. Use `GET /manual-lab/_count` to verify three live documents. A single shard and no replicas simplify this exercise. Production needs a separate availability plan.

[Search these documents](search.md) or [aggregate the numeric column](analytics.md). To see how one record supports both operations, [follow its fields into the index](fields.md).

Reuse stable IDs when testing replacement. A new ID adds another live document. For larger loads, [size a bulk request](bulk.md).
