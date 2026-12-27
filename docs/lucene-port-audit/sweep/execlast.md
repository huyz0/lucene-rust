# Execution test contracts II

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="execlast-exec_fixture_plans"></a>
## Exec fixture plans

Parses key=value fixture entries, builds per-leaf plans in three modes, and checks for 19 named paths. Compares no-score counts with the manifest, bulk and tree costs outside selected filtered disjunctions, forced dense conjunction IDs and counts with ordinary collection, and forced sparse minimum-should-match with default scoring.

The top-ten search at threshold 100 is invoked without asserting its result. Plan names and forced paths are Rust-specific.

**Compared paths** · BooleanScorerSupplier.java:72–116,176–257,297–485, BulkScorer.java:76–80 ↔ exec/tests.rs:2406–2413,2486–2693

**Commits** · `a3e670e82`

- tests.rs L2406 (`crates/lucene-search/src/exec/tests.rs#L2406`) · M75646, M75648

<a id="execlast-exec_fixture_field_similarity"></a>
## Exec fixture field similarity

Walks both scoring modes for four body terms across leaves with global statistics and field norms. Compares IDs and score bits for the default similarity against a BM25 fallback with Classic registered for another field.

Internal comparison of the fallback only. The test requires at least one comparison.

**Compared paths** · similarities/PerFieldSimilarityWrapper.java:37–48, TermScorer.java:96–106 ↔ exec/tests.rs:2419–2478

**Commits** · `ed0f96664`

- tests.rs L2419 (`crates/lucene-search/src/exec/tests.rs#L2419`) · M75647

<a id="execlast-exec_fixture_term_dismax"></a>
## Exec fixture term dismax

Compares the term specialization against a generic maximum-plus-tie disjunction for two and three terms, including absent terms, with ties 0 and 0.3. Checks cost, exactness, stepping, seeking, scores, run ends, shallow bounds, and live-filtered batch output through exhaustion.

One fixture leaf and Rust reference scorer. The minimum score update depends on reaching the designated step.

**Compared paths** · DisjunctionMaxScorer.java:60–122, DisjunctionScoreBlockBoundaryPropagator.java:63–109 ↔ exec/tests.rs:2704–2846

**Commits** · `bc63fc6ad`

- tests.rs L2704 (`crates/lucene-search/src/exec/tests.rs#L2704`) · M75649

<a id="execlast-exec_fixture_collectors"></a>
## Exec fixture collectors

Three no-score collectors support the plan comparison. Count increments once, Docs appends IDs, and Popcount accepts scalar, aggregated, or half-open range counts.

Only Docs retains a vector proportional to hits. Count-only checks cannot establish order.

**Compared paths** · TotalHitCountCollector.java:37–71, LeafCollector.java:85–135 ↔ exec/tests.rs:2851–2886

**Commits** · `a3e670e82`, `ed0f96664`

- tests.rs L2851 (`crates/lucene-search/src/exec/tests.rs#L2851`) · M75650, M75651, M75652, M75653, M75654, M75655, M75656, M75657

<a id="execlast-exec_fixture_modes"></a>
## Exec fixture modes

A no-op collector tests mapping of five collector modes to three execution modes. AllDocs checks exact match defaults, zero confirmation cost, terminal shallow boundary, ignored minimum and run end four.

Rust mode mapping and capability defaults. No concrete posting or collector workload.

**Compared paths** · ScoreMode.java:24–65, Scorer.java:58–79, DocIdSetIterator.java:70–105 ↔ exec/tests.rs:2894–2922

**Commits** · `a3e670e82`

- tests.rs L2894 (`crates/lucene-search/src/exec/tests.rs#L2894`) · M75658, M75659, M75660

<a id="execlast-exec_fixture_below"></a>
## Exec fixture below

Tests exclusive clipping across five sparse documents, repeated exhaustion, advancing past the bound, cost, score and match delegation. A synthetic run 2,9) clipped to five checks bounded scores, run end five and two-phase run end two.

Rust wrapper with fixed examples. The Java range iterator supplies the interval contract.

**Compared paths** · DocIdSetIterator.java:47–105, Scorer.java:58–79, TwoPhaseIterator.java:130–133 ↔ exec/tests.rs:2925–2978,4567–4576

**Commits** · `956ea9448`, `8d85cb797`

- [tests.rs L2925 (`crates/lucene-search/src/exec/tests.rs#L2925`) · M75661, M75736

<a id="execlast-exec_fixture_live_popcount"></a>
## Exec fixture live popcount

Compares half-open range counts and the document reaching each requested count with a scalar vector on 200 bits, every third set, optionally excluding multiples of seven. Includes empty and word-crossing ranges.

Java provides range and intersection counts. The stopping document is an additional Rust assertion.

**Compared paths** · util/FixedBitSet.java:98–108,229–258 ↔ exec/tests.rs:2984–3023

**Commits** · `bf7a187ff`

- tests.rs L2984 (`crates/lucene-search/src/exec/tests.rs#L2984`) · M75662

<a id="execlast-exec_fixture_docs_norms"></a>
## Exec fixture docs norms

Requires norms on every leaf, reads 18 top-ten runs with varied thresholds and boosts, and compares IDs, score bits, totals and relations with manifest entries. Expects eight lower-bound runs with positive skip counters.

Direct term path for unit boosts and Boolean wrapper otherwise. A skip counter cannot establish which individual blocks Java omitted.

**Compared paths** · TermScorer.java:96–131, ImpactsDISI.java:56–116, TopScoreDocCollector.java:94–172 ↔ exec/tests.rs:3033–3131

**Commits** · `bf7a187ff`

- tests.rs L3033 (`crates/lucene-search/src/exec/tests.rs#L3033`) · M75663

<a id="execlast-exec_fixture_similarity_bounds"></a>
## Exec fixture similarity bounds

Compares top ten to a larger Rust retrieval prefix for Boolean and phrase shapes using Classic, DFR, LM Dirichlet and adjusted BM25. Requires evidence of skipping across the suite.

The larger cutoff is 30000. The aggregate skip assertion does not require each case to skip.

**Compared paths** · Scorer.java:71–79, TopScoreDocCollector.java:94–172 ↔ exec/tests.rs:3139–3190

**Commits** · `65887edd6`

- tests.rs L3139 (`crates/lucene-search/src/exec/tests.rs#L3139`) · M75664

<a id="execlast-exec_fixture_disjunction_bounds"></a>
## Exec fixture disjunction bounds

Exposes Fake as its own clause scorer. Three scorers with differing starts, costs and score ceilings exercise lead selection and shallow bounds as targets, cursor positions and competitive thresholds change.

Fixed synthetic example with thresholds 1.5, 2.5 and 10.

**Compared paths** · DisjunctionScoreBlockBoundaryPropagator.java:42–109 ↔ exec/tests.rs:3194–3243

**Commits** · `2181828bc`, `8071ba676`

- tests.rs L3194 (`crates/lucene-search/src/exec/tests.rs#L3194`) · M75665, M75666

<a id="execlast-exec_fixture_iodv_lead"></a>
## Exec fixture iodv lead

Compares a wide long range against individual point and doc-values plans with and without a selective ID lead. Checks the plan trace, hit and score agreement, counts, inverted range, missing side and an optional missing-points clause next to a term.

Legacy and extended point forms. The expected plan depends on the chosen costs.

**Compared paths** · IndexOrDocValuesQuery.java:166–214 ↔ exec/tests.rs:3250–3362

**Commits** · `1ed26e29b`

- tests.rs L3250 (`crates/lucene-search/src/exec/tests.rs#L3250`) · M75667, M75668

<a id="execlast-exec_fixture_constant_cache"></a>
## Exec fixture constant cache

Wraps cached membership, replaces score nine by two and checks equality versus the next greater threshold. Expects pruning only in top scores on movement, and checks membership forwarding including unknown for a zero-score wrapper.

Rust cached-bit and membership capabilities beyond Java score and iterator APIs.

**Compared paths** · ConstantScoreScorer.java:144–174 ↔ exec/tests.rs:3365–3431

**Commits** · `e4538b228`

- tests.rs L3365 (`crates/lucene-search/src/exec/tests.rs#L3365`) · M75669

<a id="execlast-exec_fixture_constant_confirmation"></a>
## Exec fixture constant confirmation

An all-doc approximation confirms even IDs. Tests masking candidate-only bits, replacing score 19 with six, confirming two nonempty batches and an empty batch, preserving the final cursor, then changing the threshold through equality and above.

Synthetic batch capability and threshold checks. The inner bitmap alone is insufficient to represent matches.

**Compared paths** · ConstantScoreScorer.java:108–181, TwoPhaseIterator.java:92–110 ↔ exec/tests.rs:3434–3522

**Commits** · `e4538b228`

- tests.rs L3434 (`crates/lucene-search/src/exec/tests.rs#L3434`) · M75670, M75671, M75672, M75673, M75674, M75675, M75676, M75677, M75678, M75679, M75680

<a id="execlast-exec_fixture_two_phase_batch"></a>
## Exec fixture two phase batch

An all-doc approximation confirms multiples of seven individually or in a batch ending at the last candidate. Compares collected IDs over 1000 candidates with and without deletions of multiples of five. A separate default-path example checks [2,5,9] and final cursor nine.

Java checks live docs and confirmation in its scalar loop. The batch callback is Rust-specific.

**Compared paths** · TwoPhaseIterator.java:67–110, Weight.java:230–368 ↔ exec/tests.rs:3525–3604

**Commits** · `355e2aca0`, `fdcbd8d08`

- tests.rs L3525 (`crates/lucene-search/src/exec/tests.rs#L3525`) · M75681, M75682, M75683, M75684, M75685, M75686, M75687, M75688, M75689, M75690, M75691, M75692

<a id="execlast-exec_fixture_join_optional"></a>
## Exec fixture join optional

Pairs a required parent join over a child filter with an optional body term. Checks IDs and score bits at limits ten and 100000 against searches.tsv for Max/green and Total/rare plus a required-optional dispatch counter.

None/green instead compares Rust top hits against the larger prefix and expects the specialized counter to stay zero.

**Compared paths** · join/ToParentBlockJoinQuery.java:403–451, ReqOptSumScorer.java:242–288 ↔ exec/tests.rs:3613–3697

**Commits** · `1fff90f5e`

- tests.rs L3613 (`crates/lucene-search/src/exec/tests.rs#L3613`) · M75693

<a id="execlast-exec_fixture_two_phase_windows"></a>
## Exec fixture two phase windows

A collector appends scalar hits and expands ranges. Compares a full sweep against one-document partitions on 5000 candidates rejecting multiples of three, checking the expected hit sequence in scored and unscored modes.

Fixed confirmation predicate and partition sizes.

**Compared paths** · BulkScorer.java:44–80, Weight.java:230–368 ↔ exec/tests.rs:3705–3743

**Commits** · `44f1daa17`

- tests.rs L3705 (`crates/lucene-search/src/exec/tests.rs#L3705`) · M75694, M75695, M75696

<a id="execlast-exec_fixture_block_max_stop"></a>
## Exec fixture block max stop

Two synthetic scorers report score ceiling one and a shallow boundary near the sentinel. With threshold ten a collector rejects any collection. The test expects exhaustion and fewer than 100 shallow calls for 70000 document slots.

Targets termination at the leaf bound. The call limit is a Rust regression guard.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:69–115 ↔ exec/tests.rs:3753–3819

**Commits** · `44f1daa17`

- tests.rs L3753 (`crates/lucene-search/src/exec/tests.rs#L3753`) · M75697, M75698, M75699, M75700, M75701, M75702, M75703, M75704, M75705, M75706, M75707

<a id="execlast-exec_fixture_exclusions"></a>
## Exec fixture exclusions

Constructs a 40000-document leaf with deletions. Compares modular predicates against MUST or FILTER with exclusions, cache reuse, termination after ten, cancellation after a zero-score hit, varied window strides, and no-score counts. Covers doc values, isolated IDs and dense or sparse groups.

Only the isolated-ID case explicitly disables the live mask. Scope cancellation and cache counters are Rust-specific.

**Compared paths** · ReqExclBulkScorer.java:54–129, ReqExclScorer.java:140–191 ↔ exec/tests.rs:3827–4064

**Commits** · `183b4e54f`, `011c784eb`

- tests.rs L3827 (`crates/lucene-search/src/exec/tests.rs#L3827`) · M75708, M75709, M75710, M75711, M75712, M75713, M75714

<a id="execlast-exec_fixture_point_walks"></a>
## Exec fixture point walks

Generates 30000 documents in seeded random, increasing, sparse and multivalued long layouts. Compares both point-range forms with inclusive any-value matching for eight ranges, checking sorted IDs and counts.

Cache disabled. This is a one-dimensional scalar reference.

**Compared paths** · PointRangeQuery.java:134–192,252–380 ↔ exec/tests.rs:4073–4166

**Commits** · `ed0f96664`

- tests.rs L4073 (`crates/lucene-search/src/exec/tests.rs#L4073`) · M75715

<a id="execlast-exec_fixture_iodv_cache"></a>
## Exec fixture iodv cache

Creates 100000 matching point and numeric doc-values entries. A no-score counter and plan trace expect seven rare-lead runs of eight hits through doc values, then a medium lead with 7200 hits through the index and three repeated counts without rebuilding either side.

Single leaf, fixed cost ratios and cache policy assumptions.

**Compared paths** · IndexOrDocValuesQuery.java:175–211, LRUQueryCache.java:526–551,834–861 ↔ exec/tests.rs:4174–4263

**Commits** · `ed0f96664`, `0ed2584b6`

- tests.rs L4174 (`crates/lucene-search/src/exec/tests.rs#L4174`) · M75716, M75717, M75718

<a id="execlast-exec_fixture_filter_builds"></a>
## Exec fixture filter builds

For 20000 synthetic documents, a scoring term or exact phrase is combined with tenant and point filters. The test expects as many range walks as leaves, and totals of 81 or 27 respectively.

No cache. Walks are counted in aggregate and only for the point filter.

**Compared paths** · BooleanScorerSupplier.java:378–485, PointRangeQuery.java:252–341 ↔ exec/tests.rs:4270–4324

**Commits** · `24bb281ae`

- tests.rs L4270 (`crates/lucene-search/src/exec/tests.rs#L4270`) · M75719

<a id="execlast-exec_fixture_runs"></a>
## Exec fixture runs

Runs models half-open spans with a constant score and max, starting at minus one. It locates the first run ending after the target, sums run lengths for cost and optionally exhausts on the next advance after the minimum exceeds its score.

Linear in the supplied runs for lookup and cost. This is a test double.

**Compared paths** · DocIdSetIterator.java:70–105,261–263, ConstantScoreScorer.java:144–174 ↔ exec/tests.rs:4339–4390

**Commits** · `09ce0434e`

- tests.rs L4339 (`crates/lucene-search/src/exec/tests.rs#L4339`) · M75720, M75721, M75722, M75723, M75724, M75725, M75726, M75727, M75728, M75729

<a id="execlast-exec_fixture_exclusion_batches"></a>
## Exec fixture exclusion batches

Positions required and excluded run scorers on their initial match. Compares batched documents, scores and cursor against a scalar reference over successive exclusive boundaries including zero and exhaustion, with and without live masking.

Two required runs and four excluded runs. Compares Rust paths directly.

**Compared paths** · ReqExclScorer.java:140–191, Scorer.java:118–132 ↔ exec/tests.rs:4394–4430

**Commits** · `fe1398d96`

- tests.rs L4394 (`crates/lucene-search/src/exec/tests.rs#L4394`) · M75730

<a id="execlast-exec_fixture_constant_pages"></a>
## Exec fixture constant pages

Checks batched and scalar top pages and totals at score 1.5 across six segment layouts, five page sizes, twelve hit thresholds, and both behaviors for a raised minimum. Adjusts document bases between segments.

Internal comparison with gaps and contiguous spans. No live mask in this case.

**Compared paths** · TopScoreDocCollector.java:94–172, ConstantScoreScorer.java:149–193 ↔ exec/tests.rs:4439–4484

**Commits** · `09ce0434e`

- tests.rs L4439 (`crates/lucene-search/src/exec/tests.rs#L4439`) · M75731

<a id="execlast-exec_fixture_cancellation"></a>
## Exec fixture cancellation

Tripping adds individual hits or range lengths and cancels after 1500 in an all-doc search over 100000 slots. The test expects an error by 2000 hits at stride 1000 and by 4096 at setting zero.

Java polls a timeout with growing intervals. Rust checks a request scope and tests its own window sizes.

**Compared paths** · TimeLimitingBulkScorer.java:70–91 ↔ exec/tests.rs:4495–4564

**Commits** · `41699113a`

- tests.rs L4495 (`crates/lucene-search/src/exec/tests.rs#L4495`) · M75732, M75733, M75734, M75735

<a id="execlast-exec_fixture_profiling"></a>
## Exec fixture profiling

Installs a session, wraps an unrelated child outside a root and expects no entry. Under a root, checks nested wrapping, cost, both run boundaries, score bound capability, smoothing, absent Indri boost and score 1.5 with one report entry.

Rust-specific profiling. The Java comparison is the underlying scorer contract only.

**Compared paths** · Scorer.java:31–79, DocIdSetIterator.java:261–263 ↔ exec/tests.rs:4579–4604

**Commits** · `8d85cb797`

- tests.rs L4579 (`crates/lucene-search/src/exec/tests.rs#L4579`) · M75737

<a id="execlast-exec_fixture_substring"></a>
## Exec fixture substring

Writes 96 binary values with six designated matches using the Rust substring format. Checks short and longer contains patterns across within-block and cross-block seeks, score 2.5, cost floor, exhaustion and an absent field.

Rust-specific format and query. Iterator behavior is the shared contract. No skipped-block count is asserted.

**Compared paths** · DocIdSetIterator.java:124–184, ConstantScoreScorer.java:144–174 ↔ exec/tests.rs:4607–4654

**Commits** · `8d85cb797`

- tests.rs L4607 (`crates/lucene-search/src/exec/tests.rs#L4607`) · M75738

<a id="execlast-exec_fixture_prefix_reuse"></a>
## Exec fixture prefix reuse

Combines a prefix with an optional term and compares repeated top-50 IDs, score bits, totals and relations at threshold 1000. Checks one cache entry per leaf, boost 2.5 on reuse, unchanged cost versus an uncached build and matching hits with unlimited threshold.

The unlimited-threshold comparison checks only hits. Cache assertions are Rust-specific.

**Compared paths** · PrefixQuery.java:27–36, ConstantScoreScorer.java:144–174 ↔ exec/tests.rs:4657–4726

**Commits** · `eafce08e1`

- tests.rs L4657 (`crates/lucene-search/src/exec/tests.rs#L4657`) · M75739

<a id="execlast-exec_fixture_inline_filter"></a>
## Exec fixture inline filter

A counted cached scorer exposes constant bits and score two. Intersects a score-one lead every third document with a range-or-divisibility predicate over 10000 slots. Expects ordered pairs at score three, end at or beyond the bound, and zero filter seeks or steps.

Direct bulk invocation with one bitmap leg and no deletions. The counter measures filter cursor movement only.

**Compared paths** · ConjunctionDISI.java:94–147,308–332 ↔ exec/tests.rs:4732–4808

**Commits** · `e33fb6064`

- tests.rs L4732 (`crates/lucene-search/src/exec/tests.rs#L4732`) · M75740, M75741, M75742, M75743, M75744, M75745, M75746, M75747, M75748, M75749

