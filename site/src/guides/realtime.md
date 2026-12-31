# Realtime search

By default, search sees new documents after a refresh, usually once a second.
Enable realtime search on an accelerated index to include writes still in memory.
Searches share a view of those writes. With the default `20ms` setting, a query
can miss a write that just succeeded.

Use `0ms` to invalidate the shared view on every write.
If a shard cannot open its buffers, [the last refresh still applies](#staleness).
Keep `20ms` when a short delay is acceptable. If only a few writes need immediate
visibility, use `refresh=wait_for` on those writes. For a single known ID, a
realtime `GET` can read the latest document without a search.

The example uses the default shared view. See [realtime settings](../settings.md#realtime-search)
and [how searches read buffered data](../reference/realtime-search.md).

```json
PUT /orders
{ "settings": { "index.engine.accelerated": true,
                "index.search.realtime.enabled": true,
                "index.search.realtime.max_staleness": "20ms" } }
```

Both settings are fixed at creation.

## Cost of immediate visibility

On a single node, the first keyword search saw the correct result after **4,000 of
4,000** acknowledged mutations at `0ms`. At `20ms`, the first search was current
after **1,786 of 4,000** mutations. The fraction depends on when writes arrive
relative to the shared view. The test covered inserts, replacements, partial
updates and deletes without a refresh.

With realtime off, [direct search](direct-search.md) now handles eligible
queries with `allow_partial_search_results=false`. While replacing 500 documents
per second, the accelerated engine served **1,972 searches/s at 0.46 ms median**
and stock served **1,600 at 0.57 ms**. Each query matched 100 of 10,000
documents and returned ten hits. See the [direct comparison](../reference/realtime-search.md#realtime-off-with-direct-search).

Realtime queries take the same direct path. With 500 documents per second replaced,
realtime `0ms` served **2,268-2,339 searches/s at 0.39-0.40 ms median** against
1,771-1,812 at 0.52-0.53 ms when realtime searches went through the search action.
On a force-merged 1M-document index with nothing buffered, realtime searches now
run as fast as realtime off (63 shapes, 1.14x; the search action made them 0.78x).

The earlier test below used the search action for every mode, realtime off
included, to isolate the cost of realtime visibility.

| Engine and realtime setting | Median search | p95 search | Searches/s |
|---|---:|---:|---:|
| Stock OpenSearch | 0.54 ms | 0.70 ms | 1,702 |
| Accelerated, off | 0.65 ms | 1.16 ms | 1,329 |
| Accelerated, `20ms` | 0.77 ms | 1.20 ms | 1,171 |
| Accelerated, `0ms` | 0.70 ms | 1.12 ms | 1,296 |

Stock and realtime-off searches read the last refresh. At `0ms`, median
latency was 7% higher than with realtime off through the search action. Replacements arrived in batches
every 100 ms, so many strict searches reused an unchanged view. If every
search follows a new write, expect less benefit from reuse.

**Indexing cost.** With `0ms`, bulk throughput was 3% lower for inserts,
5% lower for replacements and 10% lower for partial updates than with
realtime off. See the [local benchmark](../reference/realtime-search.md#local-document-benchmark)
for the stock comparison, p99 latency and measurements before view reuse.

## Vector search

k-NN on GloVe-100 with 100,000 vectors flushed while 100,000 more were indexed at 1,500 per second
and two clients searched (4 cores). Write to visible, at the median:

| Method | Refresh 1 s | Realtime |
|---|---|---|
| `lucene` HNSW | 558 ms | 4.3 ms |
| `extended` IVF | 535 ms | 4.5 ms |
| `extended` HNSW on RaBitQ codes | 545 ms | 4.9 ms |

In this vector workload, indexing CPU and memory were similar. The flush writes the
graph already built over the buffer. Mean search time rose by 0.2 to 0.7 ms during
indexing, and by 0.1 ms with nothing buffered. See the [vector benchmark](../reference/realtime-search.md#end-to-end-on-opensearch)
for recall and CPU measurements.

## Staleness

At `0ms`, consecutive searches can reuse the same view while the writer and
base reader are unchanged. A write invalidates that view before acknowledgement.
The first search after a change may therefore cost more than subsequent searches.

If a force merge holds the writer lock or the shard cannot open a native
view, it searches the last refreshed reader alone. Even at `0ms`, that search
can miss acknowledged changes. The next search can try again.

With a positive `max_staleness` (up to 1 s), searches can reuse a view even
after a write. The limit applies when search starts. Query execution and
response delivery take additional time. With `refresh=wait_for`, the accelerated
engine makes the write visible to later searches before acknowledging it.

## Replicas

With document replication, each accelerated replica applies the primary's mutations to its own
writer. A distributed search can read those buffers on the replicas before refresh. To avoid reusing a
view from before the write, set `index.search.realtime.max_staleness` to `0ms`
at index creation and wait for acknowledgement before searching. The same
[buffer availability limits](#staleness) apply on each replica.

For ordinary documents, primaries and document replicas look up the ID in the writer
buffers to check versions and read the previous source without forcing a refresh.
Deletes keep tombstones. Writes with routing, nested documents or a different stored
source still use the version map and available translog locations. Normal refreshes
and indexing memory limits still apply.

With segment replication or remote storage, replicas copy refreshed segments and have no local
writer buffer. The plugin routes searches to primaries by default. An explicit `preference`
overrides that routing, so a search forced onto a replica can miss unrefreshed writes.

## Limits

- **Opt-in, fixed at creation.** It needs the accelerated engine and is refused together with an
  index sort (the flush would renumber buffered documents).
- [Direct search](direct-search.md) answers a realtime index over the same view of the buffers as
  the search action. A query expanded or scored over the committed terms alone (`fuzzy`, a scoring
  multi-term rewrite, a blended `multi_match`) goes to the search action instead.
- A search the native engine cannot run (a `script` query, highlighting, `version`, `explain`, named queries (`_name`), inner
  hits, nested fields, a scoring multi-term rewrite) is answered by Lucene over a one-time copy of the
  view per leaf. It still sees buffered documents; it pays a chunk write and a copy per view.
  `index.highlight.accelerated_extended` lets native highlighting read realtime views.
- Nested k-NN under realtime search is refused.
- The buffers are memory: `breaker.indexing_buffers.limit` and `indices.memory.index_buffer_size`
  bound them as for any indexing. A buffer flushed between refreshes keeps its terms in memory
  until the next refresh (its stored fields are read from the flushed segment), so a long bulk
  load with `refresh_interval: -1` grows by about the size of its terms: 1M documents peaked
  at 3.4 GB RSS against 3.0 GB with realtime off.

A realtime `GET` by ID checks the latest write, even when a search reuses a view
opened before that write. Realtime search leaves durability and replication policies unchanged.
