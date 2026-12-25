# Feature matrix (operators)

Find the operation your OpenSearch 3.9.0 application uses, then check where
it runs. A feature can work through standard OpenSearch even when it has no
native execution path.

For differences clients can observe, see [compatibility](compatibility.md).
For deployment steps, see [operations](operations.md). Contributors can trace
individual Lucene files in the [parity ledger](parity.md).

Pinned versions: **OpenSearch 3.9.0** (Lucene 10.5.1), Linux x86_64 and
aarch64.

## The short version

The plugin has two independent halves. Each is on by default for an index
unless noted, and each falls back to OpenSearch's own code for whatever it
does not handle. A fallback is never an error: the request is answered as
stock OpenSearch would, and the fallback is counted by reason.

| Half | What it replaces | Turned on by | When it does not apply |
|---|---|---|---|
| **Native search** | the shard's query phase (query, sort, aggregations, `post_filter`, `min_score`, `terminate_after`, scroll), and the stored-field reads of fetch and get | installed = on; `index.search.accelerated` (default `true`) per index | per request, for the shapes in the fallback column below |
| **accelerated engine** | the shard's indexing engine: writes, refresh, flush, merges, soft deletes, replication | every index that does not set `index.engine.accelerated: false`, by the node default `indices.engine.accelerated.default` (on; `false` opts a node out) | index configurations and field types it refuses (below) |

Native search works on any index on a local file system, whichever engine
wrote its segments. The accelerated engine writes ordinary Lucene 10.5 segments,
which OpenSearch's own engine can take over at any time
([`operations.md`](operations.md#rolling-back)).

## How much of *your* workload runs native

Every search the plugin sees is counted: `accelerated_queries`, or a fallback under
its reason. The subset `opensearch_collector_queries` counts accelerated queries that supply
matches and scores to OpenSearch aggregation collectors. A zero fallback count alone
does not tell you where the buckets were built.

```
GET /_plugins/accelerated/stats
```

`scripts/fallback-report.py [URL]` turns the counters of every node into
shares, by reason. Take two readings some time apart under real traffic; the
difference between them is that period's mix. The reasons are listed under
[Falls back](#falls-back-and-why). Performance is measured, not assumed: the read benchmark covers 174
request shapes, native against OpenSearch's path on the same shard.

## Search

How to read the **Native** column:

- ✅ runs on the accelerated path, with answers checked against OpenSearch's on the same shard.
- ↩ is answered by OpenSearch's own code (a fallback). The request still succeeds with stock's answer;
  the stats count it under the reason in the notes, for example `aggregations`.
- ? depends on what OpenSearch rewrites the query into; measure it with the stats below.

Example: a `match` query with a `terms` aggregation runs natively; the same request with a
`script_fields` entry runs its query natively and its script fields in OpenSearch's fetch phase.

### Queries

Each ✅ row is exercised by `scripts/verify-opensearch.sh`, native against
OpenSearch's answer on the same shard:

| Query DSL | Native | Notes |
|---|---|---|
| `match` (any `operator`, `minimum_should_match`, `boost`) | ✅ | |
| `multi_match` (`best_fields`, `cross_fields`), `query_string` | ✅ | |
| `term`, `terms` on `keyword` | ✅ | |
| `term`, `terms` on every numeric type and `ip` | ✅ | point ranges and point sets of any width |
| `bool` (`must`, `should`, `filter`, `must_not`, nesting, `minimum_should_match`) | ✅ | a negative `minimum_should_match` falls back |
| `constant_score`, `dis_max`, `match_all` | ✅ | |
| `match_phrase` | ✅ | exact and sloppy; a phrase with a gap (a removed stopword) falls back |
| `prefix`, `wildcard`, `regexp`, `fuzzy` | ✅ | `regexp` with non-default flags (e.g. `case_insensitive`) and `wildcard` with a `\` escape fall back |
| `range` on every numeric type, `date` and `ip` | ✅ | OpenSearch's approximate range (an early-terminating range that `track_total_hits` allows) runs natively with the exact top hits (`index.search.approximation.exact`, on by default); `false` keeps OpenSearch's approximate answer |
| `exists` | ✅ | on a vector field it falls back |
| Top-level `boosting` | ✅ | Requires two Lucene term queries and `0 < negative_boost <= 1`. Other combinations fall back. |
| any other query | ? | runs native when OpenSearch rewrites it into the Lucene queries the rows above produce (term, boolean, constant-score, boost, disjunction-max, match-all/none, phrase, prefix/wildcard/regexp/fuzzy/terms, 8-byte point range, exists) -- e.g. `simple_query_string`, `match_bool_prefix` -- and falls back otherwise, counted as `query_<Class>`/`clause_<Class>` (`nested`, `geo_*`, `knn`, `script_score`, `function_score`, `span_*`, `intervals`, ...). Not verified per query type: measure with the stats below |

Each field scores with its mapping's similarity: `BM25` with any
parameters, `boolean`, `DFR`, `IB`, `DFI`, `LMDirichlet` and
`LMJelinekMercer`, `LegacyBM25` and Lucene's `ClassicSimilarity` run native
(since 2026-10-30), and `scripted` in Painless when the static check passes
it; a plugin's similarity or a refused script falls back (`field_similarity`), as does
`search_type=dfs_query_then_fetch` (`dfs`).

### Request features

| Feature | Native | Notes |
|---|---|---|
| top hits by score, `from`/`size`, `track_total_hits` (any value), `track_scores` | ✅ | |
| `sort` on numeric, `date`, `keyword` fields, `_score`, `_doc`; `missing`; modes `min`, `max`, `avg`, `median` | ✅ | index-sorted shards and nested sort keys included |
| Leading numeric `sum`, `avg` or `median` on ordinary top hits | ✅ | `index.search.approximation.exact=false` uses stock point skipping, including its errors and pagination behavior |
| `search_after` | ✅ | |
| `scroll` | ✅ | a sorted scroll page without sort values falls back (`scroll_after`) |
| `post_filter` | ✅ | an approximate `range` post filter falls back |
| `min_score` | ✅ | behind a scroll's later pages or `terminate_after`, falls back |
| `terminate_after` | ✅ | an unscored sort, a constant-score or filter-only query's hits, or with aggregations, falls back |
| `timeout`, `allow_partial_search_results` | ✅ | checked before and after the native call; see limits |
| `collapse`, `rescore`, `profile`, `suggest`, `highlight` | ✅ | `collapse`, `rescore` and `profile` run natively (`profile` replays the query with per-clause timers); highlighting and suggesters run in OpenSearch's fetch phase as usual |
| fetch: `_source`, `stored_fields`, `_id`, get / mget | ✅ | the stored-field reads (`index.fetch.accelerated`) |
| fetch: `docvalue_fields`, `fields`, `script_fields`, `inner_hits` | ↩ | OpenSearch's fetch sub-phases, unchanged |

### Aggregations

| Aggregation | Native | Falls back when |
|---|---|---|
| `min`, `max`, `sum`, `avg`, `value_count`, `stats` | ✅ | a `script`; a `missing` with a fraction on a whole-number field, or one no `float` holds on a `float` field |
| `cardinality` | ✅ | a `script`, `missing` |
| `percentiles`, `percentile_ranks` (t-digest and `hdr`) | ✅ | a `script`; the field types the metrics refuse; a t-digest compression above 10 000 |
| `top_hits` by score or with a `sort` (score, `_doc`, numeric, date and keyword keys, `missing`, `track_scores`), with every fetch option (`_source`, `docvalue_fields`, `highlight`, `explain`, `version`, ...) | ✅ | a `rescore` on the request (unsorted); a sort key with a `mode` other than `min`/`max`, a `nested` or geo-distance key; `track_scores` under `global` |
| `significant_terms` on `keyword`, whole-number and date fields, every heuristic, `background_filter`, `include`/`exclude`, `missing`, `execution_hint: map`, sub-aggregations | ✅ | `include`/`exclude` under `execution_hint: map` or on a numeric field; floating-point and `unsigned_long` fields |
| `terms` on `keyword`, numeric fields and dates | ✅ | `unsigned_long`/`half_float`/`scaled_float` `terms`, a numeric `missing` the metrics would refuse, `include`/`exclude` on a numeric field (or under `execution_hint: map`), orders other than `_count`, `_key` or the bounded keyword `avg` case below, `min_doc_count: 0` on a numeric field or over sub-aggregations |
| `weighted_avg` over numeric fields | partial | scripts, missing overrides or unsupported numeric encodings |
| Top-level keyword `rare_terms` and two-keyword `multi_terms` | partial | children, scripts, missing overrides, include/exclude filters, over 4,096 rare keys or 65,535 candidate pairs (using summed segment cardinalities), non-default multi-term order or shard minimum |
| `geo_bounds`, `geo_centroid`, `geo_distance`, `geohash_grid`, `geotile_grid` | partial | requires plain geo points, arc distance, grids without bounds or children and geohash precision up to 3 or tile zoom up to 7 |
| `ip_range` | partial | requires indexed IP fields with doc values and no script or missing override |
| `histogram`, `date_histogram` | ✅ | `missing` as for the metrics |
| `range`, `date_range` | ✅ | `missing` as for the metrics |
| `filter`, `filters`, `global` | ✅ | |
| any nesting of the above | ✅ | |
| `composite` (top level) over `terms`, `histogram` and `date_histogram` sources, with `after`, `missing_bucket`, `missing_order` and sub-aggregations | ✅ | nested under another aggregation; a `script`; an `ip`, `geotile_grid` or other source type, or `terms` on a field type the numeric `terms` refuse; documents with `_doc_count`; an index sort led by the first source's field; a range query on the first source's field over its points; and, unless `accelerated_shapes: all`, the shapes OpenSearch answers faster: a lone `date_histogram` source its filter rewrite counts from the points, and a first source read sorted under a match-all or `exists` query with more than `size` values (any points field, a keyword with more terms) |
| pipeline aggregations (`avg_bucket`, `derivative`, `bucket_script`, `bucket_sort`, ...) | ✅ | they run at the coordinating node's reduce, over whichever shard results their parents produced |
| `nested`, `reverse_nested` | ✅ | a `top_hits` below them (a child document's score is its parent's); an unmapped path |
| Script-only string `terms`, `scripted_metric`, `matrix_stats`, `auto_date_histogram`, `variable_width_histogram`, `sampler`, `diversified_sampler`, `children`, `parent` | native or mixed | native shard collection for the cases below |
| everything else | ↩ | `aggregations` |

**Native shard collection.** On a single segment without a mapped `_doc_count`, the following
requests can also collect in the accelerated engine. OpenSearch constructs the response and
performs coordinator reduction, including the final reduce script.

- Script-only string `terms` can concatenate a keyword, a short literal and an integer remainder.
  The supported inline Painless `scripted_metric` initializes a double to zero, adds a double
  field per match and returns the sum from the combine script.
- `matrix_stats` takes two numeric fields. Automatic date buckets use UTC with default
  roundings and up to 4,096 target buckets. Variable-width histograms support a shard size
  up to 4,096 and an initial buffer up to 100,000.
- Samplers and parent/child aggregations take a keyword `terms` child ordered by descending
  count. Diversification keeps one document per keyword. Sample and terms shard sizes are
  capped at 65,535.

**Shared limits and mixed execution.** For one supported top-level aggregation on a
`size: 0` match-all or term query, native search can also supply each segment's live
match bits or scored document IDs to OpenSearch's collector. This covers multiple
segments and cases outside the native collectors' limits, including other scripts.
Both paths require a reader with at most
4,194,304 documents including deletions, whole-segment slices and no buffered writer
view. It excludes profiling, timeouts, streaming, star-tree execution, `post_filter`,
`min_score` and `terminate_after`. Other shapes go through the usual planner.

Top-level keyword `terms` can order by its sole field-based `avg` child in either direction with the default ascending key tie-breaker.
The keyword field must have no `missing` replacement and its segment dictionaries must total at most 1,024 entries.
This upper bound counts repeated terms across segments. The engine collects all candidates, then the plugin uses OpenSearch's
comparator to keep `shard_size` buckets and adds the discarded counts to `sum_other_doc_count`.

## Indexing: the accelerated engine

| Feature | Supported | Notes |
|---|---|---|
| index, update, delete, bulk, refresh, flush, force merge | ✅ | |
| realtime get, versioning, `if_seq_no`/`if_primary_term`, external versions | ✅ | |
| soft deletes, history retention, peer recovery | ✅ | |
| document replication | ✅ | primaries and replicas both on the accelerated engine |
| segment replication | ✅ | Rust primary; replicas run OpenSearch's `NRTReplicationEngine` |
| mixed clusters (some nodes with `indices.engine.accelerated.node_enabled: false`) | ✅ | shards relocate and recover between the engines both ways |
| field types | ✅ for what the accelerated writer accepts | tested as the field types OpenSearch's own REST YAML suites index, which pass with every index on the accelerated engine (`scripts/verify-opensearch.sh --engine --yaml`); a type those suites do not cover is not separately verified. Term vectors and completion are checked separately against stock. Unsupported vector and custom postings formats can still return 400. |
| index settings | | refused at creation: an `index.codec` other than `default`, `lucene_default`, `best_compression`, `zstd` and `zstd_no_dict`, `index.optimize_doc_id_lookup.fuzzy_set.enabled`, index sorting on indices created before 3.2.0 or with realtime search, context-aware segments |
| `index.merge.policy.*` (tiered, `log_byte_size`), `index.merge.scheduler.*`, `index.merge_on_flush.*` | ✅ | merges run in the accelerated writer's threads and are reported to `_stats`, the indexing throttle and the flush after a big merge as OpenSearch's merge scheduler reports them |
| `index.use_compound_file`, `index.compound_format` | ✅ | honoured, as stock's defaults |

The engine's behaviour where it differs from OpenSearch's (refresh is a commit,
scores on update-heavy indices until a force merge) is in
[`opensearch-engine.md`](opensearch-engine.md#where-it-behaves-differently).

## Falls back, and why

Each is a counter under `fallbacks` in `GET /_plugins/accelerated/stats`.

| Reason | The request |
|---|---|
| `disabled` | is on an index with `index.search.accelerated: false` |
| `query_<Class>`, `clause_<Class>` | contains a Lucene query the native side does not run (the class names it) |
| `approximate` | uses OpenSearch's approximate `range` |
| `points_width` | is a points range beyond Lucene's limits (more than 16 dimensions or 16 bytes per dimension) |
| `phrase_positions`, `boolean_msm_negative`, `boost_invalid` | uses a variant of a supported query the native side does not take |
| `query_too_deep`, `query_too_large` | nests deeper than 32 or has more than 1,024 query nodes |
| `field_similarity` | scores a field with a plugin similarity or a `scripted` one the static check refuses, or `combined_fields` over a field that is not default BM25 |
| `term_states` | carries term statistics the native side cannot reproduce |
| `dfs` | is `dfs_query_then_fetch` |
| `aggregations`, `collectors` | has an aggregation or collector the native side does not run |
| `sort_*`, `sort_nested` | sorts by something the native side does not encode |
| `search_after`, `scroll_after` | pages in a way the native side cannot resume |
| `min_score`, `terminate_after` | combines them with something above |
| `collapse`, `rescore`, `profile` | ✅ native |
| `time_series_order` | is on a time-series shard that visits segments out of order |
| `timeout`, `cancelled` | had already timed out, or was cancelled, before the native call |
| `collector_spec` | runs where another plugin replaces the top-docs collector |
| `postings_format` | is on an index with a postings field in a format the Rust reader does not decode; every default format Lucene 9.0-10.5 wrote (`Lucene90`, `Lucene99`, `Lucene912`, `Lucene101`, `Lucene103`, `Lucene104`) is served natively since Lucene 10.x support landed |
| `intra_segment` | uses split leaves outside the [partitioned numeric aggregation path](benchmarks/stock-comparison.md#partitioned-numeric-aggregation-and-completion-fetch) |
| `reader_*`, `directory_*` | is on a wrapped reader or directory the plugin cannot see through |
| `accelerated_open_failed`, `accelerated_error` | hit a native refusal or error; the node log has the message, and the request re-ran on OpenSearch's path |

## Not supported

- **Other Lucene versions and codecs.** Segments with Lucene's default codec
  of 9.0-10.5 are read natively (`Lucene90`..`Lucene104`), so an index
  upgraded from OpenSearch 2.x is served natively
  (`scripts/verify-opensearch-upgrade.sh`). Not read: Lucene 8 and earlier
  (OpenSearch 3.x cannot open them either), non-default postings formats
  (`completion`: `postings_format`), and segments the k-NN plugin wrote with
  `index.knn: true`, which name the plugin's codec (`KNN9120Codec` from 2.19)
  and fall back as `accelerated_open_failed`. The accelerated engine writes `index.codec`
  `default`, `lucene_default`, `best_compression`, and the bundled
  custom-codecs plugin's `zstd` and `zstd_no_dict` (with
  `index.codec.compression_level`) in that plugin's own format and codec names
  (`ZSTD104`, `ZSTDNODICT104`), so OpenSearch's engine opens its segments and
  native search reads OpenSearch's, back to the 2.9 names. It refuses other
  codecs (`qat_*`), and any but the default on an `index.sparse` index.
- **Windows and macOS.**
- **Other plugins that register a `QueryPhaseSearcher`** (`neural-search`):
  OpenSearch allows one per node.

Limits of what does run natively -- cancellation, the per-segment query cache,
timeouts -- are in [`accelerated-queries.md`](accelerated-queries.md#known-limits).
