# Multi-segment preparation, ranking and merge

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="multientry-multi_leaf_merge"></a>
## Multi leaf merge

Each callback fills a bounded local collector. Retained IDs are translated by the leaf base and offered to a second collector. Pagination translates the global anchor back to each leaf with saturating subtraction while retaining its score.

Two bounded queues at a time and up to leaves × K re-offers. Java merge walks the sorted heads. Rust allows K zero.

**Compared paths** · IndexSearcher.java:593–629, TopScoreDocCollector.java:63–131, TopDocs.java:281–356 ↔ multi_segment.rs:179–196,274–295

**Commits** · `1e5aa0c70`, `074781688`

- multi_segment.rs L179 (`crates/lucene-search/src/multi_segment.rs#L179`) · M78584, M78587

<a id="multientry-multi_shared_search"></a>
## Multi shared search

Sorts leaf indexes by ascending base before shifting IDs into one threshold-aware collector. The noncounting entry discards its total. Earlier competitive scores carry into later leaves where equal scores lose on global ID.

Ordering requires an index vector and at most O(L log L) sorting for L segments. Bases and local IDs are caller supplied.

**Compared paths** · IndexSearcher.java:810–864, TopScoreDocCollector.java:63–173 ↔ multi_segment.rs:207–247

**Commits** · `7867edc49`, `f22dd8a5a`

- multi_segment.rs L207 (`crates/lucene-search/src/multi_segment.rs#L207`) · M78585, M78586

<a id="multientry-multi_parallel_search"></a>
## Multi parallel search

Rayon maps one local collector per leaf, translates retained IDs, gathers leaf vectors in input order and re-offers hits serially. The shared version wires an accumulator and requested hit threshold into each local collector.

Up to L × K retained hit records before reduction. Java collector count follows slices and TopDocs.merge uses a queue of heads.

**Compared paths** · IndexSearcher.java:347–389,756–799, TopScoreDocCollectorManager.java:84–100,127–139 ↔ multi_segment.rs:320–358,439–473

**Commits** · `074781688`, `dc1cacd60`

- multi_segment.rs L320 (`crates/lucene-search/src/multi_segment.rs#L320`) · M78588, M78590

<a id="multientry-multi_callback_deadline"></a>
## Multi callback deadline

Checks the clock before each callback. Sequential collection breaks at expiry. Parallel tasks supply empty vectors and record a relaxed atomic flag. Both return kept hits and a flag for omitted work.

Checks are per callback, with no interruption inside one. Java bulk scoring polls by document interval.

**Compared paths** · IndexSearcher.java:837–868, TimeLimitingBulkScorer.java:70–91 ↔ multi_segment.rs:385–410,486–530

**Commits** · `eed269afe`

- multi_segment.rs L385 (`crates/lucene-search/src/multi_segment.rs#L385`) · M78589, M78591

<a id="multientry-multi_global_term"></a>
## Multi global term

Saturating sums track known maxDoc, field totals and exact term frequencies across leaves. Missing dictionaries can contribute termless reader or buffer statistics. A missing field everywhere yields None and a failed seek propagates.

One lookup per leaf and a seek per visible dictionary. Unknown maxDoc contributes zero. Physical frequencies include deletions.

**Compared paths** · IndexSearcher.java:1142–1170, index/TermStates.java:96–123 ↔ multi_segment.rs:540–613

**Commits** · `0f0bb57fb`, `b6f54d6a1`, `65887edd6`, `d6c27fa8f`

- multi_segment.rs L540 (`crates/lucene-search/src/multi_segment.rs#L540`) · M78592, M78593, M78594, M78595, M78596, M78597

<a id="multientry-multi_average_length"></a>
## Multi average length

Sums total term frequencies and document counts before applying the average-length helper once. Falls back to termless reader data for leaves without a field dictionary.

Linear in leaves. This helper consults the reader fallback only. FieldSums also accepts a detached buffer map.

**Compared paths** · IndexSearcher.java:1157–1170, BM25Similarity.java:102–110 ↔ multi_segment.rs:665–682

**Commits** · `eb76a889c`, `d6c27fa8f`

- multi_segment.rs L665 (`crates/lucene-search/src/multi_segment.rs#L665`) · M78599

<a id="multientry-multi_fuzzy_stats"></a>
## Multi fuzzy stats

Gathers field-bearing leaves into one fuzzy expansion and optionally registers winner states in the global map. Each uncached nonempty winner starts with every participating leaf absent, fills collected ordinals excluding hidden terms, and accumulates frequencies. Empty input or winner triggers exact state lookups.

State initialization scales with retained terms × participating leaves. The public statistics-only wrapper does not retain those per-term states.

**Compared paths** · TermCollectingRewrite.java:47–80, TopTermsRewrite.java:62–173, BlendedTermQuery.java:271–302 ↔ multi_segment.rs:701–763

**Commits** · `c9a7ce4ed`, `d58091e01`

- multi_segment.rs L701 (`crates/lucene-search/src/multi_segment.rs#L701`) · M78600, M78601

<a id="multientry-multi_stat_modes"></a>
## Multi stat modes

Scored requests enter reader_stats with the supplied or default similarity. Score-free requests first collect function sources, return None for an empty set, otherwise request function preparation only.

Preparation depends on score mode and query tree. Function sources can require reader-level weights even when the outer collector never requests scores.

**Compared paths** · IndexSearcher.java:756–762,988–1002, FunctionQuery.java:61–72,167–173 ↔ multi_segment.rs:769–825

**Commits** · `a3e670e82`, `951494268`, `fc18e364b`, `597aa222e`

- multi_segment.rs L769 (`crates/lucene-search/src/multi_segment.rs#L769`) · M78602, M78603, M78604, M78605

<a id="multientry-multi_walk_terms"></a>
## Multi walk terms

Collects field, term bytes and optional frequencies. Descends scored Boolean, dismax and boost children, extracts phrase, span and multiphrase leaves and registers fuzzy and explicit multi-term rewrites. Extended children are visited recursively.

Copies bytes per occurrence. Boolean traversal, function preparation and the unscored fuzzy walk determine which nodes reach this helper.

**Compared paths** · TermQuery.java:51–85, PhraseQuery.java:455–487, TermCollectingRewrite.java:47–80 ↔ multi_segment.rs:837–898

**Commits** · `c9a7ce4ed`, `2090b1bc4`, `b1446c567`

- multi_segment.rs L837 (`crates/lucene-search/src/multi_segment.rs#L837`) · M78607

<a id="multientry-multi_walk_unscored"></a>
## Multi walk unscored

An additional recursive walk collects fuzzy clauses through all Boolean occurrences, dismax, boosts, constant scores and extended children. This preserves the expansion input for fuzzy clauses outside scoring positions in a full reader preparation.

Linear traversal before deduplication by the caller. This function collects only the Fuzzy variant.

**Compared paths** · BooleanQuery.java:299–318, FuzzyQuery.java:60–63, TopTermsRewrite.java:62–88 ↔ multi_segment.rs:903–932

**Commits** · `d3f326980`, `fc18e364b`

- multi_segment.rs L903 (`crates/lucene-search/src/multi_segment.rs#L903`) · M78608

<a id="multientry-multi_term_entry"></a>
## Multi term entry

Delegates hits-only and counting APIs to one routine. Builds reader statistics and states, returns exact zero on absence, gates a separate count by threshold, K and physical frequency, and ranks with a shared collector. Checks the state list for known absences before calling the term scorer. A separate count replaces the ranked total with an exact relation.

The plain entry disables the split. The split entry requires at least 8192 estimated matches. The state check uses field addresses while Java indexes by leaf ordinal.

**Compared paths** · TermQuery.java:128–160,298–313, index/TermStates.java:96–123,175–183, TopScoreDocCollector.java:58–67 ↔ multi_segment.rs:1049–1056,1350–1472

**Commits** · `1e5aa0c70`, `f22dd8a5a`, `a83a264af`

- multi_segment.rs L1049 (`crates/lucene-search/src/multi_segment.rs#L1049`) · M78610, M78619, M78620, M78621, M78622

<a id="multientry-multi_or_plan"></a>
## Multi or plan

For a plain term-only SHOULD query with minimum at most one and no carried frequencies, aggregates sum, maximum and number of present lists. Known undeleted physical sizes can establish a universal term. Complete wide default-similarity queries additionally gate the decision by balance, mean list length and heap size.

O(clauses + leaves) using existing statistics. These empirical rules decide whether to count separately. They do not establish a speed comparison.

**Compared paths** · BooleanScorerSupplier.java:72–92,297–328, TopScoreDocCollector.java:58–67 ↔ multi_segment.rs:1108–1190

**Commits** · `3a473bd00`, `d6a4659ac`, `e0bfbc92e`

- multi_segment.rs L1108 (`crates/lucene-search/src/multi_segment.rs#L1108`) · M78612, M78613

<a id="multientry-multi_single_clause_checks"></a>
## Multi single clause checks

Recognizes a sole scored term-only dismax through boosts, and a sole required or filtering point set through boosts and constant scores. Rejects extra occurrence groups to preserve independent planning for mixtures.

Linear in wrapper depth and disjunct count. These are count-plan predicates, not match evaluations.

**Compared paths** · BooleanQuery.java:268–297, BooleanScorerSupplier.java:176–233 ↔ multi_segment.rs:1193–1226

**Commits** · `e33fb6064`

- multi_segment.rs L1193 (`crates/lucene-search/src/multi_segment.rs#L1193`) · M78614, M78615

<a id="multientry-multi_split_count"></a>
## Multi split count

Translates a decision into no split, a statistically known total, or the saturating sum of no-score leaf counts. Propagates planner and leaf errors.

A separate pass can revisit every leaf. The helper relies on the upstream decision for reader-wide preparation requirements.

**Compared paths** · IndexSearcher.java:501–548, BooleanWeight.java:167–237 ↔ multi_segment.rs:1238–1260,1278–1286

**Commits** · `a83a264af`, `e33fb6064`

- multi_segment.rs L1238 (`crates/lucene-search/src/multi_segment.rs#L1238`) · M78616, M78617

<a id="multientry-multi_term_page_and_parallel"></a>
## Multi term page and parallel

Both gather global term statistics and per-leaf bases before forwarding local postings, norms and live masks to a max-score scorer. Pagination uses a translated anchor and concurrency uses the shared score accumulator.

A fresh statistics pass precedes each call. Norms are indexed by the original leaf position.

**Compared paths** · IndexSearcher.java:593–629,756–799, TermQuery.java:51–85 ↔ multi_segment.rs:1485–1553

**Commits** · `074781688`, `dc1cacd60`, `0f0bb57fb`

- multi_segment.rs L1485 (`crates/lucene-search/src/multi_segment.rs#L1485`) · M78623, M78624

<a id="multientry-multi_boolean_entries"></a>
## Multi boolean entries

Ordinary sequential scoring uses one shared collector and ordinary parallel scoring shares the accumulator. The sequential max-score wrapper uses the counting entry with threshold zero. The parallel max-score wrapper uses independent local collectors with reader statistics.

One reader preparation plus leaf work. Parallel wrappers retain local top lists. Function names alone do not establish the executed pruning strategy.

**Compared paths** · IndexSearcher.java:756–816, TopScoreDocCollectorManager.java:127–139 ↔ multi_segment.rs:1565–1606,1635–1643,2485–2503

**Commits** · `1e5aa0c70`, `dc1cacd60`, `d019548b5`, `7867edc49`

- multi_segment.rs L1565 (`crates/lucene-search/src/multi_segment.rs#L1565`) · M78625, M78626, M78627, M78661

<a id="multientry-multi_positional_candidates"></a>
## Multi positional candidates

Estimates work by summing physical frequencies across leaves. Takes minima across phrase positions and near clauses, sums alternatives within a multiphrase position or span OR, and takes the maximum over scored Boolean children or dismax alternatives. Failed seeks use known leaf size.

O(positional term occurrences × leaves) dictionary probes. This Rust estimate affects slicing only. Java general slicing uses reader sizes.

**Compared paths** · IndexSearcher.java:347–389, PhraseQuery.java:455–487 ↔ multi_segment.rs:1829–1886

**Commits** · `019d7d589`

- multi_segment.rs L1829 (`crates/lucene-search/src/multi_segment.rs#L1829`) · M78632, M78633, M78634, M78635

<a id="multientry-multi_split_bounds"></a>
## Multi split bounds

A nonempty MUST list of points ranges, prefixes or wildcards with no SHOULD clauses has a bound equal to the number of scoring clauses. A separate predicate looks for fuzzy expansion through Boolean occurrences, dismax, boost and constant score.

Shape-specific gates for split ranking. Filters and prohibited clauses do not add score. The expansion predicate handles the listed wrappers.

**Compared paths** · ConstantScoreScorer.java:144–174, FuzzyQuery.java:60–63 ↔ multi_segment.rs:1942–1977

**Commits** · `684375a42`, `f2aa49404`

- multi_segment.rs L1942 (`crates/lucene-search/src/multi_segment.rs#L1942`) · M78637, M78638, M78639

<a id="multientry-multi_supplied_statistics"></a>
## Multi supplied statistics

Rewrites points ranges, gathers global statistics, applies an external source, then reapplies carried frequencies by field and term. Traverses MUST, SHOULD and prohibited clauses, expands phrase and span leaves and recurses through nested scored children before shared collection.

The restoration map holds one optional frequency per key. Repeated entries overwrite the same key in walk order. Leaf postings are still local.

**Compared paths** · IndexSearcher.java:1142–1170, TermQuery.java:51–85,298–313 ↔ multi_segment.rs:1980–2056

**Commits** · `92242ec6c`

- multi_segment.rs L1980 (`crates/lucene-search/src/multi_segment.rs#L1980`) · M78640, M78641, M78642

<a id="multientry-multi_prepared_boolean"></a>
## Multi prepared boolean

Owns a rewritten or cloned Boolean query and reader statistics for repeated per-leaf use. The local collector appends every scored hit and sorts by local document ID only if a descending pair is detected.

Stores H hits for H matches, with a linear order check and O(H log H) fallback. Callers supply a corresponding leaf and norms.

**Compared paths** · IndexSearcher.java:756–762,810–867, LeafCollector.java:71–104 ↔ multi_segment.rs:2069–2102

**Commits** · `550d0adf5`

- multi_segment.rs L2069 (`crates/lucene-search/src/multi_segment.rs#L2069`) · M78643, M78644, M78645

<a id="multientry-multi_similarity_entry"></a>
## Multi similarity entry

Default BM25 delegates to the max-score path. Otherwise the entry rewrites point ranges, gathers reader statistics and supplies the explicit similarity to each segment scorer under a shared collector.

The statistics call itself uses global_boolean_stats, whose implicit similarity can come from segment metadata. No cross-similarity claim for function preparation.

**Compared paths** · IndexSearcher.java:756–762,988–1002, TermQuery.java:51–85 ↔ multi_segment.rs:2123–2149

**Commits** · `65887edd6`

- multi_segment.rs L2123 (`crates/lucene-search/src/multi_segment.rs#L2123`) · M78646

<a id="multientry-multi_deadline_entry"></a>
## Multi deadline entry

Prepares ranges and statistics, checks deadlines across segments and within the per-leaf bulk scorer, then combines interval expiry with the skipped-leaf flag. Each leaf receives its own collector and local context.

Preparation precedes deadline polling at this layer. Partial hits are paired with a Boolean timeout signal.

**Compared paths** · IndexSearcher.java:837–872, TimeLimitingBulkScorer.java:70–91 ↔ multi_segment.rs:2157–2200

**Commits** · `e795e7001`, `eed269afe`

- multi_segment.rs L2157 (`crates/lucene-search/src/multi_segment.rs#L2157`) · M78647

<a id="multientry-multi_sparse_synonym"></a>
## Multi sparse synonym

Sums maxDoc and synonym physical document frequencies across leaves. Requires four times summed frequency strictly below maxDoc, returning false for unknown sizes or lookup errors.

O(leaves × synonym terms). Duplicate matches can inflate the estimate, which guides the split decision only.

**Compared paths** · SynonymQuery.java:183–216,285–317 ↔ multi_segment.rs:2245–2267

**Commits** · `bea7bd0ba`

- multi_segment.rs L2245 (`crates/lucene-search/src/multi_segment.rs#L2245`) · M78649

<a id="multientry-multi_lone_term"></a>
## Multi lone term

Allows exactly one required term with minimum zero or one optional term with minimum at most one. A carried document frequency excludes the shortcut.

Constant-time shape check. Caller additionally tests default similarity.

**Compared paths** · BooleanQuery.java:268–298, TermQuery.java:298–313 ↔ multi_segment.rs:2270–2283

**Commits** · `aed5129f2`

- multi_segment.rs L2270 (`crates/lucene-search/src/multi_segment.rs#L2270`) · M78650

<a id="multientry-multi_min_score"></a>
## Multi min score

Wraps the shared ranking collector or a saturating hit counter in a minimum-score filter after point rewrite and global preparation. The count checks strictly greater than the limit after processing each leaf.

Rust minimum-score API. The count can exceed the limit by a leaf's matching hits and still includes score computation.

**Compared paths** · IndexSearcher.java:810–866, LeafCollector.java:71–104 ↔ multi_segment.rs:2288–2349

**Commits** · `1835f6c82`

- multi_segment.rs L2288 (`crates/lucene-search/src/multi_segment.rs#L2288`) · M78651, M78652, M78653

<a id="multientry-multi_points_extrema"></a>
## Multi points extrema

Aggregates packed minima and maxima until a leaf lacks opened points. Returns match-none for globally missing or disjoint values and match-all for full coverage on dense one-dimensional leaves, otherwise defers to the original query.

O(leaves) per range. Rust uses packed i64 bounds. Java also validates metadata and can rewrite eligible sparse fields to field-exists.

**Compared paths** · PointRangeQuery.java:544–592,621–646 ↔ multi_segment.rs:2363–2403

**Commits** · `6c3eb8f69`

- multi_segment.rs L2363 (`crates/lucene-search/src/multi_segment.rs#L2363`) · M78655

<a id="multientry-multi_points_rewrite"></a>
## Multi points rewrite

Preflights for range nodes or removable all-document filters. Recursively reconstructs changed Boolean, boost and constant-score wrappers, processing all four occurrence groups before removing redundant filters.

The preflight avoids cloning when no candidate exists. On the reconstruction path nested Boolean subtrees may be cloned at multiple levels.

**Compared paths** · BooleanQuery.java:299–333,387–408, PointRangeQuery.java:544–572 ↔ multi_segment.rs:2359–2362,2404–2475

**Commits** · `597aa222e`, `6c3eb8f69`, `bf7a187ff`, `10e28bfb2`

- multi_segment.rs L2359 (`crates/lucene-search/src/multi_segment.rs#L2359`) · M78654, M78656, M78657, M78658, M78659, M78660

<a id="multientry-multi_numeric_merge"></a>
## Multi numeric merge

Generic field callbacks fill local collectors whose retained keys are offered with translated IDs to a global collector. The numeric range path instead orders segments by base and shares one collector across the scans.

One numeric key with direction and missing policy. The shared path keeps at most K records plus segment ordering. Java handles composite sorts too.

**Compared paths** · TopFieldCollector.java:194–229,437–462, TopDocs.java:281–356 ↔ multi_segment.rs:2548–2566,2610–2643

**Commits** · `67700b9b2`, `7867edc49`

- multi_segment.rs L2548 (`crates/lucene-search/src/multi_segment.rs#L2548`) · M78662, M78663

<a id="multientry-multi_numeric_first_page"></a>
## Multi numeric first page

The ascending visitor excludes cells above the current bottom or outside the range. Equal keys stay eligible. Each visited live document is checked against maxDoc, decoded from numeric doc values and offered under its global ID if in range. Errors stop subsequent work.

The packed value callback delegates to the document method. Equal-value handling accommodates out-of-order visits in this leaf.

**Compared paths** · comparators/NumericComparator.java:345–484, TopFieldCollector.java:437–450 ↔ multi_segment.rs:2667–2717

**Commits** · `2becce860`

- multi_segment.rs L2667 (`crates/lucene-search/src/multi_segment.rs#L2667`) · M78664, M78665, M78666

<a id="multientry-multi_numeric_points"></a>
## Multi numeric points

Requires identical range and sort column references, absent-value exclusion and one eight-byte point dimension. A full collector tightens bounds strictly in later leaves with checked arithmetic. A small ascending page on dense single-valued nonconstant points may use the visitor directly. Other cases scan the column.

Later-leaf point candidates are accumulated before value checks. Correct skipping assumes paired point and doc-value data and ascending disjoint global ID ranges.

**Compared paths** · comparators/NumericComparator.java:229–269,345–484 ↔ multi_segment.rs:2743–2847

**Commits** · `7867edc49`, `2becce860`

- multi_segment.rs L2743 (`crates/lucene-search/src/multi_segment.rs#L2743`) · M78667

<a id="multientry-multi_test_fixture"></a>
## Multi test fixture

Locates a block-tree fixture and parses the property list, first matching key, 16-byte hex segment ID and named raw files. Parses field infos and opens dictionary, index and metadata with postings bytes returned separately.

Fixture setup only. The cited commit moved the test module.

**Compared paths** · Lucene104PostingsFormat.java:427–438 ↔ multi_segment/tests.rs:7–13,191–241

**Commits** · `cf85e49ba`

- tests.rs L7 (`crates/lucene-search/src/multi_segment/tests.rs#L7`) · M78507, M78513, M78514, M78515, M78516, M78517

<a id="multientry-multi_test_after"></a>
## Multi test after

Generates bases separated by 100 and checks three pages of two equal-score hits. Expects IDs 0,1 then 2,100 then 101,102 across the boundary.

Synthetic callbacks with unchanged scores across pages.

**Compared paths** · TopScoreDocCollector.java:63–131 ↔ multi_segment/tests.rs:18–66

**Commits** · `cf85e49ba`, `074781688`

- tests.rs L18 (`crates/lucene-search/src/multi_segment/tests.rs#L18`) · M78508, M78509

<a id="multientry-multi_test_accumulator"></a>
## Multi test accumulator

Compares shared and independent parallel top two, then manually sequences collectors to check a global minimum of eight versus an isolated minimum of two. The exhaustive case records no published threshold.

The deterministic accumulator example sequences publication explicitly. The concurrent comparison checks results.

**Compared paths** · TopScoreDocCollector.java:137–173, TopScoreDocCollectorManager.java:84–100 ↔ multi_segment/tests.rs:69–184

**Commits** · `cf85e49ba`, `074781688`

- tests.rs L69 (`crates/lucene-search/src/multi_segment/tests.rs#L69`) · M78510, M78511, M78512

<a id="multientry-multi_test_real_entry"></a>
## Multi test real entry

Uses two copies of the same fixture for a term and a two-term Boolean query. Requires nonempty score-descending output and checks nonnegative IDs for the term. Another case starts a single leaf at base 1000 and requires IDs at least that large.

No specific per-leaf contribution count or Java hit list is asserted.

**Compared paths** · IndexSearcher.java:810–867, TopScoreDocCollector.java:63–131 ↔ multi_segment/tests.rs:248–299,524–601

**Commits** · `cf85e49ba`

- tests.rs L248 (`crates/lucene-search/src/multi_segment/tests.rs#L248`) · M78518, M78522, M78523

<a id="multientry-multi_test_maxscore"></a>
## Multi test maxscore

Uses three optional terms over duplicated leaves. Compares standard and max-score results for five page sizes, expects skips below K 300, and compares parallel top five. A split minimum of one checks exact totals against summed segment counts with ranking skips at K 1,10,50.

The reference is another Rust search entry. Its name in the test does not guarantee an exhaustive collector.

**Compared paths** · BooleanScorerSupplier.java:297–328, TopScoreDocCollector.java:94–173 ↔ multi_segment/tests.rs:328–520

**Commits** · `cf85e49ba`, `a83a264af`, `d019548b5`

- tests.rs L328 (`crates/lucene-search/src/multi_segment/tests.rs#L328`) · M78519, M78520, M78521

<a id="multientry-multi_test_shared"></a>
## Multi test shared

Runs 200 deterministic small layouts with up to six leaves and five K choices including zero. Compares shared collection with local merging. Another callback checks threshold carry after repeated offers and propagation of a second-leaf error.

Tests collector delegation and ranking with synthetic hits.

**Compared paths** · TopScoreDocCollector.java:63–173 ↔ multi_segment/tests.rs:622–693

**Commits** · `cf85e49ba`, `7867edc49`

- tests.rs L622 (`crates/lucene-search/src/multi_segment/tests.rs#L622`) · M78525, M78526

<a id="multientry-multi_test_merge"></a>
## Multi test merge

Feeds fixed local ID and score pairs into the merge. Checks explicit interleaved order across three leaves, top-two truncation, an empty middle leaf, equal-score preference for the lower global ID, zero K and an empty reader.

Callback semantics only. No postings work.

**Compared paths** · TopDocs.java:97–123,281–356 ↔ multi_segment/tests.rs:610–616,696–814

**Commits** · `cf85e49ba`, `1e5aa0c70`

- tests.rs L610 (`crates/lucene-search/src/multi_segment/tests.rs#L610`) · M78524, M78527, M78528, M78529, M78530, M78531, M78532

<a id="multientry-multi_test_parallel"></a>
## Multi test parallel

Generates three local hits per segment with deterministic scores. Compares concurrent and sequential ordered pairs for zero, one and sixteen leaves, ties across eight leaves and a truncated ten-leaf case. Injects MissingPosInput on the second leaf of each execution form.

Tests returned errors and results only, without scheduler guarantees.

**Compared paths** · IndexSearcher.java:756–799, TopDocs.java:281–356 ↔ multi_segment/tests.rs:823–943

**Commits** · `cf85e49ba`, `dc1cacd60`

- tests.rs L823 (`crates/lucene-search/src/multi_segment/tests.rs#L823`) · M78533, M78534, M78535, M78536, M78537, M78538, M78539, M78540, M78541, M78542, M78543

<a id="multientry-multi_test_parallel_fixture"></a>
## Multi test parallel fixture

Reopens one fixture twice and compares nonempty top-ten sequential and concurrent pairs for body cat and the cat-or-bird query.

Two copies with identical field statistics and absent norms.

**Compared paths** · IndexSearcher.java:756–816, TermQuery.java:51–85 ↔ multi_segment/tests.rs:950–1044

**Commits** · `cf85e49ba`, `dc1cacd60`

- tests.rs L950 (`crates/lucene-search/src/multi_segment/tests.rs#L950`) · M78544, M78545

<a id="multientry-multi_test_numeric_setup"></a>
## Multi test numeric setup

Builds field info for one numeric doc-values column, writes supplied dense values under a fixed segment ID and reparses metadata to return data and entry.

Setup code for Rust sorting tests.

**Compared paths** · Lucene90DocValuesConsumer.java:181–208 ↔ multi_segment/tests.rs:1048–1094

**Commits** · `cf85e49ba`, `67700b9b2`

- tests.rs L1048 (`crates/lucene-search/src/multi_segment/tests.rs#L1048`) · M78546, M78547

<a id="multientry-multi_test_point_sorts"></a>
## Multi test point sorts

Compares six small random leaf layouts with a full range scan across point availability masks, deletion masks, directions, ranges, page sizes and missing policies. Checks cell pruning, equal-key replacement, deletion and first invalid-ID error directly. Sparse data uses empty point-leaf bytes and expects IDs 248 and 246.

Points and doc values describe the same values. The direct visitor and sparse fallback tests target Rust strategy choices.

**Compared paths** · comparators/NumericComparator.java:345–484 ↔ multi_segment/tests.rs:1101–1264,1893–1952

**Commits** · `cf85e49ba`, `2becce860`, `7867edc49`

- tests.rs L1101 (`crates/lucene-search/src/multi_segment/tests.rs#L1101`) · M78548, M78549, M78568

<a id="multientry-multi_test_numeric_merge"></a>
## Multi test numeric merge

Checks explicit global IDs and numeric order for both directions, ascending ID ties, top-two truncation, no leaves, K zero and one out-of-range segment. An inflated maxDoc over three values is expected to propagate a doc-values error.

Small synthetic columns with missing values excluded.

**Compared paths** · TopFieldCollector.java:194–229,437–462 ↔ multi_segment/tests.rs:1267–1479,1616–1640

**Commits** · `cf85e49ba`, `67700b9b2`

- tests.rs L1267 (`crates/lucene-search/src/multi_segment/tests.rs#L1267`) · M78550, M78551, M78552, M78553, M78554, M78555, M78562

<a id="multientry-multi_test_deadline"></a>
## Multi test deadline

For sequential and parallel callbacks, an already expired clock should skip all work and signal timeout. A deadline one hour ahead and no deadline should preserve the corresponding ordered results with a clear flag.

No expiry during a callback or mixed completion order is asserted.

**Compared paths** · IndexSearcher.java:837–872, TimeLimitingBulkScorer.java:70–91 ↔ multi_segment/tests.rs:1484–1613

**Commits** · `cf85e49ba`, `eed269afe`

- tests.rs L1484 (`crates/lucene-search/src/multi_segment/tests.rs#L1484`) · M78556, M78557, M78558, M78559, M78560, M78561

<a id="multientry-multi_test_global_idf"></a>
## Multi test global idf

Builds temporary documents and a frequency-enabled body field. One test checks two uneven committed leaves against reader-wide idf(2,5) and a fixed tf with tolerance 1e-5. Another injects df one and count one million, requiring identical expected score bits on singleton, absent input and frequent-term routes.

No supplied norms. The expected values are calculated by Rust similarity helpers.

**Compared paths** · TermQuery.java:51–85, BM25Similarity.java:102–110 ↔ multi_segment/tests.rs:1669–1889

**Commits** · `cf85e49ba`, `0f0bb57fb`

- tests.rs L1669 (`crates/lucene-search/src/multi_segment/tests.rs#L1669`) · M78563, M78564, M78565, M78566, M78567

<a id="multientry-multi_test_wide_or"></a>
## Multi test wide or

Varies present occurrences among eight repeated common or absent terms. Tests threshold choices, unknown sizes, simulated universal frequency, K around maxDoc/32 and a live mask. Checks ranking and counts and excludes increased minimum, carried df and nesting from the simple cost shape.

Direct planner checks include fabricated statistics. The result comparison uses the original fixture.

**Compared paths** · BooleanScorerSupplier.java:297–328, TopScoreDocCollector.java:58–67 ↔ multi_segment/tests.rs:1955–2040

**Commits** · `0d36feb99`

- tests.rs L1955 (`crates/lucene-search/src/multi_segment/tests.rs#L1955`) · M78569

<a id="multientry-multi_test_slices"></a>
## Multi test slices

Builds four leaves of 700 documents. Compares exact phrase and ordered near-span rankings against sequential collection, requiring multiple slices when at least two threads exist. Plain and absent-term cases should stay single. Tests exact and thresholded totals separately.

The bounded-total case checks a lower bound. Test-mode slicing uses a smaller candidate cutoff.

**Compared paths** · IndexSearcher.java:347–389,756–799 ↔ multi_segment/tests.rs:2046–2142

**Commits** · `019d7d589`

- tests.rs L2046 (`crates/lucene-search/src/multi_segment/tests.rs#L2046`) · M78570

<a id="multientry-multi_test_sparse_synonyms"></a>
## Multi test sparse synonyms

Builds two unequal leaves with periodic deletions and three weighted or unit term sets. Checks sparse predicates, scalar versus batch score bits, exact top-ten agreement and threshold-one rankings. The two-term case requests at least a quarter fewer counted hits. A dense pair is a negative control.

The test calls the ordinary counting entry and checks planner predicates separately.

**Compared paths** · SynonymQuery.java:183–216,285–317 ↔ multi_segment/tests.rs:2151–2260

**Commits** · `bea7bd0ba`

- tests.rs L2151 (`crates/lucene-search/src/multi_segment/tests.rs#L2151`) · M78571

<a id="multientry-multi_test_rare_shapes"></a>
## Multi test rare shapes

Checks independence estimates against explicit products for conjunction, exclusion and two-of-three including nesting. Varies the split minimum around each estimate and compares top hits and counts. Checks recognition of lone dismax and boosted constant-score point sets.

Point-set coverage here is structural only. Independence is an estimate, not a distribution guarantee.

**Compared paths** · BooleanScorerSupplier.java:130–174, DisjunctionMaxScorer.java:60–76 ↔ multi_segment/tests.rs:2269–2376

**Commits** · `e33fb6064`

- tests.rs L2269 (`crates/lucene-search/src/multi_segment/tests.rs#L2269`) · M78572

<a id="multientry-multi_test_filter_rewrite"></a>
## Multi test filter rewrite

Checks that a filter-only group of all-document clauses retains one even with prohibited or optional clauses. A different filter or a required term permits removing all redundant all-document filters.

Exercises rewrite structure with an empty segment slice.

**Compared paths** · BooleanQuery.java:387–408 ↔ multi_segment/tests.rs:2381–2404

**Commits** · `10e28bfb2`

- tests.rs L2381 (`crates/lucene-search/src/multi_segment/tests.rs#L2381`) · M78573

<a id="multientry-multi_test_count_reuse"></a>
## Multi test count reuse

On a three-term disjunction checks equal ranking and exact totals with zero separate counts when K equals the number of matches and one separate count when K is three.

Uses a split minimum of one and Rust segment counts as the reference.

**Compared paths** · TopScoreDocCollector.java:94–173, BooleanWeight.java:167–237 ↔ multi_segment/tests.rs:2410–2444

**Commits** · `e33fb6064`

- tests.rs L2410 (`crates/lucene-search/src/multi_segment/tests.rs#L2410`) · M78574

<a id="multientry-multi_test_or_passes"></a>
## Multi test or passes

Checks hits, formula totals and extra count calls for common-plus-singleton terms on four small leaves and for varying widths and K on 32000 documents. Contrasts ubiquitous versus common heads and a deletion mask removing every tenth document.

Cache disabled. Pass-count expectations target the Rust cost model.

**Compared paths** · BooleanScorerSupplier.java:297–328, TopScoreDocCollector.java:58–67 ↔ multi_segment/tests.rs:2447–2485,2541–2667

**Commits** · `3a473bd00`

- tests.rs L2447 (`crates/lucene-search/src/multi_segment/tests.rs#L2447`) · M78575, M78577

<a id="multientry-multi_test_or_boundaries"></a>
## Multi test or boundaries

Uses synthetic frequencies or OrCost records to check present versus absent terms, posting-block and ceiling boundaries, heap multipliers, unknown reader size, sparsity at one sixteenth, and short tails at one thirty-second of the largest list.

Direct planning assertions. No hit results or measured costs in these cases.

**Compared paths** · BooleanScorerSupplier.java:72–92,297–328 ↔ multi_segment/tests.rs:2488–2538,2670–2742

**Commits** · `3a473bd00`, `d6a4659ac`

- tests.rs L2488 (`crates/lucene-search/src/multi_segment/tests.rs#L2488`) · M78576, M78578, M78579, M78580

<a id="multientry-multi_test_expansion"></a>
## Multi test expansion

On 16384 uncached documents checks absent point input, missing phrase positions, sparse minimum-should-match decisions and masked batches for a 512-term query. Checks no second count for range-filtered, fuzzy, prefix and wildcard cases. With a live mask, verifies term planning cutoffs, expansion calls and hit IDs.

Internal counters and expected fixture counts. The masked and unmasked inputs differ.

**Compared paths** · BooleanScorerSupplier.java:329–377, PointRangeQuery.java:252–344, TopTermsRewrite.java:62–173 ↔ multi_segment/tests.rs:2745–2968

**Commits** · `1d63ce32b`

- tests.rs L2745 (`crates/lucene-search/src/multi_segment/tests.rs#L2745`) · M78581

<a id="multientry-multi_test_term_states"></a>
## Multi test term states

Checks empty and short fuzzy terms against exact states on two leaves, and scorer reuse and seek counters for phrase and fuzzy searches. A 64-view example with an empty view and hidden term compares each fuzzy winner's statistics and state to exact lookups at expansion limits one and fifty.

The larger fixture checks states and frequencies, without scoring.

**Compared paths** · index/TermStates.java:96–123,175–183, PhraseQuery.java:455–487, TopTermsRewrite.java:62–173 ↔ multi_segment/tests.rs:2971–3108

**Commits** · `1d63ce32b`, `d58091e01`

- tests.rs L2971 (`crates/lucene-search/src/multi_segment/tests.rs#L2971`) · M78582, M78583

<a id="multientry-topdocs_shard_values"></a>
## Topdocs shard values

Constructs hits with unset or supplied shard ID, projects a field hit to the score-only view, and supports default shard-then-doc, document, shard or custom tie order. Comparator equality falls back to the cursor's hit index.

Constant work apart from the custom comparator. Requires consistently ordered shard inputs.

**Compared paths** · ScoreDoc.java:39–49, TopDocs.java:36–45,75–93 ↔ top_docs.rs:39–111,206–217

**Commits** · `c03f0737b`

- top_docs.rs L39 (`crates/lucene-search/src/top_docs.rs#L39`) · M81959, M81960, M81961, M81962, M81971

<a id="multientry-topdocs_merge_queue"></a>
## Topdocs merge queue

Uses a one-based heap with a sentinel, bubbles inserted shard references up, replaces an exhausted root with the last reference and restores order down the preferred child. Advancing a live root uses the same downward repair.

O(shards) storage, O(1) head access and O(log shards) repairs. The calling merge ensures a nonempty root.

**Compared paths** · TopDocs.java:54–69, util/PriorityQueue.java:187–194,218–270,304–339 ↔ top_docs.rs:129–201

**Commits** · `c03f0737b`

- top_docs.rs L129 (`crates/lucene-search/src/top_docs.rs#L129`) · M81963, M81964, M81965, M81966, M81967, M81968, M81969, M81970

<a id="multientry-topdocs_merge_window"></a>
## Topdocs merge window

Sums totals and propagates lower-bound status, seeds nonempty shards, then processes the available prefix up to start plus size. Validates consistent shard assignment while consuming the prefix and emits only the requested window. Scores descend before ties.

One queue repair per consumed hit. Rust saturates count and window arithmetic and stages selected index pairs.

**Compared paths** · TopDocs.java:97–123,206–234,281–356 ↔ top_docs.rs:222–328

**Commits** · `c03f0737b`

- top_docs.rs L222 (`crates/lucene-search/src/top_docs.rs#L222`) · M81972, M81973

<a id="multientry-topdocs_merge_fields"></a>
## Topdocs merge fields

Checks for a nonempty sort and sufficient values across shard hits, constructs key ordering once, applies the tie breaker after equal sort keys, and clones selected hits from the common merge.

Validation reads all input hits. Comparisons can inspect every sort key and selected field data is owned in the result.

**Compared paths** · TopDocs.java:127–197,244–275,281–356 ↔ top_docs.rs:338–390, top_field.rs:5126–5189

**Commits** · `c03f0737b`

- top_docs.rs L338 (`crates/lucene-search/src/top_docs.rs#L338`) · M81974

<a id="multientry-topdocs_rrf"></a>
## Topdocs rrf

Validates positive K and result size plus uniform shard assignment. Sums reciprocal one-based ranks with checked denominator addition in double precision by shard and document. Sorts descending by sum, then ascending by document and shard. Emits float scores with the maximum input total as a lower bound.

Expected linear accumulation over hits plus O(U log U) ordering of U unique pairs, with O(U) storage.

**Compared paths** · TopDocs.java:374–436 ↔ top_docs.rs:403–460

**Commits** · `c03f0737b`

- top_docs.rs L403 (`crates/lucene-search/src/top_docs.rs#L403`) · M81975

<a id="multientry-topdocs_test_merge"></a>
## Topdocs test merge

Creates exact totals and checks empty merge, past-end pagination retaining total seven, opposite document order for custom versus standard ties, and errors on an empty sort or missing sort values.

Small hand-built shard examples. No general field comparator oracle.

**Compared paths** · TopDocs.java:75–123,127–197,281–356 ↔ top_docs.rs:466–538

**Commits** · `c03f0737b`

- top_docs.rs L466 (`crates/lucene-search/src/top_docs.rs#L466`) · M81976, M81977, M81978, M81979, M81980

<a id="multientry-topdocs_test_rrf"></a>
## Topdocs test rrf

Checks invalid result size, zero rank constant and denominator overflow. Two ranked lists should place document two first with score one third plus one half and preserve the larger total of five.

Example uses unset shard IDs and does not exercise mixed assignment.

**Compared paths** · TopDocs.java:374–436 ↔ top_docs.rs:541–566

**Commits** · `c03f0737b`

- top_docs.rs L541 (`crates/lucene-search/src/top_docs.rs#L541`) · M81981, M81982

