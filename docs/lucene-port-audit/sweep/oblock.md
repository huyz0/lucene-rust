# Block joins and vector collectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oblock-join_search_tests"></a>
## Join search tests

Tests both directions of block membership across five parent score modes, isolated child ranges, child count and cap, a custom zero combiner and invalid overlap errors.

Static test intent on three small blocks, no estimate of per-block costs.

**Compared paths** · join/tests.rs:322–416 vs ToParentBlockJoinQuery.java:249–266,301–346,422–453, ToChildBlockJoinQuery.java:178–303, ParentChildrenBlockJoinQuery.java:115–197, ParentsChildrenBlockJoinQuery.java:314–445

**Commits** · `e54b44e37`

- tests.rs L322 (`crates/lucene-search/src/join/tests.rs#L322`) · M77795

<a id="oblock-join_explain_tests"></a>
## Join explain tests

Checks score agreement, text and child detail count for Max, Min and None, child scores, no-match cases, custom combination and nested Avg.

The best indicator does not independently establish which child detail was selected.

**Compared paths** · join/tests.rs:419–474 vs ToParentBlockJoinQuery.java:192–199,460–496, ToChildBlockJoinQuery.java:126–136, ParentChildrenBlockJoinQuery.java:109–113, ParentsChildrenBlockJoinQuery.java:171–187

**Commits** · `e54b44e37`

- tests.rs L419 (`crates/lucene-search/src/join/tests.rs#L419`) · M77796

<a id="oblock-join_matches_tests"></a>
## Join matches tests

Probes the different parent and child document identities used by matches, including union of parent and child submatches.

Presence checks on the fixture only.

**Compared paths** · join/tests.rs:477–495 vs FilterWeight.java:58–59, ToChildBlockJoinQuery.java:90, ToParentBlockJoinQuery.java:201–221, ParentsChildrenBlockJoinQuery.java:249–261

**Commits** · `e54b44e37`

- tests.rs L477 (`crates/lucene-search/src/join/tests.rs#L477`) · M77797

<a id="oblock-join_child_order_tests"></a>
## Join child order tests

Exercises numeric minimum and maximum and string minimum over children, zero fallback, absent field and type restrictions on missing values.

Small parent blocks only, no measurement of sibling traversal.

**Compared paths** · join/tests.rs:498–625 vs ToParentBlockJoinSortField.java:162–185,225–242,276–299

**Commits** · `e54b44e37`

- tests.rs L498 (`crates/lucene-search/src/join/tests.rs#L498`) · M77798

<a id="oblock-join_order_missing_tests"></a>
## Join order missing tests

Tests parent-only sorting, field without values, filtered children, 10.6.1 missing handling, absent field and string null ordering through compare_values.

Static assertions also include mixed sort-value types specific to the Rust comparator.

**Compared paths** · join/tests.rs:628–759 vs ToParentDocValues.java:40–110,267–312, ToParentBlockJoinSortField.java:162–185

**Commits** · `e54b44e37`, `f52e66566`

- tests.rs L628 (`crates/lucene-search/src/join/tests.rs#L628`) · M77799

<a id="oblock-join_absent_tests"></a>
## Join absent tests

Pairs explain on doc zero with empty search assertions for missing parents, absent child terms and absent parent masks.

No scoring detail is inspected for nonmatches.

**Compared paths** · join/tests.rs:762–785 vs ToParentBlockJoinQuery.java:192–199, ToChildBlockJoinQuery.java:126–136, ParentsChildrenBlockJoinQuery.java:171–187

**Commits** · `e54b44e37`

- tests.rs L762 (`crates/lucene-search/src/join/tests.rs#L762`) · M77800

<a id="oblock-join_producer_open_tests"></a>
## Join producer open tests

Opens a one-document segment with points and verifies parent membership before regular search, then reopens the same segment.

Rust reader callback is specific to the port. The second call only checks reopening.

**Compared paths** · join/tests.rs:790–811 vs QueryBitSetProducer.java:61–89

**Commits** · `e54b44e37`

- tests.rs L790 (`crates/lucene-search/src/join/tests.rs#L790`) · M77801

<a id="oblock-join_vector_alignment_tests"></a>
## Join vector alignment tests

Exercises refusal of mismatched segment slices for float and byte diversifying queries and empty output for two empty slices.

Java obtains aligned leaves via one reader context. The test does not exercise ranking.

**Compared paths** · join/tests.rs:814–833 vs DiversifyingChildrenFloatKnnVectorQuery.java:73–135, DiversifyingChildrenByteKnnVectorQuery.java:73–135

**Commits** · `412267c52`

- tests.rs L814 (`crates/lucene-search/src/join/tests.rs#L814`) · M77802

<a id="oblock-knn_walk_plan_tests"></a>
## Knn walk plan tests

Exercises early abandonment after few accepted nodes, continued search at sixty percent local acceptance, strict double-cost limit, omitted descent and decision at k records.

Rust cost probe is additional to Java exact retry. Synthetic walk counts only.

**Compared paths** · knn_collectors/tests.rs:6–69, knn_collectors.rs:377–459 vs AbstractKnnVectorQuery.java:265–299

**Commits** · `5e1834e91`, `cf85e49ba`

- tests.rs L6 (`crates/lucene-search/src/knn_collectors/tests.rs#L6`) · M77803, M77804, M77805, M77806

<a id="oblock-knn_beam_tests"></a>
## Knn beam tests

Checks the distance-scaled bound for cosine, dot product and Euclidean, including waiting for the hit count, zero distance and exclusion of maximum inner product.

Rust adaptive extension, no recall measurement.

**Compared paths** · knn_collectors/tests.rs:72–134, knn_collectors.rs:509–541 vs TopKnnCollector.java:43–59

**Commits** · `5e1834e91`, `cf85e49ba`

- tests.rs L72 (`crates/lucene-search/src/knn_collectors/tests.rs#L72`) · M77807

<a id="oblock-knn_heap_tests"></a>
## Knn heap tests

Exercises keeping the three largest scores, rejecting smaller values, ascending polls, clearing and offering a sorted run largest first to a blocking heap.

Single-threaded test intent only.

**Compared paths** · knn_collectors/tests.rs:137–165 vs FloatHeap.java:36–104, BlockingFloatHeap.java:37–142

**Commits** · `e795e7001`, `cf85e49ba`

- tests.rs L137 (`crates/lucene-search/src/knn_collectors/tests.rs#L137`) · M77808, M77809

<a id="oblock-knn_decay_tests"></a>
## Knn decay tests

Tests that a hit is recorded independently of updating the bound, a below-threshold visit can raise it, unit decay disables updates and visits terminate.

Small explicit sequence only.

**Compared paths** · knn_collectors/tests.rs:168–184 vs VectorSimilarityCollector.java:97–131

**Commits** · `e795e7001`, `cf85e49ba`

- tests.rs L168 (`crates/lucene-search/src/knn_collectors/tests.rs#L168`) · M77810

<a id="oblock-knn_explicit_tests"></a>
## Knn explicit tests

Exercises a ten-node trajectory and five retained matches, traversal versus result validation, NaN, signed zero and visit state.

Direct collector calls only.

**Compared paths** · knn_collectors/tests.rs:188–217 vs ExplicitVectorSimilarityCollector.java:43–84

**Commits** · `aca8c648f`, `cf85e49ba`

- tests.rs L188 (`crates/lucene-search/src/knn_collectors/tests.rs#L188`) · M77811

<a id="oblock-knn_stop_tests"></a>
## Knn stop tests

Exercises patience across three block events with one accepted update, checks partial status separately, and probes past and future deadlines while collection remains callable.

No clock timing or end-to-end graph behavior measured.

**Compared paths** · knn_collectors/tests.rs:220–255 vs HnswQueueSaturationCollector.java:52–92, TimeLimitingKnnCollectorManager.java:51–72

**Commits** · `e795e7001`, `cf85e49ba`

- tests.rs L220 (`crates/lucene-search/src/knn_collectors/tests.rs#L220`) · M77812, M77813

<a id="oblock-knn_shared_bound_tests"></a>
## Knn shared bound tests

Checks unbounded competition before filling local k, a floor after two local offers against a populated global heap and parameter errors.

The floor assertion does not determine every intermediate bound or concurrent interleaving.

**Compared paths** · knn_collectors/tests.rs:258–281 vs MultiLeafKnnCollector.java:73–132

**Commits** · `e795e7001`, `cf85e49ba`

- tests.rs L258 (`crates/lucene-search/src/knn_collectors/tests.rs#L258`) · M77814

<a id="oblock-knn_decay_state"></a>
## Knn decay state

Stores threshold and decay, initializes a floor above negative infinity, counts retained hits and moves encounter-order pairs plus early status to the caller. Storage scales with passing vectors.

Java emits TopDocs with visit metadata. Threshold and decay checks at callers are separate.

**Compared paths** · knn_collectors.rs:36–57 vs VectorSimilarityCollector.java:60–133

**Commits** · `e795e7001`

- knn_collectors.rs L36 (`crates/lucene-search/src/knn_collectors.rs#L36`) · M77815, M77816, M77817

<a id="oblock-knn_decay_visits"></a>
## Knn decay visits

Reports k of one and maintains saturating unsigned visit counts with constant-time limit and host stop checks.

Host cancellation is a Rust integration path.

**Compared paths** · knn_collectors.rs:62–76 vs AbstractKnnCollector.java:33–67, VectorSimilarityCollector.java:60–89

**Commits** · `e795e7001`, `774c47c43`

- knn_collectors.rs L62 (`crates/lucene-search/src/knn_collectors.rs#L62`) · M77818, M77819, M77820, M77821, M77822

<a id="oblock-knn_decay_collect"></a>
## Knn decay collect

Appends results at or above threshold and returns false on that branch. Below threshold, decay below one enables a double-precision interpolation rounded to float and a bound update signal.

Amortized constant work per offer apart from growing the result vector.

**Compared paths** · knn_collectors.rs:77–90 vs VectorSimilarityCollector.java:97–131

**Commits** · `e795e7001`

- knn_collectors.rs L77 (`crates/lucene-search/src/knn_collectors.rs#L77`) · M77823, M77824

<a id="oblock-knn_explicit_state"></a>
## Knn explicit state

Rejects traversal above result, starts the observed maximum at negative infinity, counts and transfers accumulated hit pairs with early state.

Result memory follows the number passing. No sort in the transfer.

**Compared paths** · knn_collectors.rs:117–147 vs ExplicitVectorSimilarityCollector.java:43–84

**Commits** · `aca8c648f`

- knn_collectors.rs L117 (`crates/lucene-search/src/knn_collectors.rs#L117`) · M77825, M77826, M77827

<a id="oblock-knn_explicit_visits"></a>
## Knn explicit visits

Exposes k of one and constant-time visit and limit access. Saturating increments feed limit and host cancellation termination.

No visit count represents a result count.

**Compared paths** · knn_collectors.rs:152–166 vs AbstractKnnCollector.java:33–67, ExplicitVectorSimilarityCollector.java:43–57

**Commits** · `aca8c648f`, `774c47c43`

- knn_collectors.rs L152 (`crates/lucene-search/src/knn_collectors.rs#L152`) · M77828, M77829, M77830, M77831, M77832

<a id="oblock-knn_explicit_collect"></a>
## Knn explicit collect

Tracks the maximum observed score, appends threshold hits, always signals true and caps the competitive floor by traversal with Java NaN and signed-zero behavior.

Constant scalar state plus accumulated results, subject to input score semantics.

**Compared paths** · knn_collectors.rs:168–192 vs ExplicitVectorSimilarityCollector.java:57–68

**Commits** · `aca8c648f`

- knn_collectors.rs L168 (`crates/lucene-search/src/knn_collectors.rs#L168`) · M77833, M77834

<a id="oblock-knn_saturation_steps"></a>
## Knn saturation steps

Tracks cumulative true delegate offers. At each block uses min(current, previous) divided by current to update a patience streak, then forwards the block. Zero over zero gives NaN and resets the streak.

Constant state per wrapper. The delegate defines which offers count.

**Compared paths** · knn_collectors.rs:215–240,269–275,280–283 vs HnswQueueSaturationCollector.java:40–112

**Commits** · `e795e7001`

- knn_collectors.rs L215 (`crates/lucene-search/src/knn_collectors.rs#L215`) · M77835, M77836, M77844, M77846

<a id="oblock-knn_saturation_forward"></a>
## Knn saturation forward

Forwards k, visits, limit and competitive score and allows extraction. Stops on inner termination or a streak beyond patience. Partial status examines the delegate separately.

A saturation stop and visit exhaustion have different meanings.

**Compared paths** · knn_collectors.rs:244–268,276–278 vs HnswQueueSaturationCollector.java:52–112, KnnCollector.java:102–151

**Commits** · `e795e7001`

- knn_collectors.rs L244 (`crates/lucene-search/src/knn_collectors.rs#L244`) · M77837, M77838, M77839, M77840, M77841, M77842, M77843, M77845

<a id="oblock-knn_clock_state"></a>
## Knn clock state

Owns the delegate and an Instant deadline. The early predicate combines deadline reached with delegate termination. The inner collector can be recovered.

Java uses a timeout callback. Clock polling occurs at checks.

**Compared paths** · knn_collectors.rs:299–310,317–319 vs TimeLimitingKnnCollectorManager.java:40–72

**Commits** · `e795e7001`

- knn_collectors.rs L299 (`crates/lucene-search/src/knn_collectors.rs#L299`) · M77847, M77848, M77849, M77851

<a id="oblock-knn_clock_delegate"></a>
## Knn clock delegate

Forwards k, visit state and changes, score offers, competitive bound and block notifications without an extra hit store.

Callers control the interval between deadline checks.

**Compared paths** · knn_collectors.rs:314–316,320–337 vs KnnCollector.java:102–151, TimeLimitingKnnCollectorManager.java:51–72

**Commits** · `e795e7001`

- knn_collectors.rs L314 (`crates/lucene-search/src/knn_collectors.rs#L314`) · M77850, M77852, M77853, M77854, M77855, M77856, M77857

<a id="oblock-knn_walk_state"></a>
## Knn walk state

Stores the walk estimate, global acceptance rate, exact scan budget and probe parameters, exposes abandonment and releases the delegate.

A Rust planning extension to filtered graph versus exact search.

**Compared paths** · knn_collectors.rs:377–405 vs AbstractKnnVectorQuery.java:265–299

**Commits** · `5e1834e91`

- knn_collectors.rs L377 (`crates/lucene-search/src/knn_collectors.rs#L377`) · M77858, M77859, M77860

<a id="oblock-knn_walk_decision"></a>
## Knn walk decision

Starts the probe on a level-zero block or offer, ignores prior descent, counts attempts and at probe or k compares estimated remaining walk at the better local or global rate against scan cost. Later visits apply a strict double-scan bound.

Filtered Probe use only. Java uses accepted cost, visit limit and exact retry. Rates are estimates.

**Compared paths** · knn_collectors.rs:415–439,446–452,456–459, vector_query.rs:1507–1546 vs AbstractKnnVectorQuery.java:265–299

**Commits** · `5e1834e91`

- knn_collectors.rs L415 (`crates/lucene-search/src/knn_collectors.rs#L415`) · M77863, M77866, M77868

<a id="oblock-knn_walk_delegate"></a>
## Knn walk delegate

Delegates k, visits, limit and competitive floor while adding planner abandonment to early termination.

Retry occurs outside these accessors.

**Compared paths** · knn_collectors.rs:409–414,440–445,453–455 vs KnnCollector.java:102–151, AbstractKnnVectorQuery.java:284–298

**Commits** · `5e1834e91`

- knn_collectors.rs L409 (`crates/lucene-search/src/knn_collectors.rs#L409`) · M77861, M77862, M77864, M77865, M77867

<a id="oblock-knn_beam_order"></a>
## Knn beam order

Uses f32 total_cmp and exposes the same order via Some for heap comparisons in the secondary beam.

Rust-only score wrapper. Derived partial equality is separate from the total comparison.

**Compared paths** · knn_collectors.rs:496–504 vs TopKnnCollector.java:43–59

**Commits** · `5e1834e91`

- knn_collectors.rs L496 (`crates/lucene-search/src/knn_collectors.rs#L496`) · M77869, M77870

<a id="oblock-knn_beam_state"></a>
## Knn beam state

Builds an optional reverse heap sized by requested hits plus one, stores distance slack and hit target, excludes maximum inner product, forwards k and early status, and supports unwrapping.

Opt-in Rust adaptation. Java ordinary top-k has no equivalent auxiliary heap.

**Compared paths** · knn_collectors.rs:509–541 vs TopKnnCollector.java:43–59, AbstractKnnVectorQuery.java:248–250

**Commits** · `5e1834e91`

- knn_collectors.rs L509 (`crates/lucene-search/src/knn_collectors.rs#L509`) · M77871, M77872, M77873, M77874

