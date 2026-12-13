# Read versioned objects

Opening an index from an object store can turn a small read into a network request. A local cache lets several nearby reads share a single transfer. Follow a request for bytes that are missing from the cache.

![Range request → Page lookup → Remote range](../img/flow-objects.svg)

The object-store reader is available to library callers. The OpenSearch plugin does not expose this path as a remote-backed index. Use the [library example](../reference/pluggable-storage.md#reading-an-object-store-by-page) for the store and directory interfaces.

A range spanning two 256 KiB default pages needs both pages. Adjacent misses can share a ranged request, and concurrent misses on one page share the fetch. The aligned download window may fetch extra pages. A fixed `download_window` overrides a supplied latency and throughput profile. Otherwise the reader can adapt using measured request timings.

## Check correctness before latency

A store that reuses names must pair the reported length and version and serve ranges from the named version. Equal lengths do not imply identical contents. Test a new object generation with the same name and length after opening the old generation. Verify readers remain internally consistent.

Use a dedicated cache directory. The [storage reference](../reference/pluggable-storage.md) describes startup cleanup and locking limits. Record bytes requested, bytes fetched, request count and first-byte latency. Raising read-ahead can help sequential scans while wasting bandwidth on random graph walks.
