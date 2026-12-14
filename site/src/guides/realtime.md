# Realtime search

By default, search sees new documents after a refresh, usually once a second.
Enable realtime search on an accelerated index to include writes still in memory.
Searches share a view of those writes. With the default `20ms` setting, a query
can miss a write that just succeeded.

If every search on the shard must see all earlier acknowledged writes, set
`index.search.realtime.max_staleness` to `0` at creation. The example below
allows a short delay to keep searches cheaper while indexing.

Settings: [Realtime search](../settings.md#realtime-search). Internals: [Realtime search: where the
data comes from](../reference/realtime-search.md).

```json
PUT /orders
{ "settings": { "index.engine.accelerated": true,
                "index.search.realtime.enabled": true,
                "index.search.realtime.max_staleness": "20ms" } }
```

Both settings are fixed at creation.

## What you get

k-NN on GloVe-100 with 100,000 vectors flushed while 100,000 more were indexed at 1,500 per second
and two clients searched (4 cores). Write to visible, at the median:

| Method | Refresh 1 s | Realtime |
|---|---|---|
| `lucene` HNSW | 558 ms | 4.3 ms |
| `extended` IVF | 535 ms | 4.5 ms |
| `extended` HNSW on RaBitQ codes | 545 ms | 4.9 ms |

Indexing CPU was equal (the flush writes the graph kept over the buffer) and so was memory. A search
took 0.2 to 0.7 ms more while indexing (for example 2.3 to 2.8 ms on IVF). With the same segments and
nothing buffered, the realtime path costs 0.1 ms over the plugin's normal path. Full text works the
same way: plain scored queries, filters, sorts and aggregations over buffered documents run natively.

## Staleness

The writer periodically opens a view of its buffers. A search can reuse that view
until it reaches `max_staleness` (0 to 1 s). At zero each search needs a fresh
view, which can increase latency while indexing. If only one write needs this
guarantee, use `refresh=wait_for` on that write to make later searches read a fresh view.

## Replicas

With document replication, each accelerated replica applies the primary's mutations to its own
writer. A distributed search can read those buffers on the replicas before refresh. For immediate
read-after-write visibility, wait for the write acknowledgement and set
`index.search.realtime.max_staleness` to `0ms` when creating the index.

Each realtime writer keeps version information and the location of the latest buffered
write in the translog. This uses extra heap on primaries and replicas. It lets updates
check the version and read the previous document without forcing a segment flush while
the translog record is available. Normal refreshes and indexing memory limits still apply.

With segment replication or remote storage, replicas copy refreshed segments and have no local
writer buffer. The plugin routes searches to primaries by default. An explicit `preference`
overrides that routing, so a search forced onto a replica can miss unrefreshed writes.

## Limits

- **Opt-in, fixed at creation.** It needs the accelerated engine and is refused together with an
  index sort (the flush would renumber buffered documents).
- **Direct search is not used** on a realtime index ([Direct search](direct-search.md)).
- A search the native engine cannot run (a `script` query, highlighting, `version`, `explain`, inner
  hits, nested fields, a scoring multi-term rewrite) is answered by Lucene over a one-time copy of the
  view per leaf. It still sees buffered documents; it pays a chunk write and a copy per view.
  `index.highlight.accelerated_extended` lets native highlighting read realtime views.
- Nested k-NN under realtime search is refused.
- The buffers are memory: `breaker.indexing_buffers.limit` and `indices.memory.index_buffer_size`
  bound them as for any indexing.

A realtime `GET` by id reads the version map and can find a document that a search misses: a search reuses the shared view for up to `max_staleness`, so a query that opened it just before a write cannot see that write. Index sorting conflicts with realtime buffers because a flush would renumber documents. None of this replaces the durability or replication policy.
