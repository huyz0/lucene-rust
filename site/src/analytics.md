# Analytics and SQL

Aggregation requests and the stock `/_plugins/_sql` endpoint work as before. The engine adds a segment cache for dashboards and a separate native SQL endpoint.

| Area | What you get | Detail |
|---|---|---|
| **Aggregation segment cache** | Per-segment partial results survive a refresh, so a repeated dashboard collects only new segments. **1.2-13x faster than stock**, 1.6-6.7x faster than the plugin without the cache. Opt-in per index; cold requests can cost 15-20% more. | [Cache dashboard aggregations](learn/cache.md) |
| **Native SQL** | `POST /_plugins/accelerated/sql` runs read-only statements: common shapes on a fast route, the rest on DataFusion over the same native searches. **2.4-7x faster** than `/_plugins/_sql` on text, point and group-by statements with 3-10x less CPU. A filtered group-by and a range count are no faster. | [SQL](guides/sql.md) |
