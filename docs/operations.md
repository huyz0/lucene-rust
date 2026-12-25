# Operating the accelerated-search plugin

Before the first restart, check the node version, installed plugins and the indexes
that could move onto this node. After restart, verify that the node loaded the
native library. Use the counters below to check which requests run natively.

For workload coverage, start with the [feature matrix](feature-matrix.md).
If the counters surprise you, check [query eligibility](accelerated-queries.md)
separately from the [engine that writes the shard](opensearch-engine.md).

## Requirements

| | |
|---|---|
| OpenSearch | **3.9.0** exactly (a plugin must match its node's version). Lucene 10.5.1, as that release bundles |
| JDK | the one OpenSearch 3.9.0 bundles (25); the plugin uses the Foreign Function & Memory API |
| Platform | Linux x86_64 or aarch64, glibc ≥ 2.34 (the `opensearchproject/opensearch:3.9.0` image has 2.34). No Windows or macOS |
| Other plugins | none that registers a `QueryPhaseSearcher` (`neural-search` does; OpenSearch accepts one per node). The security plugin works: native search, fetch and SQL run under each user's document-level, field-level and masking rules ([Security](../site/src/guides/scripts-and-security.md)) |
| Storage | a local file system, remote-backed storage, or searchable snapshots (search nodes with the `warm` role and `node.search.cache.size`, as on stock) |

## Install

Build the zip (or take it from a release): `scripts/opensearch-dist.sh`, then
`gradle -p opensearch-plugin bundlePlugin`. It carries `liblucene_ffi.so` for
each platform it was built with, plus `LICENSE` and `NOTICE`.

On every node:

```
bin/opensearch-plugin install file:///path/to/accelerated-search-0.1.0.zip
echo '--enable-native-access=ALL-UNNAMED' > config/jvm.options.d/accelerated-search.options
```

then restart the node (a rolling restart for a running cluster: see
[Upgrading](#upgrading-onto-the-plugin)). At startup the node loads the library
and checks its ABI version; a missing library, a wrong platform or a version
mismatch stops the node with one line naming the file and the platform. That is
the only way the plugin can stop a node.

Installation leaves existing data in place. After startup the plugin can serve
eligible searches immediately. When a shard opens, an index without an explicit
writer setting inherits `indices.engine.accelerated.default` (normally `true`).
If the accelerated writer refuses the configuration or creation mapping, an
index that inherits this default uses the standard engine instead.

Set `index.engine.accelerated: false` to opt out for one index. To keep the
standard writer for all indexes without an explicit choice, start the node
with `indices.engine.accelerated.default: false`.

## Vocabulary

The plugin's settings, stats and messages use four words, each for one thing:

| Word | Means | Where it appears |
|---|---|---|
| accelerated | the plugin's own execution path: its engine (writer, merges, realtime), query phase, fetch, analysis | `index.engine.accelerated`, `index.search.accelerated`, `index.fetch.accelerated`, stats `accelerated_*`, messages "the accelerated engine" |
| standard | OpenSearch's own engine, when a whole index or node uses it | stats `engines.standard` |
| fallback | OpenSearch's path for one query or fetch the accelerated path does not serve | stats `fallbacks.*`, `*.fallback` |
| extended | the k-NN engine with index types stock does not have (IVF, disk HNSW, RaBitQ/OSQ quantizers, partition clusters) | `method.engine: extended` only |

A `knn_vector` field on the stock `lucene` k-NN engine also runs accelerated;
only `extended` adds the extra index types. "Engine" means two things here:
`index.engine.accelerated` picks the index engine (how documents are
written), `method.engine` picks the k-NN engine. `extended` needs
`index.engine.accelerated: true`.

## Configure

| Setting | Scope | Default | Meaning |
|---|---|---|---|
| `index.search.accelerated` | index, dynamic | `true` | run this index's eligible searches natively. `false` sends every search to OpenSearch (counted as `disabled`) |
| `index.fetch.accelerated` | index, dynamic | `true` | read stored fields (`_source`, `_id`, `stored_fields`, get/mget) natively |
| `index.search.accelerated_shapes` | index, dynamic | `fast` | `all` also runs shapes measured slower on the accelerated path; every shape measures faster today, so the two agree |
| `index.search.approximation.exact` | index, dynamic | `true` | a `match_all` or `range` that OpenSearch would answer with its approximation (sorted by the range's field, `track_total_hits` not `true`) runs natively and returns the exact top hits, 4-5x faster. They can differ from OpenSearch's only in which documents of the last hit's value are kept when that value is tied across a BKD leaf: they are the hits OpenSearch returns with `track_total_hits: true` (see [benchmarks/newest-n.md](benchmarks/newest-n.md)). `false` keeps OpenSearch's approximate answer. With a leading numeric `sum`, `avg` or `median` sort, native search orders by the reduced values. Set `false` to use stock point skipping for ordinary top hits, including its possible skipped hits and shard errors. |
| `index.search.aggregation_segment_cache.enabled` | index, dynamic | `false` | keep each committed segment's collected aggregation part in the node's aggregation segment cache, so a dashboard repeated after a refresh collects only the new segments. Same results; see [the benchmark](benchmarks/agg-segment-cache.md) |
| `indices.aggregation_segment_cache.size` | node | `256mb` | bytes the aggregation segment cache keeps parts in across the indices that opt in; least recently used parts go first. `0` turns it off. Its counters are under `aggregation_segment_cache` in `GET /_plugins/accelerated/stats` |
| `indices.fetch.accelerated_reader` | node | `true` | read stored fields natively. The reader wrapper is installed unless the security plugin is present (it needs the index's one wrapper slot); then the engine reads stored bytes natively beneath the security plugin's own wrapper, so its field- and document-level security still applies |
| `index.engine.accelerated` | index, final | the node default | `true`: the index's shards are written by the accelerated engine. Set at creation; creation fails with the reason if the index's configuration is one the engine refuses |
| `indices.engine.accelerated.default` | node | `true` | the default of the setting above, for every index without its own setting: new ones, ones created before the plugin (on OpenSearch 3.x or 2.x), and system indices. An index that only inherits it stores no setting (a node without the plugin opens it unchanged) and falls back to OpenSearch's engine where the accelerated one would refuse it. `false` keeps OpenSearch's engine for every index that does not ask |
| `index.codec.stored_fields.recompress_on_merge` | index | `off` | accelerated engine, `index.codec: default`: merges write stored fields with a high-compression LZ4 match finder. Same LZ4 format, so OpenSearch's engine and stock Lucene read it; merged stored fields 9-28% smaller and fetches up to 30% faster, for about 1.4 CPU-s more per million log events indexed (see [benchmarks/settings-defaults.md](benchmarks/settings-defaults.md)). `false` writes stock's fast LZ4 (the default: on a warmed node recompression cost 6 CPU-s per 1M log docs, about 14% of indexing throughput). Values: `non_force` (every merge except an explicitly forced one, force merge and `_upgrade`, which copy chunks like stock), `on` (every merge; a force merge of 1M documents then takes 19.6 s instead of 5.9 s, 3.6x, for 434 instead of 479 MiB), `off` (default); `true` and `false` are accepted as `on` and `off`. With a 1 s refresh the force-merged index is 452 MiB (`non_force`) against 441 MiB (`on`), the force merge 8.1 s against 12.2 s. |
| `index.codec.index_format` | index (node default `accelerated_search.index_format` in `opensearch.yml`) | `auto` | accelerated engine: which Lucene release's index files are written. `auto` writes the newest format the Lucene on the node reads (10.5.x hosts such as OpenSearch 3.9 get 10.5 files; a 10.6 host gets doc-values format 3 with `.dvp` files and `segments_N` version 11, which a 10.5 node cannot open). `10.5` and `10.6` pin it; a value newer than the node's Lucene is refused. Read when the shard opens; segments already written keep their format and every node reads both. |
| `indices.engine.accelerated.node_enabled` | node | `true` | `false`: this node builds OpenSearch's engine even for accelerated-engine indices. Used for rolling back and for mixed clusters |
| `search.accelerated.direct.enabled` | node, at start | `true` | answer plain searches natively: single-shard ones straight from the REST layer, the others (several shards or nodes, or the security plugin installed) inside the search action after its filters: see [Direct search](#direct-search) |
| `breaker.indexing_buffers.limit` | node | 3 × `indices.memory.index_buffer_size` + `indices.store.page_cache.size` | circuit breaker for the accelerated writer's buffered documents, which the page cache's resident bytes are also charged to (never refused). A trip is a 429 on the indexing request |
| `-Daccelerated.fetch.source_prefilter=false` | JVM system property | `true` | stop dropping, natively, the `_source` members a request's includes and excludes drop before OpenSearch filters the rest. The results are the same either way; an escape hatch |
| `-Daccelerated.library.path=FILE` | JVM system property | the zip's `native/<os>-<arch>/` | load `liblucene_ffi.so` from elsewhere; for testing a custom build |

With `track_total_hits: false`, the response omits `hits.total`. Numeric zero keeps it.
For `track_total_hits: 0`, the value is zero and the relation is `gte` when there are matches
or when `size` is zero. An empty result with positive `size` reports `eq`.

`index.testing.fault_injection` exists for tests only. Do not set
it: with it on, a document carrying a `__accelerated_panic` field makes the
writer panic.

### SQL endpoint

`/_plugins/accelerated/sql` serves read-only SQL over one index with one shard, next to the stock `/_plugins/_sql`.
Node settings (static):

| Setting | Default | What it does |
|---|---|---|
| `plugins.accelerated.sql.enabled` | `true` | serve the endpoint |
| `plugins.accelerated.sql.arrow.enabled` | `false` | enable the experimental [Flight SQL pull route](../site/src/guides/flight.md) and worker pool on this node |
| `plugins.accelerated.sql.arrow.tables` | `[]` | Concrete index names for authorized Flight metadata discovery. |
| `plugins.accelerated.sql.direct` | `true` | answer from the REST layer when this node holds the index; never used with the security plugin, which sees the request through the transport action instead |
| `plugins.accelerated.sql.max_rows` | `10000` | the most rows a statement may return; a statement that returns more fails |
| `plugins.accelerated.sql.memory_limit` | `512mb` | what one table's operators (sorts, aggregations) may hold at once; also bounds the groups a group-by may make (256 bytes each) |
| `plugins.accelerated.sql.timeout` | `30s` | how long a statement may run before it stops with a 408; `0` for no limit |

What a statement allocates in the library, on every path (the router, the aggregation kernels and DataFusion's scans), is charged to the
node's `request` circuit breaker while it runs, as a search's is: a statement the breaker refuses fails with a 429, and so does a
group-by with more groups than `memory_limit` allows. A statement stops at its next checkpoint when its time limit passes.

### Hot rows (update coalescing)

`index.hot_tier.max_memory` (index setting, final, default `8mb` a shard, `0` = off) holds the latest version of rows that are
updated often in a small, bounded buffer, so the versions in between are never inverted. Rows updated once or
rarely, trickle updates and bulk updates never enter it: a row is held only after it is updated faster than
`index.hot_tier.min_update_rate` (updates per second per row, default `1.0`, range 0.5 to 100). Heat is tracked in a
sketch that costs nothing while a shard sees no updates, is allocated stripe by stripe as updates arrive,
grows with the number of distinct rows updated (never past an eighth of `max_memory`) and is freed once its
counts have decayed; held operations are counted against `max_memory` until applied, and an operation that
does not fit is written through at once, so the cost degrades to today's speed. The byte count is walked from each
held operation and checked against a counting allocator (0 to 10% above what the allocator holds).

What it changes, and what it does not:

- **Many shards.** A shard builds its tier on its first update of a row (about 7 KB), so a shard nothing updates
  holds nothing and its refresh skips the tier. The node setting `indices.hot_tier.max_memory` (a size or a
  percentage of the heap, default `2%`, native memory; `0` lifts it) bounds every shard's tier together: each
  shard holding anything may take the limit divided by the number of such shards, so 100,000 busy shards hold
  what one does, and what does not fit is written through at the normal cost.
- **Visibility.** A held update is applied at the next refresh, flush, commit or realtime view, and a refresh is
  when any update becomes searchable, so search results are the same as without the tier. `GET` by id reads the
  version map as before.
- **History.** Every update the tier drops leaves a small no-op tombstone with its sequence number and primary term
  (as `Engine.NoOp` writes), hidden by the soft-deletes field, so replicas and cross-cluster replication read a
  history with no gap. When the no-op cannot be built the dropped update is written whole.
- **Failures.** The documents a held update will add count against the document limit when it is acknowledged, so
  applying it later cannot be refused for that. If applying a held update fails anyway (an I/O error), the writer
  reports it on every later write and cut, and the shard fails as it does for any writer error.
- **Intermediate versions.** The versions a newer update replaced within one refresh are not in the segments.

### Language data packs

The plugin's `japanese`, `korean` and `chinese` tokenizers
(Lucene's `JapaneseTokenizer`, `KoreanTokenizer` and `HMMChineseTokenizer`,
run in Rust on the index and query side alike) need their dictionaries,
which the plugin zip leaves out to stay small. Opt a node in per language:

```
scripts/make-data-packs.sh /tmp/packs     # kuromoji/ nori/ smartcn/ morfologik/ stempel/
cp -r /tmp/packs/kuromoji "$OPENSEARCH_PATH_CONF/accelerated-search/packs/"
```

The plugin reads `<config>/accelerated-search/packs/<pack>/` first, then the
plugin's own `packs/` (a zip built with `gradle bundlePlugin -PdataPacks`
carries all of them, about 21 MB). Restart the node after adding a pack. A
tokenizer whose pack is missing is not registered (OpenSearch builds every
registered tokenizer for every index), so an index naming it is refused as
naming an unknown tokenizer; the node logs at startup which pack it lacks:
`[japanese] not registered, its data pack [kuromoji] is not installed`.
A library built with `cargo build --release -p lucene-ffi --features
embedded-data` has every pack compiled in and needs no directory.

### Memory

The plugin allocates native memory the JVM heap does not see. Leave headroom
beyond `-Xmx` for it:

- **Search**, per segment of 10,000 documents or more: the query cache (at most
  1,000 entries and 16 MB per segment, and `indices.queries.cache.size`
  across every segment of the node, least recently used sets evicted first,
  whichever segment holds them). The query-cache charge includes stored keys,
  cache entries, and match-set payloads. A zero budget bypasses cache
  materialization. Sorted searches use decoded sort columns
  (at most 32 MB per segment and 512 MB per process). Both are freed with the
  segment.
- **Each native search, aggregation and rescore** is charged to OpenSearch's
  `request` circuit breaker while it runs, as OpenSearch's own aggregators
  charge it: the library counts what the call allocates and asks the breaker
  for more as it grows (at least 1 MB, then an eighth of what it holds). A
  refused charge stops the call at its next checkpoint (every 1,024 documents
  an aggregation collects, and before a count array sized by a field's
  cardinality) and the search fails with the breaker's
  `circuit_breaking_exception`, a 429, rather than running again on Lucene.
  Native aggregation results count against `search.max_buckets` as
  OpenSearch's do (`too_many_buckets_exception`).
- **The node's bound**, `indices.memory.off_heap.limit` (dynamic): everything
  the library holds outside the heap -- indexing buffers, caches, running
  requests. `auto` (the default) is half of what the machine or container
  (the JDK reads the cgroup limit) leaves after the heap and the page cache
  budget, at least 256 MB; `0` turns it off. Past it, native searches fail
  with a 429 until memory is freed; indexing goes on under its own breaker.
  `GET /_plugins/accelerated/stats` reports it under `off_heap_memory`: bytes
  held and the most held, the requests each bound stopped, the query caches'
  bytes and evictions, and the largest request seen.
- **Indexing**, per Rust-engine shard: the buffered documents until the next
  refresh. The writer flushes at `indices.memory.index_buffer_size` and
  stalls indexing at twice that, as Lucene's does; the `indexing_buffers`
  breaker (three times the buffer by default) refuses documents beyond it.
  The real-memory parent breaker does not see them.
- **Reads**: segments are memory-mapped, as OpenSearch's `mmapfs`/`hybridfs`
  do, so they count as page cache, not process memory. A compound (`.cfs`)
  segment is read into memory instead, while a native reader holds it.
  OpenSearch's small, freshly flushed segments are usually compound.
  The plugin also maps the positions (`.pos`) and stored fields (`.fdt`,
  `.fdx`) that stock's `hybridfs` reads with ordinary reads, so after phrase
  queries and fetches its file-backed resident size (`RssFile` in
  `/proc/PID/status`) is higher than a stock node's. On a 40M-document
  index after a search pass of phrase, span, `multi_match`, sort and
  size-100 shapes, the plugin node held 854 MiB of mapped index pages
  (550 MiB of them `.pos`) against 331 MiB on stock, with anonymous memory
  level (2.4 GiB on the plugin, 2.5 GiB on stock). The pages are the kernel's
  page cache, shared and reclaimable under pressure, and a stock node's
  reads leave the same bytes in the cache; so compare nodes by anonymous
  memory (`RssAnon`) or by the cgroup's total, not by RSS.

### Heap size

The heap keeps OpenSearch's own work: bulk and search requests while they
are handled (parsed `_source`, `IndexRequest`s, responses), translog writes,
cluster state and mappings, aggregation reduction, and the request and
fielddata caches. The accelerated engine takes Lucene's indexing buffers out of it,
so a plugin node needs less heap than a stock node for the same indexing
load. On the 1M-document benchmark (`scripts/bench-opensearch.sh`, one shard,
four bulk clients), the most the heap held after a young collection during
the load was 180 to 260 MB on the plugin node against 360 to 730 MB on a
stock one, and both held about 60 MB once the load ended.

The JVM's resident memory follows `-Xms`/`-Xmx`, not what the heap holds:
G1 touches the whole committed heap as it moves its young generation through
it. Sizing the heap to the node's need is what lowers a plugin node's
memory; the native memory listed above comes on top of it.

`indices.memory.index_buffer_size` is a share of the heap (10% by default),
and the Rust writers flush at it. When you shrink the heap, set the buffer as
a size (for example `200mb`) to keep the same flush size.

## Watch

### Stats

```
GET /_plugins/accelerated/stats
```

This is per node. Its counters are totals since the node started:

| Field | Meaning | Healthy |
|---|---|---|
| `accelerated_queries` | searches answered on the accelerated path | most of your searches ([below](#how-much-runs-native)) |
| `fallbacks.<reason>` | searches OpenSearch answered, by reason ([the list](feature-matrix.md#falls-back-and-why)) | stable; a reason you did not expect is a query shape to look at |
| `accelerated_errors` | accelerated calls that failed and were re-run on the fallback path | **0**. Each one is logged; see [Failure signatures](#failure-signatures) |
| `open_accelerated_readers` | accelerated readers held (one per open searcher reader) | tracks refreshes; steady growth under steady traffic is a leak |
| `accelerated_fetches` | documents whose stored fields (`_source`, `_id`, `stored_fields`) the native reader served in fetch and GET | grows with hits returned |
| `accelerated_sequential_fetches` | the part of `accelerated_fetches` read as a run of adjacent hits, decoded once per compressed block | |
| `fetch_nanos.accelerated`, `fetch_nanos.fallback` | total time spent reading stored fields on each path, in nanoseconds | `fallback` near 0 |
| `query_phase_nanos.accelerated`, `query_phase_nanos.fallback` | total query-phase time (finding and scoring matches, aggregating) on each path, in nanoseconds | |
| `analyzed_values.accelerated`, `analyzed_values.fallback` | text field values the accelerated writer analysed (split into terms) natively, and those analysed by OpenSearch's analyser in Java because that analyser has no native counterpart | `fallback` near 0 |
| `engines.accelerated` | shard copies on this node served by the accelerated engine | matches the accelerated-engine shard copies placed here |
| `engines.accelerated_follower` | cross-cluster replication follower shards served by the accelerated engine | one per such follower |
| `engines.standard` | shard copies of accelerated-engine indices served by OpenSearch's engine instead (fallback or `node_enabled: false`) | 0 unless you rolled back |
| `engines.nrt_replica` | segment-replication replicas, which copy segments from their primary and run OpenSearch's read-only engine | one per such replica |
| `engines.accelerated_indexer` | accelerated engines wrapped so they can act as segment-replication primaries or CCR followers | |

Example: a reading of `{"accelerated_queries": 9800, "fallbacks": {"query_ScriptScoreQuery": 200}, "accelerated_errors": 0}`
means 98% of searches ran natively and every fallback was a `script_score` query.

### How much runs native

`scripts/fallback-report.py [URL]` reads every node's stats and prints the
native share and each fallback reason's share. Take two readings under real
traffic and report the difference between them:

```
scripts/fallback-report.py http://node:9200 --save before.json
# ... an hour of traffic ...
scripts/fallback-report.py http://node:9200 --since before.json
```

A node restarted between the readings is counted from zero again.

### Logs

Every plugin message starts with `lucene-rust:` (the accelerated engine's own
messages are OpenSearch's engine messages: it is `InternalEngine` with the
writer swapped out).

## Failure signatures

A native search never fails a request OpenSearch could answer. A native
failure is logged and counted, and the search runs again on OpenSearch's path:

```
accelerated-search: native search failed (<status>), re-running on Lucene: <message>
accelerated-search: native sorted search failed (<status>), ...
accelerated-search: native aggregation failed (<status>), ...
accelerated-search: native stored fields failed (<status>), reading with Lucene: <message>
accelerated-search: native reader open failed for [<path>] (<status>): <message>
```

`<status>` is the FFI status code:

| Code | Meaning |
|---|---|
| 4 `Io` | reading a file failed |
| 5 `Decode` | a file did not decode as the format says: a corrupt index, or a format this build does not read |
| 6 `Search` | the query could not run on this index |
| 9 `Panic` | a Rust panic, caught at the boundary. Always a bug: report it with the message |
| 10 `InvalidArgument` | the plugin sent something the library rejected: a plugin/library mismatch, or a bug |
| 11 `HandleLimit` | too many native handles open: a leak. `open_accelerated_readers` will show it |
| 1-3, 7, 8 | internal argument errors; report them |

A few `accelerated_errors` against a corrupt shard are expected: OpenSearch's own
path then fails the same way. A steady rate on healthy shards is a bug. To stop
it while it is investigated, set `index.search.accelerated: false` on
the affected index; this takes effect at once and needs no restart.

**The accelerated engine** reports writer failures as OpenSearch reports
`IndexWriter` failures, with the operation and status in the message:

```
<operation> failed in the accelerated writer (status <code>): <message>
```

- A **document the engine refuses** (for example, a completion field,
  see [the list](opensearch-engine.md#what-it-refuses)) is a 400 on that
  document. The shard carries on.
- A **breaker trip** is a 429 on the request; retry with backoff, as for any
  OpenSearch breaker.
- A **panic** (`status 9`) or an I/O failure inside the writer is *tragic*,
  exactly as a tragic `IndexWriter` exception is for OpenSearch's engine. The
  shard copy fails and OpenSearch recovers it (from its translog, or from
  another copy), then carries on. Acknowledged writes are not lost.
  `scripts/verify-opensearch.sh --engine` proves this with an injected panic.

## Upgrading onto the plugin

A rolling procedure. Rehearsed end to end, and timed, by
`scripts/verify-rollback.sh` (three nodes, every acknowledged write and a fixed
set of answers checked after every step; timings below).

1. **Install the plugin, one node at a time.** For each node: disable shard
   allocation (`cluster.routing.allocation.enable: primaries`), flush, stop the
   node, install the plugin and the JVM option, start it, wait for it to join,
   re-enable allocation and wait for green. Each shard of an existing index
   moves onto the accelerated engine as it starts on an upgraded node: it
   inherits `indices.engine.accelerated.default` (on), stores no setting, and
   keeps its stock segments, which the accelerated engine reads and merges as
   they are. While the restart runs, an index has copies on both engines,
   which replicate to each other. Indices created on OpenSearch 2.x move too:
   their Lucene 9 segments are read and merged as they are, a force merge
   merges them into Lucene 10.5 segments, and `POST /<index>/_upgrade`
   rewrites each one on its own, as OpenSearch's engine does. Eligible searches run natively from the moment a shard is on an
   upgraded node. To keep existing indices on OpenSearch's engine, start the
   upgraded nodes with `indices.engine.accelerated.default: false`.
2. **Check.** Watch `accelerated_errors` (0) and the fallback mix
   (`fallback-report.py`). To take native search back off one index, set
   `index.search.accelerated: false` on it.
3. **Pin an index to the accelerated engine** (optional). With the default
   on, there is nothing to do. With `indices.engine.accelerated.default: false`,
   an index asks for the engine at creation (`index.engine.accelerated` is
   final), so an existing one moves by reindexing into a new one:
   ```
   PUT new-index   { "settings": { "index.engine.accelerated": true, ... }, "mappings": ... }
   POST _reindex   { "source": { "index": "old-index" }, "dest": { "index": "new-index" } }
   POST _aliases   { "actions": [ { "remove": { "index": "old-index", "alias": "app" } },
                                  { "add":    { "index": "new-index", "alias": "app" } } ] }
   ```
   Writes that arrive during the reindex must go to both, or be replayed, as
   for any reindex migration. An index created this way carries the setting,
   so removing the plugin later needs the reindex in step 3 of rolling back.

## Rolling back

These steps assume ordinary Lucene 10.5 segments. Before switching readers,
check every mapping, setting and stored format. Extended vector formats,
adaptive doc values and encrypted stores need compatible readers. Reindex
unsupported mappings into a compatible destination while the source can
still read them, then verify the destination on the intended build. A force
merge alone cannot convert an extended vector mapping to a Lucene one.

1. **Stop using the accelerated engine.** Rolling restart with
   `indices.engine.accelerated.node_enabled: false` on every node. OpenSearch's engine
   now serves the Rust-written shards. Writes and searches continue
   throughout.
2. **Rewrite the Rust-written segments** (optional): force merge each
   accelerated-engine index to one segment. Afterwards everything on disk was written
   by OpenSearch's engine.
3. **Move each index created with `index.engine.accelerated: true` to one
   without it**, by reindex and an alias swap, as in the adoption step:
   ```
   PUT restored-index  { "settings": { ... without the plugin's settings ... }, "mappings": ... }
   POST _reindex        { "source": { "index": "rust-index" }, "dest": { "index": "restored-index" } }
   POST _aliases        { "actions": [ { "remove": { "index": "rust-index", "alias": "app" } },
                                       { "add":    { "index": "restored-index", "alias": "app" } } ] }
   DELETE rust-index
   ```
   This step is required before a rolling removal. The setting is final, so
   it cannot be taken off the index. A node without the plugin refuses a shard
   of an index that carries it: allocation fails with `unknown setting
   [index.engine.accelerated]`, and the replicas stay unassigned. The
   rehearsal hit exactly that before this step existed.

   Indices that only inherited `indices.engine.accelerated.default` carry no setting
   and need nothing. Nor do indices that never used the accelerated engine.
4. **Remove the plugin.** Rolling restart onto nodes without it
   (`bin/opensearch-plugin remove accelerated-search`, and remove the JVM option).

A full-cluster restart can replace steps 3 and 4: stop every node, remove the
plugin, start them all. OpenSearch archives unknown index settings
(`archived.index.engine.accelerated` and the like) when it loads the cluster metadata at startup.
That route costs downtime instead of a reindex, and the rehearsal did not run
it.

To take native search off without restarting anything, set
`index.search.accelerated: false` (and `index.fetch.accelerated:
false`) on the indices concerned.

### Timings

Measured by `scripts/verify-rollback.sh` on three nodes (one host, 1 GB heap
each). The index held 200,077 documents (3 shards, 1 replica), about 200,300
after later writes. Writes, updates and deletes ran between the steps. After
every step each index held exactly the acknowledged documents, and 60 query
shapes answered as before. The final run passed all 1,058 checks.

| Step | Time |
|---|---|
| Rolling restart onto the plugin (per node, flush to green) | 17.9 – 19.5 s |
| Adoption: reindex into a accelerated-engine index, alias swap | 33.8 s |
| Rolling restart with `indices.engine.accelerated.node_enabled: false` (per node) | 17.3 – 20.7 s |
| Force merge of the Rust-written index to one segment | 5.2 s |
| Reindex into an index without the plugin setting, alias swap | 24.0 s |
| Rolling restart onto OpenSearch without the plugin (per node) | 17.4 – 18.7 s |

A reindex scales with the index size and a restart with its recovery time.
Plan them on your own data: these are one host's numbers at 200,000 small
documents.

The rehearsal found two defects, both fixed before these numbers:
- On a accelerated-engine index with deletes, a fetch of adjacent documents failed
  the shard. The soft-deletes reader was not a `CodecReader`, which
  OpenSearch's sequential stored-fields path needs.
- The procedure above lacked step 3.

## Known limits

- **A native search stops at its `timeout` between windows of documents**,
  answering what it collected, flagged `timed_out` (see
  [the details](accelerated-queries.md#known-limits)). A task cancelled
  while the call runs (the tasks API, search backpressure) stops at the call's
  next checkpoint, within about 100 ms.
- **The native query cache** takes `indices.queries.cache.size` as its node
  budget, but its sets are not in the `query_cache` section of
  `_nodes/stats`; the plugin's stats report them.
- **A fetched document is charged to the request breaker.** Its bytes count
  twice (the copy on the heap and the one in the response) for the length of
  the fetch phase, so concurrent fetches of very large documents are refused
  with `circuit_breaking_exception` (429) rather than running the heap out:
  eight concurrent 300 MB fetches on a 2 GB heap answer two and refuse six,
  where the standard path ends the node. The native read itself counts
  toward the request breaker and `indices.memory.off_heap.limit`. A document
  is still decompressed whole, so `_source: false` on a 100 MB document costs
  about 240 ms (Lucene stops before the `_source` field).
- The **accelerated engine** commits on refresh. On update-heavy indices
  scores can differ from OpenSearch's
  engine until a force merge. See
  [where it behaves differently](opensearch-engine.md#where-it-behaves-differently)
  and the [compatibility ledger](compatibility.md).
- **Codecs**: segments written with Lucene's default codec of 9.0 to 10.5 are
  read natively, with any of its stored fields: LZ4 (`default`), DEFLATE
  (`best_compression`), or the custom-codecs plugin's `zstd` and
  `zstd_no_dict`. Segments with a custom per-field format (`completion`) or
  the stock k-NN plugin's codec are answered by OpenSearch. The accelerated
  engine writes those four codecs; `zstd` needs the bundled
  `opensearch-custom-codecs` plugin installed, as it does for OpenSearch's own
  engine.

## Verifying a build

Before rolling a new build out, run the proofs a release is held to:

| | |
|---|---|
| `scripts/docker-test.sh gate` | the workspace gate: lint, tests, coverage, fixtures, licences |
| `scripts/verify-opensearch.sh --yaml` | a real 3.9.0 node: native against OpenSearch's answer, SIGKILL, force merge, OpenSearch's REST YAML suites |
| `scripts/verify-opensearch.sh --engine --yaml` | the same with every index on the accelerated engine |
| `scripts/verify-opensearch-cluster.sh` | three nodes: replication, recovery, failover, relocation between the engines |
| `scripts/verify-rollback.sh` | this page's upgrade and rollback |

## Direct search

A cheap search spends most of its time in OpenSearch's request path: about 0.3 ms of REST and netty and 0.6 ms of the
search action (index resolution, shard iterators, the query phase's hand-off to the search pool, the fetch phase, the
response objects), on every engine. `search.accelerated.direct.enabled` (node setting, read at start, default `true`; `false` turns it off) answers eligible searches in the REST layer instead: OpenSearch's own code parses and builds the query, the
native engine runs it and reads the hits' `_id` and `_source`, and the response is written as JSON. On cheap
shapes (term, keyword, range, ids, wildcard, prefix, exists, filters) that takes the plugin from 1.0-1.4x to 2-3x
of OpenSearch's time; results are the same ids, scores, totals and sources.

A request is answered directly when all of these hold, and otherwise goes to OpenSearch unchanged:

- the URL is `/<index>/_search` where the index expression is a concrete name, or an alias, wildcard or list that
  resolves to exactly one index with no filtered alias on it (several indices, remote clusters and filtered aliases go
  to OpenSearch), with only the query-string parameters listed below;
- the index is a one-shard accelerated-engine index with `index.search.accelerated` on, no realtime search, no derived
  source and no nested fields;
- the index has no read block and no default search pipeline;
- the body is only `query`, `size`, `from`, `track_total_hits`, `_source`, `min_score`, `search_after` (with `from` 0),
  `docvalue_fields` (named fields, not patterns, not `use_field_mapping`), `stored_fields` (`_none_`, or names that are not stored fields; not
  next to a body `_source`) and a
  `sort` of field, `_score`, script or geo-distance keys (not nested ones), with `from` + `size` at most 100, or a
  `size: 0` request whose `aggs` are only top-level `min`, `max`, `sum`, `avg`, `value_count`, `stats` or `extended_stats`
  on numeric or date fields and `terms` on keyword fields (default order, no `include`/`exclude`, no script, `missing` or
  sub-aggregation; under concurrent segment search, the default `auto` mode, only on one segment with a `match_all` query or `track_total_hits: false`, where its per-slice `terminated_early` is known), with the total counted in the same pass,
  or any other `aggs` with `from` + `size` at most 100, which run the shard's own query and fetch phases in process and OpenSearch's reduce (no `post_filter`, highlight, stored fields that are mapped `store: true`, script fields, `track_scores`,
  `terminate_after`, `timeout`, rescore, collapse ...), and the native encoder accepts the query and the sort;
- the query string holds only `size`, `from`, `track_total_hits`, `_source`, `_source_includes`, `_source_excludes`,
  `rest_total_hits_as_int` (with an exact total), `preference` (not `_only_nodes`, `_shards` or the like), `routing`,
  `typed_keys`, `request_cache`, `allow_partial_search_results` (explicit `true` or `false`)
  or the other parameters that cannot change one shard's answer. A direct response includes the sole
  shard. OpenSearch handles invalid values and requests the plugin cannot answer.

What a direct search does not go through: request authorization (so it is never on when the security plugin is
installed). It keeps the rest of the search action's safety (`DirectGuard`): it is registered as an
`indices:data/read/search` task before it queues on the search pool, so `_tasks` lists it and `_tasks/<id>/_cancel`,
search backpressure or a closed client connection cancel it, and the native collection stops at its next checkpoint;
what its native calls allocate and the documents it fetches are charged to the request circuit breaker. A cancellation or
a breaker refusal is the request's answer (`task_cancelled_exception`, 429 `circuit_breaking_exception`), not a reason
to run it again on the search action. When the cluster sets `search.default_search_timeout` or
`search.cancel_after_time_interval`, which it does not implement, every request goes to the search action. It counts in
the index's search statistics and writes the query slow log at the index's thresholds. `GET /_plugins/accelerated/stats` counts them as `direct_searches`.
`benchmarks/native-node/direct_safety_check.py` checks all of this on a running node.

The same endpoint reports `direct_fallbacks` by reason. The action filter counts one decision
when it hands a search back to OpenSearch. For example, `window` counts unsupported pages,
`shard_declined` counts a shard opting out, and `shard_failure` counts failed shard work.
A REST request that succeeds through the direct action filter counts only as a direct search.
Cancellation and breaker failures end the request without a retry.

With several shards, or with the security plugin installed, the same body rules apply (minus aggregations,
`docvalue_fields` and `stored_fields`) one step later, in an action filter ordered last on `indices:data/read/search`
(`DirectShardSearch`): authorization, audit and the task are the search action's, and the native calls run under the
same cancellation and request breaker as above (the per-node shard request is a child task, cancelled with its parent). Shards are searched where the chosen
copy lives (a local copy first unless `preference` is set), other nodes through
`indices:data/read/search[accelerated/direct]`, one request per node returning top `from + size` hits with their sources.
A user's document-level query, read from the security plugin's directory reader (`dlsQuery`), is added to the
native query as a required clause, as the security plugin's shard phase adds it for searches (it does not filter the
reader for search actions). A shard whose reader carries field-level security, field masking, compliance read history
or an unknown wrapper declines and the request goes on to the search action unchanged.

To see which work belongs to the plugin and which stays with OpenSearch, [review the two execution paths](../site/src/using.md).
