# Read versioned objects

In OpenSearch, native search reads a searchable snapshot through this reader, with OpenSearch's file cache (8 MiB blocks on local disk) as the blob store. For the store and directory interfaces see the [library example](../reference/pluggable-storage.md#reading-an-object-store-by-page).

- Pages are 256 KiB by default. A range spanning two pages needs both, adjacent misses share one ranged request, and concurrent misses on one page share the fetch.
- The aligned download window may fetch extra pages. A fixed `download_window` overrides a supplied latency and throughput profile; otherwise the reader adapts to measured request timings.
- Read-ahead helps sequential scans and wastes bandwidth on random graph walks.
- Names may be reused only if the store reports length and version together and serves ranges from the named version. Equal lengths do not imply equal contents.
- Give each reader its own cache directory. Startup cleanup and locking limits are in the [storage reference](../reference/pluggable-storage.md).
