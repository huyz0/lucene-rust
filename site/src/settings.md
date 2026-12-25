# Plugin settings

Settings by feature, each with its scope (node, index creation, dynamic index setting, vector mapping, query) and where it differs from stock OpenSearch. A setting can be accepted while old segments keep their original encoding, so test write-time changes on a fresh index.

Set them in `opensearch.yml`, with the cluster settings API, or on an index. Settings for the engine library outside OpenSearch (environment variables, Arrow and SQL options, build features) are on [Engine settings](engine-settings.md).

Terms such as segment, refresh, page cache and recall are defined in the [glossary](glossary.md).

How to read the tables:

- **Scope.** *index, final* is fixed when the index is created. *index, dynamic* can be changed on a
  live index with `PUT /<index>/_settings`. *node* is set in `opensearch.yml`; *node, dynamic* can
  also be changed with the cluster settings API.
- **Default.** What you get when you set nothing. Defaults are chosen so an upgrade changes no
  result and no on-disk format a stock node cannot read, unless the group says otherwise.
- **Engine behaviour.** Where a plugin setting turns an engine behaviour on or off, the group links to the guide of that behaviour; the engine's own knobs are on [Engine settings](engine-settings.md).
- **Opt-in** marks a setting whose default is off because turning it on changes a trade-off.
- **Values.** A size takes a unit (`8mb`, `1gb`), a time takes one (`20ms`, `30s`), a share is a
  number from 0 to 1 (`0.05` is 5%), and a list is a JSON array or a comma-separated string.

The three ways to set them, shown with settings from this page:

```yaml
# opensearch.yml: node settings, read at start
indices.store.page_cache.size: 2gb
search.accelerated.direct.enabled: true
```

```http
PUT /_cluster/settings
{"persistent": {"indices.codec.adaptive_doc_values.default": "auto"}}
```

```http
PUT /logs-2026
{"settings": {"index.engine.accelerated": true, "index.hot_tier.max_memory": "16mb"}}
```

```http
PUT /logs-2026/_settings
{"index.search.accelerated": false}
```

The first is a node setting, the second a dynamic node setting, the third index settings fixed at
creation (*index, final*) and the fourth a dynamic index setting changed on a live index.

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
| `index.search.accelerated_shapes` | index, dynamic | `fast` | Which query shapes (a shape is a query type with its options, such as a `terms` aggregation under a `match_all`) run natively. `fast` runs only shapes measured at least as fast natively as in OpenSearch; `all` runs every shape the engine answers correctly, including slower ones. Every shape measures faster today, so both values behave the same. |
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
| `index.codec.index_format` (node default `accelerated_search.index_format`) | index | `auto` | Which Lucene release's index files to write. `auto` writes the newest format the node's Lucene reads; `10.5` writes the Lucene 10.5 format and `10.6` the Lucene 10.6 format, whatever the node runs. Pin it during a rolling upgrade so older nodes can still open new segments, for example `"index.codec.index_format": "10.5"` while some nodes still run a 10.5 release. |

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
| `index.search.realtime.max_staleness` | index, final | `20ms` (0 to 1 s) | How old a view of the buffers a search may read. A *view* is a snapshot of the buffered documents that searches share; building one costs work, so reusing it for a few milliseconds saves CPU at the price of missing writes made in that time. `0` reuses a view only until a write or refresh. If the view is unavailable, [search uses the last refresh](guides/realtime.md#staleness). Positive values allow reuse across writes. See [measured indexing and search costs](guides/realtime.md#cost-of-immediate-visibility). |

Example: `{"settings": {"index.engine.accelerated": true, "index.search.realtime.enabled": true, "index.search.realtime.max_staleness": "5ms"}}`
makes a document searchable within about 5 ms of the index request returning, without a refresh.

## Partitions and index sorting

Feature guide: [Partitions](guides/partitions.md). Not in stock (stock's context-aware segments are
still refused).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.segment_partition.field` | index, final | unset | The name of a `keyword` field, such as `tenant`. Every segment then holds the documents of one value of that field (one *partition*), and merges never mix partitions, so a search filtered to one tenant skips the other tenants' segments. Use it instead of one index per tenant. |
| `index.knn.ivf.partition_min_vectors` | index, final | `0` | With an index sort, cluster each partition with at least this many vectors in a segment on its own, so a filtered vector search probes only its partition's clusters. `0` clusters the field as a whole, as stock does. |
| `index.sort.*` | index, final | unset | Stock's index sort, served natively. Sorting by the partition field makes a `term` filter on it a run of document ids. |

Example: `{"settings": {"index.sort.field": "tenant", "index.knn.ivf.partition_min_vectors": 20000}}`
clusters the vectors of every tenant with at least 20,000 of them in a segment on their own.

## Hot rows

Feature guide: [Hot rows](guides/hot-rows.md). Not in stock; on by default.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.hot_tier.max_memory` | index, final | `8mb` per shard | Memory for the latest versions of rows that are updated often (a *row* is a document id). While a row is held, each update replaces the held copy, and only the version present at refresh is indexed, so the versions in between never reach the segments. `0` turns it off. |
| `index.hot_tier.min_update_rate` | index, final | `1.0` (0.5 to 100) | Updates per second per row above which a row is held. Raise it to hold only the hottest rows: `5.0` holds a counter document updated 10 times a second, not one updated twice. |
| `indices.hot_tier.max_memory` | node | `2%` of heap | Native memory for all shards' tiers together, shared equally among shards that hold anything. `0` lifts the limit. |

## Vectors

Feature guide: [Vector search](guides/vector-search.md). The stock k-NN settings (`index.knn`,
`index.knn.algo_param.ef_search`, `index.knn.advanced.*`, `knn.memory.circuit_breaker.*` and the
rest) keep their names and defaults. The settings below are additions.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.knn.target_recall` | index, dynamic | `0` (off) | Opt-in, a share above 0 and at most 1. *Recall* is the share of the true nearest `k` neighbours a search returns: `0.95` means 9.5 of the true top 10 on average. The shard tunes each field's search depth (`ef_search` or `nprobes`) to the shallowest that reaches this, measured against sampled exact scans. A query that sets `ef_search` or `nprobes` is never tuned. Example: `PUT /docs/_settings {"index.knn.target_recall": 0.95}`. |
| `index.knn.target_recall_sample_rate` | index, dynamic | `0.01` | The most queries checked against an exact scan, as a share of them: `0.01` checks at most 1 query in 100. |
| `index.knn.target_recall_check_budget` | index, dynamic | `0.05` | CPU the checks may take as a share of the searches' time. An exact scan reads every vector, so on a large shard this budget, not the sample rate, sets how often one runs. |
| `index.sparse` | index, final | `false` | Write sparse-vector fields (token-weight maps such as `{"hello": 0.8, "world": 0.3}` from a sparse encoder model) with Seismic clustered postings, as neural-search's codec does: postings grouped by similar documents so a search can skip whole groups. See [Neural, sparse and hybrid search](guides/neural-and-sparse.md). |

Choosing extended IVF, extended HNSW or disk HNSW is done per field in the mapping, never by a setting, and is
never selected silently.

## SQL

Feature guide: [SQL](guides/sql.md). The SQL engine's library defaults are on [Engine settings](engine-settings.md#sql-engine). Not in stock (stock's SQL plugin keeps `/_plugins/_sql`).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `plugins.accelerated.sql.enabled` | node | `true` | Serve `/_plugins/accelerated/sql`. |
| `plugins.accelerated.sql.arrow.enabled` | node | `false` | Enable the authenticated [Arrow Flight SQL](guides/flight.md) gRPC service and worker pool on this node. |
| `plugins.accelerated.sql.arrow.tables` | node | `[]` | Index names (no wildcards or aliases) that Flight SQL clients may list as tables, for example `["orders", "customers"]`. A user still needs read permission on an index to see or query it. |
| `plugins.accelerated.sql.direct` | node | `true` | Run statements from the REST layer when the node holds the index; never with the security plugin, where statements go through a security-checked transport action. |
| `plugins.accelerated.sql.max_rows` | node | `10000` | The most rows a statement may return; a statement that returns more fails, so add a `LIMIT`. |
| `plugins.accelerated.sql.memory_limit` | node | `512mb` | What one table's sorts and aggregations may hold; also bounds the groups of a group-by (256 bytes each, so `512mb` allows about 2 million groups). |
| `plugins.accelerated.sql.timeout` | node | `30s` | How long a statement may run before a 408; `0` for no limit. |

## Doc values, codecs and merges

Feature guides: [Columnar doc values](guides/doc-values.md),
[Disk-based text search](guides/disk-based-search.md) (smaller files to read), [Logs preset](reference/logs-preset.md),
[The accelerated engine](reference/opensearch-engine.md).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.codec.adaptive_doc_values` | index | node default `false` | Columnar numeric doc values (`Adaptive90`): numeric columns stored in blocks that each pick their own encoding (constant, delta, dictionary), so aggregations and sorts read fewer bytes. `auto` decides per shard from its first 65,536 documents whether this beats stock's encoding; `true` always uses it; `false` keeps stock's. Only this plugin reads `Adaptive90` segments. |
| `indices.codec.adaptive_doc_values.default` | node, dynamic | `false` | What an index uses when it does not set the setting above. `auto` is the recommended opt-in; `false` keeps every new index readable by a stock node. |
| `index.codec.stored_fields.page_aligned` | index, final | `false` | Stores `_source` and other stored fields compressed with zstd in 16 KiB chunks that never cross a disk page, so fetching one document reads one page. Own format: stock cannot read it. Part of the logs preset. |
| `index.codec.stored_fields.recompress_on_merge` | index | `off` | Whether merges compress stored fields again with LZ4's slower, tighter mode: merged stored fields are 9 to 28% smaller, for about 14% of logs indexing throughput. `on` (or `true`) does it in every merge, including force merges, which then take about 3.6 times as long; `non_force` does it in background merges and copies chunks unchanged in a force merge; `off` (or `false`) never does, as stock. Same LZ4 format, so stock reads it. |
| `index.codec.terms_compression` | index | `none` | How blocks of the terms dictionary (the sorted list of every term in a field) are compressed. `none` keeps stock's format; `zstd` compresses each block with zstd, which shrinks fields with many distinct terms. `zstd` is our own format; wildcard walks are up to 2 times slower and merges 2 times slower. |
| `index.merge.reorder.enabled` | index, dynamic | `false` | Renumber documents during big merges and every force merge so documents that share terms sit next to each other (recursive graph bisection, Lucene's `BPIndexReorderer`). Postings get smaller: text queries 1.13 times faster, index about 6% smaller, still readable by stock. Forced merges take about 3 times as long. A sorted index keeps its sort and is never reordered. |
| `index.merge.reorder.fields` | index, dynamic | `[]` (all indexed fields) | Fields whose terms decide which documents are similar, for example `["title", "body"]`. |
| `index.merge.reorder.min_doc_freq` | index, dynamic | `4096` | Terms in fewer documents than this are ignored when grouping: they are too rare to make postings smaller. |
| `index.merge.reorder.max_doc_freq` | index, dynamic | `1.0` | Terms in more than this share of documents are ignored: `0.5` ignores terms in over half the documents. |
| `index.merge.reorder.min_partition_size` | index, dynamic | `32` | The bisection stops splitting a group of documents smaller than this. |
| `index.merge.reorder.max_iters` | index, dynamic | `20` | Rounds of document swaps between the two halves at each split. More rounds can group better and take longer. |
| `index.merge.reorder.ram_budget` | index, dynamic | `256mb` | Memory one reordering may use; a merge that needs more keeps its order. |
| `index.merge.reorder.min_merge_docs` | index, dynamic | `65536` | Background merges producing fewer documents than this keep their order; forced merges always reorder. |
| `index.merge.reorder.min_merge_ratio` | index, dynamic | `0.0` | Background merges smaller than this share of the biggest segment keep their order: `0.1` reorders only merges at least a tenth of its size. |
| `index.seq_no.index_options` | index, final | `points` | How `_seq_no` (the per-shard operation number used by replication and optimistic concurrency) is indexed. `points` indexes it for range searches and stores doc values, as stock; `doc_values_only` stores only doc values (about 3% smaller), which is enough for replication and `if_seq_no` writes but makes a range query on `_seq_no` scan. OpenSearch's own engine refuses such an index. |
| `index.disable_sequence_numbers` | index, final | `false` | Needs `doc_values_only`. Merges replace sequence numbers that replication no longer needs (those below the retained minimum) with a placeholder, which compresses to almost nothing (about 5% smaller). For append-mostly data, where old documents are never updated with `if_seq_no`. |
| `indices.logs_preset.enabled` | node | `true` | Registers the `logs_preset@settings` and `logs_preset@mappings` component templates. It changes nothing until a template names them. |

Example: an index template with `"composed_of": ["logs_preset@settings", "logs_preset@mappings"]` gives every
matching index the [logs preset](reference/logs-preset.md); `{"index.codec.adaptive_doc_values": "auto"}`
turns on columnar doc values for one index.

## Aggregation cache

Feature guide: [Aggregation segment cache](reference/benchmarks/agg-segment-cache.md). Not in stock; opt-in.

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `index.search.aggregation_segment_cache.enabled` | index, dynamic | `false` | Keep each segment's partial aggregation result (the buckets one segment contributes before they are merged), keyed by the segment and the request. A dashboard repeated after a refresh then computes only the new segments and reuses the rest; stock's request cache throws everything away at each refresh. A miss on a cold cache runs at 0.8 to 0.85 times the uncached speed on some shapes. |
| `indices.aggregation_segment_cache.size` | node | `256mb` | Bytes the cache keeps across opted-in indices; `0` turns it off. |

## Memory and storage

Feature guides: [Disk-based text search](guides/disk-based-search.md),
[Storage and encryption](reference/pluggable-storage.md),
[Operating it: memory](reference/operations.md#memory).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `indices.memory.off_heap.limit` | node, dynamic | `auto` | Bound on everything the library holds outside the Java heap (search state, caches, buffers). `auto` is half of what the machine leaves after the heap and the page cache budget, at least 256 MB; a size such as `4gb` sets it; `0` or `-1` removes the bound. Past it, native searches fail with a 429 until memory is freed. |
| `breaker.indexing_buffers.limit` | node | 3 × `indices.memory.index_buffer_size` + `indices.store.page_cache.size` | Circuit breaker for the writer's buffered documents, which live outside the heap where OpenSearch's own breakers cannot see them; a trip is a 429 on the indexing request. A size (`6gb`) or a share of the heap (`90%`). |
| `index.store.read_mode` | index | `mmap` | How the shard's files are read. `mmap` maps them and lets the operating system cache pages, as stock. `page_cache` reads every file through the plugin's demand pager, which keeps at most `indices.store.page_cache.size` resident and evicts what was least recently used. `page_cache_vectors` reads only the vector files (`.vec`, `.vex`, `.veq`, `.ivp`, `.ivv`, `.dhn`) through the pager and maps the rest. The pager wins only under memory pressure and costs 5 to 30% on a cold first touch. |
| `indices.store.page_cache.size` | node | `1gb` | Bytes the page cache keeps resident across `page_cache` and encrypted shards. |
| `indices.store.mmap.read_advice` | node | vector files `random`, `fdt` `auto`, the rest `normal` | How the kernel should read each kind of mapped file, as a list of `extension:advice` entries; `*` names every extension not listed. `normal` reads ahead around each page, as the OS does by default; `random` reads only the page asked for, which saves reads on files read a few hundred bytes at a time; `sequential` reads far ahead and drops pages soon; `willneed` (or `preload`) reads the whole file at open; `auto` is `random` for a file larger than an eighth of available memory and `normal` otherwise. Example: `["vec:random", "fdt:auto", "*:normal"]`. It matters on IOPS-capped volumes such as EBS gp3 and changes little on local NVMe with free memory. |
| `indices.store.mmap.warm_random` | node | `true` | Read a small randomly advised file in once when a shard opens, so a cold start warms in large reads. |
| `index.store.type: encrypted` | index, final | off | Encrypt every file of the shard at rest with AES-256-GCM, each file with its own data key, which a key provider wraps (encrypts) with your master key. The settings below configure it. |
| `index.store.encrypted.key_provider_type` | index, final | `aws-kms` | The kind of key provider: the type a key-provider plugin registers (`aws-kms` for AWS KMS), or `local_keystore` for a key in the node keystore. |
| `index.store.encrypted.key_provider` | index, final | unset | The name of the configured key-provider instance to use, as that plugin names it. |
| `index.store.encrypted.kms.key_arn` | index, final | unset | The master key in the KMS, for example `arn:aws:kms:eu-west-1:111122223333:key/1234abcd-...`. |
| `index.store.encrypted.kms.encryption_context` | index, final | unset | Extra `key=value` pairs the KMS binds to every wrapped key, for example `tenant=a`; a decrypt with a different context fails, and the pairs appear in the KMS audit log. |
| `index.store.encrypted.chunk_size` | index, final | `64kb` (4 KiB to 16 MiB) | Plaintext bytes encrypted as one unit. A read decrypts whole chunks, so smaller chunks waste less on small random reads and add more per-chunk overhead. |
| `index.store.encrypted.data_key_ttl` | index, final | `1h` | How long one generated data key is reused for new files, so the KMS is called once per period, not once per file. |
| `index.store.encrypted.key_cache_ttl` | index, final | `5m` | How long an unwrapped data key stays cached: a key revoked in the KMS keeps working on this node for at most this long. |
| `indices.store.encrypted.local_key` | node keystore | unset | A 32-byte master key, base64-encoded, held in the node keystore (`bin/opensearch-keystore add indices.store.encrypted.local_key`), used when `key_provider_type` is `local_keystore`. For tests and clusters without a KMS. |
| `indices.store.encrypted.local_key_id` | node | `local-v1` | The id written into each file's header for that key; change it whenever you change the key, so files written with the old key are recognised. |
| `indices.store.encrypted.lazy_decrypt`, `.decrypt_cache_size` | node | ignored | Deprecated: the pager now decrypts as pages are read. |

Example of an encrypted index with AWS KMS:

```http
PUT /secure-logs
{"settings": {
  "index.store.type": "encrypted",
  "index.store.encrypted.key_provider_type": "aws-kms",
  "index.store.encrypted.key_provider": "main-kms",
  "index.store.encrypted.kms.key_arn": "arn:aws:kms:eu-west-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab",
  "index.store.encrypted.kms.encryption_context": "tenant=a"
}}
```

## Scripts

Feature guide: [Scripts and field security](guides/scripts-and-security.md).

| Setting | Scope | Default | What it does and when to change it |
|---|---|---|---|
| `script.js.enabled` | node | `false` | Opt-in: accept scripts written in JavaScript, with `"lang": "js"` where a request takes a script, for example `{"script": {"lang": "js", "source": "doc['price'].value * 1.2"}}`. They run in an embedded V8 engine outside the JVM. |
| `script.js.timeout` | node | `10s` | Bounds one search's script run over all its documents. |
| `script.js.max_heap` | node | `128mb` (16mb to 2gb) | Memory cap of each search thread's script isolate (a V8 isolate is one independent JavaScript heap), held outside the JVM heap. A script that needs more fails. |

## Testing only

`index.testing.fault_injection` makes a document with a `__accelerated_panic` field panic the
writer. Never set it on a real index.
