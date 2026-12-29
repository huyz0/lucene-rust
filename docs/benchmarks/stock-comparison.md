# Stock Lucene, stock OpenSearch, the plugin and the core engine

Two comparisons answer different questions. Compare stock OpenSearch 3.9.0 with the plugin for client latency, and Apache Lucene 10.6 with the standalone core engine for search speed on the same files. The two pairs use different corpora, so compare their speed ratios. For time spent inside the engine during an OpenSearch request, use the **Core in plugin** column.

## Setup

One 4-core, 15 GB cloud machine, one run at a time. The OpenSearch node (bundled JDK 25, 2 GB heap, one
shard, no replica) runs on cores 0-2 and the client on core 3; the in-process harnesses run on cores 0-1. Each side is
measured on its own start of the node, after warm-up, against a single force-merged segment. The client
is one keep-alive HTTP socket, so it adds about 0.1 ms to every REST number. All of it is in the repository:

| Column | What it is | Harness |
|---|---|---|
| Lucene | Apache Lucene 10.6.0 in a plain JVM (`jdk.incubator.vector` on), top 50, no OpenSearch | `benchmarks/java-runner` |
| Core engine | the engine as a library, top 50, no JVM, no OpenSearch, same index files | `benchmarks/rust-runner`, joined with `scripts/bench-compare.sh` |
| OpenSearch | stock OpenSearch 3.9.0, REST round trip, p50 | `benchmarks/native-node/split.py` |
| Plugin | the plugin on the same node with its defaults (direct search on, which answers eligible single-shard searches without OpenSearch's search action), REST round trip, p50; the mean of two runs | `split.py` |
| Plugin, direct off | the plugin with `search.accelerated.direct.enabled: false`, so every request goes through OpenSearch's search action | `split.py` |
| Core in plugin | the time the plugin spent in the engine for the request (query phase plus fetch), read from `/_plugins/accelerated/stats` on the direct-off run | `split.py` |

The Lucene and core-engine columns use a 1M-document synthetic corpus built by
`benchmarks/corpus` (Zipf terms, one segment, 87 query shapes in `benchmarks/queries.tsv`; the engines are
checked to return the same hits and top documents before any ratio counts). The OpenSearch columns use the
corpus from `opensearch-plugin/e2e/bench_nodes.py gen` (1M documents) plus the feature-family indices
of `benchmarks/native-node/families.py`, 195 request shapes. The two corpora share a design but not
the documents, so compare ratios across the two groups, not milliseconds.

Core in plugin is a measurement of the engine's own time inside the node: it includes the foreign-function
crossing (under 1% of a search in the bridge measurement) and excludes everything OpenSearch does around the call.
It is not available for shapes the plugin hands back to OpenSearch.

## Which shapes have which baseline

| Shape family | Lucene | OpenSearch | Plugin | Core engine on its own |
|---|---|---|---|---|
| term, match, bool, phrase, prefix, wildcard, regexp, fuzzy | yes | yes | yes | yes |
| sort, `search_after` | yes | yes | yes | yes |
| indexing, merge | yes (writer) | yes | yes | yes |
| HNSW k-NN | yes (`KnnFloatVectorQuery`, reports in the HNSW report) | yes (lucene engine) | yes | yes |
| aggregations (metrics, buckets, pipeline), joins, scripts, highlight, fetch | no: Lucene has facets and grouping, not OpenSearch's aggregation DSL | yes | yes | only as time inside the plugin |
| neural, hybrid, rerank, semantic fields | no | yes (stock k-NN, neural-search, ml-commons) | yes | only as time inside the plugin |

## Lucene against the core engine (87 shapes, 1M documents, in process)

Geometric mean of queries per second, core engine over Lucene: 2.69x; median 1.81x; 75 of 87 shapes are
faster, 12 slower.

| Shape group | Shapes | Geomean | Slowest |
|---|---:|---:|---:|
| term | 7 | 2.96x | 1.81x |
| `AND` | 5 | 1.93x | 1.76x |
| `OR` and block-max `OR` | 6 | 1.74x | 1.47x |
| phrase | 2 | 1.63x | 1.57x |
| prefix, wildcard | 4 | 5.9x | 4.26x |
| regexp | 10 | 12.5x | 1.34x |
| fuzzy | 1 | 2.14x | |
| sorted (numeric, keyword, score) | 18 | 5.62x | 1.14x |
| composed bool queries | 32 | 1.23x | 0.03x |

The composed boolean queries are where the core engine is slower than Lucene: queries with a `MUST_NOT` clause on a frequent term
(`+t2s -t0` takes 6.8 ms against Lucene's 0.38 ms, `+t0 -wc(t1?)` 7.2 ms against 3.1 ms) and a few
large-union phrase mixes. These are listed as weak spots in [Performance](https://zeroio.github.io/lucene-rust/performance.html#weak-spots). The numeric `dv_sort` shape (`0.26x`)
is the other one. Full per-query results are in the raw files kept with the benchmark records.

## Indexing: Lucene against the core engine (1M log-shaped documents, 4 writer threads, 1 s refresh)

Two alternating runs each.

| | docs/s | CPU seconds | Index MB | Force merge to one segment |
|---|---:|---:|---:|---|
| Lucene 10.6 `IndexWriter` | 78,000-93,000 | 44-51 | 226-228 | 4.8 s, 12.0 CPU s |
| Core engine writer | 202,000-230,000 | 20-21 | 227 | 2.3 s, 2.7 CPU s |

## Indexing: OpenSearch against the plugin (REST, bulk 5,000 x 4 clients)

Third pass on one node (the warm figure), new index each pass; one run per cell, run-to-run spread 5-10%.

| Documents | OpenSearch docs/s | Plugin docs/s | Ratio | OpenSearch CPU s per 1M | Plugin CPU s per 1M |
|---|---:|---:|---:|---:|---:|
| logs, 10 fields, 1M | 68,900 | 97,300 | 1.41x | 41.7 | 26.8 |
| text, 120 words, 1M | 30,800 | 47,300 | 1.53x | 92.7 | 57.9 |
| nested, 5 children, 500k (second pass) | 27,000 | 34,800 | 1.29x | 105.3 | 80.7 |

The first pass on a freshly started node is slower on both sides while the JVM compiles (logs: 40,900 docs/s for OpenSearch,
81,700 for the plugin, which compiles less Java). The earlier run of this harness on a different day measured the stock node faster
on this class of documents (about 95,000 docs/s warm on logs), which gave 1.3x for logs; treat 1.3-1.4x as the
range for warm logs, not as a precise figure.

## k-NN, neural, hybrid and rerank (OpenSearch against the plugin)

Stock's own k-NN, neural-search and ml-commons against the plugin's, with small ONNX models served locally, 4,000 documents,
300 queries per shape, best median of 2 rounds (`benchmarks/native-node/neural-ab.py`, no Docker). Model inference is
the same ONNX runtime on both sides, so shapes dominated by the model show a ratio near 1.

| Shape | OpenSearch (ms) | Plugin (ms) | Ratio |
|---|---:|---:|---:|
| `knn` k=10, precomputed vector | 2.86 | 0.90 | 3.20x |
| `knn` k=10 with a term filter | 2.49 | 0.87 | 2.88x |
| `knn` k=100, size 100 | 19.52 | 9.89 | 1.97x |
| `neural` (embed the query, then k-NN) | 6.24 | 5.44 | 1.15x |
| `neural_sparse` by model | 13.62 | 11.75 | 1.16x |
| `neural_sparse` by analyzer | 3.52 | 1.70 | 2.07x |
| semantic field, `neural` | 3.50 | 2.85 | 1.23x |
| MMR, 50 candidates | 10.32 | 6.08 | 1.70x |
| hybrid `match` + `knn` (min_max) | 6.57 | 3.72 | 1.77x |
| hybrid `match` + `neural` (min_max) | 6.37 | 4.88 | 1.30x |
| hybrid `match` + `knn` (rrf) | 6.34 | 3.65 | 1.74x |
| rerank, top 10, cross-encoder | 20.75 | 11.82 | 1.75x |
| ingest with embedding and sparse encoding (docs/s) | 204.6 | 266.6 | 1.30x |
| ingest into a semantic field (docs/s) | 581.7 | 743.8 | 1.28x |

Geometric mean of the search shapes: 1.75x. The `lucene`-engine HNSW k-NN on 200,000 128-dimension vectors, REST, best of two
rounds: k=10 4.23 against 1.66 ms, k=100 3.99 against 1.90 ms, k=10 with a `_source` fetch 3.19 against 1.72 ms,
k=10 with a keyword filter 6.03 against 1.78 ms, k=10 with a 1% range filter 2.86 against 1.17 ms.
Lucene against the core engine for HNSW on GloVe-100 is in the [HNSW report](hnsw.md) (reused, measured on Lucene 10.5).

## OpenSearch against the plugin, all 195 shapes

Geometric mean of the stock-over-plugin ratio. Shapes the plugin hands back to OpenSearch (20 of 195, mostly
the less common aggregations) run at about 1.0x by construction and are counted in the totals. The two plugin runs with direct search on agree to within 1.4%
on the whole-sweep geometric mean.

| Group | Shapes | Plugin | Plugin, direct off | CPU per request, OpenSearch over plugin |
|---|---:|---:|---:|---:|
| all | 195 | 1.76x | 1.27x | 1.83x |
| run natively | 175 | 1.86x | 1.30x | 1.97x |
| native, stock under 4.5 ms | 70 | 1.77x | 0.98x | 1.92x |
| native, stock 4.5 ms or more | 105 | 1.93x | 1.58x | 2.00x |
| handed back to OpenSearch | 20 | 1.04x | 0.97x | 0.97x |

With defaults, 114 shapes are 1.5x or faster and 28 are slower than stock. The cheap shapes show what direct search is for: with it off, shapes under 4.5 ms of stock time are level with stock (0.98x), because the OpenSearch request path is most of their time; with it on they are 1.77x. The engine's own time (core in plugin) against stock's round trip is 2.79x
over the 173 shapes where it is reported. The median time left in a native-run request outside the engine is 0.4 ms with direct search and 1.5 ms without it.

The 195 rows count benchmark labels. `core/composite category+tag` and `core/composite category+tag 100` send the same
request to the same index in `split.py` (100 buckets, no children). Their ratios of 0.79x and 1.25x show run-to-run
variation within this sweep. The native time is a batch mean and REST time is a median, so their difference cannot
measure bucket construction alone.

### Two-keyword composite rerun, 14 December 2026

The 100-bucket `category` + `tag` request was **1.18x faster** by median REST time
when alternating requests between stock OpenSearch 3.9.0 and the plugin built on `e5098f649`.
All 3,000 plugin requests ran natively. Every response matched the stock keys, counts and `after_key`.

| Node | Median (ms) | p90 (ms) | p99 (ms) |
|---|---:|---:|---:|
| Stock | 3.653 | 4.772 | 6.745 |
| Accelerated | 3.092 | 4.163 | 5.993 |

Run `python3 benchmarks/native-node/composite_repeat.py STOCK_URL OUTPUT.json PLUGIN_URL`
with separate copies of the same merged 1M-document `bench` segment. Both nodes ran locally
under WSL2 with 2 GiB heaps on CPUs 0-2 and the client on CPU 3. The client disabled request caching,
warmed both nodes for at least 10 seconds and 200 pairs, then alternated stock-first and
plugin-first pairs, one request at a time.

**Why interleave?** Timings varied when the nodes ran separately on this shared host.
The plugin was slower in one of six pairs. These runs warmed each node for at least 5 seconds
and 100 requests, then timed 500 requests. To reproduce, run the same command once per node,
omitting the third argument for the first stock run and passing its JSON file as the third argument thereafter.

| Base commit | First node | Stock median (ms) | Accelerated median (ms) | Stock / accelerated |
|---|---|---:|---:|---:|
| `ea9a6a6a6` | Stock | 2.052 | 1.694 | 1.21x |
| `ea9a6a6a6` | Accelerated | 1.942 | 1.459 | 1.33x |
| `ea9a6a6a6` | Stock | 2.004 | 1.432 | 1.40x |
| `e5098f649` | Stock | 2.944 | 2.609 | 1.13x |
| `e5098f649` | Accelerated | 1.859 | 1.441 | 1.29x |
| `e5098f649` | Stock | 1.987 | 3.280 | 0.61x |

Both builds decode flat buckets directly into the result, skipping temporary key, count and
child lists. The comparison with stock cannot isolate this change's effect. The 195-label
timings below are still the November sweep.

### Native shard collectors, 15 December 2026

The nine requests that previously needed OpenSearch collectors now use native matching
and native shard collection on the merged benchmark indices. All **540** measured plugin
responses matched stock on hits and aggregations. The query counters recorded 540 accelerated
requests, zero fallbacks and zero uses of OpenSearch collectors. The coordinating node
still reduces shard results. See [supported requests](../feature-matrix.md) for the script,
field and segment restrictions.

Median REST time in milliseconds, with speedup calculated as stock divided by accelerated.
Eight requests were faster. The geometric mean across all nine was **1.88x**.

| Request | Stock | Accelerated | Speedup |
|---|---:|---:|---:|
| `terms agg with script` | 153.555 | 26.275 | 5.84x |
| `scripted_metric` | 19.215 | 12.406 | 1.55x |
| `matrix_stats` | 23.702 | 21.497 | 1.10x |
| `auto_date_histogram 50` | 2.130 | 2.133 | 1.00x |
| `variable_width_histogram` | 54.913 | 41.425 | 1.33x |
| `sampler > terms` | 16.192 | 12.976 | 1.25x |
| `diversified_sampler` | 26.150 | 23.991 | 1.09x |
| `children agg` | 35.843 | 4.568 | 7.85x |
| `parent agg` | 8.052 | 3.854 | 2.09x |

Automatic date bucketing was effectively tied over 60 pairs. In a separate **3,000-pair**
run on the same nodes, the median fell from 1.247 ms stock to 1.160 ms accelerated
(**1.08x**). All six consecutive 500-pair blocks had lower accelerated medians. The
accelerated p99 was higher (2.974 vs 2.778 ms). All 3,000 plugin responses matched stock
and used native collection. The long run is excluded from the nine-request mean.

For a dense single-valued date field with no deletions, a match-all search counts entire
point-index cells that fit in one bucket. Only boundary cells need individual values.
A reader can retain daily frequencies for one field spanning up to 4,096 UTC days and
choose a new interval on each request. The join collectors retain up to two projections
of relation, parent ID and keyword ordinals per reader on segments of at most two million
documents. Each search applies its own matches and live documents before counting.

These are warm measurements. The first request for each shape on newly started nodes
took 105 ms stock vs 145 ms accelerated for automatic dates, 180 vs 90 ms for children
and 51 vs 68 ms for parents. These single observations include JVM startup effects and
building the reader data. They do not estimate a typical cold latency.

Run `python3 benchmarks/native-node/shard_repeat.py STOCK_URL PLUGIN_URL OUTPUT.json`.
We used separate stock and accelerated OpenSearch 3.9.0 nodes with copies of the same
single-segment indices, one shard and no replicas. The core index held 1,000,000 documents.
The join index held 333,333 parents and 999,999 children. Both nodes used 2 GiB heaps
and CPUs 0-2 under WSL2, with the client on CPU 3. Each request warmed up for at least
five pairs and three seconds. We measured 60 pairs per request, alternating which node
went first and disabling the request cache.

### Paired rerun across the 195 published labels

On 15 December we also ran the requests from `split.all_shapes()` on the same two nodes,
warming each for at least one second and four pairs, then timing 20 alternating pairs per
label. Across the November report's 195 labels, the accelerated node had a lower median
for **163**, with **1.41x** geometric mean speedup. Both labels for the 100-bucket
two-keyword composite were faster (1.06x and 1.24x). Automatic dates measured 1.20x,
children 12.29x and parent 2.26x in this shorter sweep. One nested terms request
(`core/terms tag > terms num 10`) exceeded the default bucket limit. We measured that
label with `search.max_buckets` set to 1,200,000 on both nodes.

The 191 labels that reached the query phase recorded 3,820 native executions, no
OpenSearch collector calls and no fallbacks. Four suggestion requests bypassed the
query counters. We compared hits, aggregations and suggestions once per label before
timing. Only `range/range date 1 month` differed, returning different top hits tied at
score 1.0. In an earlier check with exact hit tracking both nodes returned 82,207 matches and identical
top ten IDs, with and without explicit `_doc` sorting.

### Follow-up on the 32 slower requests

The last 1M sweep used the same 195 labels, 20 alternating pairs and disabled request
cache. The accelerated node won **165 of 195** comparisons with a **1.51x** geometric
mean. Among the 32 previously slower labels, 14 beat stock. Their geometric mean rose
from 0.80x to 1.17x. Twelve previous winners fell below 1.0x. Of the 30 losses,
22 were under one millisecond. The largest gaps were reverse nesting (5.52 ms),
simple query strings (3.19 ms) and plain highlighting (2.30 ms).

The 191 query-phase labels again recorded 3,820 native executions and zero fallbacks
or OpenSearch collectors. Four suggestion requests bypassed those counters. The
first responses agreed for 194 labels. The same one-month date range differed on
tied hits. Automatic dates measured 1.29x, children 12.18x and parent 3.43x.
The two labels for the same 100-bucket keyword composite measured 1.094x and 1.146x.

The accelerated path now merges positions for unordered term pairs, reuses per-reader
join ordinals, and reduces independently analyzed text ranges in document order.
The keyword path retains at most three dense singleton columns per reader, each
limited to two million documents, 4,096 terms and 1 MiB of key bytes. It recomputes
the requested pairs and filtered counts on each call. These warmed measurements
include reuse of those columns.

The table keeps the original group fixed. The middle ratio comes from the sweep
before restricting the constant-score cache to top-level queries. Across all 195 labels,
27 changed sides between those last two sweeps. The timings include REST overhead.

| Original label | Baseline | Before cache correction | Final stock ms | Final accelerated ms | Final ratio |
|---|---:|---:|---:|---:|---:|
| `core/span_near over span_or` | 0.904x | 5.558x | 367.621 | 58.040 | 6.334x |
| `core/composite num+category (long first)` | 0.879x | 0.870x | 1.051 | 1.289 | 0.815x |
| `core/composite ts day+category (date first)` | 0.857x | 0.794x | 1.152 | 1.542 | 0.747x |
| `core/composite tag+category after` | 0.988x | 0.971x | 1.748 | 1.647 | 1.061x |
| `core/date_histogram by month` | 0.855x | 0.860x | 0.731 | 0.791 | 0.924x |
| `wildcard/wildcard keyword *5` | 0.888x | 1.033x | 0.904 | 0.909 | 0.994x |
| `wildcard/wildcard case-insensitive` | 0.716x | 1.172x | 0.993 | 0.620 | 1.601x |
| `regexp/regexp keyword g.5.*` | 0.978x | 1.040x | 1.199 | 1.023 | 1.171x |
| `fuzzy/fuzzy body t2s fuzziness 1` | 0.984x | 1.005x | 15.038 | 15.372 | 0.978x |
| `terms/terms keyword 20 values` | 0.902x | 0.887x | 0.676 | 0.754 | 0.896x |
| `terms/terms long 50 values` | 0.838x | 1.238x | 0.950 | 0.567 | 1.677x |
| `query_string/simple_query_string` | 0.833x | 0.936x | 13.288 | 16.481 | 0.806x |
| `bool/bool must+should+must_not+filter` | 0.986x | 0.940x | 3.024 | 3.356 | 0.901x |
| `bool/multi_match most_fields` | 0.957x | 1.132x | 1.792 | 1.435 | 1.249x |
| `bool/combined_fields` | 0.988x | 1.170x | 12.068 | 11.180 | 1.079x |
| `function_score/function_score weight+filter x3` | 0.725x | 1.077x | 20.146 | 20.870 | 0.965x |
| `script/sort by script` | 0.541x | 1.026x | 27.182 | 28.443 | 0.956x |
| `highlight/unified highlight body top 10` | 0.823x | 0.784x | 7.865 | 9.896 | 0.795x |
| `highlight/plain highlight body` | 0.832x | 0.782x | 7.281 | 9.581 | 0.760x |
| `suggest/completion prefix` | 0.877x | 0.980x | 0.546 | 0.576 | 0.948x |
| `agg/range price 5 ranges` | 0.927x | 0.789x | 2.320 | 2.209 | 1.051x |
| `agg/date_range 4` | 0.936x | 0.826x | 1.435 | 2.037 | 0.704x |
| `agg/terms size 1000 on tag` | 0.912x | 0.781x | 1.557 | 1.389 | 1.121x |
| `agg/rare_terms tag` | 0.107x | 1.010x | 1.188 | 1.338 | 0.888x |
| `agg/multi_terms category+tag` | 0.869x | 12.569x | 49.118 | 3.917 | 12.539x |
| `agg/significant_terms tag (fg t8)` | 0.804x | 1.147x | 8.193 | 6.996 | 1.171x |
| `agg/significant_text body (fg t8)` | 0.758x | 2.389x | 6727.583 | 2786.165 | 2.415x |
| `nested/nested agg terms > reverse_nested` | 0.889x | 0.952x | 79.624 | 85.142 | 0.935x |
| `join/has_child term` | 0.562x | 2.320x | 4.442 | 1.730 | 2.568x |
| `join/has_child score_mode sum` | 0.847x | 1.251x | 12.323 | 12.008 | 1.026x |
| `other-types/ip term` | 0.996x | 0.943x | 0.862 | 1.761 | 0.489x |
| `floor/floor size0 term count` | 0.879x | 0.965x | 0.337 | 0.373 | 0.903x |

### Follow-up on the 30 slower requests

We kept the 30 labels below 1.0x in the preceding run fixed and repeated the
1M comparison three times as the implementation changed. All runs used 20
alternating pairs after warmup, with request caching disabled. Each ratio is
the stock median divided by the accelerated median. The last column uses the
last run for every row.

| Sweep | Faster out of 195 | Geometric mean | Faster out of 30 | Group geometric mean |
|---|---:|---:|---:|---:|
| Baseline | 165 | 1.513x | 0 | 0.855x |
| Nested counts and dense ranges | 169 | 1.485x | 10 | 1.027x |
| Sorted point prefixes | 175 | 1.537x | 14 | 1.061x |
| Script and score batches | 172 | 1.549x | 11 | 1.063x |

In the last run 19 of the original 30 and 4 other labels were slower.
The median gap was under 1 ms for 19 of the 23 losses. All 3,820 timed requests
that entered the query phase ran natively. The four suggestion-only requests
bypassed that phase. Their timing changes do not measure native code changes.
The first responses agreed on 194 labels. The one-month date range still differed
on tied top hits.

Nested terms count child documents and distinct parents together. The single-leaf
path keeps one sparse singleton column for up to 4,194,304 documents. For numeric
and date composites it can keep the first 16,384 raw points on each of two fields.
A page needing an incomplete final bucket uses the normal scan. The price range
test measures a single pass over the range values and the values being averaged.

| Label | Baseline | First | Second | Stock ms | Accelerated ms | Final |
|---|---:|---:|---:|---:|---:|---:|
| `core/count, track_total_hits` | 0.963x | 0.869x | 0.868x | 1.568 | 1.533 | 1.023x |
| `core/terms agg on category` | 0.933x | 1.070x | 1.034x | 2.404 | 2.158 | 1.114x |
| `core/composite num+category (long first)` | 0.815x | 0.854x | 1.041x | 1.344 | 1.321 | 1.017x |
| `core/composite ts day+category (date first)` | 0.747x | 0.815x | 1.186x | 3.945 | 3.579 | 1.102x |
| `core/date_histogram by month` | 0.924x | 0.924x | 0.874x | 1.222 | 1.160 | 1.054x |
| `core/stats on price` | 0.850x | 0.863x | 1.020x | 3.355 | 3.648 | 0.920x |
| `core/range num 4 > avg price` | 0.974x | 1.616x | 1.744x | 12.740 | 6.504 | 1.959x |
| `wildcard/wildcard keyword *5` | 0.994x | 0.907x | 0.973x | 2.492 | 2.676 | 0.931x |
| `fuzzy/fuzzy body t2s fuzziness 1` | 0.978x | 0.976x | 0.996x | 15.635 | 16.438 | 0.951x |
| `terms/terms keyword 20 values` | 0.896x | 0.980x | 0.924x | 1.285 | 1.386 | 0.927x |
| `range/bool filter date + term` | 0.989x | 0.940x | 2.037x | 3.145 | 3.159 | 0.996x |
| `query_string/simple_query_string` | 0.806x | 0.828x | 0.871x | 14.307 | 17.023 | 0.840x |
| `bool/bool must+should+must_not+filter` | 0.901x | 0.941x | 0.831x | 4.348 | 4.449 | 0.977x |
| `bool/boosting` | 0.944x | 0.964x | 0.951x | 20.857 | 20.974 | 0.994x |
| `function_score/function_score weight+filter x3` | 0.965x | 0.970x | 0.871x | 21.386 | 22.006 | 0.972x |
| `function_score/function_score random_score` | 0.965x | 1.106x | 1.066x | 39.698 | 36.544 | 1.086x |
| `script/sort by script` | 0.956x | 0.971x | 0.814x | 23.182 | 24.278 | 0.955x |
| `highlight/unified highlight body top 10` | 0.795x | 0.764x | 0.806x | 7.684 | 10.191 | 0.754x |
| `highlight/plain highlight body` | 0.760x | 0.749x | 0.781x | 7.431 | 10.033 | 0.741x |
| `suggest/completion prefix` | 0.948x | 0.936x | 1.018x | 1.113 | 1.173 | 0.948x |
| `suggest/completion fuzzy` | 0.973x | 0.869x | 1.043x | 0.833 | 0.857 | 0.972x |
| `suggest/term suggester` | 0.950x | 1.131x | 1.015x | 0.376 | 0.402 | 0.937x |
| `suggest/phrase suggester` | 0.719x | 0.909x | 0.962x | 0.437 | 0.447 | 0.977x |
| `agg/date_range 4` | 0.704x | 1.095x | 0.901x | 3.282 | 3.649 | 0.899x |
| `agg/rare_terms tag` | 0.888x | 1.078x | 1.087x | 2.520 | 2.721 | 0.926x |
| `nested/nested agg terms > reverse_nested` | 0.935x | 7.097x | 7.763x | 84.484 | 10.930 | 7.729x |
| `join/parent_id` | 0.981x | 1.020x | 0.692x | 0.633 | 0.574 | 1.104x |
| `other-types/ip term` | 0.489x | 0.923x | 1.123x | 0.510 | 0.510 | 1.000x |
| `other-types/ip cidr` | 0.426x | 1.066x | 1.107x | 0.719 | 0.629 | 1.143x |
| `floor/floor size0 term count` | 0.903x | 1.035x | 0.844x | 0.639 | 0.643 | 0.994x |

### Remaining work after the 1M rerun

On 16 December 2026, the changes based on `fc6dcf3b8` beat stock on
176 of 195 requests (1.570x geometric mean). Of the 23 slower requests
from the previous sweep, 11 beat stock this time. Another 7 moved in the
other direction. The table lists every remaining gap, largest first.

The comparison times HTTP requests to two OpenSearch 3.9.0 nodes on the
same 1M documents. Each request kept its original hit count and source
settings. After warmup, each node served 20 timed requests with alternating
order and the request cache disabled. All 3,820 timed query phases ran
natively. The four suggestion requests bypassed that phase. The first
responses matched for 194 requests. For `range/range date 1 month`,
both nodes reported at least 10,000 matches and ten scores of 1.0, but
only one document ID appeared in both top tens.

Variable-width histograms now search sorted centers and preserve the
original probe order for equal distances. They measured 38.442 ms against
62.642 ms stock. Two-keyword composite counting checks cancellation once
per 1,024 rows. The same category and tag request ran under two labels.
It took 4.512 ms against 5.045 ms stock (1.12x) and 1.891 ms against
2.678 ms stock (1.42x). Script sort took 22.335 ms against 23.370 ms stock.

| Request | Stock ms | Accelerated ms | Gap ms |
|---|---:|---:|---:|
| `query_string/simple_query_string` | 14.519 | 17.289 | 2.771 |
| `highlight/plain highlight body` | 7.145 | 8.778 | 1.633 |
| `highlight/unified highlight body top 10` | 7.669 | 9.127 | 1.458 |
| `regexp/regexp keyword c[1-3][0-9]` | 3.704 | 4.765 | 1.061 |
| `core/geo_distance filter` | 3.053 | 3.976 | 0.923 |
| `core/terms agg on category` | 2.461 | 3.213 | 0.752 |
| `fuzzy/fuzzy body t2s fuzziness 1` | 14.854 | 15.415 | 0.561 |
| `core/term, mid (t2s)` | 4.763 | 5.178 | 0.416 |
| `core/term, frequent (t0)` | 6.112 | 6.400 | 0.288 |
| `bool/bool must+should+must_not+filter` | 3.599 | 3.821 | 0.222 |
| `terms/terms keyword 20 values` | 0.813 | 0.891 | 0.078 |
| `core/composite num+category (long first)` | 1.156 | 1.225 | 0.069 |
| `agg/rare_terms tag` | 1.992 | 2.050 | 0.058 |
| `other-types/boolean term` | 1.433 | 1.484 | 0.051 |
| `agg/date_range 4` | 0.574 | 0.616 | 0.043 |
| `wildcard/wildcard keyword *5` | 1.344 | 1.384 | 0.040 |
| `core/count, track_total_hits` | 0.723 | 0.761 | 0.038 |
| `agg/range price 5 ranges` | 0.662 | 0.684 | 0.022 |
| `floor/floor size0 term count` | 0.361 | 0.382 | 0.021 |

The gaps use unrounded medians. Only 6 requests trailed stock in all
three sweeps (the previous 172-win run, the 176-win run before batching
composite counts, and this run). Repeat small gaps before attributing
them to a code change.

1. Profile scoring for `simple_query_string` and the body match shared
   by both highlighters. A separate match probe with highlighting and
   source disabled still took 8.78 ms against 6.92 ms stock. Measure the
   additional fetch and analysis cost separately.
2. Recheck the date-range IDs with exact hit tracking and a deterministic
   secondary sort. Keep the original unsorted case as a regression check.
3. Check multiple segments and deletions separately before generalizing
   the single-leaf results. Measure suggesters in OpenSearch's suggestion
   phase.

### Nine largest gaps from the 1M rerun

On 16 December 2026 we repeated the nine largest gaps above on an i5-13600KF
with OpenSearch 3.9.0. Both nodes used CPUs 0–7, 2 GiB heaps and separate
copies of the same merged segments. The client used CPU 10. The core index
held 1M documents. The family index held 1M parents and 3M nested children.
We used the original requests from `split.all_shapes()`, disabled request
caching, warmed each pair for at least three seconds and alternated which
node went first. All 900 timed accelerated responses matched stock on hits,
scores, highlights and aggregations. All ran natively.

| Request | Stock median (ms) | Accelerated median (ms) |
|---|---:|---:|
| Simple query string | 14.050 | 9.068 |
| Plain highlight | 7.699 | 5.999 |
| Unified highlight | 8.529 | 6.102 |
| Category regexp | 1.347 | 0.899 |
| Geo distance | 0.872 | 0.410 |
| Category terms aggregation | 0.481 | 0.542 |
| Fuzzy body | 17.088 | 15.099 |
| Mid-frequency term | 0.535 | 0.221 |
| Frequent term | 1.021 | 0.476 |

The table uses 100 pairs per request. The category aggregation changed
sides in three further blocks of 1,000 pairs. Stock and accelerated medians
were 0.334 and 0.387 ms, then 0.252 and 0.246 ms, then 0.218 and 0.198 ms.
The change targets scoring. The REST comparison alone cannot attribute
improvements in unrelated requests to it.

To isolate scoring, we compared `be398bd6d` and the changed Rust scorer on
the same segments through `IndexSearcher::search_collector` with ten hits,
a 10,000-hit threshold and the query cache disabled. We alternated build
order across four rounds of 60 searches and took the median of the round
medians. Top ten IDs and scores agreed. The simple query's rewritten
`(+body:t1 +body:t2) (-body:t3 *:*)` fell from 16.329 to 7.939 ms. The
constant-score branch skips runs of excluded documents. The highlighters'
`body:t1 OR body:t2` on the family index fell from 8.329 to 4.299 ms
before fetch and highlighting. Sparse one-byte norms now reuse the loaded
document block. Unfiltered term batches skip redundant compaction, and
score filtering skips runs below the competitive threshold before copying.

### Sparse exclusions with deletions

We also measured a required `body:t1` with a prohibited `body:t255s`.
The prohibited term matched six live documents across four 50,000-document
segments. Each segment had 2,500 deletions. In the first native run the
changed build took 3.459 ms at 10,000 hits against 3.410 ms on
`be398bd6d`. We changed the bulk scorer to pass through the live documents
when a window contains no exclusions and to intersect bitsets a word at a
time in the other windows.

| Requested hits | Original Rust (ms) | After fix (ms) |
|---:|---:|---:|
| 10 | 0.348 | 0.070 |
| 1,000 | 1.353 | 0.722 |
| 10,000 | 3.463 | 2.778 |

These are medians of 16 alternating rounds of 35 timed native searches
per build. We applied a live-doc mask clearing every twentieth document
per leaf to model the soft deletions handled by OpenSearch. The digest
of ordered document IDs and scores, hit count and count relation agreed.
On the same leaves, an AND control at 1,000 hits rose from 1.123 to
1.143 ms. At 10,000 hits AND, OR and single-term controls were all within
1% of the original. These timings exclude fetching and returning hits.

### Three-way regression check

We reran the 195 published requests on three local OpenSearch 3.9.0 nodes
with 3 GiB heaps and copies of the same segments. We disabled the request
cache and cycled through all six node orders twice per request, once for
`significant_text`. On the final build, median HTTP latency was lower for
125 requests against `be398bd6d` and 177 against stock. Geometric mean
speedups were 1.020× and 1.863× respectively. Both Rust builds recorded
183 native cases, eight fallbacks and four cases with neither counter.
These figures include all paths and give each query equal weight.

The first fix alone left unified phrase highlighting slower in a 60-round
repeat (43.38 to 46.19 ms). Swapping the two Rust libraries between nodes
and removing highlighting still showed the slowdown. Reusing the loaded
sparse norms block for single-document lookups as well as batches brought
the highlighted request to 41.61 ms against 44.07 ms in 24 rounds. In
the final sweep it measured 40.74 ms against 43.14 ms.

The Rust builds agreed on hits, aggregations and suggestions for every
published request. Both returned different tied top hits from stock on
the one-month date range. With exact hit tracking, all three returned
82,207 matches and the same top ten IDs.

### Follow-up on five native regressions

We reproduced all five regressions in 60 rounds on a fresh copy of the
same synthetic workload. We sampled user-mode CPU cycles from each Rust
node with Linux `perf` while issuing one request shape at a time, then
measured HTTP latency separately. In 96 timed rounds of the changed
build, the original Rust library and stock, all three returned matching
results. Each node occupied each position in the request order 32 times.

| Request | Stock (ms) | Original Rust (ms) | Changed Rust (ms) | Faster pairs vs original |
|---|---:|---:|---:|---:|
| Two frequent terms in a phrase | 48.987 | 23.741 | 22.424 | 96/96 |
| Terms with sorted top hits and tracked scores | 33.000 | 23.170 | 19.320 | 96/96 |
| Weighted average | 18.807 | 12.818 | 5.847 | 96/96 |
| Sampler with terms | 12.413 | 9.276 | 7.087 | 93/96 |
| Nested text match | 27.618 | 24.582 | 17.459 | 96/96 |

The exact phrase scorer passes its two position lists directly to the
counting merge. Sorted top hits share one score lookup source per window
and numeric comparisons reuse the resolved sort key. Weighted averages
read complete single-valued windows directly, retaining the order of
both compensated sums. The sampler validates and decodes scored hits
in blocks. Nested text can have a constant field length on children and
no norm on parents. The batch scorer checks membership in the loaded
block before using that constant.

The first full run also exposed a slowdown on geo grids. For a complete
window with one point per document and no sub-aggregations we now count
each mapped cell directly. Multi-point documents retain the existing
deduplication path. In 36 rounds, geotile at zoom 5 fell from 34.316 ms
on original Rust to 25.418 ms, and geohash at precision 3 from 38.760
to 29.622 ms.

We repeated the complete sweep after the grid fix, again using 12
rounds per request and six for `significant_text`. Each speedup is
the geometric mean of the per-request median latency ratios.

| Cases | Faster than original Rust | Speedup | Faster than stock | Speedup |
|---|---:|---:|---:|---:|
| 195 published | 164 | 1.085× | 182 | 1.910× |
| 36 stress | 27 | 1.128× | 36 | 2.080× |

The stress cases crossed six queries (term, AND, OR, sparse exclusion,
nested sparse exclusion and nested dense exclusion) with three result
sizes (10, 1,000 and 10,000) on the merged and four-segment indexes.
At 10,000 hits the largest HTTP slowdown against original Rust was
0.76%. The Rust responses agreed in all 231 cases. The one-month date
range remained the only difference from stock.

### Phrase prefixes, intervals, cross-fields and geo aggregation

We used Linux perf to compare three builds based on `be398bd6d`.
The library SHA-256 prefixes were `c5073772f433` for original Rust,
`fe6386422144` for the previous optimizations and `c0acfae6619a` for
the revised build. We measured these before updating the branch to
`170fa36f9` and moving point counting and ID decoding into submodules.
We reran the affected crates' tests and Clippy on the updated branch.

The short rerun before editing showed much smaller differences than
the previous sweep. We included both wide phrase-prefix variants and
checked geo bounds plus centroid separately.

The table shows median HTTP milliseconds over 48 interleaved rounds
with the request cache disabled. Each pair compares revised Rust with
original Rust in one round. The controls include four requests that
looked slower during an intermediate sweep.

| Request | Stock | Original Rust | Revised Rust | Faster pairs |
|---|---:|---:|---:|---:|
| Narrow phrase prefix | 17.990 | 9.338 | 9.103 | 35/48 |
| Intervals, any of | 113.960 | 98.261 | 91.710 | 48/48 |
| Wide phrase prefix | 133.933 | 110.600 | 83.885 | 48/48 |
| Rare-lead phrase prefix | 14.946 | 6.899 | 7.097 | 8/48 |
| Numeric terms | 80.032 | 23.971 | 22.839 | 31/48 |
| Multi-match cross-fields | 8.835 | 6.184 | 5.703 | 46/48 |
| Multi-match phrase prefix | 144.728 | 120.628 | 92.193 | 48/48 |
| Matrix stats | 23.545 | 17.373 | 10.457 | 48/48 |
| Geo bounds and centroid | 37.181 | 27.672 | 18.737 | 48/48 |
| Geo distance, three rings | 61.417 | 56.486 | 24.201 | 48/48 |
| Geo distance sort | 43.874 | 29.919 | 24.340 | 48/48 |

For adjacent exact phrases with one expanded slot, counting position
matches directly avoids filtering candidate starts and then intersecting
the positions again. Filtering consumed about a quarter of samples on
the wide expansions. The rare-lead variant remained
0.20 ms slower in this test. Advancing the postings cursor accounted
for 16.8% of samples versus 5.3% for the wide expansion.

The interval disjunction advances its current top directly and skips
heap maintenance when one source remains. It still suppresses containing
intervals, including duplicates. Cross-field disjunctions find the next
document while advancing clauses, saving a second scan.

Caching the origin cosine alone left geo distance at 58.73 ms versus
58.01 ms for original Rust in an intermediate run. The larger win came
from reading contiguous single-valued point windows in batches. Missing
points retain their presence mask. Multiple points still use the sorted
per-document distances. Geo bounds and centroid can collect a complete
single-owner window in order, preserving the compensated sums.

Geo-distance sorting reuses the origin and skips sorting when one
arc origin meets one point. Multiple origins, multiple points and
plane distances keep their existing handling. Matrix stats now reads
single-valued numeric columns directly, retaining the per-document
count check for multi-valued fields. These changes reversed slowdowns
seen in two intermediate sweeps.

We ran all 231 cases after preheating 140 short cases. Each row below
uses the geometric mean of the ratios of per-case median HTTP times.
We measured 12 rounds per case, except six for `significant_text`.

| Cases | Faster than original Rust | Speedup | Faster than stock | Speedup |
|---|---:|---:|---:|---:|
| 195 published | 107 | 1.025× | 181 | 1.993× |
| 36 stress | 23 | 1.121× | 36 | 2.054× |
| All 231 | 130 | 1.040× | 217 | 2.003× |

At 10,000 hits only three of 12 improved over original Rust, with a
1.001× geometric mean and at most 1.39% more time. Nine of the 12
sparse exclusion cases improved (1.179× overall), as did nine of 18
cases with multiple segments and deletions (1.114×). All 231 responses
agreed between Rust builds. The one-month date range remained the only
difference from stock and agreed with explicit tie-breaking.

In 24 rounds against the previous optimized library, 21 of 26 checks
were faster. Unified phrase highlighting took 42.70 ms versus 41.24 ms
previously. Its median in the complete sweep was 42.78 ms versus
43.07 ms for original Rust. Significant text took 2,443 ms versus
2,395 ms for original Rust in the six-round test.

A separate 30-round repeat of the same 140 short cases gave 77 wins
and a 1.027× speedup over original Rust, compared with 71 and 0.995×
for that subset in the complete sweep. The composite with a numeric
first key took 0.283 versus 0.274 ms on repeat, a gap of 0.009 ms
compared with 0.117 ms during the sweep.

#### Scripted average before partition support

The size-zero average of `doc['price'].value * 2` reported
`intra_segment` on every accelerated request in the diagnostic.
OpenSearch partitioned the merged segment among search threads.
`NativeHits` required whole segments to replay per-slice termination,
so it returned before the native aggregation. The plugin still plans
the request and checks eligibility before starting its Java timer.
This case does not measure native arithmetic.

We rotated all 24 orders of four JVMs, disabled acceleration on the
benchmark index and re-enabled it. With acceleration on, the final
384 warm requests per JVM averaged 6.947 ms on stock, 6.961 ms on
original Rust and 6.977 ms on revised Rust. The latter two spent 6.253
and 6.148 ms respectively in Java search. The rest includes planning,
transport and response processing. With acceleration off, wall time
averaged 7.063 and 6.857 ms respectively over 192 requests. There were
no script compilations or recorded GC time during these warm blocks.

The 12-round median was 7.81 ms versus 8.10 ms for original Rust.
In the separate 30-round repeat it was 7.57 versus 5.83 ms.
Short runs were sensitive to JVM state. On an intermediate build the
gap persisted with acceleration off. Two JVMs with identical libraries
also produced different timings. Java Flight Recorder samples showed
field access, map lookups and average collection. Restricting each JVM
to one hardware thread per physical core reduced latency, but restoring
the original affinity did not restore the initial gap. These experiments
do not isolate a single cause for the earlier slowdown.

#### Partitioned numeric aggregation and completion fetch

We repeated the seven slower requests on copies of the same indexes
with stock OpenSearch 3.9.0, the previous optimized plugin and the
revised plugin. Each JVM used a 3 GiB heap on the same four physical
cores with SMT. After at least eight seconds of shared warmup per
case, we measured 180 requests per build in rotating order with
request caching off. The table gives HTTP medians in milliseconds.

| Request | Stock | Previous | Revised |
|---|---:|---:|---:|
| Price histogram with numeric stats | 10.846 | 9.586 | 3.758 |
| Average of `doc['price'].value * 2` | 8.299 | 5.643 | 1.972 |
| Fetch 10 with explanation | 0.664 | 0.407 | 0.448 |
| Completion prefix | 0.222 | 0.195 | 0.174 |
| Numeric histogram | 5.902 | 5.768 | 2.054 |
| Four date ranges | 0.220 | 0.223 | 0.206 |
| Rare terms | 0.430 | 0.354 | 0.346 |

The two histograms and scripted average now run natively. Each
Lucene partition produces its own partial result in document order.
OpenSearch reduces those results. The collector requires one
undeleted leaf, a match-all count shortcut and dense, single-valued
columns. The script fast path handles a double field multiplied by
a positive integer literal. The histogram path accepts zero offset,
no hard bounds and bucket indices 0 through 4,095, optionally with
integral stats. Other inputs retain the general execution paths.

Adjacent integral ranges share a single points walk. Completion
still uses the OpenSearch suggester and can fetch its options through
the native stored-fields reader. The explanation and rare terms
paths were unchanged. Neither short-case result establishes a
speedup from these edits. In particular, the date-range margin was
only 14 microseconds and varied with JVM warmup.

### Routing replay

A smaller replay (5,000 core documents and 3,000 family documents plus join parents)
matched all 20 former fallbacks with acceleration off and on. All 20 ran with native
query and aggregation collection. The two additional suggesters with blank engine times
bypass the query phase. The sweep reports the subset of accelerated queries that use
OpenSearch collectors as `opensearch_collector_n`.

| Requests | Count | Routing and reason |
|---|---:|---|
| Two-term `boosting`, keyword `terms` ordered by average | 2 | Native filtered weight and bounded bucket ranking |
| `weighted_avg`, New York `date_histogram`, `rare_terms`, `multi_terms` | 4 | Native field metrics, named-zone rounding and bounded keyword sets |
| Bounds with centroid, distance rings, geohash and geotile grids, IP ranges | 5 | Native point collectors and IP range filters |
| Scripted string `terms`, `scripted_metric` | 2 | Native keyword expressions and double accumulation |
| `matrix_stats`, `auto_date_histogram`, `variable_width_histogram` | 3 | Native joint moments and adaptive bucket selection |
| Both samplers, children and parent aggregations | 4 | Native score selection and parent ID matching |

### November results by family

| Family | Shapes | Plugin vs OpenSearch |
|---|---:|---:|
| floor | 2 | 4.03x |
| totals | 4 | 2.84x |
| exists | 1 | 2.57x |
| sort | 5 | 2.49x |
| fetch | 6 | 2.23x |
| range | 4 | 2.15x |
| prefix | 2 | 2.11x |
| core mix | 63 | 2.06x |
| wildcard | 5 | 1.99x |
| ids | 1 | 1.98x |
| query_string | 7 | 1.95x |
| regexp | 3 | 1.94x |
| rescore | 1 | 1.89x |
| geo | 3 | 1.83x |
| fuzzy | 3 | 1.81x |
| bool | 12 | 1.77x |
| terms | 2 | 1.52x |
| agg | 35 | 1.52x |
| function_score | 4 | 1.36x |
| script | 7 | 1.34x |
| nested | 6 | 1.29x |
| other-types | 4 | 1.15x |
| suggest | 5 | 1.02x |
| highlight | 4 | 1.01x |
| join | 6 | 0.92x |

### Every shape (milliseconds, p50)

Core in plugin is blank where the plugin hands the shape to OpenSearch.

| Shape | OpenSearch | Plugin | Plugin, direct off | Core in plugin | Plugin vs OpenSearch |
|---|---:|---:|---:|---:|---:|
| agg/adjacency_matrix | 33.69 | 12.32 | 12.03 | 11.07 | 2.73x |
| agg/agg on query t0 (dense) | 39.72 | 9.37 | 12.30 | 10.14 | 4.24x |
| agg/auto_date_histogram 50 | 1.45 | 1.59 | 1.70 |  | 0.91x |
| agg/date_histogram day | 7.64 | 3.45 | 3.50 | 1.74 | 2.21x |
| agg/date_histogram hour fixed + tz | 53.95 | 49.24 | 54.19 |  | 1.10x |
| agg/date_range 4 | 1.26 | 1.36 | 1.32 | 0.25 | 0.93x |
| agg/diversified_sampler | 36.46 | 40.32 | 38.20 |  | 0.90x |
| agg/extended_stats price | 23.73 | 5.15 | 6.76 | 6.03 | 4.61x |
| agg/filter + filters | 24.32 | 10.60 | 10.87 | 9.99 | 2.29x |
| agg/geo_bounds + geo_centroid | 71.56 | 54.65 | 61.60 |  | 1.31x |
| agg/geo_distance agg 3 rings | 113.01 | 103.14 | 109.33 |  | 1.10x |
| agg/geohash_grid precision 3 | 95.72 | 105.09 | 93.55 |  | 0.91x |
| agg/geotile_grid zoom 5 | 85.05 | 78.82 | 72.77 |  | 1.08x |
| agg/histogram num interval 10000 | 27.24 | 10.54 | 13.25 | 11.25 | 2.59x |
| agg/matrix_stats | 46.66 | 40.81 | 42.59 |  | 1.14x |
| agg/median_absolute_deviation | 212.25 | 175.33 | 203.59 | 202.04 | 1.21x |
| agg/missing + global | 20.65 | 9.27 | 10.34 | 8.72 | 2.23x |
| agg/multi_terms category+tag | 98.75 | 102.10 | 145.54 |  | 0.97x |
| agg/percentile_ranks price | 105.47 | 103.51 | 105.91 | 105.42 | 1.02x |
| agg/pipeline date_hist > sum > cumulative_sum | 20.49 | 17.09 | 14.77 | 13.41 | 1.20x |
| agg/range price 5 ranges | 1.23 | 1.33 | 1.50 | 0.24 | 0.93x |
| agg/rare_terms tag | 1.78 | 1.90 | 2.19 |  | 0.94x |
| agg/sampler > terms | 23.29 | 19.14 | 21.83 |  | 1.22x |
| agg/significant_terms tag (fg t8) | 15.25 | 21.86 | 21.72 | 20.72 | 0.70x |
| agg/significant_text body (fg t8) | 14687.19 | 18387.45 | 21026.83 | 20914.43 | 0.80x |
| agg/terms > avg + sibling avg_bucket | 37.64 | 11.77 | 12.02 | 11.30 | 3.20x |
| agg/terms > bucket_sort | 46.42 | 14.35 | 12.86 | 11.00 | 3.23x |
| agg/terms include/exclude regex | 14.40 | 7.55 | 7.06 | 6.01 | 1.91x |
| agg/terms min_doc_count + shard_size | 1.38 | 0.57 | 1.37 | 0.11 | 2.42x |
| agg/terms on ip-less num > cardinality | 57.01 | 17.95 | 18.87 | 18.04 | 3.18x |
| agg/terms order by sub-agg avg | 39.24 | 40.30 | 36.04 |  | 0.97x |
| agg/terms size 1000 on tag | 4.07 | 2.10 | 3.44 | 0.85 | 1.94x |
| agg/value_count + min + max + avg | 25.26 | 5.79 | 9.44 | 7.91 | 4.36x |
| agg/variable_width_histogram | 104.48 | 89.30 | 100.95 |  | 1.17x |
| agg/weighted_avg | 30.22 | 31.18 | 28.77 |  | 0.97x |
| bool/bool 4 should minimum_should_match 2 | 42.77 | 13.57 | 18.38 | 17.56 | 3.15x |
| bool/bool must+should+must_not+filter | 6.51 | 5.78 | 6.33 | 5.15 | 1.13x |
| bool/boosting | 38.57 | 38.40 | 42.28 |  | 1.00x |
| bool/combined_fields | 38.14 | 19.71 | 31.19 | 26.96 | 1.93x |
| bool/common-term OR 8 terms | 27.14 | 14.38 | 22.55 | 19.90 | 1.89x |
| bool/constant_score filter | 1.22 | 0.65 | 1.45 | 0.20 | 1.88x |
| bool/dis_max 2 fields | 40.79 | 8.23 | 9.64 | 8.35 | 4.96x |
| bool/match bool_prefix | 12.94 | 8.97 | 15.75 | 12.88 | 1.44x |
| bool/more_like_this | 5.28 | 2.95 | 4.59 | 3.33 | 1.79x |
| bool/multi_match cross_fields | 17.91 | 11.79 | 15.14 | 14.18 | 1.52x |
| bool/multi_match most_fields | 4.15 | 2.41 | 4.01 | 2.34 | 1.72x |
| bool/multi_match phrase_prefix | 266.55 | 227.37 | 240.25 | 247.27 | 1.17x |
| core/bool match + range filter | 3.09 | 2.24 | 3.12 | 1.36 | 1.38x |
| core/cardinality num | 17.11 | 10.90 | 11.97 | 10.84 | 1.57x |
| core/cardinality tag | 9.32 | 1.68 | 1.69 | 0.36 | 5.56x |
| core/composite category 10 | 7.39 | 3.35 | 3.67 | 2.15 | 2.20x |
| core/composite category+tag | 3.54 | 4.50 | 4.32 | 1.98 | 0.79x |
| core/composite category+tag 100 | 3.19 | 2.54 | 2.94 | 1.16 | 1.25x |
| core/composite category+tag 100 > avg price | 4.92 | 3.87 | 4.14 | 2.38 | 1.27x |
| core/composite category+tag 100 after | 3.37 | 2.41 | 2.49 | 0.91 | 1.40x |
| core/composite category+tag > avg price | 5.34 | 5.21 | 6.26 | 3.56 | 1.02x |
| core/composite category+tag, filtered | 26.39 | 11.87 | 10.99 | 8.69 | 2.22x |
| core/composite category+tag, size 10 | 3.12 | 3.02 | 2.37 | 0.90 | 1.03x |
| core/composite num+category (long first) | 1.62 | 2.28 | 2.12 | 0.47 | 0.71x |
| core/composite tag+category (first field > size) | 12.50 | 9.64 | 8.15 | 6.19 | 1.30x |
| core/composite tag+category after | 3.49 | 3.17 | 3.30 | 1.64 | 1.10x |
| core/composite ts day+category (date first) | 2.42 | 2.97 | 3.50 | 1.57 | 0.81x |
| core/count, track_total_hits | 1.27 | 0.28 | 1.93 | 0.11 | 4.55x |
| core/date_histogram by month | 1.72 | 1.68 | 1.70 | 0.43 | 1.02x |
| core/date_histogram day > terms category | 102.84 | 31.66 | 36.99 | 31.34 | 3.25x |
| core/filters 3 > stats price | 58.45 | 31.74 | 31.50 | 30.46 | 1.84x |
| core/geo_bounding_box filter | 1.78 | 0.52 | 1.77 | 0.27 | 3.45x |
| core/geo_distance filter | 2.37 | 0.99 | 1.94 | 0.51 | 2.40x |
| core/histogram price 10 > stats num | 62.28 | 20.74 | 20.30 | 18.51 | 3.00x |
| core/intervals, any_of | 236.56 | 178.99 | 194.10 | 196.87 | 1.32x |
| core/intervals, ordered match with gaps | 317.81 | 265.20 | 309.44 | 306.07 | 1.20x |
| core/match AND, 2 frequent | 8.15 | 4.51 | 4.78 | 3.02 | 1.81x |
| core/match AND, frequent + mid | 2.95 | 1.34 | 2.56 | 0.86 | 2.21x |
| core/match OR, 2 frequent | 10.53 | 3.64 | 6.28 | 3.72 | 2.90x |
| core/match OR, 4 mixed | 4.17 | 1.71 | 3.59 | 1.44 | 2.44x |
| core/match, sort by price | 6.07 | 1.04 | 3.17 | 0.89 | 5.83x |
| core/match_all, sort by num | 2.51 | 0.54 | 2.55 | 0.46 | 4.63x |
| core/match_phrase, 2 frequent | 63.95 | 45.77 | 49.29 | 48.03 | 1.40x |
| core/match_phrase, slop 2 | 181.49 | 132.67 | 151.38 | 152.36 | 1.37x |
| core/match_phrase_prefix | 33.35 | 15.76 | 22.86 | 19.77 | 2.12x |
| core/match_phrase_prefix, rare lead | 27.63 | 11.36 | 16.79 | 13.64 | 2.43x |
| core/match_phrase_prefix, wide expansion | 224.54 | 237.48 | 233.86 | 229.87 | 0.95x |
| core/multi_match body+title | 4.50 | 2.49 | 3.44 | 1.84 | 1.80x |
| core/percentiles price | 117.06 | 100.70 | 107.58 | 109.98 | 1.16x |
| core/prefix on title | 3.54 | 1.61 | 3.15 | 1.43 | 2.20x |
| core/range num 4 > avg price | 15.01 | 14.69 | 18.17 | 16.97 | 1.02x |
| core/range on long | 2.35 | 0.85 | 1.97 | 0.38 | 2.76x |
| core/span_near over span_or | 728.58 | 697.65 | 831.64 | 832.72 | 1.04x |
| core/span_near, slop 3 in order | 218.92 | 218.84 | 209.21 | 217.21 | 1.00x |
| core/stats on price | 12.19 | 4.74 | 7.72 | 6.49 | 2.57x |
| core/t0 sort num desc, 10 | 5.31 | 0.72 | 1.46 | 0.33 | 7.41x |
| core/t0 sort tag asc, 100 | 6.82 | 1.19 | 4.36 | 2.78 | 5.73x |
| core/t0, top_hits 10 | 39.99 | 17.08 | 21.32 | 19.23 | 2.34x |
| core/t5 fetch 100 _source | 8.40 | 2.46 | 3.46 | 1.62 | 3.42x |
| core/t5 fetch 100 docvalue_fields | 8.32 | 2.00 | 4.07 | 1.82 | 4.16x |
| core/t8, terms tag > top_hits 3 | 39.36 | 17.50 | 19.55 | 16.78 | 2.25x |
| core/term on keyword | 1.99 | 0.60 | 1.78 | 0.26 | 3.29x |
| core/term, frequent (t0) | 3.42 | 1.78 | 5.93 | 0.96 | 1.92x |
| core/term, mid (t2s) | 2.66 | 0.91 | 3.51 | 0.43 | 2.91x |
| core/term, rare (t1z4) | 2.36 | 0.70 | 3.07 | 0.32 | 3.37x |
| core/terms agg on category | 1.63 | 0.48 | 2.46 | 0.30 | 3.44x |
| core/terms agg on tag, filtered | 10.00 | 3.87 | 5.62 | 3.70 | 2.59x |
| core/terms category > percentiles price | 101.13 | 112.12 | 116.49 | 112.95 | 0.90x |
| core/terms category > stats price | 59.85 | 14.60 | 14.95 | 13.35 | 4.10x |
| core/terms category > top_hits num desc tracked | 67.11 | 40.83 | 48.10 | 50.31 | 1.64x |
| core/terms category, filtered t8 | 9.48 | 2.94 | 4.24 | 2.86 | 3.22x |
| core/terms num (numeric) 25 | 240.74 | 88.58 | 112.80 | 110.35 | 2.72x |
| core/terms tag > terms category | 65.78 | 35.18 | 35.77 | 33.86 | 1.87x |
| core/terms tag > terms num 10 | 333.82 | 130.59 | 186.91 | 183.89 | 2.56x |
| core/terms tag, lone | 1.45 | 0.26 | 1.62 | 0.10 | 5.61x |
| exists/exists price | 1.41 | 0.55 | 1.33 | 0.11 | 2.57x |
| fetch/fetch 10 _source | 2.21 | 0.87 | 1.83 | 0.42 | 2.53x |
| fetch/fetch 10 explain | 2.17 | 2.00 | 1.92 | 0.35 | 1.09x |
| fetch/fetch 100 + inner source (fields) | 8.12 | 3.91 | 4.61 | 1.83 | 2.07x |
| fetch/fetch 100 _source | 5.61 | 2.17 | 3.73 | 1.71 | 2.58x |
| fetch/fetch 100 _source includes 2 fields | 6.30 | 2.19 | 4.01 | 1.84 | 2.88x |
| fetch/fetch 100 stored fields none + docvalue | 6.58 | 2.25 | 3.92 | 1.62 | 2.92x |
| floor/floor match_none | 0.87 | 0.19 | 1.29 | 0.05 | 4.55x |
| floor/floor size0 term count | 0.77 | 0.22 | 1.24 | 0.02 | 3.56x |
| function_score/function_score field_value_factor | 92.82 | 55.34 | 60.82 | 62.72 | 1.68x |
| function_score/function_score gauss decay on price | 97.78 | 55.31 | 60.77 | 62.89 | 1.77x |
| function_score/function_score random_score | 70.35 | 68.51 | 78.02 | 78.72 | 1.03x |
| function_score/function_score weight+filter x3 | 38.09 | 33.95 | 37.75 | 36.94 | 1.12x |
| fuzzy/fuzzy body t0x AUTO | 14.26 | 8.54 | 9.62 | 8.08 | 1.67x |
| fuzzy/fuzzy body t2s fuzziness 1 | 31.89 | 20.37 | 21.59 | 20.64 | 1.57x |
| fuzzy/match fuzziness AUTO 2 terms | 88.75 | 39.32 | 62.00 | 56.59 | 2.26x |
| geo/geo_distance 50km filter | 2.15 | 0.93 | 1.72 | 0.45 | 2.31x |
| geo/geo_distance sort | 74.76 | 55.28 | 60.05 | 64.44 | 1.35x |
| geo/geo_polygon | 2.62 | 1.33 | 1.95 | 0.67 | 1.97x |
| highlight/plain highlight body | 6.15 | 9.95 | 10.40 | 7.62 | 0.62x |
| highlight/unified highlight 100 hits | 10.45 | 7.24 | 11.24 | 3.49 | 1.44x |
| highlight/unified highlight body top 10 | 8.10 | 8.86 | 10.18 | 7.59 | 0.91x |
| highlight/unified phrase highlight | 39.59 | 31.53 | 32.27 | 31.33 | 1.26x |
| ids/ids 20 | 1.41 | 0.71 | 1.72 | 0.28 | 1.98x |
| join/children agg | 18.54 | 22.83 | 25.81 |  | 0.81x |
| join/has_child score_mode sum | 6.99 | 13.56 | 7.91 | 6.57 | 0.52x |
| join/has_child term | 3.41 | 6.03 | 4.63 | 3.48 | 0.57x |
| join/has_parent | 6.74 | 8.28 | 5.93 | 4.68 | 0.81x |
| join/parent agg | 3.50 | 4.27 | 4.51 |  | 0.82x |
| join/parent_id | 1.11 | 0.28 | 1.28 | 0.13 | 3.92x |
| nested/nested agg avg stars | 30.87 | 27.10 | 28.65 | 27.39 | 1.14x |
| nested/nested agg terms > reverse_nested | 57.52 | 54.01 | 53.89 | 56.79 | 1.06x |
| nested/nested bool author+stars | 2.21 | 2.02 | 1.96 | 0.63 | 1.09x |
| nested/nested match text | 17.23 | 17.01 | 14.27 | 13.39 | 1.01x |
| nested/nested score_mode max + inner_hits | 10.63 | 3.63 | 3.26 | 0.87 | 2.93x |
| nested/nested term | 2.12 | 1.81 | 2.00 | 0.42 | 1.17x |
| other-types/boolean term | 1.45 | 1.44 | 1.76 | 0.26 | 1.01x |
| other-types/ip cidr | 1.67 | 1.32 | 1.51 | 0.24 | 1.26x |
| other-types/ip range agg | 14.95 | 12.75 | 16.79 |  | 1.17x |
| other-types/ip term | 1.27 | 1.08 | 1.38 | 0.16 | 1.18x |
| prefix/prefix keyword tag g1 | 1.80 | 0.88 | 2.02 | 0.68 | 2.04x |
| prefix/prefix text title t1z (size 100) | 6.62 | 3.04 | 3.85 | 2.27 | 2.17x |
| query_string/query_string field:term + range | 3.08 | 2.11 | 3.25 | 1.55 | 1.46x |
| query_string/query_string multi-field | 5.10 | 2.48 | 3.75 | 2.37 | 2.06x |
| query_string/query_string phrase | 84.26 | 46.84 | 57.11 | 54.13 | 1.80x |
| query_string/query_string t1 AND t2 | 9.83 | 3.89 | 6.43 | 4.43 | 2.53x |
| query_string/query_string t1 OR t2 -t3 | 35.40 | 12.91 | 16.50 | 13.87 | 2.74x |
| query_string/query_string wildcard+fuzzy | 10.64 | 4.74 | 7.01 | 5.47 | 2.24x |
| query_string/simple_query_string | 36.31 | 28.82 | 40.26 | 38.13 | 1.26x |
| range/bool filter date + term | 2.16 | 1.44 | 2.44 | 0.96 | 1.50x |
| range/range date 1 month | 1.61 | 0.96 | 1.52 | 0.33 | 1.69x |
| range/range double | 1.75 | 0.77 | 1.44 | 0.28 | 2.26x |
| range/range keyword | 1.57 | 0.42 | 1.58 | 0.16 | 3.73x |
| regexp/regexp keyword c[1-3][0-9] | 2.81 | 1.57 | 2.40 | 1.10 | 1.79x |
| regexp/regexp keyword g.5.* | 2.12 | 1.16 | 1.99 | 0.68 | 1.84x |
| regexp/regexp text title t1z[a-c].* | 1.71 | 0.77 | 1.48 | 0.34 | 2.21x |
| rescore/rescore phrase top 50 | 11.99 | 6.36 | 7.42 | 5.83 | 1.89x |
| script/avg agg with script | 39.55 | 22.15 | 33.97 | 30.95 | 1.79x |
| script/script query (filter) | 4.37 | 2.47 | 3.35 | 2.05 | 1.77x |
| script/script_fields x2 | 2.08 | 1.77 | 1.80 | 0.37 | 1.18x |
| script/script_score doc['num'] | 47.08 | 23.84 | 26.80 | 25.10 | 1.97x |
| script/scripted_metric | 31.56 | 26.13 | 29.06 |  | 1.21x |
| script/sort by script | 53.31 | 83.24 | 80.71 | 85.70 | 0.64x |
| script/terms agg with script | 313.38 | 224.16 | 254.13 |  | 1.40x |
| sort/search_after by num | 2.62 | 1.44 | 2.91 | 1.14 | 1.81x |
| sort/size 1000 by score | 43.00 | 20.76 | 24.86 | 16.55 | 2.07x |
| sort/sort _score + _doc tiebreak | 8.62 | 3.69 | 5.74 | 4.35 | 2.33x |
| sort/sort date desc size 100 | 10.16 | 1.92 | 3.36 | 1.36 | 5.28x |
| sort/sort keyword desc + num asc | 3.60 | 1.73 | 2.69 | 1.19 | 2.08x |
| suggest/completion fuzzy | 1.41 | 1.49 | 1.67 | 0.11 | 0.95x |
| suggest/completion prefix | 1.31 | 1.31 | 1.53 | 0.09 | 1.00x |
| suggest/phrase suggester | 0.94 | 0.95 | 1.36 |  | 0.99x |
| suggest/search_as_you_type | 1.94 | 1.62 | 1.98 | 0.38 | 1.20x |
| suggest/term suggester | 0.90 | 0.91 | 0.74 |  | 0.99x |
| terms/terms keyword 20 values | 1.64 | 1.06 | 2.16 | 0.66 | 1.55x |
| terms/terms long 50 values | 2.04 | 1.36 | 2.35 | 0.88 | 1.50x |
| totals/collapse on category | 24.02 | 12.32 | 14.03 | 14.05 | 1.95x |
| totals/post_filter + terms agg | 33.77 | 6.04 | 6.90 | 5.42 | 5.59x |
| totals/track_total_hits false | 7.83 | 3.27 | 4.25 | 3.17 | 2.40x |
| totals/track_total_hits true (default 10k) | 8.54 | 3.43 | 4.94 | 3.61 | 2.49x |
| wildcard/wildcard case-insensitive | 2.20 | 1.44 | 2.24 | 0.90 | 1.53x |
| wildcard/wildcard keyword *5 | 2.09 | 1.24 | 2.12 | 0.65 | 1.69x |
| wildcard/wildcard keyword c?3 | 1.69 | 0.73 | 1.66 | 0.22 | 2.32x |
| wildcard/wildcard keyword g1* | 2.21 | 0.95 | 2.26 | 0.66 | 2.34x |
| wildcard/wildcard text title t1z* | 3.60 | 1.62 | 2.41 | 1.16 | 2.22x |
