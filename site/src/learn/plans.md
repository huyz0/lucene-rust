# Compare SQL and search

A SQL report and a search aggregation can answer the same question. For the [sample index](indexing.md), how many requests did each tenant make and what was their mean latency? Use the results to check that the two requests agree before comparing their execution plans.

![SQL request → Plan → Output](../img/flow-plans.svg)

Run this query on the same single-shard index as the [terms and average aggregation](analytics.md).

```http
POST /_plugins/accelerated/sql?format=jdbc
{"query":"SELECT tenant, count(*) AS n, avg(latency) AS mean FROM \"manual-lab\" GROUP BY tenant ORDER BY tenant LIMIT 10"}
```

Compare the tenant, count and mean values with the JSON aggregation. Tenant east has count 2 and mean 30. Tenant west has count 1 and mean 50. Compare by key, since bucket and row order need not match.

## Execution paths

The accelerated endpoint accepts read-only statements over one supported index. Its router can send point reads, bounded sorts and eligible aggregations directly to collectors. More general supported expressions use DataFusion over an index snapshot. Neither path forwards a refused statement to the stock SQL endpoint.

For a 400, check the shard count, column types, table name and alias filters. For a 429, examine group cardinality and the memory limit. A final LIMIT can trim returned rows without shrinking the intermediate group state. For a timeout, narrow the input and compare the equivalent search DSL. [Limits and permissions](../guides/sql.md#limits).
