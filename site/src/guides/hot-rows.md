# Hot rows

A table that keeps updating the same rows (counters, session state, an entity's latest status)
makes the engine index every version, then merge the dead ones away. The hot tier holds the latest
version of rows that are updated often in a small, bounded buffer and applies it once per refresh, so
the versions in between are never indexed. It is on by default and costs nothing when no row is hot.

Settings: [Hot rows](../settings.md#hot-rows).

| Setting | Default | Meaning |
|---|---|---|
| `index.hot_tier.max_memory` | `8mb` per shard, `0` = off | Memory for held operations. Fixed at creation. |
| `index.hot_tier.min_update_rate` | `1.0` updates per second per row (0.5 to 100) | A row is held only after it is updated faster than this. |
| `indices.hot_tier.max_memory` (node) | `2%` of heap, native memory, `0` lifts it | All shards' tiers together; shards that hold anything share it equally. |

## What you get and what to expect

- Indexing CPU and merge work fall in proportion to how often hot rows repeat within a refresh.
- Rows updated once, bulk updates and slow trickles never enter it. A shard that nothing updates holds
  nothing: the heat sketch is allocated only as updates arrive and is freed when the counts decay (about
  7 KB for the first update of a row on a shard).
- An operation that does not fit the budget is written through at once, so a small budget gives less of
  the gain and never a slowdown.
- **Visibility.** A held update is applied at the next refresh, flush, commit or realtime view. A
  refresh is when any update becomes searchable anyway, so search results equal those without the tier.
  `GET` by id reads the version map as before.
- **History.** Each update the tier drops leaves a small no-op with its sequence number and primary
  term, hidden by the soft-deletes field, so replicas and cross-cluster replication read a history with
  no gap. The intermediate versions themselves are not in the segments: do not rely on them for
  point-in-time history of those rows.
- **What can observe a version.** `GET` by id after acknowledgement sees the newest one. A search sees whatever the last refresh applied. If every intermediate state must be searchable, index an append-only event stream with one ID per event. A one-off bulk load sees little benefit, and a stream of distinct IDs cannot be coalesced. A realtime view can force earlier application.
- **Failures.** The documents a held update will add count against the document limit when it is
  acknowledged. If applying one fails later, the shard fails as it does for any writer error.

## Tuning

Leave the defaults unless an index has very many hot rows (raise `max_memory`), or you want only the
hottest rows held (raise `min_update_rate`). Set `index.hot_tier.max_memory: 0` for an index where every
version must be searchable or replayable. Details of the sketch and accounting:
[Operating it](../reference/operations.md#hot-rows-update-coalescing).
