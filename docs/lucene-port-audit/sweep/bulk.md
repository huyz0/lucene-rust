# Bulk dispatch and Boolean windows

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="bulk-bulk_cost"></a>
## Bulk cost

Rust starts a wrapped scorer with threshold zero. Cost dispatch returns a required lead estimate, minimum across a conjunction, saturating sum across OR, or sum of the C−m+1 cheapest costs for m required votes. Java caches the latter estimate at BooleanScorer construction.

A scheduling estimate. Rust may visit C children and partition a temporary cost array for an m-of-C estimate.

**Compared paths** · BulkScorer.java:76–80, Weight.java:230–249, BooleanScorer.java:104–123 ↔ exec/bulk.rs:185–237, bulk_scorer.rs:1671–1696

**Commits** · `a3e670e82`, `72afa2036`, `774c47c43`

- bulk.rs L185 (`crates/lucene-search/src/exec/bulk.rs#L185`) · M74234, M74235, M74236, M74237
- BooleanScorer.java L120 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L120`) · M19304

<a id="bulk-bulk_kind"></a>
## Bulk kind

Rust test-only variant dispatch names each implementation with a static string, constant work without walking children.

The Java API has no corresponding label hook. Naming a variant cannot establish score behavior.

**Compared paths** · BulkScorer.java:28–80 ↔ exec/bulk.rs:241–277

**Commits** · `a3e670e82`

- bulk.rs L241 (`crates/lucene-search/src/exec/bulk.rs#L241`) · M74238

<a id="bulk-bulk_score_dispatch"></a>
## Bulk score dispatch

A match dispatches each half-open leaf window with the existing leg, score buffers and bounds. A filtered nested bulk borrows an erased collector, recursive wrappers reuse the current state and each result is a resumption point.

One dispatch per call plus work in the selected scorer. Query selection and live filtering depend on the variant.

**Compared paths** · BulkScorer.java:28–80, Weight.java:252–291 ↔ exec/bulk.rs:282–400

**Commits** · `a3e670e82`, `dbb3e19d3`, `355e2aca0`

- bulk.rs L282 (`crates/lucene-search/src/exec/bulk.rs#L282`) · M74239

<a id="bulk-bulk_filter_collector"></a>
## Bulk filter collector

For a dense, directly testable filter on a nested bulk, a collector forwards only Some(true) membership and propagates the outer mode, minimum and pruning threshold. This adds one lookup per emitted candidate. Java can align a filter iterator or mask batches.

The fast path probes support and relative cost first. It assumes membership stays available at all visited IDs.

**Compared paths** · BooleanScorerSupplier.java:332–379, MaxScoreBulkScorer.java:231–277 ↔ exec/bulk.rs:419–432,2049–2079

**Commits** · `bc63fc6ad`

- bulk.rs L419 (`crates/lucene-search/src/exec/bulk.rs#L419`) · M74240, M74241, M74242, M74243

<a id="bulk-bulk_req_scorer_opt"></a>
## Bulk req scorer opt

A one-phase required scorer drives the live candidates. Rust advances the optional term only when behind and adds a float on equality. Outside top scores the loop needs no bound, in top scores the required maximum must be unbounded.

Linear in required visits plus optional seeks. Finite bounds and two-phase requirements need separate logic.

**Compared paths** · ReqOptSumScorer.java:242–258, Weight.java:252–306 ↔ exec/bulk.rs:443–483

**Commits** · `1fff90f5e`

- bulk.rs L443 (`crates/lucene-search/src/exec/bulk.rs#L443`) · M74244, M74245

<a id="bulk-bulk_window_bits"></a>
## Bulk window bits

For a 4096-document term window Rust sets relative bits from batches up to end. Unaligned live masks use at most two checked u64 reads and zero padding. Java delegates bit insertion and mask application to iterator and Bits interfaces.

Work scales with decoded postings plus masked words. Helper inputs assume a nonnegative base and bounded offsets.

**Compared paths** · DenseConjunctionBulkScorer.java:55–66,276–305, BooleanScorer.java:142–145,172–179 ↔ exec/bulk.rs:492–514,873–884

**Commits** · `ed0f96664`, `dbb3e19d3`

- bulk.rs L492 (`crates/lucene-search/src/exec/bulk.rs#L492`) · M74246, M74255

<a id="bulk-bulk_dismax_queue"></a>
## Bulk dismax queue

Both collect 4096 document windows and replay set positions in order, clearing scores inline. Java orders child bulk scorers by next ID. Rust starts with a scan, builds a min heap for sparse activity and switches back after about C/log2(C) repairs in a window of C children.

Per window costs include the child walks, bounded heap repairs or linear scanning, and replay. The 4096 floats and 64 mask words are fixed per wrapper.

**Compared paths** · DisjunctionMaxBulkScorer.java:30–45,74–117 ↔ exec/bulk.rs:740–840

**Commits** · `dbb3e19d3`, `774c47c43`

- bulk.rs L743 (`crates/lucene-search/src/exec/bulk.rs#L743`) · M74249, M74250

<a id="bulk-bulk_dismax_window"></a>
## Bulk dismax window

Each nested match sets a relative bit and retains the larger score, so a zero-score hit remains distinct from absence. The collector borrows mode and threshold state from the outer collector until replay.

Constant work per hit under the nonnegative score contract. This reduction serves zero-tie top scores.

**Compared paths** · DisjunctionMaxBulkScorer.java:49–72 ↔ exec/bulk.rs:853–868

**Commits** · `dbb3e19d3`

- bulk.rs L853 (`crates/lucene-search/src/exec/bulk.rs#L853`) · M74251, M74252, M74253, M74254

<a id="bulk-bulk_default"></a>
## Bulk default

Both align with next on adjacency or seek across a gap. The scalar loop tests live status before confirmation and optional scoring. Java can first intersect a competitive iterator. Rust publishes strictly increasing competitive scores in TopScores and branches to bits, runs or batches when supported.

Scalar cost follows candidate count and confirmation cost. A score threshold and a field-sort competitive iterator are distinct mechanisms.

**Compared paths** · Weight.java:252–333, ConstantScoreBulkScorer.java:82–117, TopScoreDocCollector.java:139–165 ↔ exec/bulk.rs:889–989,1384–1395

**Commits** · `2181828bc`, `09ce0434e`, `355e2aca0`

- bulk.rs L889 (`crates/lucene-search/src/exec/bulk.rs#L889`) · M74256, M74264
- ConstantScoreBulkScorer.java L82 (`java/core/src/java/org/apache/lucene/search/ConstantScoreBulkScorer.java#L82`) · M19511

<a id="bulk-bulk_constant_contract"></a>
## Bulk constant contract

Java accepts either a plain iterator or an explicit two-phase view in no-score mode, rejects ambiguous wrapping and delegates cost. It selects competitive iteration or bit windows. Rust checks scorer capabilities and mode at window entry before selecting the constant specialization.

Constant construction or dispatch work apart from fixed scratch. Rust also serves scored modes through the same driver.

**Compared paths** · ConstantScoreBulkScorer.java:36–80 ↔ exec/bulk.rs:185–204,889–966

**Commits** · `a3e670e82`, `2181828bc`

- ConstantScoreBulkScorer.java L36 (`java/core/src/java/org/apache/lucene/search/ConstantScoreBulkScorer.java#L36`) · M19506, M19507, M19508, M19509, M19510

<a id="bulk-bulk_confirm"></a>
## Bulk confirm

Java confirms into a 4096-bit window then applies live docs, emits a stream and clears the mask. Rust confirms the current live doc individually, then filters ranges of 256 IDs by liveness before matches_batch, reporting live positives in order and checking for exhaustion on threshold raises.

Bounded scratch, work per eligible batch. Rust requires an all-doc approximation with cost identifying its end and a constant output score.

**Compared paths** · ConstantScoreBulkScorer.java:119–150, TwoPhaseIterator.java:147–155 ↔ exec/bulk.rs:953–964,1003–1052

**Commits** · `355e2aca0`

- bulk.rs L1003 (`crates/lucene-search/src/exec/bulk.rs#L1003`) · M74257
- ConstantScoreBulkScorer.java L119 (`java/core/src/java/org/apache/lucene/search/ConstantScoreBulkScorer.java#L119`) · M19512

<a id="bulk-bulk_constant_runs"></a>
## Bulk constant runs

On an unpruned one-phase constant with no deletions, Rust forwards contiguous runs at least 2048 long via collect_range and seeks to each end. The first shorter run transfers the remaining window to next_doc. Java can group dense ranges using the same half-window scale.

Cost is one range call per long leading run plus remaining hits. The collector can expand the range itself.

**Compared paths** · DenseConjunctionBulkScorer.java:194–214, Weight.java:294–303 ↔ exec/bulk.rs:922–934,1063–1083

**Commits** · `2181828bc`, `482574045`

- bulk.rs L1063 (`crates/lucene-search/src/exec/bulk.rs#L1063`) · M74258

<a id="bulk-bulk_constant_top"></a>
## Bulk constant top

For a first run of at least 64 IDs Rust collects live hits until a tied losing prefix can be counted. With deletions it masks first and last words, popcounts, then selects the last needed set bit. Publication resumes at that boundary or after a scalar hit.

Without a live mask prefix length is arithmetic. With one the cost follows words plus at most 64 bit clears. The collector must authorize losing-hit counts.

**Compared paths** · TopScoreDocCollector.java:94–165, DenseConjunctionBulkScorer.java:194–214 ↔ exec/bulk.rs:935–949,1095–1197

**Commits** · `09ce0434e`, `f2aa49404`

- bulk.rs L1095 (`crates/lucene-search/src/exec/bulk.rs#L1095`) · M74259, M74260

<a id="bulk-bulk_batch_score"></a>
## Bulk batch score

Rust starts a preferred batch on an exact match, fills DocScores, offers the collector a prefix, replays the suffix and republishes after each batch. Java BatchScoreBulkScorer checks the current minimum per score and defers to DefaultBulkScorer for a competitive iterator.

Bounded batch storage. Rust relies on scorer opt-in, including function scorers. Java and Rust route different scorer families here.

**Compared paths** · BatchScoreBulkScorer.java:37–62, Weight.java:294–315 ↔ exec/bulk.rs:950–952,1206–1238

**Commits** · `fdcbd8d08`, `2181828bc`

- bulk.rs L1206 (`crates/lucene-search/src/exec/bulk.rs#L1206`) · M74261

<a id="bulk-bulk_constant_bits"></a>
## Bulk constant bits

Rust walks an existing cached bitset. Count-only collectors can popcount the live intersection. Full queues can accept losing tails, or a positive prefix ending exactly at threshold publication. Boundary masks and the ordinal of the last set bit determine the resume position.

Word scans and at most one word of final bit selection per requested prefix. Storage for the cached set belongs to its producer.

**Compared paths** · ConstantScoreBulkScorer.java:119–150, TopScoreDocCollector.java:94–165 ↔ exec/bulk.rs:912–921,1246–1381

**Commits** · `2181828bc`, `bf7a187ff`, `09ce0434e`

- bulk.rs L1246 (`crates/lucene-search/src/exec/bulk.rs#L1246`) · M74262, M74263

<a id="bulk-bulk_bit_filtered_term"></a>
## Bulk bit filtered term

For a scoring term with a bit filter, the filter leads on lower or equal cost. Otherwise the term can step sequentially. Rust tests membership before returning a candidate past max, checks live docs before scoring and republishes minima after hits.

Cost depends on post-filter density and seek distance. This path assumes one reusable exact bit filter.

**Compared paths** · ConjunctionScorer.java:47–64, Weight.java:252–307 ↔ exec/bulk.rs:1401–1442

**Commits** · `caf0113ff`

- bulk.rs L1401 (`crates/lucene-search/src/exec/bulk.rs#L1401`) · M74265

<a id="bulk-bulk_clause"></a>
## Bulk clause

Rust unwraps boosts for Boolean and dismax selection. Zero-tie top scores may combine nested bulks. Combined-field, join, Indri and expansion branches precede fallback to a term or wrapped child. The separate own-bulk predicate recognizes boosted Boolean and dismax shapes.

Setup scales with child or expansion width. The captured local score-mode guard affects the term-dismax branch. Other query-specific rewrites require separate review.

**Compared paths** · Weight.java:170–178, BooleanScorerSupplier.java:176–184, DisjunctionMaxQuery.java:134–170 ↔ exec/bulk.rs:1552–1652,2436–2445

**Commits** · `a3e670e82`, `dbb3e19d3`, `bc63fc6ad`

- bulk.rs L1552 (`crates/lucene-search/src/exec/bulk.rs#L1552`) · M74267, M74275

<a id="bulk-bulk_indri_terms"></a>
## Bulk indri terms

Java folds only IndriScorer children and returns zero when boost sum is zero. For at least two present plain terms Rust uses their docs-only union to supply zero scores without term frequencies.

Requires scored mode and all plain terms. A single surviving Java child keeps its own score, so Rust declines the shortcut.

**Compared paths** · IndriAndWeight.java:47–64, IndriAndScorer.java:44–67 ↔ exec/bulk.rs:1665–1682,646–712

**Commits** · `e9bee5e6a`

- bulk.rs L1665 (`crates/lucene-search/src/exec/bulk.rs#L1665`) · M74268

<a id="bulk-bulk_dismax_term_choice"></a>
## Bulk dismax term choice

Rust attempts term conversion in order, ignoring absences and declining on an unsupported child. Zero survivors produce no scorer and one remains a term. Multiple terms use scored DisMaxBulk or the local no-score union branch.

One pass over disjuncts up to the first unsupported form. The captured local visibility and mode changes have no separate commit rationale.

**Compared paths** · DisjunctionMaxQuery.java:134–170 ↔ exec/bulk.rs:1574–1595,1686–1710, lib.rs:2829

**Commits** · `eadc7c786`

- bulk.rs L1686 (`crates/lucene-search/src/exec/bulk.rs#L1686`) · M74269

<a id="bulk-bulk_lone"></a>
## Bulk lone

A sole positive survivor selects its own bulk behavior. Rust retains a term leg, wraps a plain child or re-enters bulk_clause for a nested Boolean or dismax behind any boost. Java asks the sole supplier for bulkScorer.

Constant dispatch plus any nested setup. The selection occurs after leaf-specific absences are known.

**Compared paths** · BooleanScorerSupplier.java:297–302,383–389 ↔ exec/bulk.rs:1716–1740,1854–1858

**Commits** · `a3e670e82`, `eadc7c786`, `2181828bc`

- bulk.rs L1716 (`crates/lucene-search/src/exec/bulk.rs#L1716`) · M74270

<a id="bulk-bulk_boolean_entry"></a>
## Bulk boolean entry

Rust normally enters bulk_boolean_own. The asserting configuration can exercise a default scorer over a cloned query. Its segment bound prefers context max_doc, then reader max_doc, then the sentinel.

Constant bound lookup. Cloning is specific to the asserting fallback and scales with query size.

**Compared paths** · BooleanScorerSupplier.java:176–194 ↔ exec/bulk.rs:1747–1759,2430–2434

**Commits** · `bd10e7071`, `44f1daa17`

- bulk.rs L1747 (`crates/lucene-search/src/exec/bulk.rs#L1747`) · M74271, M74274

<a id="bulk-bulk_masked_unit"></a>
## Bulk masked unit

For bit-filter windows Rust offers each leg a precomputed norm-indexed score table. Unit frequency, cost at least 4096 and dense norm bytes gate the table. Java uses a filter bitmap to limit batch matches.

One pass over legs plus a byte-domain table for each eligible leg. Amortization depends on scored survivors.

**Compared paths** · MaxScoreBulkScorer.java:73–85,216–244 ↔ exec/bulk.rs:1763–1769,1926–1934, bulk_scorer/unit_scores.rs:30–44

**Commits** · `6ca522043`

- bulk.rs L1763 (`crates/lucene-search/src/exec/bulk.rs#L1763`) · M74272

<a id="bulk-bulk_fallback_compose"></a>
## Bulk fallback compose

The fallback takes ownership of built children, discards source-clause references, composes the four occurrence groups with the vote minimum and wraps the resulting scorer. Optional asserting hooks wrap the same result.

Linear grouping plus composition. Separate fallback callers can request a fresh tree instead.

**Compared paths** · BooleanScorerSupplier.java:117–184 ↔ exec/bulk.rs:2462–2479

**Commits** · `24bb281ae`

- bulk.rs L2462 (`crates/lucene-search/src/exec/bulk.rs#L2462`) · M74277, M74278

<a id="bulk-bulk_leg_init"></a>
## Bulk leg init

Rust converts optional children to boxed scorers, copies each current ID and cost, and initializes a mutable window maximum to zero. The cached current ID is separately updated by MaxScore. Java stores a similar wrapper alongside iterator and approximation.

O(C) wrappers and constant accessor work. Construction copies the current ID and does not itself advance to the first match.

**Compared paths** · DisiWrapper.java:36–79, MaxScoreBulkScorer.java:100–122 ↔ exec/bulk.rs:2497–2525,2577–2591

**Commits** · `eadc7c786`

- bulk.rs L2497 (`crates/lucene-search/src/exec/bulk.rs#L2497`) · M74280, M74281, M74291, M74292, M74293, M74294, M74295

<a id="bulk-bulk_leg_exact"></a>
## Bulk leg exact

ScorerLeg uses exact advance and next, forwards score and bounds, and calls scorer-level batch methods explicitly. It declines cheap membership on a two-phase scorer so approximate membership cannot stand in for confirmation.

Wrapper work is constant per call apart from underlying seeks, confirmations and batches. Exact and approximate cursor contracts differ.

**Compared paths** · DisiWrapper.java:58–79, TwoPhaseIterator.java:60–84 ↔ exec/bulk.rs:2527–2574

**Commits** · `eadc7c786`, `ccb9ae7c5`, `ed0f96664`

- bulk.rs L2528 (`crates/lucene-search/src/exec/bulk.rs#L2528`) · M74282, M74283, M74284, M74285, M74286, M74287, M74288, M74289, M74290

<a id="bulk-bulk_leg_boxed"></a>
## Bulk leg boxed

BoxScorer forwards ordinary iteration, scoring and block bounds to the underlying scorer. Its batch path debug-asserts one phase, and both cheap membership and shared cached-set exposure explicitly reject two-phase scorers.

Constant forwarding work plus child operations. Correctness of the direct batch path requires caller-side eligibility.

**Compared paths** · DisiWrapper.java:58–79, MaxScoreBulkScorer.java:228–245 ↔ exec/bulk.rs:2595–2636

**Commits** · `a3e670e82`, `ed0f96664`, `e33fb6064`

- bulk.rs L2595 (`crates/lucene-search/src/exec/bulk.rs#L2595`) · M74296, M74297, M74298, M74299, M74300, M74301, M74302, M74303, M74304

<a id="bulk-bulk_segment"></a>
## Bulk segment

Without a request scope Rust can score the full leaf once. Under a scope it checkpoints memory and cancellation and checks deadline before each fixed or growing window, doubling 4096 up to 1048576. The below-end helper delegates once for 0,end).

These are separate from the Java-compatible timeout wrapper. The asserting branch may use random windows. No assertion about all public entry points.

**Compared paths** · BulkScorer.java:28–80, TimeLimitingBulkScorer.java:70–85 ↔ exec/bulk.rs:2642–2697,2800–2809

**Commits** · `41699113a`, `bcd9ce28b`, `956ea9448`

- [bulk.rs L2642 (`crates/lucene-search/src/exec/bulk.rs#L2642`) · M74305, M74317

<a id="bulk-bulk_asserting_collector"></a>
## Bulk asserting collector

The asserting-only adapter turns a borrowed, possibly unsized collector into a trait object. It forwards individual hits, thresholds, score mode, hit-count capabilities, accepted batch prefix and range calls unchanged.

Constant indirection per call, no document storage in the adapter. A Rust testing bridge with no Java method-by-method equivalent.

**Compared paths** · BulkScorer.java:76–80, Weight.java:252–291 ↔ exec/bulk.rs:2699–2732

**Commits** · `4c1acbcf1`

- bulk.rs L2705 (`crates/lucene-search/src/exec/bulk.rs#L2705`) · M74306, M74307, M74308, M74309, M74310, M74311, M74312, M74313, M74314

<a id="bulk-bulk_deadline"></a>
## Bulk deadline

Java stores non-null scorer and timeout, delegates cost and skips stack capture on timeout. Rust borrows the bulk scorer, compares Instant and reports a boolean stop. Both check before windows starting at 100 documents and growing by half, resuming from the preceding return value.

Rust saturates growth where Java suppresses overflowing growth. Checks are per window, not per hit. Only callers selecting the wrapper participate.

**Compared paths** · TimeLimitingBulkScorer.java:36–91 ↔ exec/bulk.rs:193–237,2734–2797

**Commits** · `e795e7001`, `d3f326980`

- bulk.rs L2742 (`crates/lucene-search/src/exec/bulk.rs#L2742`) · M74315
- TimeLimitingBulkScorer.java L42 (`java/core/src/java/org/apache/lucene/search/TimeLimitingBulkScorer.java#L42`) · M21660, M21661, M21662, M21664

<a id="bulk-bulk_req_opt_probe"></a>
## Bulk req opt probe

A Rust-only test probe increments a per-thread window count and returns the previous count while clearing it. Both operations are constant time.

Source inspection only. The counter measures path entries, not scoring cost.

**Compared paths** · ReqOptSumScorer.java:242–258 ↔ exec/bulk.rs:463–464,2811–2828

**Commits** · `1fff90f5e`

- bulk.rs L2821 (`crates/lucene-search/src/exec/bulk.rs#L2821`) · M74318, M74319

<a id="bulk-bulk_dense_fixture"></a>
## Bulk dense fixture

The fixture builds 16387 documents and compares exact ID lists around 2047, 4096 and a gap at 8193. A range collector expands intervals and tracks coverage, a count collector rejects scalar hits. Both masked and unmasked paths are represented.

Fixture storage grows with generated IDs. Source assertions only, no execution.

**Compared paths** · DenseConjunctionBulkScorer.java:194–214 ↔ exec/bulk.rs:2836–2921

**Commits** · `4bc4af6b8`

- bulk.rs L2836 (`crates/lucene-search/src/exec/bulk.rs#L2836`) · M74320, M74321, M74322, M74323, M74324

<a id="bulk-bulk_norm_fixture"></a>
## Bulk norm fixture

A 6000-document sparse-norm fixture compares complete tree ranking and total hits to a top-scores conjunction. Its counter expects one norm read for each of 4800 same-field matches.

Source assertions only. Two terms and an exact threshold do not bound other scoring shapes.

**Compared paths** · ConjunctionScorer.java:57–64 ↔ exec/bulk.rs:2927–2979

**Commits** · `9f5c469df`

- bulk.rs L2927 (`crates/lucene-search/src/exec/bulk.rs#L2927`) · M74325

<a id="bulk-bulk_filtered_fixture"></a>
## Bulk filtered fixture

Two 9000-document fixtures use a live mask, three score thresholds and split windows at 103 and 4163. They compare rewritten term-filter or point-filter rankings against a complete tree. The point fixture checks variant choice, optional prohibition and a bound on collected hits.

Source assertions only. These synthetic densities and thresholds do not establish general speedups.

**Compared paths** · BooleanScorerSupplier.java:332–379, MaxScoreBulkScorer.java:216–277 ↔ exec/bulk.rs:2982–3166

**Commits** · `6ca522043`, `019d7d589`

- bulk.rs L2982 (`crates/lucene-search/src/exec/bulk.rs#L2982`) · M74326, M74327

<a id="bulk-bulk_dismax_fixture"></a>
## Bulk dismax fixture

A recording collector captures ordered pairs. Fixtures bound child inspections for widths 2 through 1024 with staggered or synchronized IDs, check slot reuse after resuming past a deletion and verify sole-child collapse and post-selection cached filtering.

Source assertions only. Inspection counts exclude child work, elapsed time and allocator costs.

**Compared paths** · DisjunctionMaxBulkScorer.java:89–125 ↔ exec/bulk.rs:3168–3289

**Commits** · `a16e2084a`, `774c47c43`

- bulk.rs L3172 (`crates/lucene-search/src/exec/bulk.rs#L3172`) · M74328, M74329, M74330, M74331

<a id="bulk-bulk_boolean_queues"></a>
## Bulk boolean queues

Java partitions C children into a document-ordered head of C−m+1 and a cost-ordered tail of m−1. The tail getter bounds-checks and adjusts for one-based heap storage. Rust chooses a union, MaxScore, vote-counting bulk or tree by shape and mode.

Linear child storage, logarithmic Java heap updates. There is no single Rust queue serving all these roles.

**Compared paths** · BooleanScorer.java:45–69,104–117 ↔ exec/bulk.rs:646–675,1852–1890

**Commits** · `3f34d6eed`, `eadc7c786`

- BooleanScorer.java L45 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L45`) · M19298, M19299, M19300, M19301, M19302

<a id="bulk-bulk_boolean_replay"></a>
## Bulk boolean replay

Java masks an unscored one-vote bit union after insertion, otherwise tracks frequencies and optionally double score sums. It replays qualifying slots in order and clears touched buckets. Rust uses a 4096-bit term union for unscored one-vote queries with optional popcount, and separate scored implementations.

Window storage is bounded independently of leaf size. Scored accumulation order and generic clause handling depend on the selected implementation.

**Compared paths** · BooleanScorer.java:125–203 ↔ exec/bulk.rs:646–712,1858–1882

**Commits** · `3f34d6eed`, `dbb3e19d3`

- BooleanScorer.java L125 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L125`) · M19305

<a id="bulk-bulk_boolean_advance"></a>
## Bulk boolean advance

Java advances the cheaper head or tail candidate, swaps roots when appropriate, then promotes tail candidates while the window can still reach the required vote count. If feasible it adds remaining tail scorers for replay and rebalances. Rust routes scored term votes above one to MsmBulk and can fall back to a composed tree.

Java work varies with active child count and heap repairs. Top scores with multiple votes can bypass Java BooleanScorer entirely.

**Compared paths** · BooleanScorer.java:205–265 ↔ exec/bulk.rs:1852–1890,2407–2424

**Commits** · `eadc7c786`, `a3e670e82`

- BooleanScorer.java L205 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L205`) · M19306, M19307

<a id="bulk-bulk_boolean_window"></a>
## Bulk boolean window

Java advances to min and iterates aligned 4096-ID windows. A sole active scorer with one required vote can collect directly to the next occupied boundary before restoring the shared scorer. Rust unscored term union anchors at the minimum cursor and combines term batches before replay or counting.

The Java shortcut depends on isolation in the aligned window. Rust uses fixed word storage and scans cursors to position each window.

**Compared paths** · BooleanScorer.java:267–333 ↔ exec/bulk.rs:646–712,1852–1871

**Commits** · `3f34d6eed`, `dbb3e19d3`

- BooleanScorer.java L267 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L267`) · M19308, M19310

