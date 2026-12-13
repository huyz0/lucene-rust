# Trace a repeated update

![Repeated ID → Bounded hot tier → View or flush](../img/flow-updates.svg)

Imagine an entity already classified as hot. Its status changes from queued to running to done within one refresh interval. With sufficient budget the writer can hold the newest operation and apply it once when a view is required. An intervening realtime view can force earlier application. A one-off bulk load should see little benefit.

## Check three different contracts

- Read the ID after acknowledgement. The version map can serve a newer version than a regular search.
- Search after refresh. Expect the latest status. If every intermediate state must be searchable, store an append-only event stream with a separate ID per event.
- Examine replication requirements. Superseded operations leave no-ops retaining sequence numbers and primary terms. A continuous operation history does not preserve every document body.

The per-shard budget is fixed at creation. Setting it to zero disables coalescing. The node-level zero instead **removes the shared limit**. A budget miss writes through. See [hot-row settings](../settings.md#hot-rows) before changing either scope.
