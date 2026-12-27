# Field collapse and bounds

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="collapse-collapse_fixture"></a>
## Collapse fixture

Helpers open named indexes, construct match-all and single-term queries, derive group keys for physical documents and compare a collapsed run against each group's first occurrence in an exhaustive ranking. A keyword sort helper sets missing placement.

Test intent only. The reference uses the same Rust sort for all hits. Global indexing preserves deletion gaps.

**Compared paths** · FirstPassGroupingCollector.java:136–166,214–234, TermGroupSelector.java:53–104, top_field/collapse/tests.rs:8–132

**Commits** · `cf85e49ba`, `28119ed99`

- tests.rs L8 (`crates/lucene-search/src/top_field/collapse/tests.rs#L8`) · M81983, M81984, M81985, M81986, M81987, M81988, M81989

<a id="collapse-collapse_test_order"></a>
## Collapse test order

Fixtures compare ordered hits, keys, match totals and untracked maxima across numeric, keyword, score, document and compound sorts for four capacities. Another example checks independent slice totals and membership by leaf bases.

Test intent only. The single supplied slice is reordered before collection. Multi-slice results remain independent.

**Compared paths** · FirstPassGroupingCollector.java:183–234,363–391, IndexSearcher.java:754–799, top_field/collapse/tests.rs:135–266

**Commits** · `cf85e49ba`, `28119ed99`

- tests.rs L135 (`crates/lucene-search/src/top_field/collapse/tests.rs#L135`) · M81990, M81991

<a id="collapse-collapse_test_page"></a>
## Collapse test page

The keyword fixture requests two 25-group pages in both directions and compares against the full reference and original total. A numeric example permits repetition of the boundary group, deduplicates consecutive keys and compares the resulting prefix.

Test intent only. The combined cursor and group policy is an extension.

**Compared paths** · TopFieldCollector.java:263–289, FirstPassGroupingCollector.java:214–234, top_field/collapse/tests.rs:269–339

**Commits** · `cf85e49ba`, `28119ed99`

- tests.rs L269 (`crates/lucene-search/src/top_field/collapse/tests.rs#L269`) · M81992

<a id="collapse-collapse_test_scores"></a>
## Collapse test scores

Compare a tracked maximum under numeric sort with the first score-sorted hit. Request an empty result at an extreme minimum and compare counts at a middle distinct score with direct inclusive filtering.

Test intent only. Uses a term query, default scoring and a numeric grouping field.

**Compared paths** · FirstPassGroupingCollector.java:174–182,214–234, TopFieldCollector.java:93–130, top_field/collapse/tests.rs:342–416

**Commits** · `cf85e49ba`, `28119ed99`

- tests.rs L342 (`crates/lucene-search/src/top_field/collapse/tests.rs#L342`) · M81993

<a id="collapse-collapse_test_errors"></a>
## Collapse test errors

Fixtures request errors for multi-valued numeric and keyword keys, mismatched types, empty sort, zero groups, two-key paging and an unknown segment. An absent field should yield a single missing group.

Test intent only. Messages and cursor restrictions are specific to the adapter.

**Compared paths** · FirstPassGroupingCollector.java:93–121, TopFieldCollectorManager.java:94–112, top_field/collapse/tests.rs:419–537

**Commits** · `cf85e49ba`, `f4a116665`

- tests.rs L419 (`crates/lucene-search/src/top_field/collapse/tests.rs#L419`) · M81994

<a id="collapse-collapse_dispatch"></a>
## Collapse dispatch

Delegate without a cut. Check sort presence, positive K and one sort key with an anchor, rewrite point ranges, prepare reader statistics and decide whether max tracking needs a separate score. Sort indices within each slice and choose serial or parallel scheduling by estimated matches.

One result per slice. Without supplied slices all paired readers and segments participate. State scales with K and comparator count per slice. This adapts Java grouping for OpenSearch.

**Compared paths** · FirstPassGroupingCollector.java:93–121, IndexSearcher.java:754–799,1014–1049, top_field/collapse.rs:99–201

**Commits** · `28119ed99`

- collapse.rs L99 (`crates/lucene-search/src/top_field/collapse.rs#L99`) · M81995, M81996

<a id="collapse-collapse_termination"></a>
## Collapse termination

Compute a match-count cut, build the corresponding ordered prefix of leaves and pass an exclusive final local bound using saturated increment. Return the sole result with the cut.

An extension with a prefix-discovery pass before collection. No parallel slices or separate minimum-score filter here.

**Compared paths** · FirstPassGroupingCollector.java:214–234, IndexSearcher.java:804–871, top_field/collapse.rs:211–243

**Commits** · `28119ed99`

- collapse.rs L211 (`crates/lucene-search/src/top_field/collapse.rs#L211`) · M81997

<a id="collapse-collapse_selector"></a>
## Collapse selector

Metadata selects absent, numeric, sorted numeric, sorted or sorted set readers. Exact advance distinguishes missing, long, keyword ordinal and multiple values. Collapse rejects multiple values with a document-specific error and resolves keyword bytes on demand.

Rust numeric groups use exact longs. Java range grouping is only a selector reference. Dictionary lookup and copying depend on term length.

**Compared paths** · TermGroupSelector.java:53–104, LongRangeGroupSelector.java:57–86, top_field/collapse.rs:292–385

**Commits** · `28119ed99`, `675e4af3f`

- collapse.rs L292 (`crates/lucene-search/src/top_field/collapse.rs#L292`) · M81998, M81999, M82000, M82001, M82002

<a id="collapse-collapse_hybrid"></a>
## Collapse hybrid

The hybrid wrapper opens a selector with a missing initial key, stores the latest successful document key and materializes its value on request. Keyword bytes are resolved at copy time.

One current key per leaf. This adapts group selection for hybrid search.

**Compared paths** · TermGroupSelector.java:53–104, top_field/collapse.rs:400–422,782–794

**Commits** · `2096c4276`

- collapse.rs L400 (`crates/lucene-search/src/top_field/collapse.rs#L400`) · M82003, M82004, M82005

<a id="collapse-collapse_vector_column"></a>
## Collapse vector column

Build an ID array by scanning physical documents. Keyword IDs are local ordinals counted by a seen table. Numeric values receive dense IDs via a map and a sorted reverse index. Missing adds one group. The builder creates group member spans and consults the segment column cache.

Grouped vector search is an extension. Construction scales with maxDoc, ordinal span and numeric cardinality G, with O(G log G) reverse sorting. Cache admission and search-local builds differ in lifetime.

**Compared paths** · TermGroupSelector.java:53–104, top_field/collapse.rs:441–519, exec/cache.rs:379–393,819–886, knn_search.rs:758–781

**Commits** · `c572ba2db`, `edaef97e1`, `675e4af3f`

- collapse.rs L441 (`crates/lucene-search/src/top_field/collapse.rs#L441`) · M82006

<a id="collapse-collapse_vector_lookup"></a>
## Collapse vector lookup

Document lookup reads a stored ID with a missing default. Reverse lookup maps missing to −1, resolves keyword bytes via dictionary lookup and binary-searches the value-sorted numeric ID permutation. Member ranges borrow arrays alongside the group count.

Direct document and metadata access is constant-time. Numeric reverse lookup takes logarithmic comparisons. IDs remain segment-local.

**Compared paths** · TermGroupSelector.java:53–104, top_field/collapse.rs:527–585, vector_query/grouped.rs:44–63

**Commits** · `c572ba2db`, `edaef97e1`, `675e4af3f`

- collapse.rs L527 (`crates/lucene-search/src/top_field/collapse.rs#L527`) · M82007, M82008, M82009, M82010

<a id="collapse-collapse_vector_values"></a>
## Collapse vector values

Document conversion checks the multiple-value sentinel first. Negative IDs in the lower converter denote missing. Keyword values are copied through a selector and numeric IDs index the stored longs with checked bounds.

Group merging uses materialized cross-leaf values. Dictionary reads can fail and term copies scale with bytes.

**Compared paths** · TermGroupSelector.java:91–104, top_field/collapse.rs:592–618, knn_search.rs:850–869

**Commits** · `c572ba2db`, `675e4af3f`

- collapse.rs L592 (`crates/lucene-search/src/top_field/collapse.rs#L592`) · M82011, M82012

<a id="collapse-collapse_vector_members"></a>
## Collapse vector members

The slot helper adds one in a widened integer and defaults failed unsigned conversion to zero. Counting and prefix sums allocate per-slot starting offsets. A second pass writes IDs in increasing order with a cursor per slot and excludes the multiple-value marker during writes.

Linear work and storage in document count and maximum slot span. This is a grouped vector extension.

**Compared paths** · TermGroupSelector.java:70–104, top_field/collapse.rs:619–657, vector_query/grouped.rs:44–63,258–294

**Commits** · `edaef97e1`, `675e4af3f`, `189910f43`

- collapse.rs L626 (`crates/lucene-search/src/top_field/collapse.rs#L626`) · M82013, M82014

<a id="collapse-collapse_group_state"></a>
## Collapse group state

Both allocate a spare slot beyond K, disable comparator pruning and order representatives by sort keys then global document. Rust sets bottom from the last ordered group and initializes the ordered set via stable sort and deduplication of group indices.

Storage scales with occupied groups and K times key count. Initial sorting uses O(K log K) worst-case comparisons.

**Compared paths** · FirstPassGroupingCollector.java:93–121,258–266,363–391, top_field/collapse.rs:677–729, tree_set.rs:25–38

**Commits** · `28119ed99`, `39d12f5ed`

- collapse.rs L677 (`crates/lucene-search/src/top_field/collapse.rs#L677`) · M82015, M82016, M82017, M82018

<a id="collapse-collapse_group_collect"></a>
## Collapse group collect

Rust increments total and sets score before cursor and bottom comparisons. Competitive documents reach the selector. A per-leaf ordinal map accelerates keyword matching against global value keys. New and retained groups then take separate paths.

The page tie compares the local document with the supplied anchor ID. A keyword miss can require materialization. Core first-pass grouping has no combined paging policy.

**Compared paths** · FirstPassGroupingCollector.java:183–234, TermGroupSelector.java:70–104, TopFieldCollector.java:263–289, top_field/collapse.rs:732–794

**Commits** · `28119ed99`, `675e4af3f`

- collapse.rs L732 (`crates/lucene-search/src/top_field/collapse.rs#L732`) · M82019, M82020

<a id="collapse-collapse_group_new"></a>
## Collapse group new

Startup copies representatives into successive slots, records keys and optional ordinals, then builds ordered state at K. Both implementations recycle the bottom slot when full. Rust removes the old ordinal, updates both maps and refreshes comparator bottoms.

Group count stays bounded by K. Rust binary-searches a ring buffer of indices and moves the shorter side on insertion. Java uses an ordered tree.

**Compared paths** · FirstPassGroupingCollector.java:237–295, top_field/collapse.rs:797–852, tree_set.rs:40–57

**Commits** · `28119ed99`, `39d12f5ed`

- collapse.rs L797 (`crates/lucene-search/src/top_field/collapse.rs#L797`) · M82021

<a id="collapse-collapse_group_existing"></a>
## Collapse group existing

Rust copies into the spare slot before testing keys. Java copies one comparator at a time until a decision and completes remaining copies for a winner. Both swap winning slots, avoid reordering an improving leader and refresh the bottom if needed.

Ties preserve the earlier representative under document-order traversal. Rust key-copy work depends on the full sort. Removal and reinsertion depend on group position.

**Compared paths** · FirstPassGroupingCollector.java:297–361, top_field/collapse.rs:855–898, tree_set.rs:40–70

**Commits** · `28119ed99`, `39d12f5ed`

- collapse.rs L855 (`crates/lucene-search/src/top_field/collapse.rs#L855`) · M82022

<a id="collapse-collapse_result"></a>
## Collapse result

If fewer than K groups were retained, build the ordered set on demand. Walk indices best first, convert each slot to a hit, clone the group key and return both vectors with total and max score.

Output bounded by K plus copied bytes. Java exposes sorted group records and an optional offset.

**Compared paths** · FirstPassGroupingCollector.java:136–170, top_field/collapse.rs:901–924

**Commits** · `28119ed99`

- collapse.rs L901 (`crates/lucene-search/src/top_field/collapse.rs#L901`) · M82023

<a id="collapse-collapse_leaf"></a>
## Collapse leaf

The callback applies an optional inclusive minimum, tracks a maximum, records the first error and publishes no pruning threshold. Traversal chooses complete or unscored bulk execution, opens selectors, clears ordinal associations and collects live hits below any cut.

Callback advertises Complete while scorer construction receives an explicit mode. Leaf context has no explicit similarity here. Ordinal resets traverse retained groups. Separate maximum is emitted only if tracked and finite.

**Compared paths** · FirstPassGroupingCollector.java:174–182,385–392, TermQuery.java:60–86, IndexSearcher.java:804–871, top_field/collapse.rs:939–1030

**Commits** · `28119ed99`

- collapse.rs L939 (`crates/lucene-search/src/top_field/collapse.rs#L939`) · M82024, M82025, M82026, M82027

<a id="collapse-sorted_state"></a>
## Sorted state

Initialize a field collector with sort, K, threshold and anchor, plus a negative-infinity maximum. Finalization extracts top documents and copies a finite maximum only when tracking is requested.

One state persists across leaf batches. Score tracking is an extra result field.

**Compared paths** · TopFieldCollector.java:78–130, TopFieldCollectorManager.java:180–186, top_field/escalating.rs:13–26

**Commits** · `2d9a8f454`

- escalating.rs L13 (`crates/lucene-search/src/top_field/escalating.rs#L13`) · M82028, M82029

<a id="collapse-sorted_escalation"></a>
## Sorted escalation

Short inputs use ordinary dispatch. Otherwise Rust prepares the run, tries bounded numeric search, then processes steps serially and estimates remaining time from covered physical documents. It assigns remaining leaves largest first to the lightest available slice, restores index order and merges results.

For R remaining leaves and S slices assignment costs O(R log R + RS) before per-slice sorting. Document counts need not predict selectivity. Java normally computes slices before execution.

**Compared paths** · IndexSearcher.java:347–395,754–799,1014–1049, top_field/escalating.rs:46–155

**Commits** · `2d9a8f454`

- escalating.rs L46 (`crates/lucene-search/src/top_field/escalating.rs#L46`) · M82030

<a id="collapse-sorted_merge"></a>
## Sorted merge

Both sum totals and propagate lower bounds. Rust extends one vector with all partial hits, stably sorts by keys then document and truncates to K. Java validates partial records then advances a priority queue of slice heads to the requested window.

For H partial hits Rust processes H records before truncation with O(H log H) worst-case sorting. Java validates H records then orders via a queue sized by nonempty inputs. Standalone Rust merge does not combine tracked maxima.

**Compared paths** · TopFieldCollectorManager.java:180–186, TopDocs.java:127–196,281–355, top_field/escalating.rs:159–179, top_field.rs:5116–5120

**Commits** · `336a968c9`, `2d9a8f454`

- escalating.rs L159 (`crates/lucene-search/src/top_field/escalating.rs#L159`) · M82031

<a id="collapse-sorted_validate"></a>
## Sorted validate

Reject an empty sort or cursor with a value count unequal to sort width. If any key is a keyword require an aligned term vector as well. Java validates field array and arity.

At most one scan over sort keys. Array shape is separate from key semantics.

**Compared paths** · TopFieldCollectorManager.java:94–112, top_field/escalating.rs:183–205

**Commits** · `daf328d9e`

- escalating.rs L183 (`crates/lucene-search/src/top_field/escalating.rs#L183`) · M82032

<a id="collapse-sorted_numeric_bounds"></a>
## Sorted numeric bounds

Use table extrema or a checked minimum plus maximum encoded step count times a positive gcd. Empty input, per-block or adaptive widths, widths above 62 and checked overflows decline a bound.

Linear in table size or constant for a fixed-width column. The computed interval can be conservative.

**Compared paths** · LongComparator.java:88–106, top_field/leaf_bound.rs:18–33

**Commits** · `766cd4aa9`

- leaf_bound.rs L18 (`crates/lucene-search/src/top_field/leaf_bound.rs#L18`) · M82033

<a id="collapse-sorted_leaf_skip"></a>
## Sorted leaf skip

With a full queue, nonexhaustive collection and a lower-bound count, inspect the best direction-adjusted sign per key. A strictly losing best permits skipping, a possible tie moves to the next key and an unknown or possibly winning key keeps the leaf. All-key ties keep it.

Work scales with inspected bounds. A test-only switch disables optimization. Exact-count and partially filled collectors do not use it.

**Compared paths** · TopFieldCollector.java:78–113, top_field/leaf_bound.rs:48–77

**Commits** · `766cd4aa9`

- leaf_bound.rs L48 (`crates/lucene-search/src/top_field/leaf_bound.rs#L48`) · M82034

<a id="collapse-sorted_leaf_signs"></a>
## Sorted leaf signs

For single-valued keywords compare first and last dictionary ordinals, and for numbers use encoded extrema. Include missing placement for sparse columns. Reject int bounds outside signed 32-bit domain. Reduce signs to an optional minimum and maximum.

At most two endpoints and a missing value after metadata lookup. Multi-valued columns and unknown numeric bounds cannot provide this proof.

**Compared paths** · TermOrdValComparator.java:314–334, LongComparator.java:88–106, IntComparator.java:88–106, top_field/leaf_bound.rs:84–135

**Commits** · `766cd4aa9`

- leaf_bound.rs L84 (`crates/lucene-search/src/top_field/leaf_bound.rs#L84`) · M82035, M82036, M82037

<a id="collapse-newest_fixture"></a>
## Newest fixture

Boxed field helpers and a deterministic wrapping generator construct six committed batches, one shuffled and one singleton. Numeric point and doc-value pairs, skipper-only columns, multi-valued fields, sparse terms, ties, missing values and deletions vary sort inputs.

Test intent only. The fixture uses its specified Lucene104 codec name and 10.5.0 metadata. Java 10.6.1 remains the behavior reference.

**Compared paths** · IndexSearcher.java:347–395, TopFieldCollector.java:78–113, top_field/newest_n/tests.rs:37–105

**Commits** · `e6ac5af36`

- tests.rs L37 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L37`) · M82038, M82039, M82040

<a id="collapse-newest_cases"></a>
## Newest cases

Helpers build term and match-all clauses, overlapping range conjunctions and unions, wrapped index-or-doc-values filters, exclusions and no-hit cases. Keys vary direction, missing placement and min, max or sum selection. The runner toggles bounded search around the same entry point.

Test intent only. Both compared paths share Rust execution infrastructure.

**Compared paths** · TopFieldCollector.java:78–130,263–289, IndexSearcher.java:725–741, top_field/newest_n/tests.rs:107–271

**Commits** · `e6ac5af36`, `638e842c1`, `6d59695a0`

- tests.rs L107 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L107`) · M82041, M82042, M82043, M82044, M82045

<a id="collapse-newest_equivalence"></a>
## Newest equivalence

The matrix compares exact and bounded hits across four sizes, anchors and three thresholds. It checks totals or lower bounds between required floor and exact total, and counts slices and fallback passes. A second fixture expects one slice for a descending time key and none when missing can sort first.

Test intent only. The counters describe path selection without measuring speed.

**Compared paths** · TopFieldCollector.java:78–130,263–289, top_field/newest_n/tests.rs:274–345, top_field/newest_n.rs:68–86,414–455

**Commits** · `e6ac5af36`, `3fc8e43d9`

- tests.rs L274 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L274`) · M82046, M82047

<a id="collapse-newest_required"></a>
## Newest required

Check that a lone optional point range with minimum zero or one is required until another must clause appears. Check ascending and descending endpoint intersection, an exclusive previous boundary under wrappers and separate range filters for multiple values.

Test intent only. These target internal narrowing decisions. Core Boolean occurrence rules provide the membership constraint.

**Compared paths** · BooleanWeight.java:167–213, TopFieldCollector.java:93–113, top_field/newest_n/tests.rs:348–370,522–557

**Commits** · `6d59695a0`, `3fc8e43d9`

- tests.rs L348 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L348`) · M82048, M82052

<a id="collapse-newest_step"></a>
## Newest step

An anchored document-order match-all page is supplied to ordinary and escalating search. A step covering all leaves and a panic-on-use worker-count callback target single-step fallback and identical hits and totals.

Test intent only. Parallel handoff is deliberately excluded.

**Compared paths** · IndexSearcher.java:754–799, TopFieldCollector.java:263–289, top_field/newest_n/tests.rs:373–430

**Commits** · `8d85cb797`

- tests.rs L373 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L373`) · M82049

<a id="collapse-newest_exclusion"></a>
## Newest exclusion

A 12000-document exclusion fixture checks six repeated threshold counts, cache population, an exact total of 2280 and three ten-hit pages. A second fixture pages both directions in chunks of 97 across tied and missing keys through an empty final page.

Test intent only. The first reference uses arithmetic survivor IDs. The second shares ordinary Rust ranking.

**Compared paths** · TopFieldCollector.java:78–113,263–289, top_field/newest_n/tests.rs:433–519

**Commits** · `f47fefa1e`

- tests.rs L433 (`crates/lucene-search/src/top_field/newest_n/tests.rs#L433`) · M82050, M82051

