# Collectors and searcher setup

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="collect-collect_test_queue"></a>
## Collect test queue

Fixtures target the 8 versus 9 place displacement transition at capacity 50, near-tail replacements, increasing streams and the always-sorted limit. A shuffled 5000-document stream checks interim and final order against full sorting. The captured finalization fixture checks owned result order and pointer reuse with a borrowed snapshot.

Test intent only. Java uses a ternary heap. The Rust transition and snapshot reuse are implementation-specific. Negative infinity and canonical NaN cases are synthetic.

**Compared paths** · TopScoreDocCollector.java:34–58,125–133,188–201, collector/tests.rs:8–133,1141–1159

**Commits** · `cf85e49ba`, `d58091e01`

- tests.rs L8 (`crates/lucene-search/src/collector/tests.rs#L8`) · M72545, M72546, M72614

<a id="collect-collect_test_ranges"></a>
## Collect test ranges

A recording collector expects a translated half-open range and an empty range to yield the same events as scalar collection. A second fixture compares batched prefix plus scalar remainder with all scalar calls over several capacities, thresholds, bases and split points, checking score bits and total relation.

Test intent only. Rust provides explicit score batches. Java streams have no per-hit score guarantee. Coverage includes a cursor and shared collector but no concurrent publication.

**Compared paths** · LeafCollector.java:85–134, TopScoreDocCollector.java:94–130, collector/tests.rs:138–232

**Commits** · `cf85e49ba`, `bf7a187ff`

- tests.rs L138 (`crates/lucene-search/src/collector/tests.rs#L138`) · M72547, M72548, M72549

<a id="collect-collect_test_numeric"></a>
## Collect test numeric

A pair-to-document helper supports empty input, zero capacity, underfilled and truncated ascending and descending examples. Duplicate sort values and reversed document order check the smaller ID wins in both directions.

Test intent only. Values arrive decoded. Missing values and secondary field keys are outside these examples.

**Compared paths** · TopFieldCollector.java:93–130,437–449, collector/tests.rs:235–326

**Commits** · `cf85e49ba`, `e0966859a`

- tests.rs L235 (`crates/lucene-search/src/collector/tests.rs#L235`) · M72550, M72551, M72552, M72553, M72554, M72555, M72556, M72557, M72558

<a id="collect-collect_test_simple"></a>
## Collect test simple

One fixture records two IDs in callback order. The second counts three calls including a repeated ID.

Test intent only. The duplicate illustrates callback counting, not legal distinct-hit iteration or a weight count shortcut.

**Compared paths** · LeafCollector.java:85, TotalHitCountCollector.java:60–70, collector/tests.rs:329–343

**Commits** · `cf85e49ba`, `a37e4abc2`

- tests.rs L329 (`crates/lucene-search/src/collector/tests.rs#L329`) · M72559, M72560

<a id="collect-collect_test_score_order"></a>
## Collect test score order

Pair conversion and fixtures check empty and zero-capacity collectors, fewer than K, exactly K, eviction and rejection beyond capacity, and ties resolved toward the smaller ID even when it arrives later. Direct rank comparisons exercise the direction convention.

Test intent only. Java manager requires positive K and its fast rejection assumes increasing global IDs.

**Compared paths** · TopScoreDocCollector.java:94–130, DocScoreEncoder.java:29–41, collector/tests.rs:345–425,557–573

**Commits** · `cf85e49ba`, `e75511dd2`

- tests.rs L345 (`crates/lucene-search/src/collector/tests.rs#L345`) · M72561, M72562, M72563, M72564, M72565, M72566, M72567, M72568, M72569, M72577

<a id="collect-collect_test_special_scores"></a>
## Collect test special scores

A bit-level snapshot helper and special-score fixtures cover replacement of an all-NaN bottom, a finite replacement followed by another NaN, canonical signs above infinity, preservation of minus zero and counting negative infinity without keeping it.

Test intent only. These exercise primitive comparisons and encoding independently of whether normal scoring emits these values.

**Compared paths** · DocScoreEncoder.java:29–41, NumericUtils.java:69–72, TopScoreDocCollector.java:94–130, collector/tests.rs:428–512,547–554

**Commits** · `cf85e49ba`, `d5797a763`

- tests.rs L428 (`crates/lucene-search/src/collector/tests.rs#L428`) · M72570, M72571, M72572, M72573, M72576

<a id="collect-collect_test_runs"></a>
## Collect test runs

After publication a 33-score input with a winner at offset 16 is expected to consume only the first 16. Smaller tied IDs, a changed base and unordered floating comparisons exercise fallback and the separate losing-count acceptance rule.

Test intent only. These are Rust-specific batch guards around the Java scalar ranking rule.

**Compared paths** · TopScoreDocCollector.java:94–130, collector/tests.rs:515–542

**Commits** · `cf85e49ba`, `eb203eb0e`

- tests.rs L515 (`crates/lucene-search/src/collector/tests.rs#L515`) · M72574, M72575

<a id="collect-collect_test_collapse"></a>
## Collect test collapse

Fixtures exercise empty and zero-K results, highest scoring winner per key, distinct winners, truncation, preserving each missing key independently, rejecting a lower replacement and favoring a lower document on ties.

Test intent only. These inputs exercise a numeric expansion policy with no exact core counterpart. Java grouping provides a related winner selection contract.

**Compared paths** · FirstPassGroupingCollector.java:214–286, collector/tests.rs:578–715

**Commits** · `cf85e49ba`, `0bbcb5c42`

- tests.rs L578 (`crates/lucene-search/src/collector/tests.rs#L578`) · M72578, M72579, M72580, M72581, M72582, M72583, M72584, M72585

<a id="collect-collect_test_totals"></a>
## Collect test totals

Examples separate total callbacks from retained hits. They expect publication at fill for the default constructor, after the fifth match for threshold five, no pruning for the maximum threshold, exact counting at zero capacity and a plus sign on lower bounds.

Test intent only. Java manager applies its own threshold floor and rejects zero capacity.

**Compared paths** · TotalHits.java:34–55, TopScoreDocCollector.java:56–58,94–107,149–166, collector/tests.rs:741–801,875–903

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L741 (`crates/lucene-search/src/collector/tests.rs#L741`) · M72587, M72588, M72589, M72590, M72601, M72602

<a id="collect-collect_test_modes"></a>
## Collect test modes

The five mode flags are tabulated. A bare counting callback, a no-op complete collector returning 42 and a no-op top-score collector returning 7 distinguish advertised minimum from permission to prune. The default top-K collector is checked separately.

Test intent only. The helper collectors manufacture thresholds without driving actual scorers.

**Compared paths** · ScoreMode.java:20–65, TopScoreDocCollector.java:56–58, collector/tests.rs:721–738,804–872

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L721 (`crates/lucene-search/src/collector/tests.rs#L721`) · M72586, M72591, M72592, M72593, M72594, M72595, M72596, M72597, M72598, M72599, M72600

<a id="collect-collect_test_after"></a>
## Collect test after

A nine-hit ranking split across three pages exercises a score tie across a boundary. Separate fixtures expect previous hits still counted and equal-score IDs at or below the anchor excluded.

Test intent only. These use one in-memory stream with a stable cursor and no reader changes.

**Compared paths** · TopScoreDocCollector.java:61–75,94–115, collector/tests.rs:910–970

**Commits** · `cf85e49ba`, `074781688`

- tests.rs L910 (`crates/lucene-search/src/collector/tests.rs#L910`) · M72603, M72604, M72605

<a id="collect-collect_test_encoder"></a>
## Collect test encoder

Pairwise comparisons against rank order and bitwise round trips exercise score and complemented-ID halves, including zero, maximum ID, negative infinity and maximum finite score.

Test intent only. A small enumerated set checks representation boundaries.

**Compared paths** · DocScoreEncoder.java:29–41, collector/tests.rs:975–1024

**Commits** · `cf85e49ba`, `074781688`

- tests.rs L975 (`crates/lucene-search/src/collector/tests.rs#L975`) · M72606, M72607

<a id="collect-collect_test_shared"></a>
## Collect test shared

Examples target empty and initialized maxima, smaller-ID tie preference, one-float adjustment before the winning document, local versus shared minima, publication as local scores rise, exact-mode nonpublication and lower-bound totals for an underfilled recipient.

Test intent only. Sequential operations on a shared atomic do not exercise thread interleavings.

**Compared paths** · MaxScoreAccumulator.java:23–43, TopScoreDocCollector.java:133–171, collector/tests.rs:1027–1138

**Commits** · `cf85e49ba`, `074781688`

- tests.rs L1027 (`crates/lucene-search/src/collector/tests.rs#L1027`) · M72608, M72609, M72610, M72611, M72612, M72613

<a id="collect-collect_total_format"></a>
## Collect total format

Both render the decimal total followed by a plus sign only for a lower bound, then the hits suffix. Rust represents the count as unsigned.

Formatting follows the number of digits. Relation selection happens during collection.

**Compared paths** · TotalHits.java:34–55, collector.rs:107–117

**Commits** · `eb76a889c`

- collector.rs L107 (`crates/lucene-search/src/collector.rs#L107`) · M72617

<a id="collect-collect_callback"></a>
## Collect callback

Rust separates a document-only callback from a callback with an explicit score. The latter defaults to exhaustive scoring and no minimum. A minimum authorizes pruning only in a nonexhaustive mode. Java exposes scores through the leaf scorer.

Constant-time hooks. Custom collectors must express any stronger competitiveness contract.

**Compared paths** · Collector.java:45–56, LeafCollector.java:67–85, ScoreMode.java:20–65, collector.rs:123–171

**Commits** · `eb76a889c`, `13eeb573d`

- collector.rs L123 (`crates/lucene-search/src/collector.rs#L123`) · M72618, M72619, M72620, M72621, M72622

<a id="collect-collect_optional"></a>
## Collect optional

The fill hint is absent and losing-count, direct-count and scored-prefix optimizations decline work by default. A half-open constant-score range expands into one callback per ID. Java defaults to a document stream and scalar iteration.

The caller owns unconsumed input. The default range costs linear time in its length.

**Compared paths** · LeafCollector.java:85–134, TotalHitCountCollector.java:60–70, collector.rs:180–229

**Commits** · `7867edc49`, `bf7a187ff`, `482574045`, `476e4c72a`

- collector.rs L180 (`crates/lucene-search/src/collector.rs#L180`) · M72623, M72624, M72625, M72626, M72627

<a id="collect-collect_leaf"></a>
## Collect leaf

A borrowed wrapper translates scalar IDs and range endpoints by the leaf base and composes batch bases with saturating addition. Mode, minimum, pruning, fill and both count hooks delegate unchanged. Java normally applies the base in the consuming collector.

Constant wrapper work per delegation. Scalar and range translation assume valid global document bounds.

**Compared paths** · FilterLeafCollector.java:25–48, TopScoreDocCollector.java:61–75,125–133, collector.rs:252–310

**Commits** · `7867edc49`, `bf7a187ff`, `482574045`

- collector.rs L252 (`crates/lucene-search/src/collector.rs#L252`) · M72628, M72629, M72630, M72631, M72632, M72633, M72634, M72635, M72636, M72637

<a id="collect-collect_minimum"></a>
## Collect minimum

Rust applies an inclusive configured minimum before forwarding each hit, so NaN fails the comparison. It forwards the inner minimum and requests TopScores only for a TopScores delegate, otherwise Complete. Java positive-score filtering is a related wrapper.

This is an OpenSearch extension. A strict positive test in core is only a structural comparison. Every candidate requires a score.

**Compared paths** · PositiveScoresOnlyCollector.java:26–52, collector.rs:313–350

**Commits** · `1835f6c82`

- collector.rs L324 (`crates/lucene-search/src/collector.rs#L324`) · M72638, M72639, M72640, M72641

<a id="collect-collect_simple"></a>
## Collect simple

The vector appends IDs in encounter order with amortized constant insertion and one stored ID per callback. The count increments once regardless of identity with constant storage.

No deduplication, scoring or weight-level counting is performed here.

**Compared paths** · LeafCollector.java:85, TotalHitCountCollector.java:60–70, collector.rs:361–376

**Commits** · `a37e4abc2`

- collector.rs L361 (`crates/lucene-search/src/collector.rs#L361`) · M72642, M72643

<a id="collect-collect_encoding"></a>
## Collect encoding

The comparator prefers greater total-order score then smaller ID. Encoding canonicalizes NaNs, places the sortable float bits in the upper half and the complemented ID in the lower half. Decoding reverses both operations, as in Java.

Constant work per pair. Raw total comparison and primitive floating comparisons used to reject candidates have different NaN semantics.

**Compared paths** · DocScoreEncoder.java:29–41, NumericUtils.java:69–72, collector.rs:394–448

**Commits** · `074781688`, `d5797a763`

- collector.rs L394 (`crates/lucene-search/src/collector.rs#L394`) · M72644, M72645, M72646, M72647, M72648

<a id="collect-collect_maximum"></a>
## Collect maximum

Both start from the minimum signed long and fold packed pairs by maximum. Rust uses a relaxed atomic fetch_max, Java a LongAccumulator. The supplied document ID is global.

One logical maximum. The number of contenders affects synchronization costs. The value is a pruning hint.

**Compared paths** · MaxScoreAccumulator.java:23–43, collector.rs:485–511

**Commits** · `074781688`

- collector.rs L485 (`crates/lucene-search/src/collector.rs#L485`) · M72649, M72650, M72651

<a id="collect-collect_queue"></a>
## Collect queue

Sorted and packed-heap variants report length and access their worst retained hit at tail or root once full. The four-child sift selects the least child by paired comparisons or a short remainder loop. Ranked extraction sorts codes, reverses and decodes. Borrowed heap snapshots clone once and cache, while the captured consuming path takes a snapshot or owned storage.

Java starts with a sentinel-filled ternary heap. Rust sifting costs O(log K) and ranked heap extraction O(K log K) worst case. A borrowed snapshot can coexist with the live queue. The mode predicate is test-only.

**Compared paths** · TopScoreDocCollector.java:34–58,125–133,188–201, collector.rs:568–586,772–804,865–895

**Commits** · `d58091e01`, `ed0f96664`

- collector.rs L568 (`crates/lucene-search/src/collector.rs#L568`) · M72654, M72655, M72656, M72663, M72664, M72665, M72666, M72668

<a id="collect-collect_setup"></a>
## Collect setup

Rust default construction sets a zero total-hit threshold. Explicit construction raises it to at least K like the Java manager. Builders attach a page anchor or a shared maximum and base. Total retrieval exposes count and relation, and only the maximal threshold selects complete mode.

Constant metadata operations. Rust accepts zero capacity. Java manager requires positive K and uses the maximum signed integer for its sentinel.

**Compared paths** · TopScoreDocCollectorManager.java:85–99, TopScoreDocCollector.java:34–75, collector.rs:659–697,724–767,1197–1199

**Commits** · `eb76a889c`, `074781688`

- collector.rs L659 (`crates/lucene-search/src/collector.rs#L659`) · M72657, M72658, M72659, M72660, M72661, M72662, M72679

<a id="collect-collect_thresholds"></a>
## Collect thresholds

A rising local threshold marks the relation as a lower bound and contributes the worst global ID and score to a shared maximum. A received maximum can independently change the relation. The trait suppresses exhaustive pruning. A constant-score fill estimate subtracts total hits from max(K, threshold plus one) with saturation.

Java publishes nextUp for later tied IDs under a strict comparison. Rust uses inclusive bound rejection. No fill hint for zero K, exact mode, pagination or shared maxima.

**Compared paths** · TopScoreDocCollector.java:133–171, collector.rs:930–1002,1042–1072

**Commits** · `074781688`, `d5797a763`, `7867edc49`

- collector.rs L954 (`crates/lucene-search/src/collector.rs#L954`) · M72671, M72672, M72674, M72675, M72676

<a id="collect-collect_batched"></a>
## Collect batched

Runs of up to 16 scores use a non-short-circuit test that treats NaN as potentially competitive. Before the threshold the batch is capped by remaining exact-count room. Later it consumes only a losing prefix whose IDs follow the bottom. A verified losing count adds directly and may publish a threshold.

Linear in scores examined, constant auxiliary state. Shared accumulation declines batching. Paging disables the losing shortcut. Correct tie elimination depends on increasing IDs.

**Compared paths** · TopScoreDocCollector.java:94–130, collector.rs:1008–1038,1078–1194

**Commits** · `476e4c72a`, `bf7a187ff`, `eb203eb0e`

- collector.rs L1029 (`crates/lucene-search/src/collector.rs#L1029`) · M72673, M72677, M72678

<a id="collect-collect_scalar"></a>
## Collect scalar

Each hit increments the total before ranking or pagination. A full queue rejects lower scores and tied non-earlier IDs, the cursor excludes candidates above or at its position, and negative infinity cannot fill an empty slot. Accepted scores are canonicalized before insertion. Publication also runs on qualifying rejection paths.

Java can reject all score ties at the bottom under ascending arrival. Rust supports lower IDs arriving later for explicit offers. Queue mutation cost depends on the active representation.

**Compared paths** · TopScoreDocCollector.java:94–133, collector.rs:1202–1288

**Commits** · `074781688`, `d5797a763`, `8cc409398`

- collector.rs L1202 (`crates/lucene-search/src/collector.rs#L1202`) · M72680, M72681

<a id="collect-collect_numeric"></a>
## Collect numeric

A single numeric key orders by direction and then ascending ID. The bounded vector locates the insertion point by partition, evicts a worse tail when full and exposes an ordered slice. A bottom is available only at positive full capacity. The separate value-only competitiveness test uses strict comparison.

Binary search takes O(log K) comparisons and insertion may shift up to K−1 entries. Java updates a priority queue. The value-only shortcut assumes later IDs lose ties. Decoding and missing-value policy belong to the caller.

**Compared paths** · TopFieldCollector.java:93–130,437–449, collector.rs:1319–1336,1378–1436, doc_value_query.rs:324–344

**Commits** · `e0966859a`, `7867edc49`

- collector.rs L1319 (`crates/lucene-search/src/collector.rs#L1319`) · M72682, M72683, M72684, M72685, M72686, M72687

<a id="collect-collect_collapse"></a>
## Collect collapse

Rust maintains one highest-ranked document per numeric key by hash entry and a separate list of every missing-key document. For positive K it copies the winners and missing entries, sorts by rank and truncates. Java first-pass grouping maintains a bounded set of leading groups.

An extension with expanded missing groups, not an exact core counterpart. For G distinct keys and U missing hits Rust retains G+U entries and uses O((G+U) log(G+U)) worst-case sorting. Zero K skips finalization.

**Compared paths** · FirstPassGroupingCollector.java:93–121,214–286, collector.rs:1439–1560

**Commits** · `0bbcb5c42`

- collector.rs L1500 (`crates/lucene-search/src/collector.rs#L1500`) · M72688, M72689, M72690

<a id="collect-collect_stats_objects"></a>
## Collect stats objects

Rust floors counts to one, ensures maxDoc covers docCount, sumDocFreq covers docCount, sumTotalTermFreq covers sumDocFreq and totalTermFreq covers docFreq. Term bytes become an owned Arc slice. Java constructors validate the corresponding inequalities.

Field conversion is constant work and term conversion copies term bytes. The Rust conversion normalizes partial statistics where Java would reject inconsistent constructor arguments.

**Compared paths** · CollectionStatistics.java:80–119, TermStatistics.java:73–90, global_stats.rs:41–61

**Commits** · `3d1a25bae`

- global_stats.rs L41 (`crates/lucene-search/src/global_stats.rs#L41`) · M76982, M76983

<a id="collect-collect_stats_lookup"></a>
## Collect stats lookup

Default construction starts empty. Inserting public term statistics installs an empty state list. Field lookup directly checks a sole name or hashes across fields. Lookup by term returns borrowed statistics and leaf-state lookup distinguishes unknown state from known absence. Java indexes states by leaf ordinal.

Rust uses address comparisons for fewer than 16 leaves and validates an indexed address at higher widths. Reuse assumes the original reader remains valid. Hashing scales with key length.

**Compared paths** · TermStates.java:96–120,147–151,176–213, global_stats.rs:139–157,185–231,301–303

**Commits** · `3d1a25bae`, `d58091e01`

- global_stats.rs L139 (`crates/lucene-search/src/global_stats.rs#L139`) · M76984, M76985, M76987, M76988, M76992

<a id="collect-collect_stats_override"></a>
## Collect stats override

Rust takes one field record with positive maxDoc as a local collection input, applies an optional source result, then replaces statistics for locally present terms using the source. The separate carry helper overwrites only docFreq on an existing entry.

One collection callback per eligible field and one term callback per positive docFreq. Terms absent locally are skipped. External source cost and consistency are caller-dependent.

**Compared paths** · IndexSearcher.java:1142–1173, TermQuery.java:60–99, global_stats.rs:242–297

**Commits** · `3d1a25bae`

- global_stats.rs L242 (`crates/lucene-search/src/global_stats.rs#L242`) · M76990, M76991

<a id="collect-collect_stats_extra"></a>
## Collect stats extra

The reader preparation object owns extended rewrites keyed by string and fuzzy statistics keyed by query. Functions are installed as a unit and borrowed by reference. The emptiness predicate inspects term, fuzzy and function state.

Rust bundles information otherwise held by Java rewrites and weights. The emptiness predicate excludes the extended rewrite map. Key bytes and stored expansions determine retained size.

**Compared paths** · FuzzyQuery.java:34–61, IndexSearcher.java:883–901, global_stats.rs:306–339

**Commits** · `3d1a25bae`

- global_stats.rs L306 (`crates/lucene-search/src/global_stats.rs#L306`) · M76993, M76994, M76995, M76996, M76997, M76998, M76999

<a id="collect-collect_stats_tests"></a>
## Collect stats tests

Probe-count fixtures contrast triangular address scans below 16 leaves with one check per lookup from 16 through 1024. Reverse iteration, foreign leaves and a reordered term state list exercise identity checks. The captured singleton-field fixture expects zero field hashes before adding another field and checks both names afterward.

Test intent only. Synthetic empty leaves exercise state lookup and known absence. No postings or timing are exercised.

**Compared paths** · TermStates.java:147–151,176–213, global_stats.rs:344–455

**Commits** · `d58091e01`, `774c47c43`

- global_stats.rs L344 (`crates/lucene-search/src/global_stats.rs#L344`) · M77000, M77001, M77002

<a id="collect-collect_searcher_init"></a>
## Collect searcher init

Construction validates matching segment and norm arrays and creates one slice with all indices. Segments and norms remain borrowed. Similarity may be set and read. Scorer-only selection reads a feature-gated flag and otherwise returns false.

O(leaves) initial index storage. Missing and out-of-range norm slots both return no norms. Java manages reader contexts and an executor separately.

**Compared paths** · IndexSearcher.java:151–153,225–239,453–455,483–495, index_searcher.rs:121–151,205–212,311–318

**Commits** · `c0ac74bf5`, `d3f326980`, `ac04e49f8`

- index_searcher.rs L121 (`crates/lucene-search/src/index_searcher.rs#L121`) · M77005, M77006, M77011, M77012, M77019, M77020

<a id="collect-collect_timeout"></a>
## Collect timeout

Rust stores an optional shared timeout and sticky atomic partial-result bit. Completion-required operations directly collect without a timeout. With one they copy the slice plan into an isolated searcher, propagate interruption, preserve collection errors and check cancellation again before returning.

The isolated flag distinguishes prior interruptions from the current operation. Slice copying scales with assigned indices. The final cancellation check can fail after collection without a leaf timeout.

**Compared paths** · IndexSearcher.java:619–622,653–656,853–871, index_searcher.rs:156–202

**Commits** · `d3f326980`, `1651c7133`

- index_searcher.rs L156 (`crates/lucene-search/src/index_searcher.rs#L156`) · M77007, M77008, M77009, M77010

<a id="collect-collect_source"></a>
## Collect source

Rust exposes a pluggable source for the two Java statistics hooks. Collection lookup sums field counters across leaves, forms a local record only for a positive document count and accepts a source replacement. Term lookup prepares a single-term Boolean query and passes positive local frequencies and copied term bytes to the source.

Collection work scales with leaves. Term lookup includes reader preparation and dictionary access. An absent term returns None before consulting the source, while collection lookup allows absent local input.

**Compared paths** · IndexSearcher.java:1142–1173, TermStates.java:96–120, index_searcher.rs:55–78,216–284

**Commits** · `bd10e7071`

- index_searcher.rs L61 (`crates/lucene-search/src/index_searcher.rs#L61`) · M77003, M77004, M77013, M77014, M77015, M77016

<a id="collect-collect_slice_plan"></a>
## Collect slice plan

Rust takes caller-supplied lists of segment indices and checks each against the number of segments before replacing the plan. The getter borrows the stored lists. Java caches computed leaf partitions and checks leaf identity within a slice.

Validation scales with the number of supplied indices. The plan controls manager searches. Slice composition is caller-provided in Rust.

**Compared paths** · IndexSearcher.java:543–580, index_searcher.rs:286–308

**Commits** · `c0ac74bf5`

- index_searcher.rs L292 (`crates/lucene-search/src/index_searcher.rs#L292`) · M77017, M77018

<a id="collect-collect_doc_space"></a>
## Collect doc space

The maximum document extent is the largest saturated base plus supplied length with zero as the missing-length default. Segment lookup scans for the greatest eligible base then checks a known upper bound, accepting an unknown bound.

Each operation scans all leaves with constant auxiliary space. Physical reader lengths are known in Java. Synthetic segments may omit sizes.

**Compared paths** · IndexSearcher.java:453–455,593–605, index_searcher.rs:322–342

**Commits** · `c0ac74bf5`

- index_searcher.rs L322 (`crates/lucene-search/src/index_searcher.rs#L322`) · M77021, M77022

<a id="collect-collect_page"></a>
## Collect page

Known segment extents set a page limit floored at one. An anchor at or beyond that limit is rejected and requested size capped. After prefetch, a thresholded collector with an anchor performs the search and maps the ranked hits to shard documents.

Unknown segment length returns the requested size without the cap or anchor check. Page limits cost O(leaves) and returned score-document conversion O(retained hits).

**Compared paths** · IndexSearcher.java:593–606, TopScoreDocCollector.java:61–75,94–115, index_searcher.rs:430–471

**Commits** · `774c47c43`, `7a12cb212`

- index_searcher.rs L430 (`crates/lucene-search/src/index_searcher.rs#L430`) · M77025, M77026

<a id="collect-collect_search_leaves"></a>
## Collect search leaves

Whole-reader collection builds an index list and explicit slice collection first checks bounds. Both prepare a reader-wide query and statistics, then delegate to the same prepared search using a leaf wrapper for global IDs.

An explicit subset restricts execution but retains full-reader scoring statistics. Prepared traversal copies the selected indices and orders them by base.

**Compared paths** · IndexSearcher.java:645–650,804–871, index_searcher.rs:559–586,658–730

**Commits** · `c0ac74bf5`, `d3f326980`

- index_searcher.rs L559 (`crates/lucene-search/src/index_searcher.rs#L559`) · M77029, M77030, M77036

<a id="collect-collect_search_rewrite"></a>
## Collect search rewrite

Rust checks for rescore clauses before creating a values context. It applies reader-specific point range rewriting to the rescored or input query and passes an owned result to checked structural rewrite, cloning the input when neither reader-specific step replaced it.

Preparation can traverse the query more than once and depends on the reader. Java repeatedly rewrites to stable identity and may wrap scoreless searches.

**Compared paths** · IndexSearcher.java:883–901, index_searcher.rs:593–620

**Commits** · `c44d95fed`, `3953a0eba`, `bd10e7071`

- index_searcher.rs L593 (`crates/lucene-search/src/index_searcher.rs#L593`) · M77031, M77032, M77033

<a id="collect-collect_prepare"></a>
## Collect prepare

Default preparation enables structural rewrite. The alternate branch runs only reader-specific rewriting. Both collect global Boolean statistics with a nondefault similarity when configured and apply a statistics override afterward.

Reader-wide work depends on fields, terms and leaves, even when only selected leaves execute. Statistics work is distinct from lazy scorer construction.

**Compared paths** · IndexSearcher.java:754–761,883–901,988–996, index_searcher.rs:625–655

**Commits** · `bd10e7071`, `c44d95fed`, `ac04e49f8`

- index_searcher.rs L625 (`crates/lucene-search/src/index_searcher.rs#L625`) · M77034, M77035

<a id="collect-collect_manager"></a>
## Collect manager

Create the first collector and prepare once. With zero or one slice Rust reduces that collector after any selected work. Multiple slices receive separate collectors with checked matching modes and share the prepared query. Task results are gathered for reduction.

Collectors scale with slice count. Empty plans still call reduce. The mode guard applies to additional collectors and task failures propagate before reduction.

**Compared paths** · IndexSearcher.java:754–799, index_searcher.rs:738–778

**Commits** · `c0ac74bf5`, `2265a8f4b`

- index_searcher.rs L738 (`crates/lucene-search/src/index_searcher.rs#L738`) · M77038, M77039

