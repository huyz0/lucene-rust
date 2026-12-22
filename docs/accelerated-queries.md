# OpenSearch: which searches run native

For a [search on one shard](../site/src/architecture.md#one-search-call), the **query phase** finds matches and collects
results. The OpenSearch plugin runs this phase natively for the combinations
below. Other search shapes can use standard Lucene. Check the sort and
aggregations as well as the query clauses.

OpenSearch handles the **fetch phase** and GET by ID. Both can use the native
reader for stored fields such as `_source`, `_id`, `stored_fields` and the source
used for highlighting. The index setting `index.fetch.accelerated` enables
that reader by default. OpenSearch handles `docvalue_fields` separately.
With OpenSearch Security installed, the built-in writable engine can also
read stored fields natively with `index.engine.accelerated: false`. Security
applies document and field restrictions, masking and auditing above the
stored-field reader. Read-only segment replicas and custom engine factories
keep their existing readers. Check the change in `accelerated_fetches` at
`GET /_plugins/accelerated/stats` to verify which path served the hits.

For indexing and refresh see the [shard engine](opensearch-engine.md).

Pinned versions: **OpenSearch 3.9.0**, **Lucene 10.5.1**.

Everything here is enforced by `scripts/verify-opensearch.sh`: each row below
is backed by requests it sends (the `size: 0`/paging/`track_total_hits` row by
`match` and keyword `term` variants, with totals both above and below the
threshold), with the plugin's switch off (the Lucene reference) and on,
and it requires identical hits, scores (to 1e-5), totals and max score, and
that the plugin's own counters show the query ran where this table says.

## Runs native

A request runs native when **all** of these hold:

- the index has `index.search.accelerated: true` (the default);
- it is a top-hits request, by score or by a sort the native side encodes, with or without
  `search_after`, `post_filter`, `timeout`, a `scroll`, `terminate_after`
  (where Lucene collects document by document), and
  aggregations the native side plans (the metrics, `terms`, the histograms,
  ranges, `filter(s)`, `global` and `cardinality`, nested in any combination), and
  `min_score`, `collapse` on a keyword or numeric field (`NativeCollapse`)
  `rescore` with `query` rescorers (`NativeRescore`) and `profile` (`NativeProfile`) -- but
  not `search_type=dfs_query_then_fetch`,
  and no other plugin replacing the top-docs collector. A `post_filter`
  searches the hits as `query AND filter` (the filter a non-scoring clause, as
  `FilteredCollector` leaves the query's score alone) and the aggregations as
  the query; a scroll's later pages search after its last emitted hit, as
  `ScrollingTopDocsCollectorContext` does (by score, as the `_score` sort
  whose paging `PagingTopScoreDocCollector` shares);
- the rewritten Lucene query is built only from the shapes below --
  `TermQuery`, `BooleanQuery` (any `Occur`, any `minimum_should_match`,
  nested), `ConstantScoreQuery`, `BoostQuery`, `DisjunctionMaxQuery`,
  `MatchAllDocsQuery`, `MatchNoDocsQuery`, `PhraseQuery` (exact or sloppy,
  terms at consecutive positions), and `prefix`, `wildcard`, `regexp` and
  `terms` (`PrefixQuery`, `WildcardQuery`, `RegexpQuery` with its default
  flags, `TermInSetQuery` under Lucene's default
  constant-score rewrite, also as the index side of an
  `IndexOrDocValuesQuery`), `TermRangeQuery` the same way (a
  `range` on a `keyword`, `query_string`'s `[a TO b]`/`{a TO *]`), `range`
  and `term` on every numeric type, `date` and `ip` (`PointRangeQuery` of
  any width; a `long`, `date` or `double` range with doc values keeps its
  `IndexOrDocValuesQuery`, which takes the doc-values side per segment when
  a cheaper clause leads, as Lucene's does) and `terms` on them (`PointInSetQuery`), and `exists`
  (`FieldExistsQuery` over norms or doc values; a vector field is answered
  by Lucene), and the geo queries on `geo_point` and `geo_shape` fields
  (`geo_bounding_box`, `geo_distance`, `geo_polygon`, `geo_shape` with every
  relation, inline or `indexed_shape`; the rows below), and the join and grouping
  shapes (the second table below): `nested`, the `span_*` queries,
  `intervals`, `combined_fields` and `function_score` -- at most 32
  deep and 1,024 nodes,
  over fields that score with the default BM25 (`k1 = 1.2`, `b = 0.75`), with
  every `TermQuery` scoring from the reader's own statistics (not blended
  `TermStates`, as `multi_match` `cross_fields` builds);
- every field in the index uses a default postings format some Lucene
  9.0-10.5 wrote (`Lucene90`, `Lucene99`, `Lucene912`, `Lucene101`,
  `Lucene103`, `Lucene104`), the engine's zstd term-block format
  `ZstdTerms104` (`index.codec.terms_compression: zstd`), or a completion format
  (`Completion90`-`Completion104`, a `completion` field's) -- so
  an index an OpenSearch 2.x node wrote is served natively after the upgrade
  to 3.9.0 (`scripts/verify-opensearch-upgrade.sh`), and so is one with
  `completion` fields: its searches run native, while the suggesters
  OpenSearch runs after the query phase stay OpenSearch's own, on Lucene's
  reader (see "Suggesters and highlighters" below). An index the k-NN plugin wrote with
  `index.knn: true`: its segments carry the plugin's own codec
  (`KNN9120Codec` from 2.19), which the native reader does not open
  (`accelerated_open_failed`, once per reader).

Totals follow OpenSearch's own shortcut (`shortcutTotalHitCount`): a
`match_all` reports the reader's `numDocs`, and a `term` its document
frequency when nothing is deleted, without counting.

| Request (DSL) | Rewritten Lucene query | Measured, REST, native vs Lucene |
|---|---|---|
| `match` one term | `TermQuery` | 1.49× |
| `match` a rare term | `TermQuery` | 1.16× |
| `match` two terms (`or`) | `BooleanQuery` of `SHOULD` terms | 1.19× |
| `match` four terms | `BooleanQuery` of `SHOULD` terms | 1.18× |
| `match` with `operator: and` | `BooleanQuery` of `MUST` terms | 1.01× |
| `match` with `minimum_should_match: 2` | `BooleanQuery` with `minimumNumberShouldMatch` | 0.95× |
| `term` on a `keyword` field | `ConstantScoreQuery(TermQuery)` | 1.41× |
| `term` on a missing value | same | 1.25× |
| `bool` `must` + `should` | mixed `BooleanQuery` | 1.11× |
| `bool` with `must_not` | `BooleanQuery` with `MUST_NOT` | 1.31× |
| `bool` `must` + `filter` | `BooleanQuery` `MUST`/`FILTER` | 1.15× |
| `bool` with only `filter` | `BoostQuery(ConstantScoreQuery(…), 0)` | 1.29× |
| nested `bool` | `BooleanQuery` in `BooleanQuery` | 1.01× |
| `query_string` `a OR b` | `BooleanQuery` of `SHOULD` terms | 1.01× |
| `query_string` / `simple_query_string` with ranges, fuzzy terms, prefixes, phrases, regexps | `TermRangeQuery`, `FuzzyQuery`'s blended-statistics rewrite, and the shapes above | 1.05×-1.49× (seven rows; see below) |
| `range` on a `keyword` | `TermRangeQuery` (via `IndexOrDocValuesQuery`) | 1.08×-1.26× (1.24×-1.32× as a `bool` `filter`) |
| `bool` `must` + `should`, `minimum_should_match: 1` | `BooleanQuery` `MUST` + `SHOULD` with a minimum | 1.01× |
| any query with `boost` ≠ 1 | `BoostQuery` | 1.06× |
| `bool` with a boosted clause | `BooleanQuery` of `BoostQuery` | 1.16× |
| `constant_score` | `BoostQuery(ConstantScoreQuery(…))` | 1.17× |
| `dis_max` (`tie_breaker: 0.3`) | `DisjunctionMaxQuery` | 1.35× |
| `multi_match` (`best_fields`) | `DisjunctionMaxQuery` of terms | 1.00× |
| `match_all` | `MatchAllDocsQuery` | 1.17× |
| `bool` `match_all` + `filter` | `BooleanQuery` with `MatchAllDocsQuery` | 1.07× |
| `constant_score` of `match_all` | `BoostQuery(ConstantScoreQuery(MatchAllDocsQuery))` | 1.10× |
| `match_phrase` | `PhraseQuery` | 1.18× |
| `match_phrase` with `slop: 2` | sloppy `PhraseQuery` | 0.88× |
| `bool` `must` + `should` `match_phrase` | `BooleanQuery` with a `PhraseQuery` clause | 1.14× |
| `bool` with a `must_not` `match_phrase` | `BooleanQuery` with a `MUST_NOT` `PhraseQuery` | 1.12× |
| `prefix` on a `keyword` | `PrefixQuery` (constant-score rewrite) | 1.08× |
| `prefix` as a text `filter` | `BooleanQuery` with a `PrefixQuery` `FILTER` | 0.98× |
| `wildcard` | `WildcardQuery` | 1.12× |
| `regexp` | `RegexpQuery` (default flags, constant-score rewrite) | — |
| `terms` on a `keyword` | `TermInSetQuery` | 1.19× |
| `bool` with a `must_not` `terms` | `BooleanQuery` with a `MUST_NOT` `TermInSetQuery` | 1.13× |
| `range` on a `long` | `PointRangeQuery` (via `IndexOrDocValuesQuery`) | 1.21× |
| `bool` `must` + `range` `filter` | `BooleanQuery` with a `PointRangeQuery` `FILTER` | 1.01× |
| `range` / `term` on `integer`, `float`, `half_float`, `unsigned_long`, `ip` (2026-10-29, OpenSearch 3.9.0; query phase, `e2e/phase_bench.py`) | `PointRangeQuery` of 4, 2, 8 or 16 bytes | 1.39×-1.81× (query phase) |
| `terms` on `integer` or `ip` | `PointInSetQuery` | 1.30×-1.49× (query phase) |
| `bool` `must` + an `ip` CIDR or `integer` `filter` | `BooleanQuery` with a `PointRangeQuery` `FILTER` | 1.01×-1.28× (query phase) |
| `bool` with a `must_not` `range` | `BooleanQuery` with a `MUST_NOT` `PointRangeQuery` | 1.07× |
| any of the above with `size: 0`, `from`/`size` paging, or any `track_total_hits` | — | 0.97–1.24× |
| `geo_bounding_box` on a `geo_point` (across the dateline too) | `LatLonPoint.newBoxQuery` (a two-dimension `PointRangeQuery`; two under a `ConstantScoreQuery` across the dateline) in an `IndexOrDocValuesQuery` | 1.06× (0.99–1.12) |
| `geo_distance` on a `geo_point` | `LatLonPointDistanceQuery` in an `IndexOrDocValuesQuery` | 1.17× (1.06–1.26) |
| `geo_polygon`, and `geo_shape` polygons on a `geo_point` | `LatLonPointQuery` in an `IndexOrDocValuesQuery` | 1.01× (0.86–1.30) |
| `geo_shape` (any relation), `geo_bounding_box`, `geo_distance` on a `geo_shape` | `LatLonShapeQuery`, `LatLonShapeBoundingBoxQuery` (a `BooleanQuery` of them for a `CONTAINS` of several geometries) | 1.02× (0.85–1.70) |
| `_geo_distance` sort, one origin, metres, ascending, `min` (any `distance_type`) | `LatLonPointSortField` (Lucene's comparator; no `search_after`) | 1.07× (0.98–1.27) |
| `_geo_distance` sort, any other origins, `unit`, `order` or `mode`, `distance_type: arc`, `search_after` too | OpenSearch's `GeoDistanceSortBuilder` comparator (`DoubleComparator` over `MultiValueMode` of the distances) | 1.20× (1.05–1.66) |

The rows marked "query phase" (2026-10-29) are the plugin's own
`query_phase_nanos` per request, native against Lucene on one node, from
`e2e/phase_bench.py 60 clean` on the e2e matrix's 20,000-document index. On
the same index the `terms` aggregations measure 0.97×-1.77× over REST
(`REST=1`; median 1.34× over the 19 `agg terms` rows, keyword and numeric).
The weakest, a multi-valued `long` with a small `shard_size` (0.97×), was
measured before such a window was counted straight from the values read
ahead, which cut its native time by 19% (`bucket_aggs.rs`, in process).

"Measured" is the median REST round trip over 40 requests per engine on one
node, both engines on the same 100k-document, two-segment index
(`scripts/verify-opensearch.sh --docs 100000 --bench-out FILE --bench-rounds
40`); above 1.0 means native is faster. At this size a round trip is 2-9 ms,
most of it OpenSearch's own request handling, so REST ratios compress toward
1.0 and move by about ±0.05 between runs; the in-process numbers for the same
shapes on a 1M-document corpus built like this index are ~1.1-3.3x.
One row is under 1.0 over REST: sloppy `match_phrase` (0.88×; 1.03–1.24×
in process for most sloppy shapes, 0.84–0.91× for `(ps 1 t2 t3)`). Rows
between 0.95× and 1.0× (`minimum_should_match: 2`, a rare term with an exact
total, a text `prefix` filter) are within the run-to-run spread of about
±0.05; in process they run 1.1× or better.

The geo rows are medians over their request shapes in
`opensearch-plugin/e2e/geo_matrix.py` (range in brackets), REST round trips
on one shard of 100,000 points and shapes (`phase_bench.py` with `GEO=1
REST=1`); by the query-phase counters the same shapes measure median 1.88×.
The `geo_shape` rows under 1.0 are queries both engines answer from their
query caches, a ~2 ms response whose query phase is tens of microseconds,
where the native call's fixed cost shows.

### Join and grouping shapes

| Request (DSL) | Rewritten Lucene query | Native |
|---|---|---|
| `nested`, any `score_mode`, with or without `inner_hits` | `OpenSearchToParentBlockJoinQuery` (`ToParentBlockJoinQuery` over OpenSearch's bit-set producer for the root or parent-path filter) | yes; the parent bit sets are cached natively per segment and filter |
| `span_term`, `span_near`, `span_or`, `span_not`, `span_first`, `span_containing`, `span_within`, `field_masking_span`, `span_multi` | the `spans` package's queries (`span_multi` rewritten to a `SpanOrQuery`) | yes |
| `intervals` (`match`, `any_of`, `all_of`, `prefix`, `wildcard`, `fuzzy`, every filter) | `IntervalQuery` over Lucene's `IntervalsSource`s | yes; a Painless `script` filter runs natively when the static check passes it, else falls back (`interval_painless`, `interval_script`, `interval_options` for a script with compile options) |
| `combined_fields` | `CombinedFieldQuery` | yes |
| `function_score` with `weight`, `field_value_factor`, `random_score` (with a `seed` and `field`, or neither), numeric and date `gauss`/`exp`/`linear` decays, function filters, any `score_mode`, `boost_mode`, `max_boost`, `boost` | OpenSearch's `FunctionScoreQuery` | yes, OpenSearch's arithmetic computed natively; `min_score`, scripts, geo decays fall back (`function_score_*`) |
| `more_like_this`, `common`, `parent_id` | rewritten by OpenSearch to booleans of term queries | when the rewrite is a native shape |
| `has_child`, `has_parent`, any `score_mode`, `min_children`/`max_children`, with or without `inner_hits` | `JoinUtil`'s global-ordinal joins: `JoinRequestFilter` wraps each join of a search request (`accelerated_join`) while every data node runs the plugin, whose Lucene query on a native index defers the late-parsing query; the native search runs the from side and the join with the reader's cached global ordinals | yes; a join under `nested`, `function_score` or `hybrid`, a realtime view or a profiled search runs it in Java |
| `script_score` | OpenSearch's `ScriptScoreQuery` | no (`query_ScriptScoreQuery`) |
| `term`, `terms`, `prefix`, `wildcard`, `regexp`, `match` (and `query_string` wildcards) on a `compact_wildcard` field | `AcceleratedWildcardQuery`: the value test of OpenSearch's `wildcard` field, over the field's doc values | yes (node 49): the `Substring90` blocks' trigram index, then the same test on candidates; on plain `BINARY` doc values (an index OpenSearch's engine wrote) every value is tested. A `regexp` with `flags` other than `ALL` falls back (`substring_regexp_flags`) |

### Lucene-side leaves (Track A, 2026-10-30)

| Request (DSL) | Rewritten Lucene query | Native |
|---|---|---|
| `regexp` with any flags or `case_insensitive`, an escaped `wildcard`, `prefix`/`wildcard`/`regexp` with `rewrite: constant_score_blended` | `AutomatonQuery` (and subclasses) under `MultiTermQuery`'s blended or plain constant-score rewrite | yes: Lucene's `CompiledAutomaton` sent as is (node 27), up to 65,536 states (`automaton_states`) |
| `fuzzy` under a constant-score rewrite (`rewrite` set, or inside `query_string`) | `FuzzyQuery` | yes: `FuzzyQuery.getFuzzyAutomaton` sent as node 27 (`fuzzy_automaton` if Lucene refuses it) |
| any multi-term query on a `keyword` with `index: false` (`rewrite` over doc values) | `MultiTermQueryDocValuesWrapper` | yes: the automaton (node 27, doc-values rewrite) or a `terms` set (node 28) |
| `range`/`term`/`terms` on a numeric or `date` field with `index: false` | `SortedNumericDocValuesRangeQuery`, `SortedNumericDocValuesSetQuery` | yes (nodes 29, 30) |
| `range`/`term` on a `keyword` or `ip` with `index: false`; `terms` on such an `ip` | `SortedSetDocValuesRangeQuery`, the sandbox's `SortedSetDocValuesMultiRangeQuery` | yes (nodes 31, 32) |
| `terms_set` with `minimum_should_match_field`, a constant or a Painless `minimum_should_match_script` | the sandbox's `CoveringQuery` | yes (node 33); a script minimum that is not inline Painless (`covering_script`) or that the static check refuses (`covering_painless`), or a field that is not plain integral doc values (`covering_field_data`), falls back |
| `distance_feature` on a `date` or `geo_point` | `LongDistanceFeatureQuery`, `LatLonPointDistanceFeatureQuery` | yes (nodes 34, 35); scored per document. Lucene's scorer narrows itself to the points near the origin once a threshold is set; the native one scores every document with a value and skips those below the threshold |
| a `TermQuery` carrying `TermStates` built for another reader (`terms` lookup, `more_like_this`, percolate) or with no statistics | `TermQuery` | yes: rebuilt from the searcher's reader, or matching nothing, as `TermWeight` does |
| any scoring query on a field mapped with `similarity`: `BM25` (any `k1`, `b`, `discount_overlaps`), `boolean`, `DFR`, `IB`, `DFI`, `LMDirichlet`, `LMJelinekMercer` | the same queries, under OpenSearch's per-field similarity | yes: each scored field's similarity sent in front of the query (`SimilarityEncoder`, `similarity.rs`), scored by the port of the same Lucene class |

`index.search.accelerated_shapes` (`fast`/`all`) predates the planner that handles mixed booleans: it used to route those
to Lucene when they measured slower
(`slower_shape`); now every encodable shape runs native under both
values.

## Falls back to Lucene

Each fallback is counted by reason at `GET /_plugins/accelerated/stats`.

| Reason | What it means |
|---|---|
| `disabled` | `index.search.accelerated: false` |
| `aggregations`, `collectors` | the request adds a collector the native side does not run |
| `min_score` | `min_score` behind a scroll or `terminate_after` |
| `terminate_after` | a `terminate_after` Lucene collects in ranges (an unscored sort over anything but a plain `TermQuery`, which alone the query cache never holds; a constant-score or filter-only query), or with aggregations, `search_after`, a scroll, more than `track_total_hits` counts, or a `size: 0` count over a query whose `Weight.count` is not ported |
| `sort_*`, `search_after` | the request needs something the native top-hits path does not produce |
| `sort_*_mode_MEDIAN_nested` | a `median` nested key (OpenSearch has no nested median pick: it raises) |
| `collapse_field`, `collapse_search_after`, `collapse_refused` | `collapse` on a field neither keyword nor numeric; `search_after` with a sort other than the collapse field alone (Lucene refuses it); a multi-valued collapse field (Lucene raises the error) |
| `rescore`, `rescore_<reason>` | a rescorer other than OpenSearch's `query` one; a rescore query that falls back for `<reason>` |
| `scroll_after` | a sorted scroll page whose last emitted hit carries no sort values |
| `timeout` | the request's `timeout` had already passed when the native call would start; Lucene answers it (nothing, `timed_out`) |
| `query_<Class>` | the rewritten query's root is not a supported shape — e.g. `query_GlobalOrdinalsWithScoreQuery` (`has_child`), `query_ScriptScoreQuery` (`script_score`), `query_TermQuery` on a numeric field |
| `automaton_states`, `fuzzy_automaton` | a multi-term query whose automaton has more than 65,536 states, or a fuzzy query Lucene cannot build an automaton for |
| `script_date_values`, `script_expression_per_document`, `random_score_id`, `script_sort_score` | a Painless script reading `date` values, a Painless sort script that reads `_score`, a Lucene expression that scores, sorts or filters, or `random_score` seeded by `_id`: measured slower than OpenSearch's own implementation, so they run there unless `index.script.accelerated_extended` is `true` |
| `covering_script`, `covering_painless`, `covering_options`, `covering_field_data` | `terms_set` whose minimum is a script other than inline Painless, a Painless script the static check refuses or compiled with options (`max_loop_counter`, `picky`) or stored, or field data other than plain integral doc values |
| `clause_<Class>` | the same, for a clause anywhere below the root (inside a `bool`, `constant_score`, `dis_max`, a boost) |
| `query_too_deep`, `query_too_large` | more than 32 levels, or more than 1,024 nodes counting wrappers (Lucene counts only leaves, and `indices.query.bool.max_clause_count` can raise its limit) |
| `boolean_msm_negative` | a `BooleanQuery` with a negative `minimumNumberShouldMatch` |
| `points_width` | a points range beyond Lucene's own limits (16 dimensions, 16 bytes each); every numeric, `ip` and `geo_point` range is taken |
| `search_after_geo` | `search_after` (or a sorted scroll's later page) on Lucene's own `_geo_distance` key: its `compareTop` compares metres where the native side holds the haversine sort keys, which no conversion maps back exactly |
| `sort_geo_nested`, `sort_geo_field_data`, `sort_geo_origins`, `sort_geo_reflect` | OpenSearch's `_geo_distance` comparator under a nested sort with `mode: median` (OpenSearch raises), field data other than a `geo_point`'s doc values, non-finite or more than 1,024 origins, or fields the plugin cannot read |
| `geo_geometry`, `geo_reflect` | a geo query holding a geometry class Lucene's factories do not build, or one whose fields the plugin cannot read (a Lucene whose geo classes changed) |
| `clause_IntersectsPrefixTreeQuery` (and the other spatial-extras queries) | a `geo_shape` field on the deprecated prefix-tree mapping (`tree`) |
| `join_parents` | a block join whose parent filter is not a `QueryBitSetProducer` or OpenSearch's bit-set-cache producer |
| `span_<Class>` | a span query class outside the encoded set (payload spans) |
| `interval_<Class>`, `interval_scoring`, `interval_automaton` | an intervals source outside Lucene's own classes (OpenSearch's `script` filter), a payload-filtered term, another scoring function, a multi-term automaton past 65,536 states |
| `function_score_script`, `function_score_field_data`, `function_score_decay`, `function_score_<Class>` | a script function that is not Painless or JavaScript; a function over field data of another plugin (keyword for `random_score`; the mapper types of other plugins); a decay class of another plugin or another function class |
| `combined_fields_empty`, `extended_reflect` | a `CombinedFieldQuery` over no field; a Lucene or OpenSearch class whose private fields the plugin cannot read (a version whose classes changed) |
| `phrase_positions` | a `PhraseQuery` whose terms are not at consecutive positions (the analyzer removed a stopword, leaving a gap) |
| `field_similarity` | a field scores with a similarity the native side does not compute (a plugin's, or a `scripted` one whose script is not inline Painless or that the static check refuses), or `combined_fields` (BM25F) covers a field that is not default BM25 |
| `term_states` | a `TermQuery` subclass, or a term query whose own statistics cannot be read (built without them, or with no document frequency while some leaf holds the term) |
| `dfs` | `search_type=dfs_query_then_fetch`: scoring uses statistics aggregated across shards |
| `collector_spec` | another plugin registered a replacement top-docs collector |
| `cancelled` | the task was cancelled before the native call |
| `boost_invalid` | a negative or non-finite boost |
| `slower_shape` | a correct native shape routed to Lucene by measurement; none since the planner learned mixed booleans |
| `postings_format` | some field of the index uses a postings format outside `Lucene90`/`Lucene99`/`Lucene912`/`Lucene101`/`Lucene103`/`Lucene104`, `ZstdTerms104` and the completion formats `Completion90`-`Completion104` (the retired defaults are read natively; M13 T13.6: `completion` fields) |
| `reader_*`, `directory_*` | the searcher's reader or directory is not a local, standard one (remote store, a wrapped reader the plugin cannot see through) |
| `accelerated_open_failed`, `accelerated_error` | the native side refused the reader or the query; the node log has the message. Never a failed search: the query re-runs on Lucene |

## Suggesters and highlighters

OpenSearch registers its highlighters (`plain`, `unified`, `fvh`), its
suggesters (`completion`, `term`, `phrase`), `SuggestPhase` and its query
parsers by name, and `NamedRegistry` refuses a plugin that registers a
built-in name again: a plugin can add a highlighter or suggester, not
replace one.

### The `unified` highlighter

The plugin adds its own, `accelerated_unified`
(`highlight/NativeUnifiedHighlighter.java` over
`lucene-highlighter/src/unified/opensearch.rs`), and a search operation
listener (`HighlightRouting`, `onPreFetchPhase`) points every field whose
highlighter is `unified`, named or by default, at it before `HighlightPhase`
picks one. Per field and search the Java side writes one request
(`lucene-ffi/src/jvm_highlight.rs`): the unrewritten highlight query, the
offset source the mapping implies, the analyzers of the field and its
`matched_fields`, and the options (`number_of_fragments`, `fragment_size`,
`boundary_scanner` `sentence`/`word`, `no_match_size`, tags, `encoder`,
`require_field_match`, `max_analyzer_offset`). Per hit it sends the loaded
value (as stock loads it, multi-values joined by `U+0000`) with the hit's
segment and document; the native side reads postings offsets or term vectors
from the native reader, or re-analyzes the value, and returns the snippets.
The highlighter a request describes is built once per thread and kept for
the next hits.

The output is stock's `CustomUnifiedHighlighter`: its passage loop, its
`BoundedBreakIteratorScanner`, its formatter (look-ahead tag merging,
trailing separators stripped), its no-match summary and its
`max_analyzed_offset` errors. `e2e/highlight_matrix.py` compares the plugin
and stock nodes over ten indices (offsets, term vectors, both, the
`english`, `whitespace`, `stop`, synonym and n-gram analyzers, stored
fields), 61 queries (nested, script, geo, `intervals` and other queries read through their visit among them) and 21 option sets. A `match_phrase_prefix` is
highlighted as stock's highlighter rewrites it: a span near of its terms
with a prefix span for the last position (only the search itself still
runs on Java).

A query the highlighter's phrase helper does not support (a script, geo,
`intervals`, `combined_fields`, `distance_feature`, `more_like_this`, a
`function_score`) is read, as stock reads it, only through its `visit`:
the Java side records what that visit does (the terms it consumes behind
the field it asked to accept, its leaves, its sub-visitors and occurs, the
queries it hands over whole) and sends the record (`NODE_VISITED`), which
the native visitor replays. A `nested` query is read as its child query,
as stock's phrase helper rewrites it.

A field falls back to OpenSearch's highlighter (counted in the stats'
`fallbacks`) when its query's visit matches terms by an automaton the
encoder does not send (`highlight_<Class>`), a needed analyzer cannot be described
(the analyzer's reason), or the highlighter is switched off
(`index.highlight.accelerated: false`).

`index.highlight.accelerated_extended` (dynamic, default `false`) adds the cases
OpenSearch's highlighters kept before they were ported: a realtime view, a
derived field, a Thai locale, text with an unpaired surrogate, `more_like_this`
and an out-of-order `bool` on `plain`, and every request or hit OpenSearch
refuses (whose exception the native side then throws). Off, those fall back as
before, under `highlight_live_view`, `highlight_derived_field`,
`highlight_locale`, `highlight_lone_surrogate`, `highlight_MoreLikeThisQuery`,
`highlight_clause_order`, `highlight_fvh_hit`, `highlight_plain_hit`, and the
option reasons (`highlight_fragmenter`, `highlight_boundary_scanner`,
`highlight_fragment_size`, `highlight_fragment_offset`,
`highlight_max_analyzer_offset`, `highlight_fvh_term_vectors`,
`highlight_fvh_reflection`).

A search that reads a realtime view highlights through a native reader over
the view's buffers written as segments (`LiveView.fullReader`, built once
per view), which numbers the hits' documents as the view does; the field
falls back (`highlight_live_view`) only when a buffer was taken for a flush
since the view opened. A derived field is analyzed by its own index analyzer,
as stock does. The Thai word iterator segments by a dictionary the library
does not carry (`docs/licences.md`), so a request whose
`boundary_scanner_locale` is Thai asks the JVM for each text's word
boundaries (`highlight/ThaiWords.java`, an upcall to the JDK's own
`BreakIterator`), and cuts at what stock cuts at.

### The `plain` highlighter

`plain` fields are pointed the same way at `accelerated_plain`
(`highlight/NativePlainHighlighter.java` over
`lucene-highlighter/src/opensearch_plain.rs`): the classic `Highlighter`
with OpenSearch's `CustomQueryScorer` (its extractor reads a
`function_score` or an `IndexOrDocValuesQuery` as its query, skips
`has_child`/`has_parent`, and gives an unknown query's terms when nothing
else has), the `span`/`simple`/none fragmenter, the field's tags and
encoder. Per field and search the Java side writes one request
(`lucene-ffi/src/jvm_highlight_plain.rs`): the query, the field's index
analyzer and the options; per hit it sends the converted (and
`max_analyzer_offset`-cut) values and, with `no_match_size`, the first
raw value for the summary. The fragments are scored natively and ordered
and picked in Java with stock's comparator. Stock keeps one fragmenter per
field for the whole fetch phase, and `SimpleSpanFragmenter` does not reset
the span it waits for between texts, so a span read to the end of one
value delays the next value's (or next hit's) first cut: the plugin hands
that state from one call to the next. A `FuzzyQuery` is sent as itself
(`NODE_FUZZY`), as each term it expands to is weighted by its similarity.
A query the extractor does not know whose rewrite keeps it (a script, geo,
`intervals`, `distance_feature`, `terms_set`, `combined_fields`,
`script_score`) is sent as its recorded visit, whose terms the extractor
reads when it has none yet. `more_like_this` on the plain highlighter is sent
as its candidate terms, in Java's `HashMap` order, with their `tf * idf`; the
native side keeps those the hit's text holds in Lucene's bounded priority
queue, so ties past `max_query_terms` fall as stock's do.

`e2e/highlight_matrix.py` runs every option set above as `type: plain`
and seven of plain's own (fragmenters, sizes, score order, `html`), all
identical to stock. Falls back: the reasons above but the realtime view
(the plain highlighter reads no index), a join or points-or-doc-values query directly inside a `function_score` or
`nested` query, or such a wrapper there whose rewrite changes it
(`highlight_nested_<Class>`: Lucene's extractor, which stock hands that
query to, rewrites it against the document), an unknown
`fragmenter` or a `max_analyzer_offset` over the index limit (stock's
errors), and per hit a value past `index.highlight.max_analyzed_offset`
(stock's error) or a multi-term query expanding past the clause count over
it (stock throws): the native call names the exception stock throws (its
class and message) and the plugin throws it, so the request fails as it does
on stock. A text holding an unpaired surrogate (often left by a
`max_analyzer_offset` cut) is read as UTF-16 units, so the analysis, the
offsets and the fragments are Java's: the standard tokenizer yields nothing
for a text that ends in a high surrogate, as Java's does.

### The `fvh` highlighter

`fvh` fields are pointed at `accelerated_fvh`
(`highlight/NativeFvhHighlighter.java` over
`lucene-highlighter/src/vectorhighlight` and
`lucene-ffi/src/jvm_highlight_fvh.rs`). The field query is stock's own:
the Java side builds OpenSearch's `CustomFieldQuery` as its highlighter
does (and sets `highlight_filter` after it, in stock's order), and sends
its phrase tries and term sets once per field and search, so every query
`CustomFieldQuery` flattens is covered with no query encoding. Per hit the
native side reads the matches from the hit's term vectors in its segment
(the segment's `maxDoc` and `docFreq` weigh them, as the leaf reader does
in stock), builds the fragment list (single for `number_of_fragments: 0`,
simple with `fragment_offset` otherwise), and cuts the fragments from the
values stock's fragments builder reads, which Java passes: the stored
strings, or `_source` when the field is not stored or `force_source` is
set. The builders follow stock's pick (Lucene's score-order builder over
stored fields, OpenSearch's builders elsewhere, which move a fragment's
start back to its first match when the analyzer has a filter that
`breaksFastVectorHighlighter`, such as `edge_ngram`), with
`search.highlight.term_vector_multi_value`, the boundary scanner
(`chars`, `sentence`, `word`), tags, encoder, `matched_fields`,
`phrase_limit` and the `no_match_size` summary.

`e2e/highlight_matrix.py` runs every option set above as `type: fvh` and
thirteen of fvh's own (`matched_fields`, `fragment_offset`,
`phrase_limit`, `boundary_chars`, `force_source`, multi-valued fields,
locales, `highlight_filter`) on six term-vector indices (stored or not,
`edge_ngram`, synonyms, `english`), all identical to stock; the options
stock refuses (a field without term vectors, a `fragment_size` under the
fragment list's minimum, a negative `fragment_offset`, an unknown boundary
scanner) fail with stock's own exception, thrown from what the native call
names, and a fragment that cuts a surrogate pair keeps the half pair.
`e2e/highlight_extra.py` adds the requests stock refuses, text with
unpaired surrogates, the analyzed-offset limit, derived fields, a realtime
view and the Thai iterator (629 rows). Falls back only by the reasons the
unified highlighter's reader has.

### What runs native around the others

- the query phase of the search they ride on, by the rules above --
  including on an index with `completion` fields, which used to fall back
  whole (`postings_format`);
- the stored fields the highlighters read their text from (the fetch
  phase's native stored-fields reader) and term vectors (`fvh`); the
  suggesters' own reads (the completion FST, the term dictionary) are
  Lucene's, through the same reader;
- `query_string` and `simple_query_string`: OpenSearch's parser builds the
  Lucene query, and its shapes encode by the rules above (term ranges since
  a later release; escaped wildcards and regexps with any flags since 2026-10-30),
  except a phrase with position gaps (stopwords the analyzer removed).

The newer rows were measured on Docker Desktop (Windows host), the e2e
`single` index, 60 interleaved rounds a mode over one keep-alive
`TCP_NODELAY` connection, two runs (ranges are across them): `query_string`
keyword range 1.13×-1.23×, open text range 1.13×-1.49×, fuzzy + prefix +
sloppy phrase 1.18×-1.31×, several default fields 1.07×-1.08×, regexp +
wildcard 1.05×-1.08×; `simple_query_string` 1.22×-1.27×, with a fuzzy term
and a sloppy phrase 1.21×-1.36×. (`urllib`'s one-connection-per-request
REST timing on that host adds a ~15 ms delayed-ACK floor to both modes and
measures nothing.)

`scripts/verify-opensearch.sh` checks each against the plugin switched off:
the `completion` index's rows (suggesters, highlighters) and the
`query_string`/`simple_query_string`/highlight rows of the matrix, and
`--yaml` runs OpenSearch's `search.highlight` and `suggest` suites on both
nodes.

## Known limits

- **One `QueryPhaseSearcher` per node.** OpenSearch accepts exactly one plugin
  providing it. `neural-search` provides one too, so the two cannot be
  installed together; the test image removes the bundled plugins. The plugin
  serves neural-search itself: `sparse_vector`, `neural_sparse` by
  `query_tokens` or `query_text`, the `neural` query, its ingest and search
  processors (`scripts/check-sparse-plugin.py` and
  `scripts/check-neural-plugin.py` compare them with stock neural-search). The
  `neural` query runs as the `knn` query it wraps, natively. The `native`
  sparse engine is refused.
- **Compound segments are copied, not mapped.** The native reader reads a
  `.cfs` segment into memory (OpenSearch's small, freshly flushed segments are
  compound); only non-compound segments are memory-mapped. Released with the
  reader either way.
- **A native query phase stops at its deadline and at a cancel between
  windows of documents.** Within a segment, scoring runs in windows that grow
  from 4,096 to about a million documents, as OpenSearch's cancellable bulk
  scorer does; between windows the call checks the request's `timeout` and
  its cancel. Past the deadline it stops collecting and answers what it has,
  flagged `timed_out` (or fails without `allow_partial_search_results`), as
  `QueryPhase` does. Lucene checks its deadline against a clock cached about
  every 200 ms, so a search with a short `timeout` stops sooner here (a
  50 ms `timeout` on a 2M-document terms aggregation: 82-87 ms against
  150-330 ms). An aggregation that runs over its own index structure rather
  than the matching documents (`cardinality`) is not windowed and finishes
  its segment.
- **The native query cache is per segment, not node-wide.** It follows
  Lucene's `LRUQueryCache` policy but is bounded per segment (1,000 entries,
  16 MB), outside `indices.queries.cache.size` and its stats; a shard with
  many large segments can hold more than that setting would allow.
- **Linux only**, x86_64 and aarch64; the library needs glibc ≥ 2.34 (the
  OpenSearch 3.9.0 image has 2.34, and `verify-opensearch.sh` checks it).

## Sorts where Lucene drops hits

Lucene's numeric comparators skip documents with the field's points once the queue is full and more than
`track_total_hits_threshold` (10,000) documents match. That is exact where the points hold the values the
comparator sorts by. It is not for a `scaled_float` (its points are the scaled longs, read as doubles), a
`mode: sum` key (a sum passes the values the points bound), and a nested key (the points are the children's):
stock then returns top hits with documents missing, and which ones depends on the segment layout. The native
path never skips for those keys, so its hits are the exact sort; `e2e/verify_sort_shapes.py` checks them
against a brute-force oracle past the threshold, and against stock below it. A `half_float` and a `scaled_float`
key (least or greatest value) skips with the field's points converted to the key they sort by, exactly: a
`half_float` match-all top 10 over a million documents takes as long as a `float` one
(`e2e/bench_sort_shapes.py` fails when a shape is slower than twice stock).

## `_id` sort

`_id` has no doc values: OpenSearch sorts it through field data uninverted from its terms, decoded to the id
strings (`Uid.decodeId`) and compared as bytes. The native side does the same: it reads the segment's `_id`
terms and postings once, decodes and sorts the ids, and keeps each document's rank (a few tens of MB per
million documents, charged to the sort-column budget; a segment whose ids do not fit runs on stock). Over a
million documents a top 10 takes 6 ms against stock's 135 ms, and 26 ms against 218 ms with `search_after`;
`e2e/verify_id_sort.py` compares ids of every encoding (numeric, UTF-8, generated) with stock.

## Profile

A search with `profile: true` runs natively as any other, then the query is run once more
single-threaded through the generic per-clause scorer tree with a timer around every clause
(`lucene-search/src/exec/profile.rs`, `profile_search.rs`; `profile_blob` in `lucene-engine`). The
timers are ports of OpenSearch's `Timer` (same sampling, so counts and timings mean what stock's
do) over `build_scorer`, `next_doc`, `advance`, `match`, `score`, `shallow_advance`,
`compute_max_score` and `set_min_competitive_score`, kept per clause path and segment.
`NativeProfile` lays them into OpenSearch's own profile classes: the query tree
(`QueryProfiler`, serial or concurrent per-slice breakdowns, with the `create_weight` time the
encoding took), the post_filter's and each rescore query's tree, the collector tree (the shape
OpenSearch builds, with the time the native calls took), the aggregators' timers (the native pass's
time split over `build_leaf_collector`, `collect`, `post_collection` and `build_aggregation`, since
it does not step them apart) and the fetch profile (OpenSearch's own). Differences from stock:

- the query runs twice on a profiled request, so a profiled search costs about twice an unprofiled
  one; with `profile` off nothing runs and no timer exists;
- the replay does not skip by competitive score as the native pass does (a field-sorted search)
  and its bulk scorers differ from Lucene's, so counts such as `next_doc` and `advance` follow
  the native clause scorers rather than Lucene's;
- the clauses OpenSearch lists under a multi-term query's rewrite (one `TermQuery` per matched term
  and segment) and under a `function_score` have no native counterpart and show their
  `create_weight` time only;
- a hybrid query's profile is the hybrid root (built as slowly as its slowest sub-query, stepping through every sub-query's documents) over one replayed tree per sub-query, with the collector tree and the aggregators as for any search; its reference is the plugin's own Java hybrid path (`e2e/verify_profile_stock.py`, since a stock node has no neural-search).
