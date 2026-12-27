# Field comparator setup and traversal

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="sortcore-sort_leaf_trait"></a>
## Sort leaf trait

A leaf must supply a value from doc and optional score. The default bottom update does nothing and fast comparison returns None, allowing the general materialize-and-compare path.

Cost depends on the implementation, including whether it needs a score.

**Compared paths** · LeafFieldComparator.java:52–97 ↔ top_field.rs:168–191

**Commits** · `1b22f4b95`, `5ccf4761a`

- top_field.rs L168 (`crates/lucene-search/src/top_field.rs#L168`) · M82169, M82170, M82171

<a id="sortcore-sort_cmp_trait"></a>
## Sort cmp trait

Leaf construction and value order are required. Top comparison defaults to that order. Bytes, needs-score and reads-unscored flags default false.

Comparator-specific overrides define cross-leaf consistency.

**Compared paths** · FieldComparator.java:68–132 ↔ top_field.rs:201–226

**Commits** · `1b22f4b95`, `ad8a0d572`, `95df1e5f4`

- top_field.rs L201 (`crates/lucene-search/src/top_field.rs#L201`) · M82172, M82173, M82174, M82175, M82176, M82177

<a id="sortcore-sort_source_trait"></a>
## Sort source trait

Creates a comparator with field, capacity and direction. Defaults keep the original source, format a custom label with reversal marker and print a numeric value in decimal.

Custom text and rewrite semantics can vary by source.

**Compared paths** · FieldComparatorSource.java:32, SortField.java:582–589 ↔ top_field.rs:232–262

**Commits** · `1b22f4b95`, `3953a0eba`, `9622ab516`

- top_field.rs L232 (`crates/lucene-search/src/top_field.rs#L232`) · M82178, M82179, M82180, M82181

<a id="sortcore-sort_text"></a>
## Sort text

Renders keys with direction, joins by commas and resolves a source for custom formatting. Handles term absence, hexadecimal term bytes, raw score bits, sortable floating keys and numeric fallback.

Linear in rendered characters. Description omits missing-value details.

**Compared paths** · SortField.java:418–480, Sort.java:102–112 ↔ top_field.rs:268–339

**Commits** · `9622ab516`

- top_field.rs L268 (`crates/lucene-search/src/top_field.rs#L268`) · M82182, M82183, M82184, M82185

<a id="sortcore-sort_source_resolution"></a>
## Sort source resolution

Rewritten sources have pointer identity and a fixed debug label. Rewrite clones the sort and visits unresolved custom keys. An append-only locked Arc registry supplies integer IDs, recovers poisoned guards and rejects unknown entries. Construction prefers a rewritten source.

Linear rewrite in keys plus user hooks. Registered and embedded source lifetimes differ.

**Compared paths** · Sort.java:88–100, SortField.java:413,485–501,514–589 ↔ top_field.rs:348–424

**Commits** · `3953a0eba`, `1b22f4b95`, `e67f220b2`

- top_field.rs L348 (`crates/lucene-search/src/top_field.rs#L348`) · M82186, M82187, M82188, M82189, M82190, M82191

<a id="sortcore-sort_score_requirements"></a>
## Sort score requirements

Score keys intrinsically need scoring. Custom probes instantiate one-slot comparators for score and unscored-scorer flags with false fallback on error. Value adapters split or reassemble numeric and optional owned term payloads.

Byte conversion includes a payload copy. A probe does not validate every leaf.

**Compared paths** · Sort.java:128–138, FieldComparator.java:95–105 ↔ top_field.rs:428–462

**Commits** · `95df1e5f4`, `1b22f4b95`

- top_field.rs L428 (`crates/lucene-search/src/top_field.rs#L428`) · M82192, M82193, M82194, M82195

<a id="sortcore-sort_nested_conversion"></a>
## Sort nested conversion

Scaled and half-float data convert into comparable representations. Geo conversion fills distance values, while unsigned selection handles raw bits later. Nested equality includes limits, conversion and both queries.

Linear conversion over supplied values with extra storage for distances. Some conversions are OpenSearch extensions.

**Compared paths** · join/ToParentBlockJoinSortField.java:207–271,392–407 ↔ top_field.rs:616–656

**Commits** · `e443e4f93`, `b878d7250`

- top_field.rs L616 (`crates/lucene-search/src/top_field.rs#L616`) · M82199, M82200, M82201

<a id="sortcore-sort_key_factories"></a>
## Sort key factories

Score and doc have no field name. Numeric, value-string and custom constructors establish direction and default selector, missing and pruning settings. Embedded sources use a sentinel ID. Point widths are 2 for nonnested half, 4 for int or float and 8 for long or double.

No I/O at construction. Width checks against actual segment metadata occur later.

**Compared paths** · SortField.java:337–381,514–580 ↔ top_field.rs:694–794

**Commits** · `1ee67dcd9`, `1b22f4b95`, `c32f54288`

- top_field.rs L694 (`crates/lucene-search/src/top_field.rs#L694`) · M82202, M82203, M82204, M82205, M82206, M82207, M82208, M82209

<a id="sortcore-sort_packed_keys"></a>
## Sort packed keys

Negated sortable float bits order score descending. The inverse uses the narrowed bit pattern. Packed 2, 4 and 8 byte keys flip the high sign bit and decode big endian.

Constant work per value. The helper returns zero for unsupported widths.

**Compared paths** · util/NumericUtils.java:69–90,177–218, FieldComparator.java:153–206 ↔ top_field.rs:892–916,1616–1618

**Commits** · `1ee67dcd9`

- top_field.rs L892 (`crates/lucene-search/src/top_field.rs#L892`) · M82212, M82213, M82246

<a id="sortcore-sort_slot_order"></a>
## Sort slot order

Uses missing order and ordinals within the same reader generation, term bytes across generations. Short keys use a padded big-endian word then length. Custom or numeric comparisons feed direction-adjusted ordering.

Same-leaf ordinal comparisons are constant time. Longer aligned prefixes can require reading more bytes.

**Compared paths** · FieldComparator.java:235–319, comparators/TermOrdValComparator.java:134–153,178–193 ↔ top_field.rs:967–1057

**Commits** · `1b22f4b95`, `b658a5c64`, `1ee67dcd9`, `db6423472`

- top_field.rs L967 (`crates/lucene-search/src/top_field.rs#L967`) · M82214, M82215, M82216, M82217, M82218

<a id="sortcore-sort_heap"></a>
## Sort heap

A plain numeric key packs direction-adjusted value and unsigned doc in i128. General comparisons consider keys then ascending doc. The zero-based worst-first queue bubbles additions up, refreshes or replaces the root and restores order downward. Pop swaps in the last element.

Peek constant, updates logarithmic in K with up to all fields per comparison. Empty pop yields None.

**Compared paths** · FieldValueHitQueue.java:75–122, util/PriorityQueue.java:304–339 ↔ top_field.rs:1072–1182

**Commits** · `3fc8e43d9`, `1ee67dcd9`

- top_field.rs L1072 (`crates/lucene-search/src/top_field.rs#L1072`) · M82219, M82220, M82221, M82222, M82223, M82224, M82225, M82226, M82227

<a id="sortcore-sort_output"></a>
## Sort output

Score mode distinguishes score-led competitive, other finite-threshold and exhaustive requests with or without scores. Hits include raw score bits, comparable keys and optional term vectors. Draining worst-first then reversing restores output order with total and NaN max score.

Up to K heap removals plus copied field payloads. A separate tracking layer can set max score.

**Compared paths** · TopFieldCollector.java:326–359,458–480, FieldValueHitQueue.java:205–216 ↔ top_field.rs:1339–1417

**Commits** · `1ee67dcd9`, `28119ed99`

- top_field.rs L1339 (`crates/lucene-search/src/top_field.rs#L1339`) · M82229, M82230, M82231, M82232

<a id="sortcore-sort_fed_queue"></a>
## Sort fed queue

Fed collection requires a nonempty sort, at least one slot and exhaustive mode. Each supplied doc and score may change the insertion counter. Terminated leaves ignore input. Finish flushes leaf state, held IDs follow heap order and final docs follow sort order.

Input traversal and score production belong to the caller.

**Compared paths** · TopFieldCollector.java:194–229,437–480 ↔ top_field.rs:1434–1492

**Commits** · `27c1dae8a`, `d3afb7e60`

- top_field.rs L1434 (`crates/lucene-search/src/top_field.rs#L1434`) · M82233, M82234, M82235, M82236, M82237, M82238

<a id="sortcore-sort_hybrid_queue"></a>
## Sort hybrid queue

The hybrid adapter supports paging, exposes fullness and doc-first state, disables leaf early stopping and doc competition, and reports skipped versus entered slot, reusing the displaced bottom slot. Final ordered hits retain their slots.

Caller maintains payloads indexed by slot. Java provides the queue contract, not this hybrid wrapper.

**Compared paths** · TopFieldCollector.java:194–229,437–480 ↔ top_field.rs:1527–1612

**Commits** · `2096c4276`

- top_field.rs L1527 (`crates/lucene-search/src/top_field.rs#L1527`) · M82239, M82240, M82241, M82242, M82243, M82244, M82245

<a id="sortcore-sort_nested_cursor"></a>
## Sort nested cursor

A cursor walks an ordered child vector or seeks a remaining suffix. Selection uses the preceding parent boundary, reads available single or multi-values and converts them. Parent zero gives missing and a repeated parent reuses its value.

Assumes forward parent traversal. Parent boundary lookup uses partitioning.

**Compared paths** · join/ToParentBlockJoinSortField.java:253–323 ↔ top_field.rs:1701–1755

**Commits** · `b878d7250`

- top_field.rs L1701 (`crates/lucene-search/src/top_field.rs#L1701`) · M82248, M82249, M82250, M82251, M82252

<a id="sortcore-sort_nested_pick"></a>
## Sort nested pick

Accumulates matching child values up to the child limit. Min and max select extremes, integer sums wrap and average rounds, floating inputs use double arithmetic. Unsigned selection compares as u64, rounds division upward and flips sign for storage.

Linear in visited children and their values. Sum, average and unsigned handling extend the Java extreme selectors.

**Compared paths** · join/ToParentBlockJoinSortField.java:253–323 ↔ top_field.rs:1765–1888

**Commits** · `e443e4f93`, `b878d7250`

- top_field.rs L1765 (`crates/lucene-search/src/top_field.rs#L1765`) · M82253, M82254

<a id="sortcore-sort_nested_docs"></a>
## Sort nested docs

Rewrites point ranges for a single segment and collects a plain unscored context into child or parent doc IDs. Match-all expands the segment range and no scorer yields empty.

Storage follows matched docs. Java exposes a per-core cached bitset.

**Compared paths** · join/QueryBitSetProducer.java:61–85 ↔ top_field.rs:1893–1906

**Commits** · `597aa222e`

- top_field.rs L1893 (`crates/lucene-search/src/top_field.rs#L1893`) · M82255

<a id="sortcore-sort_numeric_fetch"></a>
## Sort numeric fetch

Fast comparisons use cached longs and presence bits or direct column access where possible, declining on a failed probe. Regular reads propagate errors, apply missing or int narrowing and memoize the current doc.

The fast probe is optional. Storage depends on column caching.

**Compared paths** · comparators/LongComparator.java:51–110 ↔ top_field.rs:1924–1955,2890–2898

**Commits** · `4769ffd88`, `1ee67dcd9`, `bbdb8ce56`

- top_field.rs L1924 (`crates/lucene-search/src/top_field.rs#L1924`) · M82256, M82257, M82287

<a id="sortcore-sort_skip_test_switch"></a>
## Sort skip test switch

A test-only thread-local can suppress skipper use. The production branch is constant false.

Test control only, no search executed.

**Compared paths** · comparators/NumericComparator.java:122–134 ↔ top_field.rs:1971–1980

**Commits** · `dfdea3ca9`

- top_field.rs L1971 (`crates/lucene-search/src/top_field.rs#L1971`) · M82258

<a id="sortcore-sort_iter_dispatch"></a>
## Sort iter dispatch

Doc ID, cost and advance dispatch among all, range, materialized IDs, bitset, skip, adaptive and union variants. IDs seek by increasing probes and partitioning, bits seek the next set position and unknown-cost variants use a sentinel.

Advance assumes monotone targets. Cost is a lead-selection hint.

**Compared paths** · DocIdSetIterator.java:124–184 ↔ top_field.rs:2023–2089

**Commits** · `1ee67dcd9`, `4769ffd88`, `15b7bc82c`

- top_field.rs L2023 (`crates/lucene-search/src/top_field.rs#L2023`) · M82259, M82260, M82261

<a id="sortcore-sort_doc_bounds"></a>
## Sort doc bounds

Starts with all docs. Once the threshold permits skipping, a full queue eliminates later docs and a paging anchor can exclude an earlier leaf or define a suffix.

Constant-size range representation. Depends on ascending doc collection.

**Compared paths** · comparators/DocComparator.java:83–160 ↔ top_field.rs:2106–2144

**Commits** · `dfdea3ca9`

- top_field.rs L2106 (`crates/lucene-search/src/top_field.rs#L2106`) · M82262, M82263

<a id="sortcore-sort_term_union"></a>
## Sort term union

Rebuild orders active postings by current ID and sums costs. Advances a lagging root and sifts it down until the minimum reaches target.

Sorting rebuild and logarithmic repair per advanced posting, with work depending on overlap.

**Compared paths** · comparators/TermOrdValComparator.java:596–667 ↔ top_field.rs:2166–2215

**Commits** · `15b7bc82c`

- top_field.rs L2166 (`crates/lucene-search/src/top_field.rs#L2166`) · M82264, M82265, M82266

<a id="sortcore-sort_bitmap_cleanup"></a>
## Sort bitmap cleanup

On destruction, moves spare and active competitive bitmaps back to the pool when present.

Rust ownership and pool behavior. Clearing cost depends on allocated words.

**Compared paths** · comparators/NumericComparator.java:399–479 ↔ top_field.rs:2259–2272

**Commits** · `c605cb5de`

- top_field.rs L2259 (`crates/lucene-search/src/top_field.rs#L2259`) · M82267

<a id="sortcore-sort_value_presence"></a>
## Sort value presence

Entry metadata selects absent, all or a checked sparse byte slice. Sparse indexed DISI enumeration populates a maxDoc bitset with cardinality as cost.

Sparse conversion visits present IDs plus bitmap allocation and word counts. Metadata errors remain distinct from missing values.

**Compared paths** · comparators/NumericComparator.java:462–475 ↔ top_field.rs:2289–2336

**Commits** · `15b7bc82c`, `3dca853f7`

- top_field.rs L2289 (`crates/lucene-search/src/top_field.rs#L2289`) · M82268, M82269

<a id="sortcore-sort_encode_bounds"></a>
## Sort encode bounds

Bottom direction determines the bounded end. Prunable ties tighten it by one unless at an integer limit. Top tightens only for a full single-key queue with tie pruning. Missing eligibility combines direction, bottom ties and the paging top.

Comparable-domain arithmetic only. Indexed range validity depends on the selected key.

**Compared paths** · comparators/NumericComparator.java:275–337 ↔ top_field.rs:2341–2396

**Commits** · `1ee67dcd9`

- top_field.rs L2341 (`crates/lucene-search/src/top_field.rs#L2341`) · M82270, M82271, M82272

<a id="sortcore-sort_update_iterator"></a>
## Sort update iterator

Chooses skipper range or estimates bounded points against one eighth of iterator cost. Expensive ranges can switch to docs with values. Accepted ranges intersect to sorted deduplicated IDs or a bitset, recycling prior storage. Sampling adapts between 32 and 8192 with success and failure counters.

Estimate is a work heuristic. Point and skipper representations differ in setup cost.

**Compared paths** · comparators/NumericComparator.java:399–506 ↔ top_field.rs:2552–2659

**Commits** · `1ee67dcd9`

- top_field.rs L2552 (`crates/lucene-search/src/top_field.rs#L2552`) · M82275, M82276

<a id="sortcore-sort_point_visitor"></a>
## Sort point visitor

Converts packed bounds and classifies cells. Inside docs and batches respect the visited floor, crossing values need explicit checks. Records the first invalid doc, tracks additions and transfers sparse IDs to a reused or fresh bitmap at the size threshold. Batch length can trigger promotion.

Threshold scales near maxDoc divided by 128. Addition count may include repeated IDs.

**Compared paths** · comparators/NumericComparator.java:399–460 ↔ top_field.rs:2688–2815

**Commits** · `e443e4f93`, `6e557471f`, `c033a90cb`, `1ee67dcd9`, `139c10fc9`

- top_field.rs L2688 (`crates/lucene-search/src/top_field.rs#L2688`) · M82277, M82278, M82279, M82280, M82281, M82282, M82283, M82284

<a id="sortcore-sort_binary_access"></a>
## Sort binary access

Opens binary data by field metadata, handles absence, rejects other doc-value kinds and reads optional borrowed bytes.

Column lifetime bounds returned values. Retained slot bytes are a separate concern.

**Compared paths** · index/DocValues.java:253–274 ↔ top_field.rs:2836–2874

**Commits** · `db6423472`, `1b22f4b95`

- top_field.rs L2836 (`crates/lucene-search/src/top_field.rs#L2836`) · M82285, M82286

<a id="sortcore-sort_term_access"></a>
## Sort term access

Caches the current doc ordinal, translates lookup results with checked narrowing, distinguishes absent columns, and copies term bytes for retained values. Bottom comparisons substitute the configured missing ordinal.

Ordinal comparisons apply within the leaf. Term retrieval can allocate by length.

**Compared paths** · comparators/TermOrdValComparator.java:299–334,352–385 ↔ top_field.rs:3053–3091

**Commits** · `b658a5c64`, `15b7bc82c`

- top_field.rs L3053 (`crates/lucene-search/src/top_field.rs#L3053`) · M82291, M82292, M82293, M82294

<a id="sortcore-sort_walk_bits"></a>
## Sort walk bits

Exact unscored bitset traversal masks the first word and intersects live bits. It tracks competitive skips, can transfer to a cheaper lead, probes runs at eight adjacent bits and full words, and handles early counting.

Logical progress is forward. The amount of run lookahead depends on rejection and collector state.

**Compared paths** · Weight.java:230–366 ↔ top_field/walk/bits.rs:16–169

**Commits** · `f2aa49404`

- bits.rs L16 (`crates/lucene-search/src/top_field/walk/bits.rs#L16`) · M82157, M82158

<a id="sortcore-sort_walk_competitive"></a>
## Sort walk competitive

Aligns scorer and competitive iterator, optionally using membership on a cheaper lead. Exact scoring-independent matches can use runs or batches after 64 short-run probes. Batches preread ordinals, track narrowing and resume from the leading iterator. Scalar checks live docs before confirmation and reads scores lazily.

Run length 16 resets patience. Early count, scoring requirements and two-phase semantics restrict shortcuts.

**Compared paths** · Weight.java:230–366 ↔ top_field/walk.rs:12–273

**Commits** · `e6d623afb`

- walk.rs L12 (`crates/lucene-search/src/top_field/walk.rs#L12`) · M82159

<a id="sortcore-sort_walk_score"></a>
## Sort walk score

The optional scoring wrapper changes its requested doc without immediate seeking. Motion, cost and max score delegate to the inner scorer. A score advances a lagging tree and checks for an exact ID before use.

Requires agreement between matching and scoring trees. Failure is explicit.

**Compared paths** · Weight.java:230–366, Scorer.java:49–134 ↔ top_field/walk.rs:295–334

**Commits** · `e6d623afb`

- walk.rs L295 (`crates/lucene-search/src/top_field/walk.rs#L295`) · M82161, M82162, M82163, M82164, M82165, M82166, M82167

<a id="sortcore-sort_test_inputs"></a>
## Sort test inputs

Exercises incompatible types, empty keys, paging arity, zero hits, missing numeric defaults and incompatible point width.

Expected validation only. No tests run.

**Compared paths** · Sort.java:88–112, comparators/NumericComparator.java:354–377, index/DocValues.java:253–274 ↔ top_field/tests.rs:683–796

**Commits** · `cf85e49ba`

- tests.rs L683 (`crates/lucene-search/src/top_field/tests.rs#L683`) · M82130, M82131, M82132, M82133

<a id="sortcore-sort_test_order"></a>
## Sort test order

Checks floating special cases, key round trips, 2, 4 and 8 byte decoding and target advancement across explicit IDs, bits and all-doc forms.

Fixture expectations only.

**Compared paths** · util/NumericUtils.java:69–90, DocIdSetIterator.java:124–184 ↔ top_field/tests.rs:799–873

**Commits** · `cf85e49ba`

- tests.rs L799 (`crates/lucene-search/src/top_field/tests.rs#L799`) · M82134, M82135

<a id="sortcore-sort_test_visitor"></a>
## Sort test visitor

Exercises sampling growth after repeated failures, success decay and limits, visitor promotion at a small threshold, spare reuse and invalid positive and negative IDs.

Synthetic iterator and visitor inputs.

**Compared paths** · comparators/NumericComparator.java:399–506 ↔ top_field/tests.rs:876–1005

**Commits** · `cf85e49ba`

- tests.rs L876 (`crates/lucene-search/src/top_field/tests.rs#L876`) · M82136, M82137

<a id="sortcore-sort_test_bounds"></a>
## Sort test bounds

Builds a long comparator and competitive state with bottom 10, top 3 and missing 7. Checks encoded bounds, full queue and threshold gates, fallback to presence IDs, missing updates and absent, dense, sparse or invalid entry offsets.

Local states isolate comparator behavior.

**Compared paths** · comparators/NumericComparator.java:241–337,462–475 ↔ top_field/tests.rs:1007–1056,1108–1230

**Commits** · `cf85e49ba`

- tests.rs L1007 (`crates/lucene-search/src/top_field/tests.rs#L1007`) · M82138, M82139, M82142, M82143, M82144

<a id="sortcore-sort_test_pool"></a>
## Sort test pool

Checks reuse of two cleared 1003-bit sets across segments, mismatched lengths and pool byte cap.

Rust-specific pool expectations.

**Compared paths** · comparators/NumericComparator.java:399–479 ↔ top_field/tests.rs:1059–1105

**Commits** · `cf85e49ba`

- tests.rs L1059 (`crates/lucene-search/src/top_field/tests.rs#L1059`) · M82140, M82141

<a id="sortcore-sort_test_collection"></a>
## Sort test collection

Exercises lazy doc 5 scoring and absent-doc errors, exact or threshold-limited rest counts with masks, ordinal recovery from postings, first-error retention, unscored collection, minimum score filtering including NaN and empty heap pop.

Fixture assertions only. Uninversion and error propagation include Rust-specific paths.

**Compared paths** · Weight.java:230–366, TopFieldCollector.java:194–229, util/PriorityQueue.java:304–339 ↔ top_field/tests.rs:1233–1427

**Commits** · `cf85e49ba`

- tests.rs L1233 (`crates/lucene-search/src/top_field/tests.rs#L1233`) · M82145, M82146, M82147, M82148, M82149

<a id="sortcore-sort_test_segment_bounds"></a>
## Sort test segment bounds

Builds five 3000-doc groups with sparse and dense keys and optional deletions. Compares bounded and unbounded hit order across directions, K 1, 10, 100 and thresholds 0, 10, 1000 and exhaustive, checking totals and exact mode.

Fixed shape and expected comparisons only.

**Compared paths** · TopFieldCollector.java:194–229, comparators/NumericComparator.java:241–337 ↔ top_field/tests.rs:1438–1624

**Commits** · `766cd4aa9`, `e6d623afb`

- tests.rs L1438 (`crates/lucene-search/src/top_field/tests.rs#L1438`) · M82150, M82151, M82152

<a id="sortcore-sort_test_adaptive"></a>
## Sort test adaptive

Probes full-range crossings until adaptive skipping gives up and verifies the maxDoc boundary.

Rust adaptive behavior. No observed timing.

**Compared paths** · comparators/NumericComparator.java:241–273 ↔ top_field/tests.rs:1627–1650

**Commits** · `8d85cb797`

- tests.rs L1627 (`crates/lucene-search/src/top_field/tests.rs#L1627`) · M82153

<a id="sortcore-sort_test_child_unsigned"></a>
## Sort test child unsigned

Uses unsigned child values including raw minus one to exercise extremes, wrapping sum, average, child cap, repeated parent and missing cases.

Unsigned extension beyond Java extreme selectors.

**Compared paths** · join/ToParentBlockJoinSortField.java:253–323 ↔ top_field/tests.rs:1653–1703

**Commits** · `8d85cb797`

- tests.rs L1653 (`crates/lucene-search/src/top_field/tests.rs#L1653`) · M82154

<a id="sortcore-sort_test_batches"></a>
## Sort test batches

Compares batch and scalar sorted walks for keyword, long and secondary score, single term and OR, K 1, 10 and 300, three thresholds, first and later pages, with and without deletions. Includes batch-use instrumentation.

Parity test intent only.

**Compared paths** · Weight.java:230–366, TopFieldCollector.java:194–229 ↔ top_field/tests.rs:1711–1773

**Commits** · `e6d623afb`

- tests.rs L1711 (`crates/lucene-search/src/top_field/tests.rs#L1711`) · M82155, M82156

