# Search fixtures, tree sets and grouped vectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pthree-pthree_score_mix"></a>
## Pthree score mix

Assert equal 1.0 maps for four term expansion forms, empty maps for no positives and explicit no match, and scores 11 and 9 after boosted half-tie DisMax, optional match all and exclusions.

Test intent only. Fixed small expansion and ties.

**Compared paths** · tests.rs:5211–5257 ↔ ConstantScoreQuery.java:135–177, DisjunctionMaxScorer.java:60–73, BooleanQuery.java:268–275

**Commits** · `579febbee`

- tests.rs L5211 (`crates/lucene-search/src/tests.rs#L5211`) · M81941

<a id="pthree-pthree_positions"></a>
## Pthree positions

Check ordered zero-gap spans, two alternative phrase slots, and unequal synonym boosts against known IDs. Scored maps must cover the same IDs at positive finite scores.

Test intent only. Scores need no specific magnitude.

**Compared paths** · tests.rs:5260–5313 ↔ SpanNearQuery.java:211–233, MultiPhraseQuery.java:209–311, SynonymQuery.java:183–193,285–313

**Commits** · `579febbee`

- tests.rs L5260 (`crates/lucene-search/src/tests.rs#L5260`) · M81942

<a id="pthree-pthree_missing"></a>
## Pthree missing

Expect a named missing-reader error for both document and score paths for existence, plus no hits for two required votes from one optional clause.

Test intent only. Captured edits at the pinned revision change the empty result check to collection emptiness. Missing reader is a Rust API case.

**Compared paths** · tests.rs:5316–5342 ↔ FieldExistsQuery.java:165–216, BooleanQuery.java:268–308

**Commits** · `579febbee`, `daf328d9e`

- tests.rs L5316 (`crates/lucene-search/src/tests.rs#L5316`) · M81943

<a id="pthree-pthree_count_probe"></a>
## Pthree count probe

An exhaustive scoreless probe increments one counter per collected ID, accepts batch hit totals separately and requires zero individual callbacks on three uncached expansions over 8000 documents. Verify totals also via count.

Test intent only. The callback counts constrain delivery, not internal allocation count or representation.

**Compared paths** · tests.rs:5350–5407 ↔ IndexSearcher.java:501–534, MultiTermQueryConstantScoreBlendedWrapper.java:51–119

**Commits** · `0ed2584b6`

- tests.rs L5350 (`crates/lucene-search/src/tests.rs#L5350`) · M81944, M81945, M81946, M81947

<a id="pthree-pthree_count_plans"></a>
## Pthree count plans

Check counts 2000, 6000 and 4000 across two commits for conjunction, disjunction and wildcard alone. Reset and require two planned counts for each shape.

Test intent only. Plan instrumentation belongs to Rust.

**Compared paths** · tests.rs:5410–5460 ↔ IndexSearcher.java:501–534, BooleanScorer.java:227–264

**Commits** · `0ed2584b6`

- tests.rs L5410 (`crates/lucene-search/src/tests.rs#L5410`) · M81948

<a id="pthree-pthree_dense_prefix"></a>
## Pthree dense prefix

Prefix and wildcard encounter one term covering all 5000 documents plus 500 narrower terms. Assert only one streamed term for the first ten tied results and full count separately.

Test intent only. Covering term sorts first.

**Compared paths** · tests.rs:5467–5506 ↔ AbstractMultiTermQueryConstantScoreWrapper.java:170–194, MultiTermQueryConstantScoreBlendedWrapper.java:83–100

**Commits** · `2c2c56f54`

- tests.rs L5467 (`crates/lucene-search/src/tests.rs#L5467`) · M81949

<a id="pthree-pthree_cutoff"></a>
## Pthree cutoff

Measure cutoff words on 17 terms overlapping the same 64 hits and a frequent term mixed with singleton expansions. Check one versus four words, winning ID and threshold-limited counts.

Test intent only. The million-document bound is supplied to a small physical leaf.

**Compared paths** · tests.rs:5509–5581 ↔ MultiTermQueryConstantScoreBlendedWrapper.java:51–116, TopScoreDocCollector.java:94–135

**Commits** · `d58091e01`

- tests.rs L5509 (`crates/lucene-search/src/tests.rs#L5509`) · M81950

<a id="pthree-pthree_wildcard"></a>
## Pthree wildcard

Check overlap, deletions, exact and capped totals, first hit and a block-decode ceiling on one unmasked pattern. Break the first postings pointer and expect errors before collection. A short mask admits only doc 42 across thresholds.

Test intent only. Short masks and manually corrupted states target Rust boundaries.

**Compared paths** · tests.rs:5584–5692 ↔ MultiTermQueryConstantScoreBlendedWrapper.java:51–119, TopScoreDocCollector.java:94–135

**Commits** · `d58091e01`

- tests.rs L5584 (`crates/lucene-search/src/tests.rs#L5584`) · M81951

<a id="pthree-pthree_empty_fuzzy"></a>
## Pthree empty fuzzy

Vary edit and expansion limits and pruning for an empty target. Assert zero edit budget on a dictionary without the empty term, exact empty bytes only in memory and no terms across repeated leaves.

Test intent only. The physical leaves contain no empty term.

**Compared paths** · tests.rs:5695–5719 ↔ FuzzyQuery.java:203–209, FuzzyTermsEnum.java:145–161,193–220

**Commits** · `774c47c43`

- tests.rs L5695 (`crates/lucene-search/src/tests.rs#L5695`) · M81952

<a id="pthree-pthree_slots"></a>
## Pthree slots

Two terms skip different subsets of 128 empty field containers. Assert distinct lookups for known state, known absence and unregistered leaf using container identity.

Test intent only. Java registers by leaf ordinal.

**Compared paths** · tests.rs:5722–5756 ↔ TermStates.java:136–153,175–209

**Commits** · `774c47c43`

- tests.rs L5722 (`crates/lucene-search/src/tests.rs#L5722`) · M81953

<a id="pthree-pthree_direct_term"></a>
## Pthree direct term

Use the materialized ID list as a reference at frequencies 2 and 8250. Check streaming order with and without every-third-document visibility while asserting zero counted materializations.

Captured test addition over pinned commit. Intent only. The counter covers instrumented materializations.

**Compared paths** · tests.rs:5759–5786 ↔ TermQuery.java:120–177

**Commits** · `daf328d9e`

- tests.rs L5759 (`crates/lucene-search/src/tests.rs#L5759`) · M81954

<a id="pthree-pthree_direct_msm"></a>
## Pthree direct msm

Cycle three optional terms to widths through 1024, including absent and duplicate terms, at sparse and dense costs. Compare sorted IDs to an explicit vote tally, checking short posting and materialization counters.

Captured test addition over pinned commit. Intent only. Includes an impossible minimum.

**Compared paths** · tests.rs:5789–5835 ↔ BooleanScorer.java:227–264,324–334

**Commits** · `daf328d9e`

- tests.rs L5789 (`crates/lucene-search/src/tests.rs#L5789`) · M81955

<a id="pthree-pthree_direct_dismax"></a>
## Pthree direct dismax

Repeat a term at several widths for three tie weights. Compare unscored and scored ordered IDs to a single scored term, verify score bits through the shared combination helper and assert a zero materialized-doc counter.

Captured test addition over pinned commit. Intent only. Equal repeated disjuncts, shared score arithmetic.

**Compared paths** · tests.rs:5838–5893 ↔ DisjunctionMaxScorer.java:60–73

**Commits** · `daf328d9e`

- tests.rs L5838 (`crates/lucene-search/src/tests.rs#L5838`) · M81956

<a id="pthree-pthree_direct_negative"></a>
## Pthree direct negative

Expect an unavailable existence reader to be irrelevant for purely score-contributing clauses and a pure negative. Require the error once its optional vote becomes mandatory.

Captured test addition over pinned commit. Intent only. Includes nested filter context.

**Compared paths** · tests.rs:5896–5930 ↔ BooleanQuery.java:213–259,268–275

**Commits** · `daf328d9e`

- tests.rs L5896 (`crates/lucene-search/src/tests.rs#L5896`) · M81957

<a id="pthree-pthree_direct_window"></a>
## Pthree direct window

Check that two disjoint terms needing both votes produce no IDs and zero window postings. With repeated dense terms and eight live bits, expect six IDs and exactly 16800 counted window postings.

Captured test addition over pinned commit. Intent only. Instrumentation and window widths are Rust-specific.

**Compared paths** · tests.rs:5933–5966 ↔ BooleanScorer.java:227–264,324–334

**Commits** · `daf328d9e`

- tests.rs L5933 (`crates/lucene-search/src/tests.rs#L5933`) · M81958

<a id="pthree-pthree_tree_build"></a>
## Pthree tree build

Start empty or stable-sort and deduplicate by comparator, preserving the earliest tied item. Binary search in a sorted VecDeque takes logarithmic comparisons. Add or remove moves up to a linear number of items near the middle.

Java caller uses TreeSet with comparator. Assumes consistent ordering. JDK internals outside checkout.

**Compared paths** · tree_set.rs:20–68 ↔ FirstPassGroupingCollector.java:273–290,325–352,380–382

**Commits** · `39d12f5ed`

- tree_set.rs L20 (`crates/lucene-search/src/tree_set.rs#L20`) · M82360, M82361, M82362, M82363, M82364

<a id="pthree-pthree_tree_ends"></a>
## Pthree tree ends

Read or pop either end and check size or emptiness in constant time. Iterate in comparator order. Test checks first equal representative survives, removal by key and empty poll.

Test intent only for the final key. Rust endpoint reads are optional even on an empty collection.

**Compared paths** · tree_set.rs:71–115 ↔ FirstPassGroupingCollector.java:149–156,273–290,325–352

**Commits** · `39d12f5ed`, `8d85cb797`

- tree_set.rs L71 (`crates/lucene-search/src/tree_set.rs#L71`) · M82365, M82366, M82367, M82368, M82369, M82370, M82371, M82372

<a id="pthree-pthree_vector_direct"></a>
## Pthree vector direct

Typed nearest dispatch chooses float or byte query and an explicit visit limit. Single-segment query uses its own limit. Shared runner validates k, resolves the field, widens collector depth, delegates one leaf, truncates and propagates the early flag internally.

Single query wrapper returns only local hits. Candidate widening, slack and IVF controls are extensions.

**Compared paths** · vector_query/direct.rs:3–50 ↔ KnnFloatVectorQuery.java:94–133, KnnByteVectorQuery.java:93–132, AbstractKnnVectorQuery.java:240–298

**Commits** · `457465b92`, `774c47c43`

- direct.rs L3 (`crates/lucene-search/src/vector_query/direct.rs#L3`) · M82554, M82555, M82556

<a id="pthree-pthree_disk"></a>
## Pthree disk

Gate on field, collector controls and filter cost. Widen list by passing share within cap, score through disk layout and recover insufficient hits via local float L2 scan when supported. Re-evaluate cosine hits on originals in document order and re-sort.

Rust backend. Java references ordinary filtered and graph selection only. None delegates to outer fallback.

**Compared paths** · vector_query/disk_hnsw_leaf.rs:10–115 ↔ AbstractKnnVectorQuery.java:240–298, Lucene99HnswVectorsReader.java:341–404

**Commits** · `70ee0fe7d`, `cf0790c99`

- disk_hnsw_leaf.rs L10 (`crates/lucene-search/src/vector_query/disk_hnsw_leaf.rs#L10`) · M82557

<a id="pthree-pthree_faiss"></a>
## Pthree faiss

Estimate passing share, cap exploration growth at eightfold and supply optional IVF probe count. On PQ request a larger shortlist, restore scores by monotone ordinal lookup, sort by descending score then ID and trim. Missing fields, cheap scans and short results delegate.

Rust backend. Java counterpart supplies the ordinary approximate versus exact boundary only.

**Compared paths** · vector_query/faiss_leaf.rs:14–101 ↔ AbstractKnnVectorQuery.java:240–298, Lucene99HnswVectorsReader.java:341–404

**Commits** · `177193696`, `ac09092dc`, `cf0790c99`

- faiss_leaf.rs L14 (`crates/lucene-search/src/vector_query/faiss_leaf.rs#L14`) · M82558

<a id="pthree-pthree_group_keys"></a>
## Pthree group keys

Resolve group member slices via shifted starts accommodating group minus one. Invalid spans give empty slices. Debug output exposes counts. Compare group hits by float score then lower document ID, independent of vector ordinal, with equality and partial order delegated to that order.

Java parent diversification and queue order are analogues. Group indexing is supplied by the caller.

**Compared paths** · vector_query/grouped.rs:57–103 ↔ DiversifyingNearestChildrenKnnCollector.java:77–105, HitQueue.java:73–82

**Commits** · `c572ba2db`, `edaef97e1`

- grouped.rs L57 (`crates/lucene-search/src/vector_query/grouped.rs#L57`) · M82559, M82560, M82561, M82562, M82563, M82564

<a id="pthree-pthree_group_collector"></a>
## Pthree group collector

Use saturating group-count times member-count for the beam, track visited versus limit and map each ordinal before offering. Retain the first translation error, publish the worst held member score once enough groups exist, and use negative infinity earlier.

Java keeps one child per block parent. Rust can keep several documents per arbitrary key. The bound can apply before every group fills.

**Compared paths** · vector_query/grouped.rs:121–175 ↔ DiversifyingNearestChildrenKnnCollector.java:57–86,190–215, AbstractKnnCollector.java:33–86

**Commits** · `c572ba2db`

- grouped.rs L121 (`crates/lucene-search/src/vector_query/grouped.rs#L121`) · M82565, M82566, M82567, M82568, M82569, M82570, M82571, M82572

<a id="pthree-pthree_group_exact"></a>
## Pthree group exact

Visit every ordinal, score accepted ones, keep each group's strongest members until completion and drain in group rank order. Select the leading k groups before sorting selected documents globally by score.

Rust retains state across all encountered groups. Java processes consecutive children by parent.

**Compared paths** · vector_query/grouped.rs:180–220 ↔ DiversifyingChildrenFloatKnnVectorQuery.java:115–151,233–253

**Commits** · `c572ba2db`

- grouped.rs L180 (`crates/lucene-search/src/vector_query/grouped.rs#L180`) · M82573, M82574

<a id="pthree-pthree_group_walk"></a>
## Pthree group walk

Choose whether to translate collected IDs by graph generation, skip empty work and search with a bounded grouped collector. Propagate deferred errors, count held groups and return sorted members plus visit status.

Collector state reflects walk order. Reader can choose exhaustive visitation.

**Compared paths** · vector_query/grouped.rs:225–251 ↔ DiversifyingNearestChildrenKnnCollector.java:77–107,190–215, Lucene99HnswVectorsReader.java:341–404

**Commits** · `c572ba2db`

- grouped.rs L225 (`crates/lucene-search/src/vector_query/grouped.rs#L225`) · M82575

<a id="pthree-pthree_group_fill"></a>
## Pthree group fill

Run through each selected group's members using direct ordinals when the last proves density, otherwise binary search monotone mappings. Gather accepted ordinals, size score storage to the group, score chunks of 64 and offer to group lists.

Java's ordered parent traversal differs. Rust reuses buffers across groups and their size depends on accepted members.

**Compared paths** · vector_query/grouped.rs:258–311 ↔ DiversifyingChildrenFloatKnnVectorQuery.java:233–253, Lucene99HnswVectorsReader.java:369–404

**Commits** · `edaef97e1`

- grouped.rs L258 (`crates/lucene-search/src/vector_query/grouped.rs#L258`) · M82576, M82577

<a id="pthree-pthree_group_leaf"></a>
## Pthree group leaf

Use explicit fill first. Without a filter run the walk. For filtered vectors compare cardinality to requested member capacity and bound visits by cost plus one, retrying exactly on short or early collection unless timed out. Return score-ordered local hits and separately sorted ordinals.

Collector depth and target group count are computed separately. Input filter presence changes the path.

**Compared paths** · vector_query/grouped.rs:318–401 ↔ AbstractKnnVectorQuery.java:240–298, DiversifyingChildrenFloatKnnVectorQuery.java:115–151

**Commits** · `c572ba2db`, `edaef97e1`

- grouped.rs L318 (`crates/lucene-search/src/vector_query/grouped.rs#L318`) · M82578

<a id="pthree-pthree_group_entry"></a>
## Pthree group entry

Float and byte wrappers share per-leaf planning. Preserve empty slots, reset leaf top k to the requested k, raise collector capacity to at least k and forward local hits in segment order for caller merging.

Rust grouping extension. The Java pro-rata calculation concerns document candidates.

**Compared paths** · vector_query/grouped.rs:411–459 ↔ AbstractKnnVectorQuery.java:228–251,314–344

**Commits** · `c572ba2db`, `774c47c43`

- grouped.rs L411 (`crates/lucene-search/src/vector_query/grouped.rs#L411`) · M82579, M82580, M82581

<a id="pthree-pthree_group_examples"></a>
## Pthree group examples

A fixed array scorer supplies size and score by ordinal. Test exact group rank and retained seconds, restricted masks and mapping errors. Test fill on doubled ordinal IDs, a missing vector and dense IDs. Check beam, floor, replacement, visit termination, delayed error and debug text.

Test intent only. Synthetic group keys and explicit collection order.

**Compared paths** · vector_query/grouped.rs:469–584 ↔ DiversifyingChildrenFloatKnnVectorQuery.java:115–151,233–253, DiversifyingNearestChildrenKnnCollector.java:77–107

**Commits** · `c572ba2db`, `edaef97e1`

- grouped.rs L469 (`crates/lucene-search/src/vector_query/grouped.rs#L469`) · M82582, M82583, M82584, M82585, M82586

<a id="pthree-pthree_seed_ord"></a>
## Pthree seed ord

Clone local seed lists, prune out-of-range, deleted or filtered IDs, resolve the field and sort and deduplicate before mapping exact ordinals in place. Missing lists or fields yield empty leaf entries. Sorting depends on surviving seeds.

Raw document seeds extend Java's query-generated seed facility.

**Compared paths** · vector_query/seeds.rs:8–54 ↔ SeededKnnVectorQuery.java:120–165,315–355

**Commits** · `774c47c43`

- seeds.rs L8 (`crates/lucene-search/src/vector_query/seeds.rs#L8`) · M82587

<a id="pthree-pthree_seed_retain"></a>
## Pthree seed retain

Clear matched pairs if the vector field is absent. Otherwise select byte or float cursor and move hits with an exact ordinal to a compact prefix by swapping, then truncate. One forward pass preserves kept order.

Input must be ascending by document. Obtaining the scored pairs is separate.

**Compared paths** · vector_query/seeds.rs:58–101 ↔ SeededKnnVectorQuery.java:120–165,315–355

**Commits** · `774c47c43`

- seeds.rs L58 (`crates/lucene-search/src/vector_query/seeds.rs#L58`) · M82588, M82589

<a id="pthree-pthree_accept"></a>
## Pthree accept

Compare interval popcounts to direct bit reads, vary identity mask lengths around word boundaries and check live and filter intersection counts including absent masks. Test ignored out-of-range IDs and negative document bounds.

Test intent only. Identity mappings use dense document ordinals.

**Compared paths** · vector_query/tests.rs:4–49,117–131,225–231 ↔ AbstractKnnVectorQuery.java:240–268, Lucene99HnswVectorsReader.java:341–404

**Commits** · `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/vector_query/tests.rs#L4`) · M82590, M82591, M82595, M82602

<a id="pthree-pthree_vector_plan"></a>
## Pthree vector plan

Check walk, probe and scan choices at selected filter ratios and widths including zero size, exploration slack validation for both encodings and exact IVF partition budget across leaves versus local count.

Test intent only. The planner, slack and partition rules extend Java. No latency inference.

**Compared paths** · vector_query/tests.rs:54–114 ↔ AbstractKnnVectorQuery.java:240–298, Lucene99HnswVectorsReader.java:341–404

**Commits** · `cf85e49ba`

- tests.rs L54 (`crates/lucene-search/src/vector_query/tests.rs#L54`) · M82592, M82593, M82594

<a id="pthree-pthree_vector_order"></a>
## Pthree vector order

Check float ordering for signed zero and NaNs and worst-first queue behavior for score and document ties. Expect empty hits to produce a no-match clause.

Test intent only. Heap comparison does not establish acceptance of nonfinite targets.

**Compared paths** · vector_query/tests.rs:137–159 ↔ HitQueue.java:73–82, AbstractKnnVectorQuery.java:147–153

**Commits** · `cf85e49ba`

- tests.rs L137 (`crates/lucene-search/src/vector_query/tests.rs#L137`) · M82596, M82597

<a id="pthree-pthree_vector_proportion"></a>
## Pthree vector proportion

Pin single and fractional leaf budgets using the multiplier 16, a one-slot floor for zero share and NaN, and saturation at the signed integer maximum.

Test intent only. Empty-index NaN deliberately returns one in Rust.

**Compared paths** · vector_query/tests.rs:162–180 ↔ AbstractKnnVectorQuery.java:57,321–344

**Commits** · `cf85e49ba`

- tests.rs L162 (`crates/lucene-search/src/vector_query/tests.rs#L162`) · M82598

<a id="pthree-pthree_vector_options"></a>
## Pthree vector options

Check zero-k errors for both encodings and positive float construction. Assert explicit beam, visit and similarity settings, byte defaults, and all four similarity ordinal round trips plus out-of-range rejection.

Test intent only. Unbounded visits use the Rust integer sentinel. Builder settings are checked before execution.

**Compared paths** · vector_query/tests.rs:183–222 ↔ AbstractKnnVectorQuery.java:64–73,240–251, VectorSimilarityFunction.java:35–96

**Commits** · `cf85e49ba`

- tests.rs L183 (`crates/lucene-search/src/vector_query/tests.rs#L183`) · M82599, M82600, M82601

