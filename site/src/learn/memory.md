# Size memory and disk

A node can run short of memory even when the JVM heap has plenty of space. Follow a request beyond the heap to account for the buffers the engine allocates and the file pages it touches.

![Workload → Memory budgets → Observe](../img/flow-memory.svg)

Build a budget for each node role. Heap, native allocations and file-backed pages can all contribute to resident size. A page charge may appear in multiple counters. Adding every reported total double-counts memory.

| Resource | Observe | Capacity test |
|---|---|---|
| JVM heap | Heap occupancy and GC pauses | Sustained ingest plus representative queries |
| Native allocations | `off_heap_memory` and request breaker | Concurrent high-cardinality aggregations and fetches |
| File-backed memory | Resident file pages, faults and I/O | Repeat a working set larger than RAM |
| Indexing buffers | Buffered bytes, refresh duration and rejections | Peak batch sizes across active shards |
| Disk | Store size and transient peak space | Merge while a reader holds old segments |

## Estimate before a rollout

If 10 million chunks average 2,000 stored bytes per chunk across all index structures, that is 20 GB of primary data in decimal units. One replica makes 40 GB across the cluster before merges, translogs and headroom. Use a measured bytes-per-chunk figure on representative segments. The [vector calculator](../vectors/capacity.md) only estimates selected payloads.

Replay the busiest shard distribution with one node unavailable in a test cluster. Measure recovery traffic and free disk at peak. A balanced total can hide one overloaded shard. Inspect [memory configuration](../settings.md#memory-and-storage) and [heap measurements](../reference/benchmarks/gc-pressure.md) before changing limits.

Before deploying, [check the budget against node counters](monitor.md) during a representative load test.
