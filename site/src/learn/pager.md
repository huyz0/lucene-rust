# Tune local page residency

If repeated searches still wait for disk, test whether keeping frequently read vector pages in a dedicated cache helps. The [storage overview](storage.md) explains who controls page residency in each configuration.

Compare two otherwise identical indices using the same queries and storage device. Keep one on the default `mmap`. For the other, start with a vector-only policy on the [vector workload](../vectors/start.md).

```json
{"settings":{"index.engine.accelerated":true,"index.knn":true,"index.store.read_mode":"page_cache_vectors"}}
```

Add the mapping before indexing. Set the node's `indices.store.page_cache.size` for the total intended cache across indices. The default is 1 GB. Confirm pager support at startup. When `userfaultfd` is unavailable the ordinary local path stays mapped. Check the actual stats before interpreting timings.

## Interpret the counters

Read `page_cache` from `GET /_plugins/accelerated/stats` before warm-up, after one pass and after a repeated pass. Separate resident bytes from whole-file bytes. Faults on the first pass are expected. Repeated refaults with evictions suggest the working set does not fit or other indices are competing. Inspect read errors before changing the budget.

Repeat with the same client count during ingestion. The indexing buffers and cache share accounting. A larger cache can change write pressure. [Measured comparison with mmap](../reference/pluggable-storage.md#against-mmap).
