# Plugin settings

Settings by feature, each with its scope (node, index creation, dynamic index setting, vector mapping, query) and where it differs from stock OpenSearch. A setting can be accepted while old segments keep their original encoding, so test write-time changes on a fresh index.

Set them in `opensearch.yml`, with the cluster settings API, or on an index. Settings for the engine library outside OpenSearch (environment variables, Arrow and SQL options, build features) are on [Engine settings](engine-settings.md).

How to read the tables:

- **Scope.** *index, final* is fixed when the index is created. *index, dynamic* can be changed on a
  live index with `PUT /<index>/_settings`. *node* is set in `opensearch.yml`; *node, dynamic* can
  also be changed with the cluster settings API.
- **Default.** What you get when you set nothing. Defaults are chosen so an upgrade changes no
  result and no on-disk format a stock node cannot read, unless the group says otherwise.
- **Engine behaviour.** Where a plugin setting turns an engine behaviour on or off, the group links to the guide of that behaviour; the engine's own knobs are on [Engine settings](engine-settings.md).
- **Opt-in** marks a setting whose default is off because turning it on changes a trade-off.

Settings stock OpenSearch plugins already define (`index.knn.*`, `knn.*`, the neural-search and
ml-commons settings) keep their stock names and defaults; [Compatibility](reference/compatibility.md#3-index-and-node-settings)
lists them.

To see what the node is doing with them, use `GET /_plugins/accelerated/stats`
([Operating it](reference/operations.md#stats)).

## Switches

Feature guides: [What the plugin runs natively](features.md), [The accelerated engine](reference/opensearch-engine.md),
[Which searches run natively](reference/accelerated-queries.md).
Stock has none of these: the plugin replaces the query phase and the engine, and these turn each half
on or off.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.search.accelerated` | index, dynamic | `true` | Serve this index's eligible searches natively. `false` sends every search to OpenSearch, counted as `disabled` in the stats. Use it to compare answers or to isolate a problem on one index. |
| `index.search.accelerated_shapes` | index, dynamic | `fast` | `all` also runs shapes measured slower natively. Every shape measures faster today, so both values behave the same. |
| `index.fetch.accelerated` | index, dynamic | `true` | Read `_source`, `_id` and stored fields natively in fetch and get. |
| `index.highlight.accelerated` | index, dynamic | `true` | Run `unified`, `plain` and `fvh` highlighting natively. |
| `index.highlight.accelerated_extended` | index, dynamic | `false` | Opt-in: also highlight realtime views, derived fields and a few rare shapes natively, and raise OpenSearch's own errors from the native path. |
| `index.script.accelerated_extended` | index, dynamic | `false` | Opt-in: also run natively the script shapes that measured slower than OpenSearch's classes (Painless over `date` values, `random_score` seeded by `_id`, Lucene expressions that score or sort). See [Scripts and field security](guides/scripts-and-security.md). |
| `index.search.approximation.exact` | index, dynamic | `true` | A sorted `match_all` or `range` that stock answers with its approximation returns the exact top hits, 4 to 5 times faster. Only which documents of the last hit's value survive a tie can differ. `false` keeps OpenSearch's approximate answer. With a leading numeric `sum`, `avg` or `median` sort, native search orders by the reduced values. Set `false` to use stock point skipping for ordinary top hits, including its possible skipped hits and shard errors. |
| `index.engine.accelerated` | index, final | node default | Write this index with the accelerated engine. Creation fails with the reason if the index's configuration is one the engine refuses. |
| `indices.engine.accelerated.default` | node | `true` | The default of the setting above for every index that does not set it. An index that only inherits it falls back to OpenSearch's engine where the accelerated one would refuse it. |
| `indices.engine.accelerated.node_enabled` | node | `true` | `false` makes this node build OpenSearch's engine even for accelerated indices. Use it for a mixed-cluster rollout or a rollback. |
| `indices.fetch.accelerated_reader` | node | `true` | Install the native stored-field reader. With the security plugin present the engine reads beneath its wrapper, so field and document security still apply. |
| `index.engine.accelerated_source_parsing` | index, final | `true` | Read `_source` of plain documents in the library instead of the document mapper: 1.14 times stock's documents per second on a logs bulk at 0.83 times its CPU, 1.19 times on text, 1.14 times on nested. Documents it cannot reproduce exactly go to the mapper. `false` turns it off. |
| `index.codec.index_format` (node default `accelerated_search.index_format`) | index | `auto` | Which Lucene release's index files to write. `auto` writes the newest format the node's Lucene reads; `10.5` and `10.6` pin it. Pin it during a rolling upgrade so older nodes can still open new segments. |

## Direct search

Feature guide: [Direct search](guides/direct-search.md). Not in stock.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `search.accelerated.direct.enabled` | node, at start | `true` | Answer plain searches on an accelerated index natively: single-shard ones from the REST layer (2 to 3 times faster on cheap shapes; skips request authorization, so never with the security plugin; keeps tasks, cancellation and the request breaker), the others inside the search action after the security plugin's checks, across shards and nodes (1.4 to 2 times faster). |

## Realtime search

Feature guide: [Realtime search](guides/realtime.md), internals in
[Realtime search: where the data comes from](reference/realtime-search.md). Not in stock; opt-in.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.search.realtime.enabled` | index, final | `false` | A search reads the writer's buffers next to the refreshed segments, subject to the view age limit below. Refused together with an index sort. |
| `index.search.realtime.max_staleness` | index, final | `20ms` (0 to 1 s) | How old a view of the buffers a search may read. `0` reuses a view only until a write or refresh. If the view is unavailable, [search uses the last refresh](guides/realtime.md#staleness). Positive values allow reuse across writes. See [measured indexing and search costs](guides/realtime.md#cost-of-immediate-visibility). |

## Partitions and index sorting

Feature guide: [Partitions](guides/partitions.md). Not in stock (stock's context-aware segments are
still refused).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.segment_partition.field` | index, final | unset | Every segment holds one partition's documents, and merges never mix partitions. Use it instead of one index per tenant. |
| `index.knn.ivf.partition_min_vectors` | index, final | `0` | With an index sort, cluster each partition with at least this many vectors in a segment on its own, so a filtered vector search probes only its partition's clusters. `0` clusters the field as a whole, as stock does. |
| `index.sort.*` | index, final | unset | Stock's index sort, served natively. Sorting by the partition field makes a `term` filter on it a run of document ids. |

## Hot rows

Feature guide: [Hot rows](guides/hot-rows.md). Not in stock; on by default.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.hot_tier.max_memory` | index, final | `8mb` per shard | Memory for the latest versions of rows that are updated often, so the versions in between are never indexed. `0` turns it off. |
| `index.hot_tier.min_update_rate` | index, final | `1.0` (0.5 to 100) | Updates per second per row above which a row is held. Raise it to hold only the hottest rows. |
| `indices.hot_tier.max_memory` | node | `2%` of heap | Native memory for all shards' tiers together, shared equally among shards that hold anything. `0` lifts the limit. |

## Vectors

Feature guide: [Vector search](guides/vector-search.md). The stock k-NN settings (`index.knn`,
`index.knn.algo_param.ef_search`, `index.knn.advanced.*`, `knn.memory.circuit_breaker.*` and the
rest) keep their names and defaults. The settings below are additions.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.knn.target_recall` | index, dynamic | `0` (off) | Opt-in: tune each field's search depth to the shallowest that reaches this mean recall at `k`, measured against sampled exact scans. A query that sets `ef_search` or `nprobes` is never tuned. |
| `index.knn.target_recall_sample_rate` | index, dynamic | `0.01` | The most queries checked, as a share of them. |
| `index.knn.target_recall_check_budget` | index, dynamic | `0.05` | CPU the checks may take as a share of the searches' time. An exact scan reads every vector, so on a large shard this budget, not the sample rate, sets how often one runs. |
| `index.sparse` | index, final | `false` | Write sparse-vector fields with Seismic clustered postings, as neural-search's codec does. See [Neural, sparse and hybrid search](guides/neural-and-sparse.md). |

Choosing extended IVF, extended HNSW or disk HNSW is done per field in the mapping, never by a setting, and is
never selected silently.

## SQL

Feature guide: [SQL](guides/sql.md). The SQL engine's library defaults are on [Engine settings](engine-settings.md#sql-engine). Not in stock (stock's SQL plugin keeps `/_plugins/_sql`).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `plugins.accelerated.sql.enabled` | node | `true` | Serve `/_plugins/accelerated/sql`. |
| `plugins.accelerated.sql.arrow.enabled` | node | `false` | Enable the authenticated [Arrow Flight SQL](guides/flight.md) gRPC service and worker pool on this node. |
| `plugins.accelerated.sql.arrow.tables` | node | `[]` | Concrete index names for authorized Flight metadata discovery. |
| `plugins.accelerated.sql.direct` | node | `true` | Run statements from the REST layer when the node holds the index; never with the security plugin, where statements go through a security-checked transport action. |
| `plugins.accelerated.sql.max_rows` | node | `10000` | The most rows a statement may return; a statement that returns more fails, so add a `LIMIT`. |
| `plugins.accelerated.sql.memory_limit` | node | `512mb` | What one table's sorts and aggregations may hold; also bounds the groups of a group-by (256 bytes each). |
| `plugins.accelerated.sql.timeout` | node | `30s` | How long a statement may run before a 408; `0` for no limit. |

## Doc values, codecs and merges

Feature guides: [Columnar doc values](guides/doc-values.md),
[Disk-based text search](guides/disk-based-search.md) (smaller files to read), [Logs preset](reference/logs-preset.md),
[The accelerated engine](reference/opensearch-engine.md).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.codec.adaptive_doc_values` | index | node default `false` | Columnar numeric doc values (`Adaptive90`). `auto` chooses per shard from its first 65,536 documents; `true` always; `false` keeps stock's. Only this plugin reads `Adaptive90` segments. |
| `indices.codec.adaptive_doc_values.default` | node, dynamic | `false` | What an index uses when it does not set the setting above. `auto` is the recommended opt-in; `false` keeps every new index readable by a stock node. |
| `index.codec.stored_fields.page_aligned` | index, final | `false` | Paged zstd stored fields (16 KiB chunks that never cross a page). Own format: stock cannot read it. Part of the logs preset. |
| `index.codec.stored_fields.recompress_on_merge` | index | `off` | `on` or `non_force`: merged stored fields 9 to 28% smaller, for about 14% of logs indexing throughput. Same LZ4 format, so stock reads it. |
| `index.codec.terms_compression` | index | `none` | `zstd`: zstd-compressed term blocks. Own format; wildcard walks up to 2 times slower, merges 2 times slower. |
| `index.merge.reorder.enabled` and `.fields`, `.min_doc_freq`, `.max_doc_freq`, `.min_partition_size`, `.max_iters`, `.ram_budget`, `.min_merge_docs`, `.min_merge_ratio` | index, dynamic | disabled | Document reordering at merge for smaller postings (text queries 1.13 times faster, index about 6% smaller), stock-readable. Forced merges take about 3 times as long. Defaults: all indexed fields, `4096`, `1.0`, `32`, `20`, `256mb`, `65536`, `0.0`. |
| `index.seq_no.index_options` | index, final | `points` | `doc_values_only` writes `_seq_no` without points (about 3% smaller). OpenSearch's own engine refuses such an index. |
| `index.disable_sequence_numbers` | index, final | `false` | Needs `doc_values_only`. Merges write placeholder sequence numbers below the retained minimum (about 5% smaller). For append-mostly data. |
| `indices.logs_preset.enabled` | node | `true` | Registers the `logs_preset@settings` and `logs_preset@mappings` component templates. It changes nothing until a template names them. |

## Aggregation cache

Feature guide: [Aggregation segment cache](reference/benchmarks/agg-segment-cache.md). Not in stock; opt-in.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.search.aggregation_segment_cache.enabled` | index, dynamic | `false` | Keep each committed segment's aggregation part, so a dashboard repeated after a refresh collects only the new segments. A cold miss costs 0.8 to 0.85 times on some shapes. |
| `indices.aggregation_segment_cache.size` | node | `256mb` | Bytes the cache keeps across opted-in indices; `0` turns it off. |

## Memory and storage

Feature guides: [Disk-based text search](guides/disk-based-search.md),
[Storage and encryption](reference/pluggable-storage.md),
[Operating it: memory](reference/operations.md#memory).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `indices.memory.off_heap.limit` | node, dynamic | `auto` | Bound on everything the library holds outside the heap. `auto` is half of what the machine leaves after the heap and the page cache budget, at least 256 MB; `0` or `-1` removes the bound. Past it, native searches fail with a 429 until memory is freed. |
| `breaker.indexing_buffers.limit` | node | derived | Circuit breaker for the writer's buffered documents; a trip is a 429 on the indexing request. |
| `index.store.read_mode` | index | `mmap` | `page_cache` or `page_cache_vectors` read the shard through the demand pager within `indices.store.page_cache.size`. Wins only under memory pressure and costs 5 to 30% on a cold first touch. |
| `indices.store.page_cache.size` | node | `1gb` | Bytes the page cache keeps resident across `page_cache` and encrypted shards. |
| `indices.store.mmap.read_advice` | node | none | Per-extension `ext:advice` entries (`normal`, `random`, `sequential`, `willneed`, `auto`) for mapped shard files. |
| `indices.store.mmap.warm_random` | node | `true` | Read a small randomly advised file in once when a shard opens, so a cold start warms in large reads. |
| `index.store.type: encrypted` with `index.store.encrypted.key_provider_type`, `.key_provider`, `.kms.key_arn`, `.kms.encryption_context`, `.chunk_size`, `.data_key_ttl` (`1h`), `.key_cache_ttl` (`5m`) | index, final | off | Per-file AES-256-GCM encryption with keys from a KMS plugin. `key_cache_ttl` bounds how long a revoked key keeps working. |
| `indices.store.encrypted.local_key`, `.local_key_id` | node | unset | A key held in the node keystore, for tests and clusters without a KMS. |
| `indices.store.encrypted.lazy_decrypt`, `.decrypt_cache_size` | node | ignored | Deprecated: the pager now decrypts as pages are read. |

## Scripts

Feature guide: [Scripts and field security](guides/scripts-and-security.md).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `script.js.enabled` | node | `false` | Opt-in: `"lang": "js"` scripts. |
| `script.js.timeout` | node | `10s` | Bounds one search's script run over all its documents. |
| `script.js.max_heap` | node | `128mb` (16mb to 2gb) | Cap of each search thread's script isolate, held outside the JVM heap. |

## Testing only

`index.testing.fault_injection` makes a document with a `__accelerated_panic` field panic the
writer. Never set it on a real index.
