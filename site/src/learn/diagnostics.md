# Diagnose latency and failures

When a search gets slower, first establish whether the same request now takes longer or a different mix of requests is reaching the node. A single reproducible example lets you investigate one cause at a time.

![Observe → Isolate → Confirm](../img/flow-diagnostics.svg)

Capture the request shape, index UUID, shard placement, node build, time window, concurrency and recent changes. Redact document contents and credentials. Use a separate test copy to reproduce expensive queries.

| Symptom | Discriminating check | Next action |
|---|---|---|
| Successful request, rising latency | Compare `fallbacks` with `accelerated_errors` | For fallback isolate the added clause. For errors correlate the logged status and time |
| Slow only on first touch | Compare faults, read time and bytes on a repeated pass | Check [page residency](pager.md) before changing query logic |
| Slow only with hits | Compare `size: 0`, IDs and full source | Inspect stored-field fetch and highlighting |
| Indexing stalls | Check merge bytes, refresh duration and partition count | Reduce concurrent bulk bytes and compare sustained throughput |
| Rejections | Identify request, indexing or native memory pressure | Reduce the relevant in-flight work and retry only transient failures |
| Stale result | Compare GET by ID, refreshed search and replica state | Check [visibility contracts](visibility.md) and routing |
| Vector quality falls | Compare exact results on the same allowed documents | Separate routing depth, shortlist size and encoding loss |

## When to stop tuning

If a shard fails, recovery cannot open a segment or a known ID returns conflicting contents after convergence, preserve logs and the relevant snapshot. Verify format and plugin versions before proceeding. Do not treat a failed writer like a query fallback. Follow [failure signatures](../reference/operations.md#failure-signatures).
