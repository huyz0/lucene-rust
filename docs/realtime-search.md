# Realtime search: where the data comes from

How can a query find a document before the next segment is available? With [realtime search](../site/src/guides/realtime.md) enabled (`index.search.realtime.enabled`), a query can also read a view of the writer's buffers. Searches can share that view for up to 20 ms by default, so a recent
write can be missing even after acknowledgement. Set
`index.search.realtime.max_staleness` to zero to prevent reuse of a view across writes.
When a shard can open its buffers, that view includes writes acknowledged
before the search starts. If the writer is busy with a force merge or the
native view cannot open, the shard searches its refreshed reader alone.
That search can miss unrefreshed changes even at zero staleness. The cache
does not retain this fallback, so a later search can try again.

Follow a document from the indexing thread to the query thread to see which
structures searches share and which each query has to build.

Code: `crates/lucene-index/src/concurrent_writer/live.rs` (buffers, views,
chunk writes), `concurrent_writer/live/{doc_values,chunk_fields}.rs`
(columns), `index_writer/pending_postings/live.rs` (reading buffered
postings), `crates/lucene-search/src/live_segment.rs` (per-search postings
segments) and `crates/lucene-ffi/src/live.rs` (chunk cache, warmer, the
plugin entry points).

```mermaid
flowchart LR
  subgraph W["Write path"]
    ADD["Each add, indexing thread<br/>(slot write lock):<br/>invert terms, pack fields,<br/>append columns, keep stored fields,<br/>resolve deletes against the buffer"]
    CUT["Inline cut, indexing thread:<br/>every 32 adds, a buffer with<br/>&ge;1024 docs past its last chunk"]
    WARM["Warmer thread, every 5 ms:<br/>tails of &ge;256 docs"]
    FLUSH["Flush (RAM full or refresh):<br/>segment encoded from the<br/>postings streams"]
    REFRESH["Refresh = NRT snapshot (no commit, no fsync):<br/>buffers released once external<br/>searches moved on and no view reads them"]
  end

  subgraph D["Where search data lives"]
    subgraph BUF["Slot buffer (DWPT), RAM"]
      PP["Postings streams<br/>term hash + byte slices"]
      PF["Packed fields<br/>(full blocks shared)"]
      LC["Live columns: norms, delete bits,<br/>stored arena, doc-values columns,<br/>field presence, packed points"]
    end
    CH["Chunk cache, in-memory segments:<br/>lean chunks (no postings),<br/>per-request postings overlays,<br/>full chunks for fuzzy/span"]
    FB["Flushing / retained buffers, RAM:<br/>read as lean chunks until published,<br/>then as the published segment"]
    SEG[("Segment files on disk")]
  end

  subgraph S["Built per search"]
    VO["View open ~0.5 ms:<br/>one cut across slots,<br/>doc counts, deletes, chunk plan"]
    SN["Snapshot ~1 ms:<br/>decode only the query's terms"]
    TAIL["Tail since last chunk 0.35-0.5 ms:<br/>postings-only segment (plain query) or<br/>lean segment, doc values per field on read"]
    OV["Chunks + overlays:<br/>write missing chunks,<br/>encode query terms per chunk (cached)"]
    MASK["Live-docs masks"]
    RUN["Run natively over segments,<br/>chunks and tail; fetch reads<br/>the stored arena"]
  end

  ADD --> BUF
  CUT --> CH
  WARM --> CH
  BUF -- "columns + packed fields,<br/>written off-lock" --> CH
  FLUSH --> FB --> SEG
  REFRESH --> SEG
  BUF --> VO
  PP --> SN
  LC --> TAIL
  CH --> OV
  FB --> OV
  SEG --> RUN
  MASK --> RUN
```

## Where each piece is built

| Data | Built by | When | Read by a search as |
|---|---|---|---|
| Segment files | flush | RAM buffer full, or refresh (an NRT snapshot, as without realtime) | the snapshot's reader; deletes since the snapshot applied as masks |
| Postings streams (term hash + byte slices) | indexing thread | every add | the snapshot decodes the query's terms only |
| Packed fields | indexing thread | every add | source for chunk writes (full blocks shared, not copied) |
| Live columns (norms, deletes, stored arena, doc values, presence, points) | indexing thread | every add | chunk and tail writes; fetch reads the stored arena |
| Lean chunks (norms, doc values, points, stored; no postings) | indexing thread (inline cut), warmer thread, or a search | inline every 1024 docs; warmer every 5 ms for tails of at least 256 docs | cached segments, with the query's terms overlaid |
| Postings overlays | the first search with that request | per chunk, up to 8 kept | reused by later searches with the same request |
| Tail segment | each search | always, for the docs after the last chunk | a postings-only segment (plain query) or a lean segment with doc values encoded per field on first read and points only when queried |
| Full chunks with postings | a search that needs them | fuzzy, span, uncompiled regexp | slow path |

A new chunk absorbs the one before it when that one is no bigger, so a
buffer holds about log2(docs / chunk) chunks and each document is written a
few times. A search absorbs at most 4096 docs itself; larger rewrites are
left to the warmer. A buffer taken for a flush stays readable as lean chunks
until it is published and no view reads it that way, then as its published
segment (files pinned against merges) until the reader's segment list
holding it is released. Views are keyed by the version of the segment list
a reader opened, an NRT snapshot's as a commit's, so a refresh writes no
`segments_N` and syncs nothing.

The stored arena keeps a copy of each small document's stored fields, so a
fetch costs no decompression. A document of a stored-fields chunk's size or
more (16-480 KiB by codec) closes its chunk as it is added; the arena keeps
that compressed chunk instead, and a fetch decompresses it. Its `_source` is
then held once uncompressed only while it is being indexed. With 100 MB
documents this cut realtime's extra peak RSS over realtime off from about
0.08 GiB to 0.02 GiB.

Once a buffer is published, its arena and its postings go: its documents
are read from the published segment's stored fields, and its terms from the
segment's dictionary and postings, which hold the same documents in the same
order (not under an index sort, which realtime refuses). The field
statistics stay the buffer's. A segment that cannot be opened, or whose
fields' term counts and document frequencies differ from the buffer's, keeps
the buffer's copy; so does a segment of more than one postings format. The
postings stay while a view still writes chunks from them. Deletes handed
over later resolve against the segment, skipping a buffer whose `_id` filter
rules the ID out. Without this a bulk load with refresh off kept every
flushed buffer in memory until the next refresh: 1M documents peaked at
3.73 GB RSS against 3.0 GB with realtime off, 3.1 GB now.

An ID lookup reads only the deletes not yet handed over that name its ID, or
that reach documents by anything but `_id` (an OpenSearch document has one
`_id`): the log keeps their positions by ID hash. It used to resolve all of
them, every update since the last flush with refresh off, so updating
already loaded IDs slowed down as the load went on: 20k updates of a 1M load
took 20-31 s, now 1.0 s (realtime off: 200k in 5.3 s, realtime now 8.3 s).

At zero staleness, `LiveSearchers` checks the writer's mutation counter and the
identity of the base reader before opening a native view. `SharedLiveReader`
keeps one result, including the case where the base reader already has every
document. The writer increments the counter after applying a mutation and before
acknowledgement. A search records the counter before opening the view, so a
concurrent write prevents later searches from reusing the old result. Refresh
and close clear the cache. Existing searches retain their own reader references.
Concurrent misses can open separate views. The cache does not store query results.

With a positive `index.search.realtime.max_staleness` (20 ms by default),
searches share one view instead of opening their own, and the warmer opens
the next shared view (writing its tails and making the reads of recent
requests) ahead of them. It replaces a shared view with one holding later
writes once a search took the current one, or once the current one is three
quarters of the bound old, so searches further apart than the bound still
find a view written ahead. Opening a new view on every write instead (every
5 ms under a steady load) made views nobody read. At 12k docs/s, node CPU
went down 1-4% with 60 searches/s and 5% with 20 searches/s, with the same
search latency; the median time to visibility went from 4-5 ms to 7-8 ms,
within the bound.

On the Java side, searches that reuse a reader can reuse its cached data,
including global ordinals. A new reader needs its own per-reader caches.
The plugin's aggregation processor therefore builds the aggregators of a
search over the buffers only when their collector is first asked for; a
natively answered `terms` aggregation never builds the global ordinals
OpenSearch's aggregator would (about 1 ms per search at 1M).

## Local document benchmark

Use these measurements to choose a view age for keyword searches. The
[vector benchmark](#end-to-end-on-opensearch) uses different data and queries.
The accelerated engine's [buffered ID lookup comparison](opensearch-engine.md)
isolates version tracking within realtime search. The comparison here measures
the cost of enabling the whole feature.

### Indexing throughput

One client sent 20 sequential bulks of 500 documents per phase, using explicit
IDs and two short keyword fields. It inserted 10,000 documents, replaced each
one, then changed one field on every document with a partial update. Each phase
ended with an explicit refresh outside the timer. No search client ran during
these phases. Rates include HTTP and response handling.

| Configuration | Inserts/s | Replacements/s | Partial updates/s |
|---|---:|---:|---:|
| Stock OpenSearch | 73,672 | 73,233 | 45,232 |
| Accelerated, off | 78,530 | 72,109 | 40,359 |
| Accelerated, `20ms` | 69,202 | 61,576 | 34,581 |
| Accelerated, `0ms` | 76,382 | 68,197 | 36,459 |

At `0ms` the rates were 2.7% lower for inserts, 5.4% lower for replacements
and 9.7% lower for partial updates than with realtime off. Partial updates
were 19.4% below stock. Reusing a view helps repeated searches. These
write-only phases have no searches to benefit from reuse, and indexing
rates varied between runs.

### Keyword search latency

One client cycled through 100 keyword values. Each search counted 100 matches
and fetched ten sources. After 100 warmup queries it sent 500 timed searches
against the refreshed index. It then searched continuously for six seconds
while a second client replaced 50 documents every 100 ms. Replacements changed
a tag but preserved the queried keyword. Stock and realtime-off searches read
the last refresh, so matching counts were equal even though source revisions
could differ. Query and request caches were disabled.

### Realtime off with direct search

The benchmark sends `allow_partial_search_results=false`. Previously that
parameter sent every request through OpenSearch's search action. On an
eligible single-shard index, a successful direct response covers the entire
shard. The plugin now accepts either boolean value and reuses one stored
fields reader to fetch the ten hits in each response.

| Configuration | Refreshed p50 / p95 / p99 (ms) | During writes p50 / p95 / p99 (ms) | During writes, searches/s |
|---|---:|---:|---:|
| Stock OpenSearch | 0.561 / 0.790 / 0.983 | 0.568 / 0.845 / 1.078 | 1,600 |
| Accelerated, previous search action | 0.598 / 0.938 / 1.215 | 0.562 / 0.882 / 1.207 | 1,617 |
| Accelerated, direct routing alone | 0.479 / 0.762 / 0.953 | 0.483 / 0.801 / 1.035 | 1,802 |
| Accelerated, direct routing and reader reuse | 0.470 / 0.754 / 1.038 | 0.458 / 0.731 / 0.952 | 1,972 |

During writes, direct search with reader reuse reduced median latency by
19% and increased throughput by 23% over stock. Stock ranged from 1,505 to
1,790 searches/s across the two run medians. The optimized build ranged from
1,813 to 1,998. Reader reuse added little throughput in the first run and
more in the second. The direct search counter covered all 145,892 measured
requests on the optimized build and none of 117,060 on the previous build.
This optimization affects search and fetch. It leaves the write path unchanged.

### Realtime search through the search action

The following earlier comparison isolates view reuse. All configurations
used the search action, including realtime off. Realtime queries now take the
direct path too (see below).

### Realtime with direct search

Direct search reads the same view of the buffers as the search action. A plain
query searches the view's postings beside the commit; a sort or aggregation
reads the buffers written as segments. A query expanded or scored over the
committed terms alone (`fuzzy`, a scoring multi-term rewrite, a blended
`multi_match`) still goes to the search action, which gives Lucene the buffers
first. Same benchmark, 500 documents per second replaced:

| Realtime setting | Search action p50 / searches/s | Direct p50 / searches/s |
|---|---:|---:|
| `0ms` | 0.52-0.53 ms / 1,771-1,812 | 0.39-0.40 ms / 2,268-2,339 |
| default | 0.58-0.59 ms / 1,605-1,631 | 0.40-0.44 ms / 2,117-2,225 |

On a 1M-document index, 63 shapes: 1.46x faster than the search action with
nothing buffered (now level with realtime off), 1.11-1.31x with 20,000
documents buffered.

| Configuration | Refreshed p50 / p95 / p99 (ms) | During writes p50 / p95 / p99 (ms) | During writes, searches/s |
|---|---:|---:|---:|
| Stock OpenSearch | 0.56 / 0.71 / 0.85 | 0.54 / 0.70 / 0.89 | 1,702 |
| Accelerated, off | 0.62 / 0.92 / 1.19 | 0.65 / 1.16 / 1.44 | 1,329 |
| Accelerated, `20ms` | 0.63 / 0.93 / 1.21 | 0.77 / 1.20 / 1.56 | 1,171 |
| Accelerated, `0ms` | 0.63 / 0.88 / 1.02 | 0.70 / 1.12 / 1.65 | 1,296 |
| Earlier `0ms`, opening a view per search | 3.13 / 3.73 / 4.44 | 1.19 / 2.25 / 2.75 | 767 |

Reusing unchanged strict views cut median latency by 80% after refresh
and 42% during writes. Search throughput during writes increased 69%.
The writer applied replacements in batches 100 ms apart. Many searches
could use the same view between batches. With a mutation between every
pair of searches, each search still needs to open a view.

The `stages` run checks strict searches after each refresh. Median latency
was 0.69 ms after inserts, 0.73 ms after replacements and 0.66 ms after
partial updates. With one more replacement buffered it was 0.78 ms.
Each stage used 100 warmup and 300 measured queries. These are medians of
three runs after one warmup. They measure repeated searches on an unchanged
index. The first search after a write still needs to open a view.

### Acknowledgement to visible result

A separate client wrote one document at a time and immediately searched for
its unique keyword. It checked the ID and full source, or zero hits for a delete.
After a stale response it waited 0.5 ms before retrying. The timer started when
the client received the complete write acknowledgement and ended when it received
the first correct search response. It includes loopback HTTP, search and retries.
There was no other traffic, refresh or new segment during measurement.

| View age | Correct on first search | p50 (ms) | p95 (ms) | p99 (ms) |
|---|---:|---:|---:|---:|
| `20ms` | 1,786 / 4,000 | 2.13 to 2.36 | 7.41 to 7.47 | 8.20 to 8.26 |
| `0ms` | 4,000 / 4,000 | 1.54 to 2.31 | 3.03 to 3.65 | 4.39 to 4.96 |

The ranges show the two runs per setting. Each run measured 500 cycles of
insert, replace, partial update and delete after 50 warmup cycles. The order
was `0ms`, `20ms`, `20ms`, `0ms`. At `20ms` the first search saw only 27 of
1,000 deletes. The fixed operation order and polling affect these counts.
They are workload observations, not probabilities for other traffic.

### Reproduce the measurements

[bench_realtime_local.py](../opensearch-plugin/e2e/bench_realtime_local.py)
runs against one dedicated local OpenSearch 3.9.0 node at a time. The test
used WSL2 on an Intel Core i5-13600KF, a 1 GiB heap, one primary shard, zero
replicas and scheduled refresh disabled. Both distributions included the
custom codecs plugin. Only the accelerated build included accelerated search.
The benchmark creates and removes its own indices.

Run the first command against stock. Stop that node and start the accelerated
build on the same port for the remaining commands.

```sh
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 stock
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 routes
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 off
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 accelerated
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 visibility
python3 opensearch-plugin/e2e/bench_realtime_local.py 9200 stages
```

The `routes` suite checks the direct search counter and compares IDs, scores,
totals and sources with a search forced through the search action. For the
direct comparison we ran `stock`, then `off` on each of the three builds in
table order and repeated in reverse. Each build had two runs of six timed
trials after discarding trial zero. Each cell gives the median of 12 values.

For the earlier view comparison we ran stock, the earlier plugin, the
optimized plugin, then the same three in reverse order. Both plugins used
the same native library. Each run discarded trial zero and measured six
trials per configuration on fresh indices, rotating the accelerated modes.
The tables give medians across the resulting 12 measurements per metric.
Only the earlier plugin's strict results are shown. Latency arrays contain
p50, p95 and p99 in milliseconds. For phase timings, start the accelerated
node with `ACCELERATED_LIVE_TIMING=1` and run the `profile` suite. Read the
five-second reports from the node's standard error.

## Vector fields

A k-NN query on a realtime index runs natively over the view
(`ffi_live_view_knn`; `KnnEncoder.topHits` routes a live reader there):
committed segments search their graphs or IVF lists as usual, and each leaf of
buffered documents is scanned exactly, so its scores are exact and merge
directly with the committed ones. A filter overlays only its own terms on the
lean chunks, and the deletes since the commit mask both. A nested k-NN query
reads the view's reader of every term.

A field whose format has an HNSW graph keeps one over each buffer's vectors
as they arrive (`lucene_codecs::buffer_vectors::BufferGraph`). The indexing
thread only appends the vector (shared with the document, not copied); one
background inserter per buffer and field adds the appended ordinals to the
graph in order, so the graph is exactly the one the flush's
`HnswGraphBuilder` builds over the same vectors, seed and parameters. The
flush writes that graph instead of building it, and the segment is byte for
byte the one written with realtime off. A search of the view walks the graph
over the vectors the inserter finished (per-node locks, the published prefix
only) and scores the rest exactly; a buffer smaller than about 400k vector
components (4k 100-d vectors), or a filter that leaves fewer documents than
the walk would visit, is scanned exactly. Fields with a Hamming byte format
or an index sort keep no graph and are scanned exactly; IVF fields keep
cluster lists (below).

Why per-node locks (`crates/lucene-search/examples/realtime_knn_concurrent.rs`,
search p50/p99 in us while one inserter runs, 1 searcher unless noted):

| Data, buffer, insert rate | no inserts | one lock around the graph | per-node locks |
|---|---|---|---|
| GloVe 100-d, 50k, 2k/s | 105 / 177 | 112 / 809 | 110 / 216 |
| GloVe 100-d, 100k, 5k/s, 3 searchers | 139 / 268 | 721 / 2542 (inserter fell to 2.3k/s) | 129 / 245 |
| fastText 300-d, 60k, 2k/s | 170 / 290 | 213 / 1743 | 163 / 268 |

Run with `cargo run --release -p lucene-search --example
realtime_knn_concurrent -- /tmp/data/glove100 --buffer 50000 --rate 2000
--searchers 2 --seconds 10` (the example's doc lists its modes and data). For comparison, scanning 100k buffered
GloVe vectors exactly took 1480 us.

End to end (`lucene-ffi` `live_knn_tail_timing`, release, 128-d random
vectors, 20k committed and 100k buffered, k 10 over 100 candidates): a k-NN
search of the view takes 521 us p50 (796 us with the view's first reader
build), against 414 us once the same documents are flushed. The flush and
commit of the 100k buffered vectors takes 1.3 s, as the graph is already
built. A burst of adds outruns the inserter (about 3k 128-d vectors a second
with M 16 and beam 100): the vectors it has not reached are scanned exactly
until it catches up.

Memory. There is no queue of pending vectors: the inserter's backlog is the
buffer's own vectors, shared with the documents, so a burst that outruns it
costs exact scoring of the tail, not memory. The buffer flushes at the RAM
buffer's limit as with realtime off, which bounds both the backlog and the
graph; the graph itself (about 0.4 KB a vector at M 16, reported by
`live_bytes` while the buffer is in its slot) is not charged to the RAM buffer, so segments end at the same
documents. A buffer's graph goes with its flush: a view of a flushing
buffer scans its vectors exactly from the buffer's chunks (the flush keeps
the vector lists, their values shared, for that) until it is published, then
reads them from the segment, and an inserter still running stops once the
flush is done with the graph. A view that opened while the buffer was in its
slot writes its chunks from the flushing buffer the same way, its postings
included, so a search racing a flush neither fails nor falls back to Lucene. Peak RSS of a burst
(`lucene-index` example `live_vector_memory`, 4 indexing threads on 4 cores,
64 MB RAM buffer, a view opened every 100 ms, no commit until the end):

| Burst | realtime off | realtime on |
|---|---|---|
| 300k x 128-d (146 MiB of vectors) | 446 MiB | 497-501 MiB |
| 80k x 768-d (234 MiB of vectors) | 416 MiB | 422-467 MiB |

An IVF field (`IvfVectorsFormat`) keeps cluster lists over each
buffer's vectors instead (`lucene_codecs::buffer_lists::BufferLists`): the
clusters are the ones the field's last flush wrote (its centroids, routing
tree, radii and default probe depth), and one background task routes each
appended vector to its nearest centroid. A vector more than 1.5 radii from
it goes to an outlier list. A search of the view scores exactly the lists of
the `nprobe` clusters nearest the query (the field's default depth when the
query names none), doubles the probes while a filter leaves fewer than `k`
hits, and scores the outliers and the vectors not routed yet exactly. The
flush clusters the segment as it does with realtime off, so the segment is
byte for byte the same; a buffer before the field's first flush has no
clusters to route to and is scanned exactly. A list entry costs about 40
bytes a vector. Measured with the `lucene-index` example `live_ivf_search`
(100k vectors flushed, the next 100k buffered, clusters of 128, recall@10
against an exact scan of the buffer, one core):

| Data | exact scan p50 | lists, default probes: p50, recall | routing |
|---|---|---|---|
| GloVe 100-d (1837 clusters) | 2707 us | 866 us, 0.979 | 18 us a vector |
| fastText 300-d (1952 clusters) | 11443 us | 2552 us, 0.986 | 36 us a vector |

Twice the default probes, the depth first planned, reached 0.998 at about
twice the time; scored exactly, the default depth already finds more than a
segment's quantized search of as many clusters.

Chunks and tails with vectors write them flat, with no HNSW graph and no IVF
lists (`.vem` records no graph levels, the layout of a stock segment too small
for a graph, which Java's `Lucene99HnswVectorsReader` and the plugin's IVF
format also read exactly); a k-NN search of a buffer with a graph reads only
their deletes and filter matches. Chunks and tails with vectors are still
written as segments, not lean parts: about 1.3 ms per view for a tail of about
2.5k 128-d vectors.


### End to end on OpenSearch

`opensearch-plugin/e2e/bench_knn_realtime.py` (one shard, GloVe-100 L2,
100k vectors flushed, the next 100k indexed at 1.5k docs/s from one client
while two clients send k=10 searches, half filtered to 2% of documents, 20/s
each; recall@10 against every document acknowledged before the search; 4
cores). `check_knn_realtime.py` checks each method finds vectors written
after the last refresh.

| Method | mode | took mean (unfiltered / filtered) | recall@10 (unfiltered) | write to visible p50 | indexing CPU |
|---|---|---|---|---|---|
| lucene hnsw | refresh 1s | 2.3 / 1.9 ms | 0.845 | 558 ms | 55.3 s |
| lucene hnsw | realtime | 2.5 / 2.2 ms | 0.857 | 4.3 ms | 54.5 s |
| extended ivf | refresh 1s | 2.3 / 1.6 ms | 0.988 | 535 ms | 47.7 s |
| extended ivf | realtime | 2.8 / 2.5 ms | 0.993 | 4.5 ms | 47.7 s |
| extended hnsw rabitq | refresh 1s | 2.0 / 1.6 ms | 0.805 | 545 ms | 56.7 s |
| extended hnsw rabitq | realtime | 2.7 / 2.7 ms | 0.808 | 4.9 ms | 54.6 s |

In this k-NN workload, indexing CPU and memory were similar with realtime on
and off. The flush writes the graph kept over the buffer. k-NN derived source works under realtime: a
buffered document's `_source` is stored masked, as a flushed one's is, and its
vectors are put back from the buffer when it is read; a `_source` in another
content type than JSON is stored whole while buffered. With the same segments
and nothing buffered the realtime path costs 0.1 ms over the plugin's.
An index sort is refused with realtime search (the flush would renumber the
buffered documents).

## Searches Lucene answers

To Lucene a leaf of buffered documents holds no terms or values and every
document in it is deleted, so a search the native engine cannot run (a
`script` query, highlighting, `version`, `seq_no_primary_term`, `explain`,
inner hits, nested fields, a scoring multi-term rewrite) would miss them.
Before Lucene runs one, the view is handed to it once
(`ffi_live_view_lucene`, `LiveDirectoryReader.readByLucene`):

- each leaf of buffered documents gets a segment of them with postings: the
  view's full chunk (written as a search needing postings writes it, kept in
  memory and copied to a Java `ByteBuffersDirectory`), or, for a buffer
  flushed since the view opened, its published segment (waited for up to 30 s;
  the leaf's part copied out with `IndexWriter.addIndexes` when the segment
  holds more documents than the view saw). The view's deletes are its live
  documents; stored fields stay read through the view;
- the commit's leaves leave out the documents deleted since the commit (an
  update's old version), as the native search's masks do;
- the reader takes a new cache key, the aggregators built so far are built
  again, and the query is rewritten again, so nothing read before counts.

The cost is a chunk write with postings and a copy per leaf, once per view;
natively answered searches pay nothing.

## Measured search-side costs

1M-doc bench, indexing and closed-loop searchers together on a saturated
4-core box:

| Phase | Under load | Note |
|---|---|---|
| View open | ~0.5 ms | 0.03 ms of it is CPU; the rest is waiting |
| Snapshot of query terms | ~1 ms | time under slot locks, not decoding |
| Chunk writes | ~1.4 ms | mostly inline cuts on indexing threads |
| Lean view reader (sort/agg) | ~2.9 ms | chunks + snapshot + overlays + tail + append |
| Lean tail write | ~0.35 ms | idle: ~0.5 ms of a 0.9 ms term search |

## Not built yet

- Sealed 256-doc postings blocks in the buffer, in Lucene's `.doc` block
  format, so the snapshot reads them in place (idle micro: 113 to 41 us).
- A flush that reuses those blocks or the chunks; today the flush encodes the
  segment again from the postings streams.
