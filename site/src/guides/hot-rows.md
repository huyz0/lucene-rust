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

For example, a page-view counter updated 50 times a second:

```http
POST /pages/_update/home
{"script": {"source": "ctx._source.views += 1"}}
```

With a 1-second refresh, stock indexes 50 versions of `home` per second and merges 49 of them away.
With the hot tier, once `home` is updated faster than `min_update_rate`, each update replaces the held
copy and one version per refresh is indexed. Searches and `GET /pages/_doc/home` return the same values
as on stock.

## What you get and what to expect

- Indexing CPU and merge work fall in proportion to how often hot rows repeat within a refresh.
- Rows updated once, bulk updates and slow trickles never enter it. A shard that nothing updates holds
  nothing: the heat sketch (a small fixed-size table that estimates how often each id is updated, without
keeping a counter per id) is allocated only as updates arrive and is freed when the counts decay (about
  7 KB for the first update of a row on a shard).
- The writer applies an operation immediately if it does not fit the budget. A smaller
  budget leaves fewer opportunities to combine updates.
- **Visibility.** A refresh, flush, commit or new realtime view applies held updates.
  A realtime `GET` by ID can read the latest acknowledged source directly from a held row.
  Ordinary searches see the last refresh. With [realtime search](realtime.md), a search
  can see newer writes, subject to the configured view age.
- **History.** Each update the tier drops leaves a small no-op with its sequence number and primary
  term, hidden by the soft-deletes field, so replicas and cross-cluster replication read a history with
  no gap. The intermediate versions themselves are not in the segments: do not rely on them for
  point-in-time history of those rows.
- **Intermediate versions.** If every intermediate state must be searchable, index an
  append-only event stream with one ID per event. The tier cannot combine writes to distinct IDs.
- **Failures.** The documents a held update will add count against the document limit when it is
  acknowledged. If applying one fails later, the shard fails as it does for any writer error.

## Tuning

Leave the defaults unless an index has very many hot rows (raise `max_memory`), or you want only the
hottest rows held (raise `min_update_rate`). Set `index.hot_tier.max_memory: 0` for an index where every
version must be searchable or replayable. Details of the sketch and accounting:
[Operating it](../reference/operations.md#hot-rows-update-coalescing).
