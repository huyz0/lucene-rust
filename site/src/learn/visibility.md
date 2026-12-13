# Visibility and consistency

Why can a realtime GET find an order by ID while a search for that same order comes back empty? The write has succeeded, but a normal search still sees the last refreshed view. Realtime search on the accelerated engine can also read buffered orders. If another query opened the shared view just before the write, the order can still be missing until the view changes.

![Acknowledgement → Shared view → Search](../img/flow-visibility.svg)

## Verify the contract

Create a separate test index with the [realtime settings](../guides/realtime.md). Index a unique keyword without requesting a refresh. Record the acknowledgement time, poll a term query and record first visibility. Repeat with updates and deletes. Use the same routing and distinguish primary and replica observations when diagnosing distributed lag.

For a strict local view, test `index.search.realtime.max_staleness: "0ms"` at creation. Compare query p95 under writes with the default 20 ms. When only a particular write needs visibility, compare `refresh=wait_for` on a regular index.

Index sorting conflicts with realtime buffers because flushing can renumber documents. Nested k-NN is refused. A query using the standard fallback may pay for copying a view. None of these choices replaces the durability or replication policy.
