# Search execution and upgrades

Every `_search` request uses the OpenSearch search action. OpenSearch owns authorization,
routing, task registration, replica selection, partial results and final response delivery.
The plugin accelerates eligible shard work. The Security plugin retains its reader wrapper.

Remove `search.accelerated.direct.enabled` from node configuration before upgrading, even
when set to `false`. Remove `direct_searches` from dashboards. Older nodes can still use
the shortcut during a rolling upgrade. The independent SQL setting and counter are unchanged.

Use `GET /_plugins/accelerated/stats` on each data node to inspect `accelerated_queries`,
fallback reasons and `accelerated_fetches`. These count shard work and fetches, not HTTP requests.
List running searches with `GET /_tasks?actions=indices:data/read/search*&detailed=true`.
Cancel a search with `POST /_tasks/<node_id>:<task_id>/_cancel`. Cancellation is cooperative.

Stored-field prefetch processes up to 1,024 document IDs per batch. The Java transport still
buffers the final response. Limit result sizes when handling many concurrent clients.
