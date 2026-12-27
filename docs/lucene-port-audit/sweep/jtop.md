# Java top hits and term queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jtop-jtop_sorted_descriptor"></a>
## Jtop sorted descriptor

Default selector is MIN. Java constructor and identity extend the base sort with the selector and render reverse, missing marker and selector. Rust exposes these as typed descriptors, defaulting to missing first for string searches. Segment metadata separately represents unset, first and last.

Constant descriptor fields plus owned field name. Java setter accepts only two sentinel objects. Rust search keys encode missing as an integer.

**Compared paths** · SortedSetSortField.java:56–81,138–184 ↔ top_field.rs:479–498,804–817, lucene-index/src/segment_info.rs:335–370,1292–1315

**Commits** · `b658a5c64`, `b50ad70cb`, `074781688`

- SortedSetSortField.java L56 (`java/core/src/java/org/apache/lucene/search/SortedSetSortField.java#L56`) · M21499, M21500, M21501, M21507, M21508, M21509, M21510, M21511

<a id="jtop-jtop_sorted_codec"></a>
## Jtop sorted codec

Provider reads and writes field, reverse integer, selector ordinal and missing marker. Ordinals 0–3 select min, max, middle-min or middle-max. Marker 1 or 2 selects first or last, otherwise unset. Rust rejects unknown selectors.

Linear field-name I/O plus fixed-width metadata. Malformed negative selectors can differ in error type.

**Compared paths** · SortedSetSortField.java:90–135 ↔ lucene-index/src/segment_info.rs:979–990,1014–1032,1137–1158,1202–1214

**Commits** · `eb76a889c`, `074781688`

- SortedSetSortField.java L90 (`java/core/src/java/org/apache/lucene/search/SortedSetSortField.java#L90`) · M21502, M21503, M21504, M21505, M21506

<a id="jtop-jtop_sorted_comparator"></a>
## Jtop sorted comparator

Both reduce a sorted set to one ordinal before comparison or index sorting. Rust maps singleton columns directly and reads multi-valued ranges into a reusable vector before selecting first, last or a middle ordinal. The search comparator can suppress pruning.

Storage for uncached multi-valued reads follows maximum row width. Cached ordinals and singleton columns use other paths.

**Compared paths** · SortedSetSortField.java:186–206, SortedSetSelector.java:115–162 ↔ top_field.rs:489–498,1210–1236,2980–2996,3608–3633, lucene-index/src/index_sorter.rs:54–72

**Commits** · `b50ad70cb`, `ba8be87ee`

- SortedSetSortField.java L186 (`java/core/src/java/org/apache/lucene/search/SortedSetSortField.java#L186`) · M21512, M21513, M21514, M21515

<a id="jtop-jtop_synonym_builder"></a>
## Jtop synonym builder

Both accept one field, require boost in (0,1], reject NaN, enforce a clause limit and stable-sort terms by bytes while retaining duplicates. Rust takes term bytes paired with boosts under one field and applies a fixed cap.

O(T log T) comparison bound with O(T) term storage, plus bytes. Java convenience overload supplies unit boost.

**Compared paths** · SynonymQuery.java:67–118 ↔ extended_query.rs:345–376

**Commits** · `b1446c567`

- SynonymQuery.java L67 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L67`) · M21516, M21517, M21518, M21519, M21520, M21521

<a id="jtop-jtop_synonym_identity"></a>
## Jtop synonym identity

Java exposes field and terms, shows nonunit boosts and uses field plus term-and-boost array for equality and hashing. Rust exposes the pairs, derives equality and hashes bytes and weight bits structurally.

Linear term traversal and bytes. Rust debug presentation and Java query rendering are separate.

**Compared paths** · SynonymQuery.java:121–158 ↔ extended_query.rs:345–376, query/partial.rs:105–111

**Commits** · `b1446c567`, `3f59e1f06`

- SynonymQuery.java L121 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L121`) · M21522, M21523, M21524, M21525, M21526

<a id="jtop-jtop_synonym_rewrite"></a>
## Jtop synonym rewrite

Java rewrites zero synonyms to an empty Boolean and one unit alternative to a TermQuery. Without scores Java builds a SHOULD disjunction. Rust handles zero at scorer construction and routes unscored or singleton-unit cases through a SHOULD Boolean.

Scorer equivalence on trivial cases does not imply identical pre-search query structures. Clause setup follows term count.

**Compared paths** · SynonymQuery.java:160–170,182–197 ↔ exec/extended.rs:1133–1153

**Commits** · `b1446c567`

- SynonymQuery.java L160 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L160`) · M21527, M21529

<a id="jtop-jtop_synonym_visit"></a>
## Jtop synonym visit

Both guard by accepted field and build a batch of named terms. Java gets a SHOULD subvisitor, while the Rust synonym branch calls consume_terms on the incoming visitor.

O(T) term construction plus byte copies. Default subvisitor behavior and visitor-specific overrides must be distinguished.

**Compared paths** · SynonymQuery.java:172–180 ↔ query_visitor.rs:172–198,263–274,514–523

**Commits** · `2e0ed42ae`, `01ac19e45`

- SynonymQuery.java L172 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L172`) · M21528

<a id="jtop-jtop_synonym_stats"></a>
## Jtop synonym stats

Both use maximum document frequency and the sum of positive members' total term frequencies to build one pseudo-term for similarity. Rust looks up prepared reader statistics with a local fallback and returns absent when no term contributes.

One lookup per term. Reader context determines the statistics scope.

**Compared paths** · SynonymQuery.java:205–233 ↔ exec/extended.rs:51–81,1154–1180

**Commits** · `b1446c567`, `847767c22`

- SynonymQuery.java L205 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L205`) · M21530

<a id="jtop-jtop_synonym_matches"></a>
## Jtop synonym matches

Per-field disjunction of member term matches with the synonym as the source query. Rust clones the term bytes into a list and passes it to the term-set match helper.

Setup scales with alternatives. Positions and offsets depend on the index.

**Compared paths** · SynonymQuery.java:235–245 ↔ matches.rs:994–1028,1123–1128

**Commits** · `4f0de322b`

- SynonymQuery.java L235 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L235`) · M21531

<a id="jtop-jtop_synonym_explain"></a>
## Jtop synonym explain

Java advances one scorer to the target and explains frequency and norm, defaulting norm to one. Rust explicitly explains an unscored Boolean disjunction or uses the generic scored extended resolver and locates the requested document.

The generic resolver collects matching doc-score pairs. Explanation detail differs from a frequency tree.

**Compared paths** · SynonymQuery.java:247–282 ↔ explain.rs:634–676, exec/extended.rs:2772–2822

**Commits** · `b1446c567`, `fc18e364b`

- SynonymQuery.java L247 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L247`) · M21532

<a id="jtop-jtop_synonym_supply"></a>
## Jtop synonym supply

Java initializes term states lazily for cost or scorer creation, sums iterator costs, selects impacts for TopScores and specializes zero, one or several present postings. Rust builds present members with weights and costs, creates FreqSumScorer and enables windows or impacts where applicable. Java allows caching and Rust uses policy gates.

O(T) member state. The Java empty scorer and Rust absent result are distinct representations.

**Compared paths** · SynonymQuery.java:284–406 ↔ exec/extended.rs:90–114,1181–1205,1526–1561,1787–1789, exec/cache.rs:590–623

**Commits** · `b1446c567`, `f272cb854`, `ed0f96664`

- SynonymQuery.java L284 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L284`) · M21533, M21534, M21535, M21536, M21537

<a id="jtop-jtop_synonym_levels"></a>
## Jtop synonym levels

Java takes levels from the member with the earliest level-zero end and locates the first covering level per participating member. Rust takes the minimum shallow boundary and checks level zero then one, caching the requested bound with member boundary keys.

O(T) boundary checks. Missing coverage uses a conservative fallback. A level collection is not exposed as a standalone Java-style object.

**Compared paths** · SynonymQuery.java:410–454,455–478,580–589 ↔ exec/extended.rs:1586–1625,1658–1676

**Commits** · `f272cb854`

- SynonymQuery.java L410 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L410`) · M21538, M21541, M21542, M21543, M21544, M21547

<a id="jtop-jtop_synonym_merge"></a>
## Jtop synonym merge

Both apply ceiling to boosted frequencies and merge frequency deltas by ascending unsigned norm, clamping at signed int maximum and discarding nonincreasing bounds. Java maintains a heap with exhausted members last. Rust stores current indices and previous frequencies and scans lists at each distinct norm.

For T lists, P entries and U norm groups, Java uses O(P log T) heap work and Rust O(TU) scans plus preparation. Single-list paths bypass the merge.

**Compared paths** · SynonymQuery.java:422–437,480–576 ↔ exec/extended.rs:1213–1251,1627–1693

**Commits** · `f272cb854`

- SynonymQuery.java L422 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L422`) · M21539, M21540, M21545, M21546

<a id="jtop-jtop_synonym_score"></a>
## Jtop synonym score

Java and Rust track a disjunction cursor and sum boost times frequency for members on the current doc before scoring once with the norm. Rust unrolls a pair and can use dense BM25 norm bytes and a cached score table.

Per-doc frequency work follows matching members plus disjunction scheduling. Batch scoring has a separate dispatch.

**Compared paths** · SynonymQuery.java:600–640,662–670 ↔ exec/extended.rs:1526–1543,1712–1775,1790–1799

**Commits** · `b1446c567`, `f272cb854`

- SynonymQuery.java L600 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L600`) · M21548, M21549, M21550, M21551, M21552, M21556, M21557

<a id="jtop-jtop_synonym_bounds"></a>
## Jtop synonym bounds

Java delegates maximum and shallow moves to a cache and forwards the competitive floor to its impact iterator. Rust records the floor and advances past finite windows whose bound is strictly smaller, using a global maximum when local coverage is unavailable.

Specific to impact-enabled scoring. Bound recomputation depends on member blocks.

**Compared paths** · SynonymQuery.java:642–655 ↔ exec/extended.rs:1695–1712,1777–1786,1801–1808

**Commits** · `f272cb854`

- SynonymQuery.java L642 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L642`) · M21553, M21554, M21555

<a id="jtop-jtop_synonym_single"></a>
## Jtop synonym single

Java wraps a lone discounted term, scores the weighted frequency with a norm and forwards bounds to the underlying term. Rust uses the weighted member machinery and a single-list bound shortcut, with boost validation at construction.

O(1) member work for one posting. Conservative bounds can differ when boosts discount frequencies.

**Compared paths** · SynonymQuery.java:679–718 ↔ extended_query.rs:354–370, exec/extended.rs:1181–1205,1631–1641,1682–1688,1712–1808

**Commits** · `b1446c567`, `f272cb854`

- SynonymQuery.java L679 (`java/core/src/java/org/apache/lucene/search/SynonymQuery.java#L679`) · M21558, M21559, M21560, M21561, M21562, M21563

<a id="jtop-jtop_task_invoke"></a>
## Jtop task invoke

Java wraps executor rejection with inline execution, delegates N−1 opportunities and lets the caller claim tasks via an atomic index. Rust uses an indexed result slot per task and caller execution of the first task inside a Rayon scope, with separate sequential selection.

O(N) slots and ordered results. No injected executor or corresponding description in this helper.

**Compared paths** · TaskExecutor.java:55–118,139–142 ↔ slices.rs:16–29,172–222

**Commits** · `7a3d917f3`, `774c47c43`, `45f1c3c00`

- TaskExecutor.java L55 (`java/core/src/java/org/apache/lucene/search/TaskExecutor.java#L55`) · M21564, M21565, M21567

<a id="jtop-jtop_task_join"></a>
## Jtop task join

Java starts or cancels each task once by CAS, cancels unstarted siblings on failure, joins futures and accumulates suppressed exceptions. Rust scopes parallel invocations and waits for spawned tasks before consuming results. Errors returned as values occupy slots like successes.

Neither interrupts running tasks on sibling failure. Rust panic propagation differs from ordered aggregation of checked exceptions.

**Compared paths** · TaskExecutor.java:120–137,144–200 ↔ slices.rs:179–222

**Commits** · `7a3d917f3`, `774c47c43`, `77f7a8545`

- TaskExecutor.java L120 (`java/core/src/java/org/apache/lucene/search/TaskExecutor.java#L120`) · M21566, M21568, M21569, M21570, M21571, M21572, M21573

<a id="jtop-jtop_collect_builder"></a>
## Jtop collect builder

Java supplies generic builder and finish hooks plus clause insertion with optional term states. Rust dispatches rewrite variants over an ordered map of bytes and summed statistics, then constructs the selected query form.

Builder state follows retained terms. Constant-score and doc-values branches leave this Boolean expansion path.

**Compared paths** · TermCollectingRewrite.java:33–45 ↔ exec/extended.rs:2574–2644

**Commits** · `b1446c567`

- TermCollectingRewrite.java L33 (`java/core/src/java/org/apache/lucene/search/TermCollectingRewrite.java#L33`) · M21574, M21575, M21576, M21577

<a id="jtop-jtop_collect_enumerate"></a>
## Jtop collect enumerate

Java loops over leaves with a dictionary, installs reader and enum context and stops the whole enumeration on a false callback. Rust exposes a ControlFlow sink, with expand_terms collecting per-leaf term states before the outer loop accumulates statistics.

Work follows visited dictionaries and terms. Rust temporary storage on this route follows expansions from a leaf, subject to a supplied limit.

**Compared paths** · TermCollectingRewrite.java:47–90 ↔ exec/extended.rs:2405–2438,2574–2606

**Commits** · `b1446c567`, `956084f52`

- TermCollectingRewrite.java L47 (`java/core/src/java/org/apache/lucene/search/TermCollectingRewrite.java#L47`) · M21578, M21579, M21580, M21581

<a id="jtop-jtop_inset_construct"></a>
## Jtop inset construct

Java chooses a default blended rewrite or an explicit method and shares one packed term set across index and doc-values alternatives. Rust represents the constant-score query as field plus owned term vectors and also exposes separate document query forms.

Storage grows with term count and bytes. Rewrite APIs differ.

**Compared paths** · TermInSetQuery.java:75–114 ↔ query.rs:607–633, document/doc_values_queries.rs:887–903,1295–1336

**Commits** · `e6d623afb`, `5d9edc366`

- TermInSetQuery.java L75 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L75`) · M21582, M21583, M21584, M21585, M21586

<a id="jtop-jtop_inset_pack"></a>
## Jtop inset pack

Java sorts references by bytes using get and swap unless already naturally ordered, skips duplicates, and exposes a count and prefix-decoding iterator. Rust sorts an owned vector in place, deduplicates it and exposes length and iteration directly.

Rust sort is bounded by O(T log T) comparisons. Uncompressed bytes and per-term vectors remain available for direct access.

**Compared paths** · TermInSetQuery.java:116–168 ↔ query.rs:607–633

**Commits** · `e6d623afb`, `f98390824`

- TermInSetQuery.java L116 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L116`) · M21587, M21588, M21589, M21590, M21591

<a id="jtop-jtop_inset_visit"></a>
## Jtop inset visit

Accepted fields expose one exact term, multiple terms via membership, or nothing for an empty set. Java supplies a deferred binary union automaton. Rust builds an ordered set from owned copies and passes a membership matcher.

Rust materialization depends on total term bytes even when callbacks ignore the matcher. Owned matcher requests can clone it again.

**Compared paths** · TermInSetQuery.java:170–194 ↔ query_visitor.rs:143–153,496–506

**Commits** · `01ac19e45`, `17879c70d`

- TermInSetQuery.java L170 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L170`) · M21592, M21593

<a id="jtop-jtop_inset_identity"></a>
## Jtop inset identity

Java checks cached hash then packed equality, renders space-separated terms and accounts for packed RAM with no child resources. Rust has structural query identity and a borrowed leaf key backed by the owned field and term vector.

Hashing and rendering scale with represented bytes absent a cached value. No matching packed resource tree is exposed here.

**Compared paths** · TermInSetQuery.java:196–240 ↔ query.rs:607–633,1069–1094

**Commits** · `e6d623afb`, `f98390824`

- TermInSetQuery.java L196 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L196`) · M21594, M21595, M21596, M21597, M21598, M21599

<a id="jtop-jtop_inset_seek"></a>
## Jtop inset seek

Java starts with the first key, skips smaller keys, seeks forward after success or failure and ends at exhaustion. Rust normalizes unsorted public inputs when needed and looks up each key in order, collecting found term states and summed doc frequency.

Rust expansion holds a reference list plus found terms and reserves for all input keys. Dictionary seek count and key comparisons depend on gaps.

**Compared paths** · TermInSetQuery.java:242–288 ↔ lib.rs:546–575, query.rs:631–633

**Commits** · `e6d623afb`, `60adf53d8`

- TermInSetQuery.java L242 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L242`) · M21600, M21601, M21602, M21603

<a id="jtop-jtop_term_matches"></a>
## Jtop term matches

Java snapshots frequency and advances the posting one position per next call. Rust maps occurrences to intervals with shared source query and an index. A term has identical start and end positions, offsets from the occurrence and no submatches.

Java cursor state is constant beyond the posting. Rust interval storage follows term frequency within the target document, including placeholders for unavailable positions.

**Compared paths** · TermMatchesIterator.java:32–75 ↔ matches.rs:290–366,678–740

**Commits** · `4f0de322b`

- TermMatchesIterator.java L32 (`java/core/src/java/org/apache/lucene/search/TermMatchesIterator.java#L32`) · M21604, M21605, M21606, M21607, M21608, M21609, M21610, M21611

<a id="jtop-jtop_range_construct"></a>
## Jtop range construct

Java wraps nullable bytes or converted strings in a binary interval and defaults to blended constant score. Rust keeps optional byte bounds and performs ordered comparisons or compiles the corresponding binary interval for a visitor. Missing bounds are effectively inclusive.

Comparison cost follows shared prefixes. Visitor compilation and direct term acceptance are distinct paths.

**Compared paths** · TermRangeQuery.java:57–137 ↔ extended_query.rs:524–565, query_visitor.rs:313–321

**Commits** · `b1446c567`, `b9f8ad9a0`

- TermRangeQuery.java L57 (`java/core/src/java/org/apache/lucene/search/TermRangeQuery.java#L57`) · M21636, M21637, M21638, M21639, M21640

<a id="jtop-jtop_range_identity"></a>
## Jtop range identity

Both keep endpoint bytes and inclusion flags for identity and expose access to them. The Rust span formatter mirrors brackets, open stars and escaping of literal stars.

Linear in endpoint lengths. Span formatting is specific to its caller.

**Compared paths** · TermRangeQuery.java:140–208 ↔ extended_query.rs:524–551, query/partial.rs:87, spans/mod.rs:2425–2452

**Commits** · `b1446c567`, `3f59e1f06`, `4f1a01cc0`

- TermRangeQuery.java L140 (`java/core/src/java/org/apache/lucene/search/TermRangeQuery.java#L140`) · M21641, M21642, M21643, M21644, M21645, M21646, M21647

<a id="jtop-jtop_term_stats"></a>
## Jtop term stats

Both constructors enforce positive doc frequency and total frequency at least that large. Java requires a term. Rust attaches bytes optionally via with_term.

Constant count checks and optional term copy. Rust public fields allow construction outside the validating helper.

**Compared paths** · TermStatistics.java:73–89 ↔ similarities.rs:96–129

**Commits** · `e732cd178`, `847767c22`

- TermStatistics.java L73 (`java/core/src/java/org/apache/lucene/search/TermStatistics.java#L73`) · M21659

<a id="jtop-jtop_knn_limit"></a>
## Jtop knn limit

A timed collector delegates scoring and combines timeout with delegate termination. Java wraps only an available collector with a timeout and adjusts the returned relation. Rust branches on an optional deadline, wraps the top or patience collector and combines timeout with partial status at extraction.

Constant overhead per check. A Rust Instant deadline differs from a general shouldExit predicate.

**Compared paths** · TimeLimitingKnnCollectorManager.java:30–72 ↔ knn_collectors.rs:290–338, vector_query.rs:1280–1337

**Commits** · `e795e7001`

- TimeLimitingKnnCollectorManager.java L30 (`java/core/src/java/org/apache/lucene/search/TimeLimitingKnnCollectorManager.java#L30`) · M21665, M21666, M21667, M21668, M21669, M21670

<a id="jtop-jtop_merge_score"></a>
## Jtop merge score

Hits and totals sit beside a heap of shard and current hit indices. Both compare larger scores first and resolve ties through a configurable comparator then earlier within-shard hit index. Default ties prefer lower shard then lower document.

A queue entry and its diagnostic identity require constant state. Comparison cost may depend on custom code.

**Compared paths** · TopDocs.java:48–123 ↔ top_docs.rs:59–123,129–216,293–312

**Commits** · `c03f0737b`

- TopDocs.java L48 (`java/core/src/java/org/apache/lucene/search/TopDocs.java#L48`) · M21671, M21672, M21673, M21674, M21675, M21676

<a id="jtop-jtop_merge_field"></a>
## Jtop merge field

Java validates incoming field hits and initializes one comparator per key with no pruning. Rust checks each typed hit for enough field values and compares Keys lexicographically in requested directions, then applies the same tie policy.

Validation reads all supplied hits even for a short output window. Comparisons can visit every key.

**Compared paths** · TopDocs.java:134–196 ↔ top_docs.rs:338–374

**Commits** · `c03f0737b`

- TopDocs.java L134 (`java/core/src/java/org/apache/lucene/search/TopDocs.java#L134`) · M21677, M21678

<a id="jtop-jtop_merge_window"></a>
## Jtop merge window

Score and field overloads share one forward merge. Both add totals and propagate lower bounds, keep one head per nonempty shard, check consistent shard indexing on consumed entries and skip the requested prefix. Rust uses saturating counts and window end.

O(S) queue plus selected hits. For S shards and K outputs, at most O((S+start+K) log(S+1)) comparisons assuming sorted inputs.

**Compared paths** · TopDocs.java:206–356 ↔ top_docs.rs:222–282,293–327,338–389

**Commits** · `c03f0737b`

- TopDocs.java L206 (`java/core/src/java/org/apache/lucene/search/TopDocs.java#L206`) · M21679, M21680, M21681, M21682, M21683, M21684, M21685

<a id="jtop-jtop_rrf"></a>
## Jtop rrf

Both validate positive k and topN and uniform shard conventions, accumulate reciprocal checked rank plus k in double precision by shard and doc, then sort descending with doc and shard ties. Return maximum input count as lower bound.

Expected O(H+U log U) for H hits and U distinct keys. Temporary scores cover all distinct entries before truncation.

**Compared paths** · TopDocs.java:374–436 ↔ top_docs.rs:403–459

**Commits** · `c03f0737b`

- TopDocs.java L374 (`java/core/src/java/org/apache/lucene/search/TopDocs.java#L374`) · M21686

<a id="jtop-jtop_result_heap"></a>
## Jtop result heap

Java retains a bounded priority queue, counts available real hits as min(total,queue size), reverse-drains results and supplies an empty default. Rust selects a sorted vector or packed heap of real hits and tracks total hits independently.

State follows K. Result and empty handling also depend on the concrete collector.

**Compared paths** · TopDocsCollector.java:55–91 ↔ collector.rs:551–585,684–695,749–790

**Commits** · `eb76a889c`, `d58091e01`, `e75511dd2`

- TopDocsCollector.java L55 (`java/core/src/java/org/apache/lucene/search/TopDocsCollector.java#L55`) · M21687, M21688, M21689, M21690, M21691

<a id="jtop-jtop_result_page"></a>
## Jtop result page

Java validates offset and size, prunes worst entries outside the requested end then pops a page in reverse. Rust exposes sorted results through a lazily cached borrowed view or a consuming conversion.

Heap drain costs up to O(K log K). Borrowed Rust output can keep a second sorted copy. The base Java destructive pagination API differs.

**Compared paths** · TopDocsCollector.java:94–176 ↔ collector.rs:684–695,749–828

**Commits** · `d58091e01`, `e75511dd2`

- TopDocsCollector.java L94 (`java/core/src/java/org/apache/lucene/search/TopDocsCollector.java#L94`) · M21692, M21693, M21694, M21695

<a id="jtop-jtop_field_count"></a>
## Jtop field count

Count before rejecting a noncompetitive hit. Java transitions to a lower bound beyond the nonexhaustive threshold, checks a shared floor periodically and allows early exit on a compatible sort. Rust tracks local count and threshold and compares against the current worst key.

Constant bookkeeping plus variable key comparisons. Exhaustive counting restricts early exit even when ordering is known.

**Compared paths** · TopFieldCollector.java:77–112 ↔ top_field.rs:4250–4284,4563–4696

**Commits** · `1ee67dcd9`, `28119ed99`, `336a968c9`

- TopFieldCollector.java L77 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L77`) · M21697, M21698

<a id="jtop-jtop_field_queue"></a>
## Jtop field queue

Java fills slots then updates the least competitive slot and refreshes its threshold. Rust retains comparable document keys and updates its bounded winners on fill or replacement.

O(K) retained hits plus key payloads. Replacement work depends on collector specialization and key width.

**Compared paths** · TopFieldCollector.java:114–132,437–450 ↔ top_field.rs:4563–4696

**Commits** · `1ee67dcd9`, `28119ed99`

- TopFieldCollector.java L114 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L114`) · M21699, M21700, M21717, M21718

<a id="jtop-jtop_field_iterator"></a>
## Jtop field iterator

Java connects scorer, threshold and competitive iterator to the comparator, recognizing document order or an exact prefix of the physical sort. Rust plans eligible comparators and uses segment compatibility and skip checks to choose its walk.

Sort-prefix checks follow key count. Iterator availability also depends on field metadata and pruning flags.

**Compared paths** · TopFieldCollector.java:134–172 ↔ top_field.rs:1209–1353,1369–1419,4042,4250–4284

**Commits** · `1ee67dcd9`, `336a968c9`

- TopFieldCollector.java L134 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L134`) · M21701, M21702, M21704, M21705

<a id="jtop-jtop_field_simple"></a>
## Jtop field simple

Unpaged leaf collection counts, rejects uncompetitive hits when full, then either copies into a fresh slot or replaces the bottom. Rust caches a score by current doc and accepts a prescored bulk callback.

At most K retained slots. Scoring needs depend on sort keys and collector mode.

**Compared paths** · TopFieldCollector.java:182–223 ↔ top_field.rs:3720–3745,4083–4093,4650–4685,4754–4790

**Commits** · `1ee67dcd9`, `28119ed99`

- TopFieldCollector.java L182 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L182`) · M21706, M21707, M21708

<a id="jtop-jtop_field_paging"></a>
## Jtop field paging

Java and Rust install after values as top comparison keys and reject earlier hits and ties with document IDs at or before the cursor. Total hit counting precedes paging checks.

O(number of sort keys) worst-case comparison count, with variable byte costs. Cursor doc IDs must use the correct segment base.

**Compared paths** · TopFieldCollector.java:236–301 ↔ top_field.rs:1209–1353,4150–4175,4650–4685

**Commits** · `1ee67dcd9`, `28119ed99`

- TopFieldCollector.java L236 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L236`) · M21709, M21710, M21711

<a id="jtop-jtop_field_thresholds"></a>
## Jtop field thresholds

Both choose modes by score needs, finite threshold and leading score order, keep a threshold at least K and raise a competitive score from the filled queue once eligible. Java can poll a shared minimum. Rust sliced field collection builds separate local thresholds.

Tracking a maximum requires full scoring. Separate floors may differ in pruning opportunities.

**Compared paths** · TopFieldCollector.java:328–393 ↔ top_field.rs:1209–1353,4686–4696,4744–4790,4990–5113

**Commits** · `1ee67dcd9`, `28119ed99`, `336a968c9`

- TopFieldCollector.java L328 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L328`) · M21712, M21713, M21714, M21715

<a id="jtop-jtop_field_rescore"></a>
## Jtop field rescore

Java sorts cloned hit references by doc ID, groups by leaf, advances to exact targets and mutates scores, rejecting nonmatches. Rust offers a prepared leaf target scoring helper returning optional scores in target order.

Java adds O(K log K) sorting. Rust helper assumes target preparation by its caller and is a lower-level counterpart.

**Compared paths** · TopFieldCollector.java:405–435 ↔ index_searcher.rs:1013–1058

**Commits** · `774c47c43`

- TopFieldCollector.java L405 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L405`) · M21716

<a id="jtop-jtop_field_results"></a>
## Jtop field results

Both materialize retained slot values and put popped results in best-first order with totals and relation even for empty output. Java includes sort descriptors and exposes early termination by relation. Rust stores values plus optional term bytes, with relation in total.

O(K log K) drain and O(K times sort width) values plus copied strings. Lower bound status can also result from threshold handling.

**Compared paths** · TopFieldCollector.java:457–487, TopFieldDocs.java:32–35 ↔ top_field.rs:1369–1419

**Commits** · `1ee67dcd9`, `28119ed99`

- TopFieldCollector.java L457 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L457`) · M21719, M21720, M21721, M21722
- TopFieldDocs.java L32 (`java/core/src/java/org/apache/lucene/search/TopFieldDocs.java#L32`) · M21729

<a id="jtop-jtop_field_manager"></a>
## Jtop field manager

Java validates sort, positive K, nonnegative threshold and cursor arity, creates simple or paging collectors, enables single-sort handling on a lone unpaged key and keeps a collector list. Rust uses unsigned sizes, validates cursor data and builds collectors within search.

Zero K can take an empty-result route in Rust. Collector storage scales by active slice count.

**Compared paths** · TopFieldCollectorManager.java:57–177,195–198 ↔ top_field.rs:1209–1353,4922–4955,4990–5086, top_field/escalating.rs:159–196

**Commits** · `1ee67dcd9`, `336a968c9`, `daf328d9e`

- TopFieldCollectorManager.java L57 (`java/core/src/java/org/apache/lucene/search/TopFieldCollectorManager.java#L57`) · M21723, M21724, M21725, M21726, M21728

<a id="jtop-jtop_field_reduce"></a>
## Jtop field reduce

Java obtains field results from each collector and merges sorted heads via TopDocs. Rust sliced search combines totals and lower bounds and orders concatenated winners before truncating.

For R retained slice hits Rust can sort O(R log R) with variable key cost. Single-slice execution avoids this reduction.

**Compared paths** · TopFieldCollectorManager.java:179–187 ↔ top_field.rs:4990–5118

**Commits** · `1ee67dcd9`, `336a968c9`

- TopFieldCollectorManager.java L179 (`java/core/src/java/org/apache/lucene/search/TopFieldCollectorManager.java#L179`) · M21727

<a id="jtop-jtop_knn_heap"></a>
## Jtop knn heap

Both bound neighbor state by k, allow overflow replacement, report a negative-infinity floor until full and extract highest similarity first. Java packages visited count and termination relation with hits. Rust exposes collector counters and returns score pairs to its caller.

O(k) queue and O(log k) accepted replacement. Strategy and termination metadata live separately from returned Rust pairs.

**Compared paths** · TopKnnCollector.java:34–81 ↔ lucene-codecs/src/hnsw.rs:312–460

**Commits** · `eb76a889c`, `e795e7001`

- TopKnnCollector.java L34 (`java/core/src/java/org/apache/lucene/search/TopKnnCollector.java#L34`) · M21730, M21731, M21732, M21733, M21734, M21735, M21736

<a id="jtop-jtop_score_compete"></a>
## Jtop score compete

Leaf setup supplies a competitive floor when available. Java counts before after-filtering and rejects equal bottom scores under increasing doc IDs before replacing a packed worst hit. Rust uses explicit doc tie ordering and canonical score keys and supports shared floors.

O(log K) packed-heap replacement. A small sorted vector has linear shifts. Pruning depends on threshold and visit order.

**Compared paths** · TopScoreDocCollector.java:83–135 ↔ collector.rs:431–448,501–585,1237–1287

**Commits** · `074781688`, `ac2e7b970`, `d58091e01`

- TopScoreDocCollector.java L83 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L83`) · M21741, M21742, M21743

<a id="jtop-jtop_score_results"></a>
## Jtop score results

Java distinguishes actual hits from packed sentinels, prunes to requested size and reverse-pops for best-first output with count and relation. Rust uses real retained length and can sort a cached snapshot or consume its queue.

Result storage follows retained hits. Packed ordering does not require a sentinel per unfilled Rust slot.

**Compared paths** · TopScoreDocCollector.java:50–55,176–200 ↔ collector.rs:551–585,740–790

**Commits** · `074781688`, `d58091e01`

- TopScoreDocCollector.java L50 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L50`) · M21738, M21746, M21747, M21748

<a id="jtop-jtop_score_manager"></a>
## Jtop score manager

Java validates positive K, normalizes the hit threshold, shares a minimum across eligible collectors and merges score results via TopDocs. Rust combines slice winners by descending score and ascending doc ID and preserves total lower bounds.

Rust reduction can sort all slice winners, up to K times slice count. Shared-floor availability depends on selected route.

**Compared paths** · TopScoreDocCollectorManager.java:58–139 ↔ collector.rs:501–585,1237–1287, multi_segment.rs:1889–1937

**Commits** · `074781688`, `019d7d589`

- TopScoreDocCollectorManager.java L58 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollectorManager.java#L58`) · M21749, M21750, M21751, M21752, M21753

<a id="jtop-jtop_count"></a>
## Jtop count

Java requests no scores, tries weight.count, then either adds a stream count or increments per document without needing the scorer. Rust tries query-specific count paths and can fall back to unscored collection.

Constant counter state. Cost ranges from metadata lookups to full matching traversal.

**Compared paths** · TotalHitCountCollector.java:32–72 ↔ index_searcher.rs:874–931, lib.rs:2420–2472

**Commits** · `c0ac74bf5`, `ed0f96664`

- TotalHitCountCollector.java L32 (`java/core/src/java/org/apache/lucene/search/TotalHitCountCollector.java#L32`) · M21765, M21766, M21767, M21768, M21769, M21770, M21771, M21772

<a id="jtop-jtop_count_partition"></a>
## Jtop count partition

Java detects partial leaf partitions and elects one whole-leaf count via shared futures, falling back to partition collection when unavailable, summing collectors and clearing state. Rust counts over whole leaves and organizes slices by leaf.

Rust inspected route has no corresponding partial-leaf election. Java coordination follows distinct leaf keys.

**Compared paths** · TotalHitCountCollectorManager.java:48–144 ↔ index_searcher.rs:292–304,849–928

**Commits** · `c0ac74bf5`, `ed0f96664`

- TotalHitCountCollectorManager.java L48 (`java/core/src/java/org/apache/lucene/search/TotalHitCountCollectorManager.java#L48`) · M21773, M21774, M21775, M21776, M21777, M21778

<a id="jtop-jtop_total"></a>
## Jtop total

Java rejects negative values and renders a trailing plus for lower bounds. Rust encodes a nonnegative count and typed relation in a struct.

Constant metadata. Presentation is separate from count semantics.

**Compared paths** · TotalHits.java:45–55 ↔ collector.rs:88–105

**Commits** · `eb76a889c`

- TotalHits.java L45 (`java/core/src/java/org/apache/lucene/search/TotalHits.java#L45`) · M21779, M21780

<a id="jtop-jtop_vector_bulk"></a>
## Jtop vector bulk

Java exposes scoring and an iterator, intersects accepted documents within an upper limit, fills a score block and returns its maximum. Rust exact search handles accepted ordinals before scoring and consumes bulk scores through the collection path.

Work follows vectors scored and dimensions. Filter preparation and block storage are separate.

**Compared paths** · VectorScorer.java:41–106 ↔ vector_query.rs:816–894,1041–1097, lucene-codecs/src/vectors.rs:2316–2337

**Commits** · `eb76a889c`, `92d8abbb6`

- VectorScorer.java L41 (`java/core/src/java/org/apache/lucene/search/VectorScorer.java#L41`) · M21803, M21804, M21805, M21806

<a id="jtop-jtop_vector_ordinals"></a>
## Jtop vector ordinals

Dense Java document IDs serve directly as ordinals. Sparse bulk scoring saves document IDs and restores them after the random scorer uses ordinals. Rust can retain ordinal-space hits and translate the selected ordinals to docs at extraction.

Translation cost depends on sparse mapping and the number of retained hits. Returned Rust top hits and Java reusable blocks have different consumers.

**Compared paths** · VectorScorer.java:108–172 ↔ vector_query.rs:816–894,1041–1097,1584–1600, lucene-codecs/src/vectors.rs:2316–2337

**Commits** · `eb76a889c`, `92d8abbb6`

- VectorScorer.java L108 (`java/core/src/java/org/apache/lucene/search/VectorScorer.java#L108`) · M21807, M21808, M21809

<a id="jtop-jtop_vector_threshold"></a>
## Jtop vector threshold

The nominal k of one does not cap threshold hits. Both start the traversal floor above negative infinity, keep scores meeting the result threshold and support double-precision interpolation for decay below one. They track count and partial status.

O(H) storage for H qualifying vectors. Admission threshold and adaptive exploration floor have distinct purposes.

**Compared paths** · VectorSimilarityCollector.java:60–132 ↔ knn_collectors.rs:26–93

**Commits** · `e795e7001`

- VectorSimilarityCollector.java L60 (`java/core/src/java/org/apache/lucene/search/VectorSimilarityCollector.java#L60`) · M21810, M21811, M21812, M21813, M21814, M21815

<a id="jtop-jtop_vector_values"></a>
## Jtop vector values

Java obtains a field scorer or empty values, advances monotonically to the target and delegates similarity. Rust checks field metadata, locates an ordinal via exponential and binary search and compares supplied query and vector values.

Search depends on ordinal gap and similarity cost on dimension. Float reads and borrowed byte vectors use separate paths. Missing-field and encoding checks precede scoring.

**Compared paths** · VectorSimilarityValuesSource.java:31–55 ↔ values_source.rs:1089–1184,1201–1267,1285–1325

**Commits** · `b50ad70cb`, `774c47c43`

- VectorSimilarityValuesSource.java L31 (`java/core/src/java/org/apache/lucene/search/VectorSimilarityValuesSource.java#L31`) · M21816, M21817, M21818, M21819, M21820

<a id="jtop-jtop_vector_policy"></a>
## Jtop vector policy

Vector similarity depends on stored vectors and query input, with no prior scores required. Java rewrites to itself and permits caching. Rust uses concrete score-independent field sources.

Policy checks are independent of the number of matching documents. Actual result reuse depends on caller cache policy.

**Compared paths** · VectorSimilarityValuesSource.java:57–70 ↔ values_source.rs:1201–1267,1285–1325

**Commits** · `b50ad70cb`, `774c47c43`

- VectorSimilarityValuesSource.java L57 (`java/core/src/java/org/apache/lucene/search/VectorSimilarityValuesSource.java#L57`) · M21821, M21822, M21823

