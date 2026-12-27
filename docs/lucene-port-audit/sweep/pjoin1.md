# Join selectors and vector collectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin1-base_ordinal_score"></a>
## Base ordinal score

The Java scorer stores per-leaf values and approximation, reads a confirmed score times boost and reports an infinite upper bound. Rust resolves the score through direct or mapped ordinal confirmation with the boost applied to the result.

Score and bound contract only. Does not price the eager translation of global score arrays.

**Compared paths** · BaseGlobalOrdinalScorer.java:33–48 vs exec/query_join.rs:368–437,495–500

**Commits** · `5c90b6bee`, `107b42380`

- BaseGlobalOrdinalScorer.java L33 (`java/join/src/java/org/apache/lucene/search/join/BaseGlobalOrdinalScorer.java#L33`) · M29292, M29293, M29294

<a id="pjoin1-base_ordinal_cursor"></a>
## Base ordinal cursor

Java exposes doc ID from the approximation and converts the subclass two-phase iterator to an exact iterator. Rust walks the target approximation exactly and checks ordinal membership, with batching available for constant-score candidates.

Candidate iteration presumes a prepared target scorer on a compatible reader.

**Compared paths** · BaseGlobalOrdinalScorer.java:50–65 vs exec/query_join.rs:472–542

**Commits** · `5c90b6bee`, `107b42380`

- BaseGlobalOrdinalScorer.java L50 (`java/join/src/java/org/apache/lucene/search/join/BaseGlobalOrdinalScorer.java#L50`) · M29295, M29296, M29297, M29298

<a id="pjoin1-parent_mask_api"></a>
## Parent mask api

The producer accepts one leaf and can report no matching parents. Rust returns a shared fixed bitset or None and provides an additional producer key method.

Interface only. Cache lifetime and construction costs depend on the implementation.

**Compared paths** · BitSetProducer.java:30 vs join/mod.rs:49–60

**Commits** · `e54b44e37`

- BitSetProducer.java L30 (`java/join/src/java/org/apache/lucene/search/join/BitSetProducer.java#L30`) · M29299

<a id="pjoin1-block_selector_existence"></a>
## Block selector existence

Java presents a Bits view with the original length, testing filtered children between the prior and current parent until any has a value. Rust derives presence alongside selection by folding filtered child documents in that interval.

No independent Bits view in the Rust sort helper. The fold can inspect the full sibling range.

**Compared paths** · BlockJoinSelector.java:38–89 vs join/sort.rs:58–70,350–411

**Commits** · `e54b44e37`, `9f565b464`

- BlockJoinSelector.java L38 (`java/join/src/java/org/apache/lucene/search/join/BlockJoinSelector.java#L38`) · M29300, M29301, M29302, M29303

<a id="pjoin1-block_selector_ordinals"></a>
## Block selector ordinals

Java reduces sorted sets with a MIN or MAX selector then delegates to ToParentDocValues using an unconsumed cursor and a zero-cost child bit iterator. Rust opens fresh singleton or multi ordinal readers, chooses the child extremum and combines it with child missing order.

Restriction to sorted and sorted-set fields. Rust uses a child mask directly and can buffer a whole child ordinal list.

**Compared paths** · BlockJoinSelector.java:97–139 vs join/sort.rs:226–264,315–335,448–469,625–681

**Commits** · `e54b44e37`, `9f565b464`

- BlockJoinSelector.java L97 (`java/join/src/java/org/apache/lucene/search/join/BlockJoinSelector.java#L97`) · M29304, M29305, M29306

<a id="pjoin1-block_selector_numeric"></a>
## Block selector numeric

Sorted numeric selection interprets values as longs and passes one extremum per matching child to parent selection. Rust chooses the first or last decoded value and folds child missing values according to sort configuration when at least one child has a value.

Java checks an already-consumed cursor. Rust constructs a column for this comparator and uses reusable value storage.

**Compared paths** · BlockJoinSelector.java:146–201 vs join/sort.rs:226–264,350–411,568–614

**Commits** · `e54b44e37`, `9f565b464`

- BlockJoinSelector.java L146 (`java/join/src/java/org/apache/lucene/search/join/BlockJoinSelector.java#L146`) · M29307, M29308, M29309

<a id="pjoin1-check_join_boundaries"></a>
## Check join boundaries

Both skip empty leaves, require a parent and a terminal parent, and reject any block whose child live state differs from its parent. With deletions the child walk covers each block once. Rust also checks supplied bit lengths and counts parent bits.

Requires a producer for all parent boundaries including deleted parents. This is an explicit validation operation.

**Compared paths** · CheckJoinIndex.java:30–89 vs join/mod.rs:179–245

**Commits** · `e54b44e37`, `150eae781`

- CheckJoinIndex.java L30 (`java/join/src/java/org/apache/lucene/search/join/CheckJoinIndex.java#L30`) · M29310, M29311

<a id="pjoin1-child_knn_factories"></a>
## Child knn factories

Java constructs byte or float searches with an explicit or default strategy, a child query and parent producer. Rust wraps a typed vector query and shared parent producer and takes child filter bits from the parallel vector inputs.

Filtering and segment alignment are caller responsibilities in the Rust direct API.

**Compared paths** · DiversifyingChildrenByteKnnVectorQuery.java:73–103 and DiversifyingChildrenFloatKnnVectorQuery.java:73–103 vs join/knn.rs:25–106,vector_query.rs:545–606,3758–3786

**Commits** · `412267c52`

- DiversifyingChildrenByteKnnVectorQuery.java L73 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenByteKnnVectorQuery.java#L73`) · M29312, M29313
- DiversifyingChildrenFloatKnnVectorQuery.java L73 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenFloatKnnVectorQuery.java#L73`) · M29320, M29321

<a id="pjoin1-child_knn_exact_queue"></a>
## Child knn exact queue

Both exact searches retain at most min(k, cost) parent winners, starting with negative-infinity sentinels and replacing the worst on strict improvement. The final drain rejects sentinels and yields ranked results. Rust iterates accepted vector ordinals in document order.

Valid complete child blocks assumed. Java also checks timeout per group and returns a hit-count relation. The Rust direct helper returns ranked triples.

**Compared paths** · DiversifyingChildrenByteKnnVectorQuery.java:105–158 and DiversifyingChildrenFloatKnnVectorQuery.java:105–157 vs vector_query.rs:3547–3609,3670–3736

**Commits** · `412267c52`, `db6423472`

- DiversifyingChildrenByteKnnVectorQuery.java L105 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenByteKnnVectorQuery.java#L105`) · M29314
- DiversifyingChildrenFloatKnnVectorQuery.java L105 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenFloatKnnVectorQuery.java#L105`) · M29322

<a id="pjoin1-child_knn_approximate"></a>
## Child knn approximate

Java asks the manager for a parent-aware collector and delegates nearest-vector search when available. Rust chooses the appropriate document translation for graph hits, retains an early-termination indicator and can fall back to exact filtered search.

Field encoding and the caller’s search strategy determine the vector implementation. No recall estimate.

**Compared paths** · DiversifyingChildrenByteKnnVectorQuery.java:160–180 and DiversifyingChildrenFloatKnnVectorQuery.java:159–179 vs vector_query.rs:3641–3736

**Commits** · `412267c52`

- DiversifyingChildrenByteKnnVectorQuery.java L160 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenByteKnnVectorQuery.java#L160`) · M29315, M29316
- DiversifyingChildrenFloatKnnVectorQuery.java L159 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenFloatKnnVectorQuery.java#L159`) · M29323, M29324

<a id="pjoin1-child_knn_identity"></a>
## Child knn identity

Java describes the field, target prefix, count and filter and extends inherited equality and hashing with query parameters and parents. The Rust entry points use directly executed typed wrappers with Clone and Debug.

No matching structural equality or hash API for these Rust wrappers. No inference about unrelated query cache keys.

**Compared paths** · DiversifyingChildrenByteKnnVectorQuery.java:182–211 and DiversifyingChildrenFloatKnnVectorQuery.java:181–210 vs join/knn.rs:25–45,64–68

**Commits** · `412267c52`

- DiversifyingChildrenByteKnnVectorQuery.java L182 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenByteKnnVectorQuery.java#L182`) · M29317, M29318, M29319
- DiversifyingChildrenFloatKnnVectorQuery.java L181 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenFloatKnnVectorQuery.java#L181`) · M29325, M29326, M29327

<a id="pjoin1-child_knn_exact_group"></a>
## Child knn exact group

Java advances to the first accepted child, finds its parent, then scores accepted children through the group boundary and remembers the first best doc. Rust maps each accepted ordinal to a doc and checks its next parent, offering the previous winner on a group change and flushing the last.

Per-group versus per-child boundary lookup. Assumes each candidate precedes a real terminal parent.

**Compared paths** · DiversifyingChildrenFloatKnnVectorQuery.java:221–258 vs vector_query.rs:3577–3602

**Commits** · `412267c52`, `db6423472`

- DiversifyingChildrenFloatKnnVectorQuery.java L221 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingChildrenFloatKnnVectorQuery.java#L221`) · M29328, M29329, M29330, M29331

<a id="pjoin1-child_knn_collector_init"></a>
## Child knn collector init

Constructors combine K, visit limit and parent mask with a per-parent heap. Java passes strategy through to the base collector. Rust passes search options to the graph and retains a document translation closure with the collector.

Construction and strategy placement only. No guarantee of K reachable parents.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:45–62 vs vector_query.rs:3443–3472,3641–3662

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L45 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L45`) · M29332, M29333

<a id="pjoin1-child_knn_collect"></a>
## Child knn collect

For each candidate the collector finds its enclosing parent and offers the child to the heap. The competitive similarity is negative infinity until K distinct parents are present and then equals the worst retained score. Rust tracks visited count separately and defers translation errors to drain.

Java exposes count and diagnostic text directly. Distinguish parent count from vector visits.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:76–91,112–115 vs vector_query.rs:3493–3536

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L76 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L76`) · M29334, M29335, M29336, M29338

<a id="pjoin1-child_knn_topdocs"></a>
## Child knn topdocs

Collectors drain the worst remaining child into reverse result order for O(h log h) work and h output slots. Rust consumes the collector and preserves the ordinal alongside the doc and score.

Java reports visited count and termination relation in TopDocs. Rust separately returns an early flag to its search driver.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:93–110 vs vector_query.rs:3474–3490,3641–3662

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L93 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L93`) · M29337

<a id="pjoin1-child_heap_shape"></a>
## Child heap shape

Both use a one-based heap and parent-to-slot map with constant-time size and root access. Java validates requested capacity and sizes the heap initially. Rust caps the initial node array at 2^20 slots and can extend it for later insertions.

Root access requires a nonempty heap. Storage includes the separate parent map.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:136–156,233–235 vs vector_query.rs:3317–3352

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L136 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L136`) · M29339, M29340, M29341, M29347

<a id="pjoin1-child_heap_replacement"></a>
## Child heap replacement

A known parent is updated only on strictly higher similarity. New parents append if space remains or compete against the root by score and child ID. Eviction removes the outgoing parent key and restores ordering.

O(log K) accepted replacement with expected constant-time map lookups. Equal scores within a parent keep its current representative.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:158–213,226–230 vs vector_query.rs:3354–3391

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L158 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L158`) · M29342, M29343, M29344, M29346

<a id="pjoin1-child_heap_sift"></a>
## Child heap sift

Heap order compares float scores and favors a smaller child ID at equal score. Upward and downward sifts move nodes and update parent slots on the traversed path in logarithmic time.

Map coherence is required while collection remains open.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:237–271,298–306 vs vector_query.rs:3309–3315,3393–3433

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L237 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L237`) · M29348, M29349, M29351

<a id="pjoin1-child_heap_drain"></a>
## Child heap drain

During final extraction both shrink the heap, move the final node to the root when needed and sift without maintaining parent lookups. Rust reuses the downward routine with its cache flag disabled.

Destructive drain only. Java marks the heap closed and Rust consumes its owner.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:215–224,273–291 vs vector_query.rs:3407–3441,3475–3490

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollector.java L215 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollector.java#L215`) · M29345, M29350

<a id="pjoin1-child_knn_manager"></a>
## Child knn manager

Java advertises optimistic collection, mapping a parentless leaf to no collector and otherwise using the requested override or original K. Rust loads the masks for aligned leaves and passes parent state into the multi-segment planning and rerun path.

Planner and collector creation are separate in Rust. This comparison does not establish an identical number of graph visits.

**Compared paths** · DiversifyingNearestChildrenKnnCollectorManager.java:45–84 vs join/knn.rs:48–106,vector_query.rs:2413–2457,2521–2526,2577–2604,3680–3688

**Commits** · `412267c52`

- DiversifyingNearestChildrenKnnCollectorManager.java L45 (`java/join/src/java/org/apache/lucene/search/join/DiversifyingNearestChildrenKnnCollectorManager.java#L45`) · M29352, M29353, M29354, M29355

<a id="pjoin1-join_terms_bind"></a>
## Join terms bind

Java binds a field-specific function returning a sorted or sorted-set iterator each time the leaf changes. Rust opens the corresponding single or multi column when switching leaf and initializes the per-segment ordinal bookkeeping.

Binding costs include local state sized from the dictionary. No target-side lookup covered.

**Compared paths** · DocValuesTermsCollector.java:31–52 vs join/query_time.rs:398–413,624–640

**Commits** · `5c90b6bee`, `e36f1e0b8`

- DocValuesTermsCollector.java L31 (`java/join/src/java/org/apache/lucene/search/join/DocValuesTermsCollector.java#L31`) · M29356, M29357, M29358, M29359, M29360

<a id="pjoin1-join_terms_modes"></a>
## Join terms modes

The factory separates unscored collection from average and other scored modes and exposes terms and aligned scores. Rust tracks unseen ordinals with a bitset in None mode and groups buffered ordinal-score pairs before resolving terms in scored modes.

The bitset depends on dictionary size. The scored drain threshold is checked after the current document and can include all of its values.

**Compared paths** · GenericTermsCollector.java:34–52 vs join/query_time.rs:373–375,398–456,580–616,642–710,954–1002

**Commits** · `5c90b6bee`, `e36f1e0b8`, `8f84e60f4`

- GenericTermsCollector.java L34 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L34`) · M29361, M29362, M29363

<a id="pjoin1-join_terms_verbose_motion"></a>
## Join terms verbose motion

The Java diagnostic wrapper delegates docID and logs the results of advancing by one, by target, or exactly to a document. Rust collectors use the underlying iterator methods and exact document probes directly.

No corresponding verbose join decorator identified. The diagnostic wrapper is separate from mode selection.

**Compared paths** · GenericTermsCollector.java:54–114 vs reader/mod.rs:83–110,573,645–655 and join/query_time.rs:415–432,642–665

**Commits** · `5c90b6bee`, `e36f1e0b8`

- GenericTermsCollector.java L54 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L54`) · M29364, M29365, M29366, M29367, M29368

<a id="pjoin1-join_terms_verbose_values"></a>
## Join terms verbose values

The diagnostic sorted-set view delegates cost, next ordinal and per-document count. Rust exposes those operations through the reader traits and iterates ordinals after successful document positioning.

These accessors describe cursor state. They do not determine the caller’s dictionary storage or aggregate score semantics.

**Compared paths** · GenericTermsCollector.java:86–99 vs reader/mod.rs:83–110,645–655 and join/query_time.rs:415–432,642–665

**Commits** · `5c90b6bee`, `e36f1e0b8`

- GenericTermsCollector.java L86 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L86`) · M29369, M29370, M29371

