# The accelerated engine in OpenSearch 

An OpenSearch 3.9.0 shard can use the [plugin’s accelerated writer](../site/src/using.md) to index documents
and merge segments. A search on that shard can still run through standard
Lucene. The plugin makes a [separate decision for each query](accelerated-queries.md).

Before changing the writer, check which settings the shard needs and where
its replicas may run. Those choices determine whether another node can take
over the shard.

## What it is

`AcceleratedEngine` **is** `InternalEngine`, with the writer swapped out.
`opensearch-plugin/tools/derive_engine.py` copies `InternalEngine` from the
pinned OpenSearch sources and patches only the places that touch Lucene's
`IndexWriter`. Every patch must apply exactly once, so a new OpenSearch
release fails the derivation instead of silently producing a different engine.
The package-private helpers it needs are copied unchanged.

So sequence numbers, the local checkpoint, the version map and optimistic
concurrency control, the translog, commit user data, history retention and
safe commits all come from OpenSearch's own code, not from a reimplementation.

The writer side works like this:

| Concern | How |
|---|---|
| Documents | Inverted in Java by `DocumentEncoder`, a port of `IndexingChain` / `FreqProxTermsWriterPerField` / `FieldInvertState`, including payloads, and norms through the index's `Similarity`. The inverted fields cross JNI as one blob per operation, and Rust writes them as explicit documents (`lucene-index/src/index_writer/explicit.rs`). |
| Updates and deletes | `softUpdateDocuments`: the new document (or delete tombstone) is added, and every earlier document with the `_id` gets `__soft_deletes`, atomically. |
| Refresh | A Rust **commit**, carrying the live commit data. Indexing continues while it runs. The writer reads the commit data through an upcall after it has flushed the buffered documents, as `IndexWriter.commit` reads `liveCommitData` after `flushAllThreads`, so the recorded `max_seq_no` covers every flushed operation. The engine's readers are Java `StandardDirectoryReader`s opened on those commits and reuse every unchanged segment reader. `SoftDeletesReader` applies soft deletes the way `IndexWriter`'s NRT readers do, and keeps fully soft-deleted segments for the history they hold. |
| File lifetime | OpenSearch's `CombinedDeletionPolicy` runs in Java and names the commits to drop, and Rust deletes them. A reader pins its commit's files until it closes (`hold_commit` / `release_files`). |
| Merges | The Rust writer's `TieredMergePolicy`, run on a `ConcurrentMergeScheduler` configured from `index.merge.scheduler.*`, with `SoftDeletesRetentionMergePolicy`, `PrunePostingsMergePolicy` and `RecoverySourcePruneMergePolicy` ported. The minimum retained sequence number comes from OpenSearch's `SoftDeletesPolicy` at every commit and force merge. The upgrade API (`POST /<index>/_upgrade`, `only_ancient_segments`) rewrites each segment an older Lucene wrote on its own, as `OpenSearchMergePolicy` does. |
| Memory | The buffered documents' RAM is accounted to the `indexing_buffers` circuit breaker. Its limit, `breaker.indexing_buffers.limit`, defaults to three times `indices.memory.index_buffer_size` (30% of the heap by default) plus `indices.store.page_cache.size`, because the page cache's resident bytes are charged to it too, without ever refusing anything. The writer stalls indexing once its buffered and flushing bytes pass twice its RAM buffer, as Lucene's `DocumentsWriterStallControl` does, so the limit sits above that bound. Only a primary indexing operation whose sequence number is allocated locally can trip it, and the trip is a 429 on that document. CCR replay, replicas, recovery, deletes, and the no-op that records a refused write are accounted without tripping it. A CCR follower leaves the decision to fill a sequence number with a no-op to the leader. The parent breaker adds these bytes in only with `indices.breaker.total.use_real_memory: false` (the default real-memory parent measures the heap, and these bytes are native). |
| Failure | A Rust panic is caught at the FFI boundary. The writer records it as tragic, the engine fails that one shard, and OpenSearch recovers the shard from its translog. |
| `maxDocs` | Enforced by the accelerated writer (`IndexWriter.MAX_DOCS`, or the engine's lower limit), with Lucene's message. |

## Turning it on

| Setting | Scope | Meaning |
|---|---|---|
| `index.engine.accelerated` | index, final | `true` serves the index's primaries and document-replication replicas with the accelerated engine. If the index is configured in a way the accelerated writer refuses (below), creating the index fails with the reason. |
| `indices.engine.accelerated.default` | node | On by default; `false` opts the node out. Sets the default of the index setting above, so every index without its own setting (system indices included) uses the accelerated engine **where it can**. An index that only inherits this default is served by OpenSearch's engine instead if it needs something the accelerated writer refuses: a refused index configuration, or a creation mapping with a field whose documents it refuses. |
| `indices.engine.accelerated.node_enabled` | node | `false` makes the plugin build OpenSearch's own engine for accelerated-engine indices on this node, for a mixed cluster during a rollout or rollback. Rust-written segments are ordinary Lucene 10.5 segments, so either engine takes over a shard from the other. |
| `index.testing.fault_injection` | index, final | Test only: a document with a `__accelerated_panic` field makes the writer panic. |
| `index.segment_partition.field` | index, final | Names a field whose value is each document's partition, like a partitioned table's partition key: see [Partitions](#partitions). Empty (the default) partitions nothing. |

`GET /_plugins/accelerated/stats` counts the engines built, as
`engines.accelerated`, `engines.standard` and `engines.nrt_replica`.

## Partitions

With `index.segment_partition.field` set, every segment of a shard holds
the documents of one partition, and merges never mix partitions, so a
partition's documents stay together on disk however many partitions share
the shard. Use it instead of an index per partition, which multiplies
shards and their memory.

- A document's partition is the field's value on the document (on the root
  of a nested block): a keyword's or ip's value, or a numeric's or date's.
  Documents without a value, and delete tombstones, share the default
  partition.
- The writer keeps one indexing buffer per partition in flight, up to 1024
  of them, all under the shard's indexing buffer: when that fills, the
  largest is flushed, and a refresh flushes them all, one segment per
  partition. Past 1024 partitions in flight, a buffer of another partition
  is flushed to make room, so segments get small.
- Each segment records its partition the way OpenSearch's context-aware
  segments do (the `bucket` attribute on the segment and on `_id` and
  `_seq_no`), and merges are chosen per partition, as
  `CriteriaBasedMergePolicy` does. OpenSearch's own engine therefore reads
  and merges these segments alike, and stock Lucene reads them as any other.
- A document's partition is the smallest value when it has several. Bytes
  that are not UTF-8 (an ip's) are recorded as `0x` and hex. A value held
  only as analyzed text is refused.
- A document may move to another partition on update: the earlier version is
  soft deleted wherever it is.
- The default partition is recorded as `-2`, as OpenSearch records it, so a
  partition whose value is `-2` shares segments with it.
- An index served by OpenSearch's engine (a fallback, or
  `indices.engine.accelerated.node_enabled: false`) ignores the setting.
- OpenSearch's own context-aware setting (`index.context_aware.enabled`, with a
  `context_aware_grouping` script) is still refused.

## Index sorting

`index.sort.*` is served natively: every segment is flushed and merged in the
sort's order, with OpenSearch's parent field (`__nested_parent`) keeping each
nested block whole, so the segments are those OpenSearch's own writer would
write. Sorting by a keyword partition field (`index.sort.field: tenant`) puts
each partition's documents side by side: a `term` filter on the sort's first
field is then matched as that run of doc ids, checked against the term's
postings, and the other clauses skip straight to it.

## Derived source

`index.derived_source.enabled` (and `index.derived_source.translog.enabled`)
works as on OpenSearch's own engine: `_source` is not stored, and OpenSearch's
mappers rebuild it at fetch from doc values and stored fields, so searches,
gets, `top_hits`, updates and reindexing return what a stock node returns and
the shard is the same size. What the mappers read comes from the native
reader: a leaf of such an index keeps the last document it read, so the one
read per rebuilt stored field becomes one read per hit, and a hit's doc
values come back in one native call (`ffi_jvm_reader_doc_values_alloc`) for
every field asked for. The fetch phase's `docvalue_fields` are read the same
way in every index. An iterator walked as a scan (`nextDoc`, `advance`, or
more than 128 documents) hands over to the segment's own.
With `index.search.realtime.enabled`, a buffered hit's doc values come
from the writer's buffers (`ffi_live_view_doc_values_alloc`), so its derived
`_source` and `docvalue_fields` are those it has once refreshed.

## Leaner sequence numbers

Every document carries `_seq_no`, which stock OpenSearch indexes twice: as a
point (for the range queries recovery and history use) and as doc values. Two
opt-in index settings, both fixed at creation, trim it, after Elasticsearch's
`index.seq_no.index_options` (9.1) and `index.disable_sequence_numbers` (9.4):

| Setting | Meaning |
|---|---|
| `index.seq_no.index_options` | `points` (default) as stock. `doc_values_only` writes `_seq_no` as doc values with a skip index and no points. Recovery, history snapshots and every search on `_seq_no` (`range`, `term`, `terms`, sorts, aggregations) answer exactly as stock: the engine's own ranges read the doc values, a search's `_seq_no` clause runs on them natively, and the shard's readers show them to Lucene as points, so OpenSearch's point queries rewrite and match as before. |
| `index.disable_sequence_numbers` | Needs `doc_values_only`. Merges also write `UNASSIGNED_SEQ_NO` (-2) and `UNASSIGNED_PRIMARY_TERM` (0) for every document below the shard's retained minimum (the operations soft-deletes retention no longer keeps for replicas and recovery), so those values compress to nothing. Replication, recovery and history above the minimum are unchanged. |

With `disable_sequence_numbers`, a document whose history is gone reports no
`_seq_no` or `_primary_term` in a get or a search hit (`seq_no_primary_term`),
`if_seq_no` writes on it conflict, an `_update` of it runs without a
sequence-number check (as for an index without them), and a search on
`_seq_no` sees it as -2. Use it for append-mostly data such as logs; keep
`doc_values_only` alone where clients rely on optimistic concurrency.
The segments of both stay readable by stock Lucene. Both need the accelerated engine:
a node that would open such an index with OpenSearch's engine refuses it,
since that engine runs its history and retention ranges on `_seq_no` points.
Segment-replication replicas and realtime-buffered documents show `_seq_no` as
points too.
Numbers: [docs/benchmarks/lean-seq-no.md](benchmarks/lean-seq-no.md).

## Reading `_source` in the library

`index.engine.accelerated_source_parsing` (default `true`, fixed at creation) makes
the engine read a document's `_source` in the library instead of through
OpenSearch's document mapper and the plugin's field encoder. It applies to an
index whose mapping is made only of `keyword` (with `ignore_above`), `text` with
the standard analyzer, `integer`, `long`, `float`, `double`, `boolean`, `date` and
`geo_point` fields at their default parameters, `object` and `nested` fields to any
depth, multi-fields and `copy_to` between those fields, and no partition field. A
value may be `null` (no value, as the mapper reads it) or an array of values (a
keyword array is one entry of its distinct values, a text array one analyzed field
with the mapper's gap between values, an object or nested field may be an array of
objects). A nested object becomes its own document before its parent, as the mapper
orders them, and the `index.mapping.nested_objects.limit` is enforced on the count.
The check runs for every document, and a document the library does not reproduce
digit for digit goes to OpenSearch's mapper unchanged: an unmapped field (dynamic
mapping, so the cluster state flow is as stock; once the field is mapped the next
documents are read in the library), an array inside an array, a dotted key, a
repeated key, a number or date in a shape the library does not reproduce (a number
or boolean given to a keyword, a numeric string, an integer of fewer than five
digits given to a date), `_routing`, a comment or trailing text, or a source that is
not JSON or not valid UTF-8. A keyword longer than `ignore_above` is skipped, as the
mapper skips it. The documents are not handed to the writer as an operation blob. The library reads the source into
the writer's own document structures, adds `_id`, `_source` and (for a nested child) `_nested_path`
itself, and keeps them for the thread that read them; the engine then applies them with the sequence
number, primary term and version it assigned, which are the only values missing when the source is read.
A thread that no longer holds the documents reads the source again. An operation whose documents gained
a field after they were read (a stale operation's soft-deletes marker), or an index that writes `_seq_no`
without its point after the mapping was read, is encoded in Java as before.
`GET _plugins/accelerated/stats` reports node-local parsing attempts in `source_parsing`.
The `accelerated` and `fallback` counters cover documents accepted and refused by the native
parser. The `skipped` object counts earlier decisions by reason. A disabled `mapper-size`
plugin field is compatible with native parsing. The Java mapper handles an enabled field
(`size_enabled`) or one whose state cannot be verified (`size_unknown`). Other reasons
cover disabled parsing, an unavailable writer, mapping updates, unsupported mappings,
plan errors, routing, media type and extra fields. Retries and replicas can each count an attempt. Stored fields, doc values, postings, points and the `_source`
bytes are the same as the mapper's: the system property `accelerated.ingest.verify` runs both
paths on every document and counts any difference, and
`opensearch-plugin/e2e/fuzz_ingest.py` compares a plugin node with stock on random
valid and malformed documents (`--shape objects` for object, array and null shapes, `--shape rich` for geo_point, nested, multi-field and `copy_to`).
On a logs bulk (4 clients, 5,000-document requests, one shard, one million
documents, 2 GB heap, three cores, third pass on a warm node, two runs) it indexes
106.5k documents/s at 24.6 to 26.9 CPU-seconds per million, against 67 to 71k and
39.5 to 42.2 with the setting off and 86.6 to 87.6k and 31.4 to 33.3 on stock
OpenSearch (1.22x its documents per second at 0.8x its CPU; a cold node's first
pass is 82 to 85k against stock's 53 to 56k). The JSON read itself takes about
0.5 microseconds of a document's 25: the gain is the document mapper and field
encoder the library replaces.

## Term vectors

The writer indexes term vectors on fields added at creation or by a later
mapping update. Positions, offsets and payloads follow the field's
`term_vector` options independently of `index_options`. The comparison in
`opensearch-plugin/e2e/compare_term_vectors.py` checks single and bulk writes,
merge, reopen and search against a stock node.

## What it refuses

When an index is created:

- an `index.codec` other than `default`, `lucene_default`, `best_compression`, `zstd` and `zstd_no_dict`
- `index.optimize_doc_id_lookup.fuzzy_set.enabled`
- index sorting on an index created before 3.2.0 (whose nested blocks have no
  parent field), or together with `index.search.realtime.enabled`
- context-aware segments

For each document, as a 400 on that document (the shard carries on). The
node-default fallback reads the creation mapping and its dynamic templates
only: a refused field that arrives later -- a mapping update, or dynamic
mapping outside any template -- has its documents refused this way on an
index that never asked for the accelerated engine. Set `index.engine.accelerated:
false` on such indices, or add their fields to the creation mapping:

- vector fields
- custom term frequencies
- any per-field postings or doc-values format other than Lucene104 / Lucene90

The writer routes completion fields to `Completion104`, including fields
added after index creation. On reopen it restores the format from the
segment before a merge can run. `compare_completion.py` checks weighted,
fuzzy and category suggestions against stock.

**Replication.** Both modes work. With document replication, primaries and
replicas both run the accelerated engine on enabled nodes. Each applies mutations to its own
writer. With realtime search and zero staleness, a replica can search acknowledged writes
before a search refresh. The three-node test in `verify_cluster.py::realtime_docrep` checks
the first and repeated replica-only searches after inserts, replacements, partial updates and deletes.
It verifies the live IDs, sources and term counts and checks every copy for internal
and external refreshes and new segment files.

Under the per-ID lock, realtime writers look up the encoded `_id` in buffered
postings on a version-map miss. The lookup checks delete masks and pending
deletes, reads `_version`, `_seq_no` and `_primary_term`, and retrieves stored
`_source` only for a source read. It checks held hot-tier rows before writer slots
and includes flushing buffers until the internal reader takes over.
When a buffered query delete is not yet resolved, the buffers cannot answer:
the engine refreshes its internal reader and reads it, as OpenSearch does
for a version map that is not safe to read.
An ID lookup skips retained rows that the installed internal reader already
covers, even if external searches still need them. It bypasses shared search
views and their staleness window.
This avoids a Java map entry per ordinary write on both copies. Deletes retain
tombstones. Routed or multi-document writes, sources that differ from the
original, and writers using derived source, pluggable formats or context keep
version entries and available translog locations. If a required translog record
is unavailable the internal refresh fallback still applies.

Run `scripts/verify-opensearch-cluster.sh --bench-id` on each build to measure
the cost. The benchmark sends 20 sequential bulks of 500 explicit IDs per phase
through the coordinating node. Each round uses two fresh shards, one document
replica, zero search staleness and no scheduled refresh. After each phase it
checks refresh counters and counts the new tag on replicas outside the timer.

Local OpenSearch 3.9.0 results with 768 MiB heaps, in documents per second.
The eager build used the engine from `9efeb6c6` with the same release native
library and bridge. The order was eager, native, native, eager. Each cluster
ran seven rounds. These are medians over ten samples per variant after dropping
two warmups per cluster. Memory columns sum the reported writer and version-map
bytes across both copies, in decimal MB.

| Phase | Eager docs/s | Native docs/s | Eager MB | Native MB |
|---|---:|---:|---:|---:|
| Insert | 30,855 | 33,155 | 9.80 | 6.80 |
| Replace | 29,862 | 30,143 | 13.85 | 10.76 |
| Partial update | 27,550 | 25,867 | 15.27 | 12.19 |

The version map alone fell from 2,999,800 bytes to zero for 10,000 IDs in
all three phases. This measures retained indexing structures, excluding
transient allocations and other process memory. Throughput varied between
runs. Partial updates were 6.1% slower by the pooled median, though the
native median was slightly higher within each pair. These short runs do
not establish a consistent throughput advantage. They do not measure
concurrent clients or long pending delete queues across writer slots.

With segment replication, the primary runs
the accelerated engine and its replicas run OpenSearch's `NRTReplicationEngine`,
which copies the accelerated writer's segments and serves them through the native
reads. A promoted replica becomes a Rust primary on the segments it copied.

A plugin engine is not a segment-replication primary on OpenSearch 3.8 by
itself. The primary's `CopyState` asks the shard's `Indexer` for the last
refreshed checkpoint, and `EngineBackedIndexer` answers only for an
`InternalEngine`. `InternalEngine.lastRefreshedCheckpoint()` is final, and
enough of `InternalEngine` is final that a subclass cannot work either.
`AcceleratedIndexerFactory` closes the gap. `IndicesService` chooses
the indexer factory with no plugin hook, but the index's `IndexModule` holds
it until it builds the `IndexService`, which hands it to every shard. Plugins
see the module first (`onIndexModule`). The plugin replaces the module's
factory there, once per index and before any shard exists. The replacement
wraps a `AcceleratedEngine` in an `EngineBackedIndexer` that answers from the
engine's own checkpoint listener, and builds every other engine as before.

That is the plugin's one reflective write into OpenSearch's state. It is
per-index because the module is the last place the factory passes through
before it is copied into each shard. The field is resolved at node start, so
an OpenSearch version without it fails the node, not a shard at failover.

Every writable engine a shard runs is built through that factory: the first
one, one after a reset, and one on a replica's promotion. A `AcceleratedEngine` built
any other way refuses to start as a segment-replication primary, and says
why. `_plugins/accelerated/stats` counts the wrapped engines as
`engines.accelerated_indexer`.

**Without the hook.** The upstream fix is an overridable
`Engine#lastRefreshedCheckpoint()` (and `currentOngoingRefreshCheckpoint()`)
that `EngineBackedIndexer` asks, instead of testing for `InternalEngine`.
`AcceleratedEngine`'s public methods of the same signature then override it with no
change on our side. The plugin checks at startup whether `Engine` declares
them. If it does, it writes nothing into `IndexModule`, and `stats` reports
`engines.segrep_primary: native` (otherwise `indexer_factory`). The change is
on `huyz0/opensearch`, branch `rust-engine-refresh-checkpoint`, off 3.8.0,
with a unit test. With that patched `opensearch-3.8.0.jar` in the node image,
the cluster proof passes with the hook unused:
`OS_IMAGE=<patched image> scripts/verify-opensearch-cluster.sh --no-build`.

The temporary read-only engine during an engine reset is the one exception,
as on stock OpenSearch: a `CopyState` in that window fails there too.

**Remote-backed storage.** A remote-store index (remote segment and translog
store) runs the accelerated engine as its primary and `NRTReplicationEngine`
replicas. OpenSearch's refresh listener uploads the segments, the translog goes
through the remote translog factory, and `_remotestore/_restore` restores. Two
differences from `InternalEngine`:

- OpenSearch's upload listener retries a refresh whose upload could not start yet
  only for an `InternalEngine` (it checks the class). Segments written while a
  restore replays its translog therefore upload at the next refresh, not at once.
- The Rust writer commits a forced merge itself, so the flush after it is empty
  and rolls nothing. On a remote-store node the global checkpoint is persisted
  only when the translog uploads (the checkpoint sync skips the local fsync there),
  so the engine syncs the translog after that flush; without it the replaced
  commits and their files would stay until the next flush (twice the store size).

On a 1M-document load (4 cores, filesystem repository) the index loads in 37.5 s
against 46.5 s for stock, the same store size (479 vs 480 MiB), and 63 search
shapes are 1.88x faster (geometric mean).

**Searchable snapshots.** A `remote_snapshot` index has no writer: OpenSearch's
`ReadOnlyEngine` opens it, as on stock. Native search reads its files through
OpenSearch's own directory: each page the native reader misses (64 KiB, read
ahead to 256 KiB) is one call into the shard's `IndexInput`, which reads 8 MiB
blocks through the node's file cache (`node.search.cache.size`), so blocks are
fetched, kept and evicted as on stock. The native pages stay in memory within
`indices.store.page_cache.size` and never go to disk. Where `userfaultfd` is
unavailable, native search does not open such a shard and the query runs on
OpenSearch's path (`directory_unsupported`). Against stock on the same 1M-document
snapshot (fresh node, caches dropped): the first request of each of 63 shapes is
1.63x faster (4.2-4.5 s against 7.7-8.0 s in total), and repeated requests 2.0-2.1x.

**Cross-cluster replication.** A leader on the accelerated engine serves the replication
plugin as OpenSearch's engine does. Replication reads changes from the Java
translog, which honours replication's retention-lease translog deletion policy,
or from soft-deleted history (`newChangesSnapshot`). With k-NN derived source,
the translog holds the vectors and the stored `_source` reads them back. A
follower keeps its leader's settings, `index.engine.accelerated` included, and
stock CCR normally serves it with its own `ReplicationEngine`, writing Java
segments that accelerated search can read. Both clusters need the CCR plugin.
A fully stock follower can follow an index that inherits acceleration from
the leader's node setting and uses stock-compatible mappings, settings, and
segments. Leave `index.engine.accelerated` unset for that setup. Stock CCR
3.9.0.0 can replay documents with the explicit setting, but its metadata sync
fails when it encounters that unknown setting on the leader.

With stock CCR on OpenSearch 3.9.0, set
`indices.engine.accelerated.ccr_followers: true` in `opensearch.yml` on every
follower node. The leader index must explicitly set `index.engine.accelerated: true`.
CCR still claims the engine slot. The plugin adapts its factory through the
private `IndexModule.indexerFactory` field so the follower can write accelerated
segments and follow `extended` k-NN fields. The accelerated follower replays at
the leader's sequence numbers and leaves gaps for the leader to resolve.
Followers whose leader does not explicitly request acceleration keep CCR's
Java engine. See [the CCR setup](../opensearch-plugin/ccr/README.md).

## Where it behaves differently

- **Refresh is a commit.** Every refreshed operation is already in the last
  Lucene commit. A restart therefore replays only what was never refreshed.
  The safe commit also advances more often, so history retention (which is
  bounded by the safe commit) releases history sooner. On update-heavy indices
  this means merges reclaim deleted documents on a different schedule than
  Java's, and BM25 statistics, so scores, can differ until a force merge.
  Scores on insert-only indices match exactly. A restart also rolls back to
  the newest safe commit, and that may be a refresh: the derived
  `testRebuildLocalCheckpointTrackerAndVersionMap` records every commit the
  engine writes as a commit point -- including the engine's own refreshes,
  such as a replica's `unsafe_version_map` refresh -- through an internal
  refresh listener, where `InternalEngineTests` records only flushes
  (`COMMIT_MODEL` in `opensearch-plugin/tools/derive_engine_tests.py`).
- **Merges run in the accelerated writer.** Its merge threads take the
  `index.merge.policy.*` (tiered or `log_byte_size`, and `index.merge.enabled`),
  `index.merge.scheduler.*` and `index.merge_on_flush.*` settings, and report each merge to the engine as OpenSearch's merge
  scheduler does: `_stats` merge counts and times, the indexing throttle once
  more than `max_merge_count` merges are in flight, the flush after a big merge
  or once merges finish on an idle shard, and a failed merge failing the
  shard. On segment-replication indices each merged segment goes to
  OpenSearch's merged-segment warmer before the merge is published
  (`indices.replication.merges.warmer.enabled`). A finished merge becomes
  visible at the next refresh.
- **No infoStream.** Lucene's `IndexWriter` debug log has no counterpart.

## How it is verified

| What | Where |
|---|---|
| OpenSearch's own `InternalEngineTests`, derived to build `AcceleratedEngine` | `scripts/opensearch-engine-tests.sh`. Sorted and nested sorted segments run through merge. `testSegments` checks retained deletes. The 29 skipped are each listed with a reason in `opensearch-plugin/tools/derive_engine_tests.py`: the refusals above, failure injection through a Java `IndexWriter` or in-memory `Directory`, and the differences above. |
| The Rust writer against Lucene's `IndexWriter` on the same operations | `EngineWriterDiffTest` (`gradle -p opensearch-plugin check`) |
| One node, the accelerated engine against OpenSearch's, operation for operation: bulk results, OCC, get, search, scores, aggregations; then restart, SIGKILL, a panic, the breaker, the refusals | `scripts/verify-opensearch.sh --engine` (`opensearch-plugin/e2e/verify_engine.py`) |
| OpenSearch's REST YAML suites with every index on the accelerated engine, against a stock node | `scripts/verify-opensearch.sh --engine --yaml` |
| Three nodes: document replication, peer recovery, failover, relocation between Rust and Java nodes both ways; segment replication from a Java primary to native-read replicas, and from a Rust primary through failover, promotion into the accelerated engine, a replica on the Java node and a force merge | `scripts/verify-opensearch-cluster.sh` (`opensearch-plugin/e2e/verify_cluster.py`) |
