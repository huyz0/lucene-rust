# Realtime search

By default a document becomes searchable at the next refresh, as in OpenSearch (1 second unless you
change it). With realtime search a search also reads the writer's in-memory buffers, so a document is
searchable as soon as it is acknowledged, with no refresh and no extra segments.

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

The writer opens a view of its buffers every few milliseconds and searches share it, so a search can
miss at most the writes of the last `max_staleness` (default `20ms`, 0 to 1 s). Set it to `0` to give
every search a view of every write acknowledged before it (read after write), at a higher search
latency while indexing. `refresh=wait_for` makes the searches after it read a fresh view.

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
