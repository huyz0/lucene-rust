# Ordinal maps, priority queues and block joins

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oords-ordinal_distinct_count"></a>
## Ordinal distinct count

Constant-time stored distinct-term count converted from the map's signed integer into usize.

Unrepresentable counts yield zero in Rust.

**Compared paths** · global_ords.rs:281–283, OrdinalMap.java:422–424

**Commits** · `baebcd38f`

- global_ords.rs L281 (`crates/lucene-search/src/global_ords.rs#L281`) · M76970

<a id="oords-ordinal_streaming"></a>
## Ordinal streaming

Both merge current dictionary terms with a min heap. Rust can keep the ordered distinct bytes for reuse up to 65536 terms and 65536 total bytes. It stores explicit per-ordinal indices and representatives.

Java uses packed deltas and identity shortcuts. The streaming path still holds mapping arrays.

**Compared paths** · global_ords.rs:294–309, ordinal_map.rs:332–429, OrdinalMap.java:127–176,266–358

**Commits** · `536939dfa`, `baebcd38f`

- global_ords.rs L294 (`crates/lucene-search/src/global_ords.rs#L294`) · M76971, M76972

<a id="oords-ordinal_segment_cursors"></a>
## Ordinal segment cursors

Build one cursor slot per segment in order. An absent dictionary contributes an exhausted cursor. Storage errors convert via the doc-values layer. Setup arrays scale with segment count.

Java obtains terms enums and weights from doc values. Run exclusion is a Rust feature.

**Compared paths** · global_ords.rs:313–338,493–500, OrdinalMap.java:127–155,268–275

**Commits** · `baebcd38f`, `597aa222e`

- global_ords.rs L313 (`crates/lucene-search/src/global_ords.rs#L313`) · M76973, M76978, M76979

<a id="oords-ordinal_overlap_keys"></a>
## Ordinal overlap keys

Use segment ID and field doc-values generation for normal segments. Match omitted run slots in their original order. Each ordinary key searches the saved list from the start.

Cross-view lookup is a Rust extension. Repeated key scans can be quadratic in leaf count.

**Compared paths** · global_ords.rs:368–397, OrdinalMap.java:157–176

**Commits** · `17285d739`, `baebcd38f`

- global_ords.rs L368 (`crates/lucene-search/src/global_ords.rs#L368`) · M76974, M76975

<a id="oords-ordinal_cache_resolution"></a>
## Ordinal cache resolution

Choose the most overlapping kept map under a mutex. Reuse identical order, otherwise remap or merge anew. Retain up to four term-bearing maps per field slot. Over-budget runs retry with normal dictionaries.

Plain and run-skipping slots share the map. Java's base builder has no corresponding overlap cache.

**Compared paths** · global_ords.rs:406–486, ordinal_map.rs:441–506, OrdinalMap.java:157–176,266–335

**Commits** · `17285d739`, `baebcd38f`

- global_ords.rs L406 (`crates/lucene-search/src/global_ords.rs#L406`) · M76976, M76977

<a id="oords-ordinal_empty_and_run_tests"></a>
## Ordinal empty and run tests

Fixtures expect zero values and no segment for empty readers, identity on unchanged input and unmatched positions for extra runs or new segment IDs.

Static test intent. Run markers are specific to Rust.

**Compared paths** · global_ords.rs:507–530, OrdinalMap.java:268–279,334–335,422–424

**Commits** · `baebcd38f`, `8d85cb797`

- global_ords.rs L507 (`crates/lucene-search/src/global_ords.rs#L507`) · M76980, M76981

<a id="oords-java_double_extrema"></a>
## Java double extrema

Two strict comparisons handle ordered doubles. A cold tie helper propagates the first NaN and chooses the appropriate signed zero by bits. Constant time and space.

JDK Math.min and Math.max semantics. Java references are usage sites.

**Compared paths** · java_math.rs:10–62, JoinUtil.java:157–181, TermsWithScoreCollector.java:240–244

**Commits** · `baebcd38f`

- java_math.rs L10 (`crates/lucene-search/src/java_math.rs#L10`) · M77561, M77562, M77563, M77564

<a id="oords-java_double_extrema_tests"></a>
## Java double extrema tests

Asserts NaN handling on either side, signed zero selection in both orders and ordinary extrema.

Static assertions on selected inputs.

**Compared paths** · java_math.rs:69–80, JoinUtil.java:157–181

**Commits** · `baebcd38f`

- java_math.rs L69 (`crates/lucene-search/src/java_math.rs#L69`) · M77565

<a id="oords-heap_storage"></a>
## Heap storage

A one-based optional slot vector starts with the unused slot and grows with occupancy. Root and size are constant time. Present pairs use the supplied ordering.

Java allocates the validated bound at construction and supports prefilling with sentinels.

**Compared paths** · java_priority_queue.rs:20–39,116–118, PriorityQueue.java:79–109,179,217–223,269–272

**Commits** · `b633db614`, `041d4c096`, `4c5e67d72`, `df6ad5a8a`

- java_priority_queue.rs L20 (`crates/lucene-search/src/java_priority_queue.rs#L20`) · M77566, M77567, M77568, M77574

<a id="oords-heap_mutation"></a>
## Heap mutation

Append or reuse a free slot then sift up. Pop moves the last element to the root and sifts down using the smaller child, preferring the left on ties. Logarithmic heap work.

Rust swaps occupied slots while Java shifts references. Growth may reallocate.

**Compared paths** · java_priority_queue.rs:42–50,121–162, PriorityQueue.java:187–194,226–237,304–334

**Commits** · `b633db614`, `041d4c096`

- java_priority_queue.rs L42 (`crates/lucene-search/src/java_priority_queue.rs#L42`) · M77569, M77575, M77576, M77577

<a id="oords-heap_overflow"></a>
## Heap overflow

When full, the public path drops the old root if the newcomer is at least as good. The strict helper requires a strictly better newcomer as Java does. A zero-capacity queue keeps nothing.

Callers select the tie policy. Public insertion discards the dropped value.

**Compared paths** · java_priority_queue.rs:54–103, PriorityQueue.java:203–215, MultiTermQueryConstantScoreBlendedWrapper.java:60–65,104–111

**Commits** · `b633db614`, `ccb9ae7c5`, `847767c22`

- java_priority_queue.rs L54 (`crates/lucene-search/src/java_priority_queue.rs#L54`) · M77570, M77571, M77572

<a id="oords-heap_traversal"></a>
## Heap traversal

Skip slot zero, take the live prefix, unwrap occupied entries in heap order and collect a vector in linear time.

Java exposes a lazy iterator. Rust consumes the queue.

**Compared paths** · java_priority_queue.rs:106–113, PriorityQueue.java:346–364

**Commits** · `ccb9ae7c5`

- java_priority_queue.rs L106 (`crates/lucene-search/src/java_priority_queue.rs#L106`) · M77573

<a id="oords-heap_probe_tests"></a>
## Heap probe tests

The fixture checks empty operations, retaining three largest distinct values, ascending pop order, slot reuse, rejection below threshold and zero capacity.

Static intent. Equal-key overflow is outside this fixture.

**Compared paths** · java_priority_queue.rs:170–198, PriorityQueue.java:203–237

**Commits** · `c03e0ac35`

- java_priority_queue.rs L170 (`crates/lucene-search/src/java_priority_queue.rs#L170`) · M77578

<a id="oords-join_knn_queries"></a>
## Join knn queries

Both typed wrappers take a KNN query and shared parent producer. Each search borrows per-leaf parents and delegates to the diversifying multi-leaf vector search.

Java uses a child-filter query and segment-specific collector manager. Rust receives prepared segment filters.

**Compared paths** · join/knn.rs:43–82, vector_query.rs:3758–3789, DiversifyingChildrenFloatKnnVectorQuery.java:73–178, DiversifyingChildrenByteKnnVectorQuery.java:73–179

**Commits** · `412267c52`

- knn.rs L43 (`crates/lucene-search/src/join/knn.rs#L43`) · M77579, M77580, M77581, M77582

<a id="oords-join_knn_parent_sets"></a>
## Join knn parent sets

Reject mismatched array lengths or document bases before fetching one optional parent bitset per leaf. The wrapper stores one shared reference per returned set.

The caller supplies corresponding leaf views. Equal bases alone do not prove identity.

**Compared paths** · join/knn.rs:87–103, DiversifyingChildrenFloatKnnVectorQuery.java:106–119,160–178, DiversifyingChildrenByteKnnVectorQuery.java:106–120,161–179

**Commits** · `412267c52`

- knn.rs L87 (`crates/lucene-search/src/join/knn.rs#L87`) · M77583

<a id="oords-parent_producer_interface"></a>
## Parent producer interface

A leaf may return no parents or a shared fixed bitmap. Rust also asks implementors for a string identity used by join equality.

Java uses object equality and hashCode and permits other bitset implementations.

**Compared paths** · join/mod.rs:53–59, BitSetProducer.java:23–30, QueryBitSetProducer.java:97–108

**Commits** · `ad27f3605`

- mod.rs L53 (`crates/lucene-search/src/join/mod.rs#L53`) · M77584, M77585

<a id="oords-parent_producer_state"></a>
## Parent producer state

Own the filter query and synchronize an initially empty cache. Query access borrows it. Explicit clear removes all entries and lock acquisition recovers poisoned state.

Java synchronizes a weak-key cache. Rust segment identities persist until clear or producer drop.

**Compared paths** · join/mod.rs:81–106, QueryBitSetProducer.java:36–58,61–88

**Commits** · `ad27f3605`, `150eae781`

- mod.rs L81 (`crates/lucene-search/src/join/mod.rs#L81`) · M77586, M77587, M77588, M77589

<a id="oords-parent_producer_key"></a>
## Parent producer key

Debug prints the wrapped query, and key formats the whole producer. Cost follows rendered query size.

Java compares actual wrapped queries. Rendering and structural equality are separate interfaces.

**Compared paths** · join/mod.rs:110–112,132–134, QueryBitSetProducer.java:91–108

**Commits** · `ad27f3605`

- mod.rs L110 (`crates/lucene-search/src/join/mod.rs#L110`) · M77590, M77592

<a id="oords-parent_producer_lookup"></a>
## Parent producer lookup

Look up a shared optional value by segment name and ID, compute outside the mutex, and insert on a reader-backed miss. A cached absence avoids another search.

Concurrent misses can compute the same value. Leaves without a reader bypass caching.

**Compared paths** · join/mod.rs:116–130, QueryBitSetProducer.java:61–88

**Commits** · `ad27f3605`

- mod.rs L116 (`crates/lucene-search/src/join/mod.rs#L116`) · M77591

<a id="oords-parent_filter_bitset"></a>
## Parent filter bitset

Requires maxDoc and suppresses live checks and query caching. Rewrites point ranges for one leaf, fills all bits directly for match-all, otherwise records bulk matches then sets bounded IDs in a fixed bitmap.

Java rewrites against the top context and selects sparse or dense storage from scorer cost.

**Compared paths** · join/mod.rs:139–177, segment_match.rs:30–85, QueryBitSetProducer.java:70–85, BitSet.java:33–44

**Commits** · `ad27f3605`, `39d12f5ed`, `baebcd38f`

- mod.rs L139 (`crates/lucene-search/src/join/mod.rs#L139`) · M77593

<a id="oords-join_index_validation"></a>
## Join index validation

Skip empty segments. Check parent cardinality and final parent, then compare every child's live state with the closing parent when deletions exist. Stop at the first violation.

Linear block traversal plus bitset scans. Rust also guards short bitmaps.

**Compared paths** · join/mod.rs:184–245, CheckJoinIndex.java:37–89

**Commits** · `ad27f3605`

- mod.rs L184 (`crates/lucene-search/src/join/mod.rs#L184`) · M77594

<a id="oords-join_modes"></a>
## Join modes

Writes the corresponding enum spelling for each of the five join aggregation modes.

Formatting only.

**Compared paths** · join/query.rs:30–39, ScoreMode.java:19–36

**Commits** · `e54b44e37`

- query.rs L30 (`crates/lucene-search/src/join/query.rs#L30`) · M77595

<a id="oords-join_filter_identity"></a>
## Join filter identity

Accept shared object identity immediately and otherwise compare producer keys.

Distinct objects may require full key construction.

**Compared paths** · join/query.rs:44–46, QueryBitSetProducer.java:97–108

**Commits** · `e54b44e37`

- query.rs L44 (`crates/lucene-search/src/join/query.rs#L44`) · M77596

<a id="oords-join_parent_description"></a>
## Join parent description

Owns the child, shared parent producer and mode. All three participate in equality. Rust debug includes the producer key and mode.

Java displays the child in its short string.

**Compared paths** · join/query.rs:61–89, ToParentBlockJoinQuery.java:81–90,629–642

**Commits** · `e54b44e37`

- query.rs L61 (`crates/lucene-search/src/join/query.rs#L61`) · M77597, M77598, M77599

<a id="oords-join_child_description"></a>
## Join child description

Owns the parent clause and shared parent producer. Compares both and displays their descriptions.

Java short rendering displays the parent query.

**Compared paths** · join/query.rs:103–125, ToChildBlockJoinQuery.java:63–70,322–332

**Commits** · `e54b44e37`

- query.rs L103 (`crates/lucene-search/src/join/query.rs#L103`) · M77600, M77601, M77602

<a id="oords-join_single_parent_description"></a>
## Join single parent description

Store a global parent ID with a shared parent producer and owned child. Compare all three and include them in debug output.

Identity depends on the producer key.

**Compared paths** · join/query.rs:140–168, ParentChildrenBlockJoinQuery.java:53–86

**Commits** · `e54b44e37`

- query.rs L140 (`crates/lucene-search/src/join/query.rs#L140`) · M77603, M77604, M77605

<a id="oords-join_combination_operator"></a>
## Join combination operator

Combine two float scores by sum or an operator accepting parent then child. Names expose the default sum or the supplied identifier.

Java compares operator objects. Rust names are supplied by the caller.

**Compared paths** · join/query.rs:186–198, ParentsChildrenBlockJoinQuery.java:71–100,435–440,480–485

**Commits** · `e54b44e37`

- query.rs L186 (`crates/lucene-search/src/join/query.rs#L186`) · M77606, M77607

<a id="oords-join_multi_parent_description"></a>
## Join multi parent description

Reject nonpositive limits, bind both clauses with the parent selector and default sum, and allow a replacement combiner. Debug and equality include selector, both clauses, limit and combiner name.

Java's rewrite constructs a default-combiner query when a child changes. This group covers descriptors.

**Compared paths** · join/query.rs:228–276, ParentsChildrenBlockJoinQuery.java:71–100,455–485

**Commits** · `e54b44e37`

- query.rs L228 (`crates/lucene-search/src/join/query.rs#L228`) · M77608, M77609, M77610, M77611

<a id="oords-query_join_float_tests"></a>
## Query join float tests

Fixture checks NaN, signed zero and both ordinary argument orders for float extrema. It distinguishes positive from negative double zero for the score sentinel.

Test intent only. Lucene 10.6 accumulates totals in double.

**Compared paths** · join/query_time/tests.rs:10–22, JoinUtil.java:157–181, TermsWithScoreCollector.java:135–141,240–244

**Commits** · `cf85e49ba`, `8f84e60f4`

- tests.rs L10 (`crates/lucene-search/src/join/query_time/tests.rs#L10`) · M77613

<a id="oords-query_join_seeking_tests"></a>
## Query join seeking tests

Helper copies UTF-8 fixtures into shared terms. Cases exercise one-shot seek, catching up linearly, matches at intermediate and final terms, misses and exhaustion.

Also probes direct empty input. Java constructor expects a nonempty terms array.

**Compared paths** · join/query_time/tests.rs:5–7,27–63, SeekingTermSetTermsEnum.java:43–100

**Commits** · `5c90b6bee`, `cf85e49ba`

- tests.rs L5 (`crates/lucene-search/src/join/query_time/tests.rs#L5`) · M77612, M77614

<a id="oords-query_join_numeric_encoding_tests"></a>
## Query join numeric encoding tests

Checks sortable signed integer bytes, float and double widths, canonical NaNs, numeric display and unsigned hexadecimal rendering.

Only selected examples. Finite float byte ordering is not established by width alone.

**Compared paths** · join/query_time/tests.rs:66–97, JoinUtil.java:321–400, PointInSetIncludingScoreQuery.java:60–67

**Commits** · `5c90b6bee`, `cf85e49ba`

- tests.rs L66 (`crates/lucene-search/src/join/query_time/tests.rs#L66`) · M77615

<a id="oords-query_join_scored_stream_tests"></a>
## Query join scored stream tests

Checks a valid two-point scored stream, display and clone equality, then invalid width, wrong packed length, duplicates and descending order.

Constructor checks only, no scoring path.

**Compared paths** · join/query_time/tests.rs:100–138, PointInSetIncludingScoreQuery.java:95–137,340–375

**Commits** · `5c90b6bee`, `cf85e49ba`

- tests.rs L100 (`crates/lucene-search/src/join/query_time/tests.rs#L100`) · M77616

<a id="oords-query_join_lazy_blocks_tests"></a>
## Query join lazy blocks tests

Fixture allocates the outer block table, writes one score and expects only its block to be populated, with fill preserved for neighbors. Checks empty and past-end block access.

Generic Rust helper uses a float infinity fixture. Java stores double scores and integer occurrence blocks.

**Compared paths** · join/query_time/tests.rs:141–156, GlobalOrdinalsWithScoreCollector.java:297–373

**Commits** · `5c90b6bee`, `cf85e49ba`

- tests.rs L141 (`crates/lucene-search/src/join/query_time/tests.rs#L141`) · M77617

<a id="oords-query_join_pending_tests"></a>
## Query join pending tests

A simulated lookup and ID cache checks stable per-term document order through two sorted drains, lookup reuse, segment reset, missing ordinals and reaching the drain threshold.

Rust-specific batching. The test pushes pairs individually and does not bound a whole document's fanout.

**Compared paths** · join/query_time/tests.rs:159–224, join/query_time.rs:280–329, TermsWithScoreCollector.java:113–155,218–249

**Commits** · `faebd37bb`, `e36f1e0b8`, `cf85e49ba`

- tests.rs L159 (`crates/lucene-search/src/join/query_time/tests.rs#L159`) · M77618, M77619

<a id="oords-query_join_numeric_scores_tests"></a>
## Query join numeric scores tests

Asserts first-score initialization preserves negative zero for total and average. Further cases check each aggregation mode and ascending output for distinct signed keys.

In-memory aggregation only. Java uses a double ScoreCell and a separate occurrence map.

**Compared paths** · join/query_time/tests.rs:227–241,345–363, JoinUtil.java:151–225,612–614

**Commits** · `cf85e49ba`, `8f84e60f4`

- tests.rs L227 (`crates/lucene-search/src/join/query_time/tests.rs#L227`) · M77620, M77624

<a id="oords-query_join_ordinal_score_tests"></a>
## Query join ordinal score tests

Manually populated score, count and membership test three occurrences against inclusive bounds, missing and invalid ordinals, average, unscored and maximum results, then disabled bounds.

Direct fixture, no reader or collector lifecycle.

**Compared paths** · join/query_time/tests.rs:244–273, GlobalOrdinalsWithScoreCollector.java:67–81,214–228,282–284

**Commits** · `cf85e49ba`, `765f4159c`

- tests.rs L244 (`crates/lucene-search/src/join/query_time/tests.rs#L244`) · M77621

<a id="oords-query_join_ordinal_lookup_tests"></a>
## Query join ordinal lookup tests

Asserts identity without a map, mapped lookup, rejection of out-of-range indices, bounded bit operations and no segment map for a missing map.

Rust explicitly tests negative and oversized arguments.

**Compared paths** · join/query_time/tests.rs:276–287, GlobalOrdinalsWithScoreCollector.java:88–96,115–123,144–153

**Commits** · `5c90b6bee`, `cf85e49ba`

- tests.rs L276 (`crates/lucene-search/src/join/query_time/tests.rs#L276`) · M77622

<a id="oords-query_join_term_score_tests"></a>
## Query join term score tests

Checks single-valued positive-zero restart, extrema and mean, and multi-valued modes with term insertion order differing from lexical order. Ordinal permutation keeps scores aligned.

Direct unscored collector calls also exercise branches that ordinary factories bypass.

**Compared paths** · join/query_time/tests.rs:290–342, TermsWithScoreCollector.java:113–199,218–280

**Commits** · `cf85e49ba`, `8f84e60f4`

- tests.rs L290 (`crates/lucene-search/src/join/query_time/tests.rs#L290`) · M77623

<a id="oords-query_join_description_tests"></a>
## Query join description tests

Fixtures compare copied sets, distinct term arrays, changed scores and equivalent bitmaps, inspect debug prefixes and check score-free conversion of both families.

Java's reader-context identity is not exercised by these directly constructed Rust objects.

**Compared paths** · join/query_time/tests.rs:366–439, TermsQuery.java:103–123, TermsIncludingScoreQuery.java:93–115, GlobalOrdinalsQuery.java:106–132, GlobalOrdinalsWithScoreQuery.java:125–158

**Commits** · `cf85e49ba`, `765f4159c`

- tests.rs L366 (`crates/lucene-search/src/join/query_time/tests.rs#L366`) · M77625

<a id="oords-query_join_precision_tests"></a>
## Query join precision tests

Checks a cancellation sequence in opposite orders and compares older float accumulation and division to the 10.6 double path with a final float cast.

Version-specific assertions. The chosen cancellation example does not establish general associativity.

**Compared paths** · join/query_time/tests.rs:444–496, join/query_time.rs:111–139,1149–1200, JoinUtil.java:183–225,612–614

**Commits** · `8f84e60f4`, `765f4159c`

- tests.rs L444 (`crates/lucene-search/src/join/query_time/tests.rs#L444`) · M77626, M77627, M77628

