# Java hit queues and searcher entry points

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jsearcher-hit_queue"></a>
## Hit queue

Java optionally fills a bounded queue with maximum-ID negative-infinity sentinels. Both favor higher scores, then lower document IDs. Rust grows a sorted short list or packed heap and canonicalizes NaN for encoding.

Heap replacement costs logarithmic time in capacity. The short-list path shifts entries.

**Compared paths** · HitQueue.java:62–82, collector.rs:394–412,550–587,684–696

**Commits** · `7867edc49`, `074781688`

- HitQueue.java L62 (`java/core/src/java/org/apache/lucene/search/HitQueue.java#L62`) · M20210, M20211

<a id="jsearcher-hnsw_saturation_state"></a>
## Hnsw saturation state

Both start current and previous acceptance counters at zero, increment on delegate success and combine local stop with delegate stop. Result construction distinguishes local saturation from a partially visited delegate.

Counts describe successful insertions, not the instantaneous queue length.

**Compared paths** · HnswQueueSaturationCollector.java:40–79, knn_collectors.rs:196–284

**Commits** · `e795e7001`

- HnswQueueSaturationCollector.java L40 (`java/core/src/java/org/apache/lucene/search/HnswQueueSaturationCollector.java#L40`) · M20212, M20213, M20214, M20215

<a id="jsearcher-hnsw_saturation_callback"></a>
## Hnsw saturation callback

Each candidate compares min(previous,current) divided by current to the threshold. The run must exceed patience. Java wraps HNSW or its seeded form and preserves the entry points. Rust observes the next vector block through the collector callback.

The empty-counter ratio is NaN. This is constant state per collector and depends on callback frequency.

**Compared paths** · HnswQueueSaturationCollector.java:81–112, knn_collectors.rs:196–284

**Commits** · `e795e7001`

- HnswQueueSaturationCollector.java L81 (`java/core/src/java/org/apache/lucene/search/HnswQueueSaturationCollector.java#L81`) · M20216, M20217

<a id="jsearcher-impacts_cache_threshold"></a>
## Impacts cache threshold

Java exposes the score cache on the wrapper. The Rust term leg keeps the cache alongside postings. A rising competitive score invalidates the remembered block endpoint.

The contract assumes a monotonically increasing minimum. Equal minima permit reuse.

**Compared paths** · ImpactsDISI.java:41–65, bulk_scorer.rs:881–944,1008–1021

**Commits** · `7867edc49`, `ccb9ae7c5`

- ImpactsDISI.java L41 (`java/core/src/java/org/apache/lucene/search/ImpactsDISI.java#L41`) · M20218, M20219, M20220

<a id="jsearcher-impacts_target"></a>
## Impacts target

Retain targets inside a competitive block. Otherwise compare the level-zero bound and skip past a larger noncompetitive endpoint when available, advancing to exhaustion when necessary. Rust also checks a global maximum and uses saturating endpoint arithmetic.

The number of bound lookups depends on impacts quality. Rechecking the current document requires movement only when no longer competitive.

**Compared paths** · ImpactsDISI.java:67–122, bulk_scorer.rs:881–944,1008–1021

**Commits** · `7867edc49`, `ccb9ae7c5`

- ImpactsDISI.java L67 (`java/core/src/java/org/apache/lucene/search/ImpactsDISI.java#L67`) · M20221, M20222, M20223, M20224

<a id="jsearcher-searcher_construction"></a>
## Searcher construction

Java binds a top-level context, ordered leaves, task executor and default BM25, exposes the reader and stored fields and permits changing similarity. Rust binds segment and norm slices with optional similarity. Parallel grouping is separately configured.

Java exposes the executor and includes it in diagnostics. Segment reader access in Rust differs from the top-level reader API.

**Compared paths** · IndexSearcher.java:141–153,195–249,453–494,1003–1005,1126–1129,1179–1181, index_searcher.rs:99–141,205–213,311–341, slices.rs:172–220

**Commits** · `c0ac74bf5`, `d3f326980`

- IndexSearcher.java L141 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L141`) · M20242, M20243, M20248, M20249, M20250, M20251, M20261, M20262, M20263, M20264, M20294, M20302, M20305

<a id="jsearcher-searcher_cache_selection"></a>
## Searcher cache selection

Java exposes mutable cache and policy defaults and instance overrides. Weight wrapping is gated by no scores and an enabled cache. Rust passes a segment cache through the reader and applies its policy at execution.

Java permits null cache and requires a policy. Default entry and memory budgets concern the cache population, not every scorer.

**Compared paths** · IndexSearcher.java:160–189,280–316,988–995, directory_reader.rs:246,1023–1024,1090,3466,3541, query_cache.rs:148–173,261–285,497–524, exec/cache.rs:1–102

**Commits** · `77f7a8545`, `2f9c6853d`

- IndexSearcher.java L160 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L160`) · M20244, M20245, M20246, M20247, M20254, M20255, M20256, M20257, M20293

<a id="jsearcher-searcher_clause_limit"></a>
## Searcher clause limit

Java validates the process-wide mutable positive cap and reports it in dedicated exceptions for direct and nested clause overflow. Rust uses a fixed cap through query validation and reports an invalid query.

The default is 1024. Counting visitor callbacks and checking constructor arity are separate operations.

**Compared paths** · IndexSearcher.java:257–267,1191–1217, index_searcher.rs:1139–1211

**Commits** · `774c47c43`

- IndexSearcher.java L257 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L257`) · M20252, M20253, M20306, M20307, M20308, M20309

<a id="jsearcher-searcher_slicing"></a>
## Searcher slicing

Java sorts leaves by descending maxDoc and groups under leaf-count and document budgets, separating oversized leaves or dispatching partitioning. It lazily caches the result under synchronization and checks leaf identity within each slice. Rust supports explicit groups of leaf indices and positional grouping.

Java default budgets are five leaves and 250000 docs. Sorting costs O(L log L). Requested groups and segment sizes determine load balance.

**Compared paths** · IndexSearcher.java:329–396,543–581, index_searcher.rs:134,292–307,681–683, multi_segment.rs:1797–1830, slices.rs:172–220

**Commits** · `c0ac74bf5`, `45f1c3c00`

- IndexSearcher.java L329 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L329`) · M20258, M20259, M20266, M20267, M20268

<a id="jsearcher-searcher_partitions"></a>
## Searcher partitions

Java represents a whole leaf with zero start and the exhaustion sentinel, charges maxDoc, and validates partial bounds with a nonempty interval. Slice construction orders by document base then lower bound and sums sizes. Rust search_prepared orders whole leaves by document base.

Partial width is the exclusive upper minus lower bound. The explicit Rust group API addresses leaves.

**Compared paths** · IndexSearcher.java:1029–1058,1080–1123, index_searcher.rs:292–307,681–683, slices.rs:172–220

**Commits** · `c0ac74bf5`, `45f1c3c00`

- IndexSearcher.java L1029 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L1029`) · M20295, M20296, M20297, M20298, M20299, M20300, M20301

<a id="jsearcher-searcher_timeout"></a>
## Searcher timeout

Java exposes the configured timeout and partial-result flag. Rust stores an optional timeout and updates the atomic partial flag when time-limited scoring stops on a leaf.

The flag is searcher state. These accessors do not prescribe polling frequency for every dispatch path.

**Compared paths** · IndexSearcher.java:614–621,654–656, index_searcher.rs:156–169,702–718

**Commits** · `d3f326980`

- IndexSearcher.java L614 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L614`) · M20270, M20271, M20274

<a id="jsearcher-searcher_score_collection"></a>
## Searcher score collection

Java ranked search delegates to searchAfter and the collector overload uses its score mode for rewriting and weight construction before walking leaves. Rust selects a BM25 route or collector route and prepares segment-aware query state.

Global statistics can be shared across leaves. Actual iteration cost depends on the scorer and collector.

**Compared paths** · IndexSearcher.java:629–651, index_searcher.rs:350–390,559–586,658–731

**Commits** · `c0ac74bf5`, `d3f326980`

- IndexSearcher.java L629 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L629`) · M20272, M20273

<a id="jsearcher-searcher_field_collection"></a>
## Searcher field collection

Java forwards field-sort overloads to the typed search-after path and checks the cursor subtype. Without an explicit request it omits score population. Rust accepts a typed cursor and uses checked structural rewrite followed by the field collection entry point.

Cursor validation and field comparison precede any optional post-collection scoring. The cited Java overloads dispatch into the internal sorted implementation.

**Compared paths** · IndexSearcher.java:668–723, index_searcher.rs:430–445,480–555, top_field.rs:4925–4965

**Commits** · `378ce9539`, `774c47c43`

- IndexSearcher.java L668 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L668`) · M20275, M20276, M20277, M20278

<a id="jsearcher-searcher_manager"></a>
## Searcher manager

Java creates a first collector even when reducing empty slices, checks score-mode consistency, submits work per slice and reduces after completion. Rust prepares query state for reuse and passes segment-local collection through the selected groups.

Additional collector state scales with concurrent slices. Reduction costs depend on the manager.

**Compared paths** · IndexSearcher.java:764–797,814–822, index_searcher.rs:673–777, slices.rs:172–220

**Commits** · `c0ac74bf5`, `45f1c3c00`

- IndexSearcher.java L764 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L764`) · M20281, M20282

<a id="jsearcher-searcher_rewrite"></a>
## Searcher rewrite

Java runs rewrite to object identity then visits the final tree. Rust explicitly handles segment-aware rescore and point rewrites and feeds the owned result into structural rewriting and validation.

The work depends on the number of passes and the size of each intermediate query tree.

**Compared paths** · IndexSearcher.java:883–892, index_searcher.rs:607–620,1121–1151

**Commits** · `774c47c43`, `3953a0eba`

- IndexSearcher.java L883 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L883`) · M20284

<a id="jsearcher-searcher_nested_counter"></a>
## Searcher nested counter

The Java visitor shares one counter across all occurrences including prohibited clauses. Leaf, term batch and matching-automaton callbacks each check the prior value against the limit then increment once. Rust estimates before the more detailed visitor check.

At a cap of 1024 the Java pre-increment comparison trips on callback 1026. The count depends on how each query exposes children.

**Compared paths** · IndexSearcher.java:908–944, index_searcher.rs:1139–1211, query_visitor.rs:509–585

**Commits** · `774c47c43`, `853e03ac8`

- IndexSearcher.java L908 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L908`) · M20286, M20287, M20288, M20289, M20290

<a id="jsearcher-searcher_explain"></a>
## Searcher explain

Java builds a complete scoring weight, maps the global document through subIndex and checks live docs before explaining the local ID. Rust finds the containing segment and translates the document to a leaf ID.

The Rust segment lookup can handle non-base-ordered input by scanning segments. Individual explanations depend on query kind.

**Compared paths** · IndexSearcher.java:953–980, index_searcher.rs:331–341,945–986

**Commits** · `7a12cb212`

- IndexSearcher.java L953 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L953`) · M20291, M20292

<a id="jsearcher-searcher_statistics"></a>
## Searcher statistics

Java wraps supplied term frequencies and sums leaf document counts, total term frequencies and document frequencies for field statistics, returning no collection statistics at zero document count. Rust builds reader-wide Boolean statistics and permits an override source.

The Java collection aggregation walks leaves. Term statistics computation is upstream of its wrapper.

**Compared paths** · IndexSearcher.java:1142–1172, index_searcher.rs:232–284

**Commits** · `bd10e7071`

- IndexSearcher.java L1142 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L1142`) · M20303, M20304

<a id="jsearcher-sorted_numeric_identity"></a>
## Sorted numeric identity

Inclusive range endpoints, field and fallback form query identity. The Java renderer presents the range and its accepted-field visitor also visits the fallback. The Rust representation retains the fallback and its visitor handles the outer field leaf.

Hashing a nested fallback may visit its subtree. Field acceptance controls visitation independently of scorer eligibility.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:81–127, extended_query.rs:1234–1258, query/partial.rs:151–154, query_visitor.rs:542–544

**Commits** · `b1446c567`, `01ac19e45`

- IndexSortSortedNumericDocValuesRangeQuery.java L81 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L81`) · M20310, M20311, M20312, M20313, M20314, M20315

<a id="jsearcher-sorted_numeric_rewrite"></a>
## Sorted numeric rewrite

Java recognizes the full numeric domain as field existence and handles a rewritten fallback. Rust recognizes the full domain at scorer construction, rejects inverted bounds and defers fallback building.

Full domain still requires field presence. Fallback cost depends on its own clause type.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:129–150, exec/ranges.rs:616–637

**Commits** · `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L129 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L129`) · M20316

<a id="jsearcher-sorted_numeric_weight"></a>
## Sorted numeric weight

Java uses a specialized constant-score iterator when available and delegates other leaves and cacheability decisions to the fallback. Rust dispatches the range through the extended scorer builder and checks reader, block, primary field and singleton conditions.

Eligibility is evaluated per segment. A matching sort name alone does not prove the values are ordered and single-valued.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:152–175, exec/extended.rs:212–213, exec/ranges.rs:616–665, segment_cacheable.rs:84–92

**Commits** · `f3276236e`, `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L152 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L152`) · M20317, M20318, M20319

<a id="jsearcher-sorted_numeric_count"></a>
## Sorted numeric count

Java can return zero for an inverted interval and can derive a count from dense point or singleton integer-sort bounds under the deletion and block guards. Otherwise it delegates. Rust range scoring distinguishes a dense interval from documents requiring presence checks.

Width alone is exact only when the relevant documents have values and live-document filtering cannot reduce the answer.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:177–226, exec/ranges.rs:616–737, lib.rs:2427–2493

**Commits** · `f3276236e`, `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L177 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L177`) · M20320

<a id="jsearcher-sorted_numeric_bkd_successor"></a>
## Sorted numeric bkd successor

Java recursively prunes ordered point subtrees by their maximum then visits packed values crossing the bound. It preserves a copy of the first qualifying value and can continue through duplicates. Rust probes the sorted doc values directly.

Inclusive and strict searches choose different boundaries at equality. The Rust binary-search path does not traverse this point tree.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:241–304, exec/ranges.rs:632–707

**Commits** · `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L241 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L241`) · M20321, M20322, M20323, M20324

<a id="jsearcher-sorted_numeric_bkd_duplicate"></a>
## Sorted numeric bkd duplicate

Java returns a sentinel for no successor and can search for the last document of an equal-value run, ascending to siblings and retaining candidate subtrees for reverse traversal. Rust searches both interval endpoints with comparator predicates.

Duplicate runs change how much of a point leaf must be visited. Both boundaries must account for descending order.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:311–410, exec/ranges.rs:665–707

**Commits** · `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L311 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L311`) · M20325, M20326, M20327, M20328, M20329

<a id="jsearcher-sorted_numeric_bkd_interval"></a>
## Sorted numeric bkd interval

Java tests a single indexed point dimension, four or eight bytes and one point per point-bearing document with the primary sort. Extremes permit none or all. Otherwise ascending bounds use the first qualifying documents and descending bounds use last occurrences plus one. Rust derives the interval from sorted doc values.

When only a subset has points the interval can need a presence iterator. Data distribution affects whether the extrema allow early completion.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:412–515, exec/ranges.rs:616–737

**Commits** · `f3276236e`, `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L412 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L412`) · M20330, M20331, M20332

<a id="jsearcher-sorted_numeric_eligibility"></a>
## Sorted numeric eligibility

Java excludes blocks and requires unwrap to singleton values before the point route and integer sort comparator fallback. Rust checks block metadata, primary field, sort kind and single-value representation before probing.

Sorted numeric metadata by itself need not indicate singleton storage. An ineligible segment can use its fallback.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:517–545, exec/ranges.rs:632–665

**Commits** · `f3276236e`, `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L517 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L517`) · M20333

<a id="jsearcher-sorted_numeric_binary"></a>
## Sorted numeric binary

Both swap endpoints for descending order, use direction-adjusted comparison, distinguish integer and long casts and search first using non-strict and then strict comparison. Java reloads comparator state on backward moves. Rust directly requests values and substitutes the configured missing key.

Two logarithmic searches count comparator probes. The cost per probe depends on column encoding. Arithmetic near the document limit is a separate consideration.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:559–655, exec/ranges.rs:665–707

**Commits** · `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L559 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L559`) · M20334, M20335, M20336, M20337

<a id="jsearcher-sorted_numeric_shapes"></a>
## Sorted numeric shapes

Java associates exact sizes with empty, full and dense intervals and marks a sparse count unknown. Rust returns no scorer on empty, uses DocRange when missing keys cannot sort inside and builds a DocList for the presence-checked case.

A missing sort key inside the range requires distinguishing missing data from an actual indexed value.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:663–677, exec/ranges.rs:706–737

**Commits** · `f670b99cf`

- IndexSortSortedNumericDocValuesRangeQuery.java L663 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L663`) · M20338, M20339, M20340, M20341

<a id="jsearcher-sorted_numeric_bounded"></a>
## Sorted numeric bounded

Java clamps the delegate target to the start, cuts off at the exclusive end and reports the lesser of delegate cost and width. Rust represents the dense run arithmetically and enumerates the presence-checked interval into IDs.

The bounded delegate carries constant extra state. The explicit list occupies space proportional to retained IDs and requires a pass across the interval.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:689–719, exec/ranges.rs:709–737,813–850

**Commits** · `f670b99cf`, `ed0f96664`

- IndexSortSortedNumericDocValuesRangeQuery.java L689 (`java/core/src/java/org/apache/lucene/search/IndexSortSortedNumericDocValuesRangeQuery.java#L689`) · M20342, M20343, M20344, M20345

<a id="jsearcher-indri_and_weight"></a>
## Indri and weight

Children use top scoring and unit boost. Both omit absent scorers, return none or the single survivor directly, and construct a boosted composite for multiple survivors. Java requires all children cacheable. Rust also specializes a union of ordinary term legs.

Setup visits the clauses. The number of surviving scorers is leaf-specific and controls the single-scorer shortcut.

**Compared paths** · IndriAndQuery.java:25–34, IndriAndWeight.java:33–73, exec/extended/fusion.rs:87–108, exec/bulk.rs:1665–1682

**Commits** · `b1446c567`, `671e4f439`, `e9bee5e6a`

- IndriAndQuery.java L25 (`java/core/src/java/org/apache/lucene/search/IndriAndQuery.java#L25`) · M20346, M20347
- IndriAndWeight.java L33 (`java/core/src/java/org/apache/lucene/search/IndriAndWeight.java#L33`) · M20352, M20353, M20354

<a id="jsearcher-indri_and_fold"></a>
## Indri and fold

Both scoring and smoothing evaluate a weighted mean over Indri scorers only, with zero on a zero denominator. Rust precomputes the participating indices and boosts, then calls the composite smoothing evaluator for the requested document.

Per-document folding visits the participating subset after setup. Plain term scorers do not contribute to the composite denominator.

**Compared paths** · IndriAndScorer.java:28–69, exec/extended/fusion.rs:10–87

**Commits** · `b1446c567`, `671e4f439`

- IndriAndScorer.java L28 (`java/core/src/java/org/apache/lucene/search/IndriAndScorer.java#L28`) · M20348, M20349, M20350, M20351

<a id="jsearcher-indri_and_explanation"></a>
## Indri and explanation

Java gathers matching sub-explanations and required failures before consulting a scorer and advancing to the document. The Rust Indri query stores an untagged child list and selects its scorer by surviving child count.

The Java required-clause explanation depends on occurrence metadata. Scorer construction alone establishes no equivalence for explanation text or detail trees.

**Compared paths** · IndriAndWeight.java:75–106, extended_query.rs:722–732, exec/extended/fusion.rs:87–108

**Commits** · `b1446c567`, `671e4f439`

- IndriAndWeight.java L75 (`java/core/src/java/org/apache/lucene/search/IndriAndWeight.java#L75`) · M20355

