# Term legs and MaxScore

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="maxscore-max-window-cap"></a>
## Max window cap

Both clip the inclusive shallow end by max minus one and window start plus 65536. Rust uses saturating addition and can take the entire terminal span when both limits equal NO_MORE_DOCS.

Constant time. The exceptional branch matters where no segment limit was provided, as it avoids traversing the unused ID space in increments.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:87–109 and bulk_scorer.rs:93–101, bulk_scorer/conjunction.rs:44–57

**Commits** · `476caf979`, `44f1daa17`

- bulk_scorer.rs L93 (`crates/lucene-search/src/bulk_scorer.rs#L93`) · M72409

<a id="maxscore-max-accumulator"></a>
## Max accumulator

Parallel documents and f64 scores are copied or compacted together. Rust can combine the first competitiveness check with widening, then narrow to a reusable f32 vector for collect_many and send the remaining suffix individually.

Linear in batch length with extra narrowing storage. Correct order depends on the collector reporting the consumed prefix.

**Compared paths** · DocAndScoreAccBuffer.java:44–76, MaxScoreBulkScorer.java:341–349,468–471 and bulk_scorer.rs:121–158

**Commits** · `7867edc49`, `bf7a187ff`, `dee585650`, `9654d22a9`

- bulk_scorer.rs L125 (`crates/lucene-search/src/bulk_scorer.rs#L125`) · M72410, M72411, M72412, M72413

<a id="maxscore-max-sum-bounds"></a>
## Max sum bounds

Both leave sums of at most two unchanged, otherwise inflate by twice the relative error using 2^-52. Subtract the remaining bound from the competitive minimum, reduce in float ULP steps until conservative, then compact survivors in order.

Linear pass over active hits only for a positive cutoff. Assumes nonnegative scores. At f32::MAX the next-up difference is infinite, so the Rust decrement can be more conservative than Java Math.ulp.

**Compared paths** · MathUtil.java:162–194, ScorerUtil.java:135–168 and bulk_scorer.rs:173–227

**Commits** · `7867edc49`, `7aa95ff72`, `9654d22a9`

- bulk_scorer.rs L173 (`crates/lucene-search/src/bulk_scorer.rs#L173`) · M72415, M72416, M72417, M72418, M72419

<a id="maxscore-max-leg-api"></a>
## Max leg api

BulkLeg couples cursor movement, score, shallow boundary, maximum and batch retrieval. Term implementations dispatch to the postings cursor and TermLeg directly. The exact batch default delegates, with the boxed scorer adapter selecting its exact variant where needed.

Constant forwarding overhead per call. Underlying advance and scoring costs depend on postings and two-phase verification.

**Compared paths** · Scorer.java:43–79,118–132, TermScorer.java:80–104,116–166 and bulk_scorer.rs:233–255,391–411,434–449,691–703, exec/bulk.rs:2527–2564

**Commits** · `a3e670e82`, `eadc7c786`, `ccb9ae7c5`

- bulk_scorer.rs L234 (`crates/lucene-search/src/bulk_scorer.rs#L234`) · M72420, M72421, M72422, M72423, M72424, M72425, M72426, M72427, M72446, M72448, M72449, M72450, M72454, M72455, M72456, M72466, M72467, M72468

<a id="maxscore-max-leg-extensions"></a>
## Max leg extensions

Optional hooks default to normal advance, no cached set, no norm sharing and regular scoring. Term legs can test a bit in the resident block and use a single decoded norm inverse when both BM25 legs identify the same norms.

Work saved per candidate depends on block encoding or shared norms. A cheap miss leaves the cursor behind. Callers still need to preserve monotonic progress.

**Compared paths** · ScorerUtil.java:177–215, TermScorer.java:96–105 and bulk_scorer.rs:256–281,397–399,412–432, bulk_scorer/conjunction.rs:134–245

**Commits** · `7aa95ff72`, `e33fb6064`, `9f5c469df`

- bulk_scorer.rs L260 (`crates/lucene-search/src/bulk_scorer.rs#L260`) · M72428, M72429, M72430, M72431, M72432, M72447, M72451, M72452, M72453

<a id="maxscore-max-leg-state"></a>
## Max leg state

The cached document, cost and maximum for the current window occupy fixed fields per leg. Rust uses the term's own slots or a scorer wrapper. The document last observed by the queue can be updated separately from the cursor.

O(width) metadata. Correctness depends on refreshing cached documents after advances and draining blocks.

**Compared paths** · DisiWrapper.java:32–49,58–80 and bulk_scorer.rs:287–295,339–359, exec/bulk.rs:2504–2525,2576–2592

**Commits** · `eadc7c786`

- bulk_scorer.rs L289 (`crates/lucene-search/src/bulk_scorer.rs#L289`) · M72433, M72434, M72435, M72436, M72437, M72440, M72441, M72442, M72443, M72444

<a id="maxscore-max-mask-offset"></a>
## Max mask offset

Java OffsetBits preserves maxDoc as the logical length and subtracts the offset on get. Rust passes base plus a slice, tests one relative bit and can assemble a live word from two words with zero padding. This caller aligns the base to 64.

Constant time per bit or word. Clipping the upper bound to the aligned buffer may give a shorter first window.

**Compared paths** · MaxScoreBulkScorer.java:245–253,370–396 and bulk_scorer.rs:69–80,329–337,2489–2497,2516–2524

**Commits** · `ed0f96664`, `332ffa68d`

- MaxScoreBulkScorer.java L376 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L376`) · M20693, M20694, M20695, M20696
- bulk_scorer.rs L69 (`crates/lucene-search/src/bulk_scorer.rs#L69`) · M72408, M72439

<a id="maxscore-max-mask-batches"></a>
## Max mask batches

The default masked batch stably compacts paired docs and scores, retrying when the mask rejects an entire batch. Concrete term legs try binary masked blocks, a unit-frequency specialization or an acceptance predicate before scoring. Java passes Bits into nextDocsAndScores.

Batch storage follows returned postings. Costs depend on scorer implementation, mask selectivity, deleted docs and whether a binary block qualifies.

**Compared paths** · MaxScoreBulkScorer.java:299–316, TermScorer.java:134–166 and bulk_scorer.rs:301–326,360–388, exec/bulk.rs:2546–2592

**Commits** · `332ffa68d`, `1d63ce32b`, `875e0df3f`

- bulk_scorer.rs L301 (`crates/lucene-search/src/bulk_scorer.rs#L301`) · M72438, M72445

<a id="maxscore-max-term-setup"></a>
## Max term setup

BM25 distinguishes a segment-frequency bound from the Float.MAX_VALUE fallback for windows. Binary docs-only impacts use frequency and norm one. Other similarities keep a separate scorer and scratch. Plain filters score zero, explicit constant clauses set a dedicated batching flag.

Each leg reserves frequency and inverse-norm buffers of BLOCK_SIZE plus one. The tighter bound requires valid frequency statistics and matching norm semantics.

**Compared paths** · TermScorer.java:46–78, MaxScoreCache.java:45–51, ConstantScoreScorer.java:98–107,143–152 and bulk_scorer.rs:574–688,964–971

**Commits** · `7867edc49`, `a3e670e82`, `bf7a187ff`, `65887edd6`, `ccb9ae7c5`

- MaxScoreCache.java L45 (`java/core/src/java/org/apache/lucene/search/MaxScoreCache.java#L45`) · M20703
- bulk_scorer.rs L574 (`crates/lucene-search/src/bulk_scorer.rs#L574`) · M72461, M72462, M72463, M72464, M72465, M72483, M72484

<a id="maxscore-max-impact-values"></a>
## Max impact values

Java uses reusable float scratch and a bulk scorer for impact pairs. Rust computes BM25 bounds through the inverse-norm table or unnormed helper and folds general similarity scores over impacts. Missing norms become one for general scorers. A NaN global similarity bound becomes infinity.

Linear in impact count per fresh bound. Depends on nonnegative monotone scores and scalar versus bulk similarity agreement. A constant returns the stored value.

**Compared paths** · MaxScoreCache.java:45–51,74–89, TermScorer.java:96–105 and bulk_scorer.rs:526–567,720–728,1042–1050

**Commits** · `65887edd6`, `1b50f2d87`, `ccb9ae7c5`

- MaxScoreCache.java L74 (`java/core/src/java/org/apache/lucene/search/MaxScoreCache.java#L74`) · M20706
- bulk_scorer.rs L526 (`crates/lucene-search/src/bulk_scorer.rs#L526`) · M72457, M72458, M72459, M72460, M72470, M72490

<a id="maxscore-max-impact-levels"></a>
## Max impact levels

Shallow advance selects the level-zero end. Both seek the first covering level and cache bounds by its last doc. Rust reserves level zero and three higher slots, can fold encoded BM25 impacts directly and uses global fallback for an uncovered range. Constants need no shallow block lookup.

Binary term postings expose at most two levels here and SimpleText caps levels at four. Java grows its arrays. The inline Rust limit depends on the postings implementations.

**Compared paths** · MaxScoreCache.java:59–72,96–134 and bulk_scorer.rs:710–715,733–860,1004–1006, bulk_scorer/postings.rs:137–148, simpletext/skip.rs:38

**Commits** · `7867edc49`, `ac04e49f8`, `4e24fe93c`, `65887edd6`

- MaxScoreCache.java L59 (`java/core/src/java/org/apache/lucene/search/MaxScoreCache.java#L59`) · M20704, M20705, M20707, M20708, M20709, M20710
- bulk_scorer.rs L710 (`crates/lucene-search/src/bulk_scorer.rs#L710`) · M72469, M72471, M72472, M72473, M72474, M72487

<a id="maxscore-max-impact-skip"></a>
## Max impact skip

Increasing the competitive threshold invalidates the current end. Both skip to one past the last level whose bound is strictly below that threshold. Rust also checks a global bound before shallow traversal and bypasses ensure_competitive when no bar exists.

Time follows visited impact spans and levels. Equality is retained. The early global check reads max_score_global, distinct from global_max for ordinary scored terms.

**Compared paths** · MaxScoreCache.java:137–158, ImpactsDISI.java:56–108 and bulk_scorer.rs:867–925,1009–1021

**Commits** · `7867edc49`, `ccb9ae7c5`, `7aa95ff72`

- MaxScoreCache.java L137 (`java/core/src/java/org/apache/lucene/search/MaxScoreCache.java#L137`) · M20711, M20712
- bulk_scorer.rs L867 (`crates/lucene-search/src/bulk_scorer.rs#L867`) · M72476, M72477, M72478, M72488

<a id="maxscore-max-impact-move"></a>
## Max impact move

The tree uses plain cursor movement before the minimum becomes positive. Within a competitive span next_doc stays direct. Crossing a span switches to an impact-based target before advancing postings.

Constant routing overhead. Benefit depends on how many entire blocks can be ruled out.

**Compared paths** · ImpactsDISI.java:110–122, TermScorer.java:126–131 and bulk_scorer.rs:930–961

**Commits** · `a3e670e82`, `fdcbd8d08`

- bulk_scorer.rs L930 (`crates/lucene-search/src/bulk_scorer.rs#L930`) · M72479, M72480, M72481, M72482

<a id="maxscore-max-filter-load"></a>
## Max filter load

Run ends delegate to postings. Plain binary filter terms can advance to min and fill words relative to min rounded down to a multiple of 64. Scoring, explicit constant and other codec legs decline the hook.

Scratch belongs to the caller. Other representations need iterator fallback and competitive or two-phase behavior as applicable.

**Compared paths** · DocIdSetIterator.java:186–210, ConstantScoreScorer.java:59–70 and bulk_scorer.rs:974–1001

**Commits** · `011c784eb`, `ccb9ae7c5`

- bulk_scorer.rs L974 (`crates/lucene-search/src/bulk_scorer.rs#L974`) · M72485, M72486

<a id="maxscore-max-term-batch"></a>
## Max term batch

Read a bounded postings batch and repeat after an entirely deleted or rejected block. Rust optionally narrows docs and frequencies by a predicate in the same pass. The unscored variant normally retains live IDs and supplies zero scores, with explicit constants handled separately.

Work follows postings visited plus accepted docs scored. No deletions and no additional predicate allow the compaction pass to be skipped.

**Compared paths** · TermScorer.java:134–166 and bulk_scorer.rs:1056–1110,1144–1198

**Commits** · `bc63fc6ad`, `483c969ce`, `fa28d6987`, `ccb9ae7c5`

- bulk_scorer.rs L1056 (`crates/lucene-search/src/bulk_scorer.rs#L1056`) · M72491, M72492, M72493, M72495, M72496

<a id="maxscore-max-constant-batch"></a>
## Max constant batch

The term-backed constant helper steps the iterator to at most 64 live documents per batch and fills their constant scores. Java 10.6.1 calls intoArray with a 4096-entry buffer then masks deletions. Empty rejected batches are consumed until progress or exhaustion.

Both bound temporary storage. Distinguish this explicit constant leg from the plain filter and other generic scorers. Batch boundaries can affect when collectors observe thresholds.

**Compared paths** · ConstantScoreScorer.java:175–199 and bulk_scorer.rs:1116–1137, exec/build.rs:741–755,846–851

**Commits** · `ccb9ae7c5`

- bulk_scorer.rs L1116 (`crates/lucene-search/src/bulk_scorer.rs#L1116`) · M72494

<a id="maxscore-max-score-batch"></a>
## Max score batch

Both gather norms and run the similarity over the batch. Rust dispatches between raw norm values for general scorers, a constant fill, a unit-frequency table when available, and BM25 over gathered norm inverses.

Linear in batch size. Actual vectorization and equivalence of custom scalar and bulk scoring require separate checks.

**Compared paths** · TermScorer.java:155–167 and bulk_scorer.rs:1202–1239, similarity.rs:254–286

**Commits** · `7867edc49`, `65887edd6`, `875e0df3f`

- bulk_scorer.rs L1202 (`crates/lucene-search/src/bulk_scorer.rs#L1202`) · M72497

<a id="maxscore-max-candidate-join"></a>
## Max candidate join

Ordered candidates are intersected with required clauses or retained with any matching optional contribution. Rust can test exact membership before advance and restores the cursor to at least the final input target after cheap misses.

One pass per consulted clause over surviving candidates plus cursor advances. The required path compacts in place and retains the original final target.

**Compared paths** · ScorerUtil.java:177–215 and bulk_scorer.rs:1252–1305

**Commits** · `7867edc49`, `7aa95ff72`, `eb203eb0e`

- bulk_scorer.rs L1252 (`crates/lucene-search/src/bulk_scorer.rs#L1252`) · M72498, M72499

<a id="maxscore-max-filter-term"></a>
## Max filter term

For one scoring term and one-phase non-term filters, the exhaustive Rust branch obtains membership from cached bits, contains or an advancing filter before scoring. Java orders conjunction iterators by cost. Rust reuses the term's paired output batch.

Batch work follows the term stream and accepted hits. TopScores with a single MUST takes a separate branch. Distinguish the two-phase path and pure term conjunctions.

**Compared paths** · BooleanScorerSupplier.java:428–439, ConjunctionBulkScorer.java:44–57,131–171 and bulk_scorer.rs:1374–1436, exec/bulk.rs:1967–2048

**Commits** · `bc63fc6ad`, `7aa95ff72`, `ccb9ae7c5`

- bulk_scorer.rs L1374 (`crates/lucene-search/src/bulk_scorer.rs#L1374`) · M72502

<a id="maxscore-max-required-bits"></a>
## Max required bits

For exhaustive scoring with a cached constant bitset as the required side and one optional term, enumerate set bits in order, check live docs, and add the optional term's score in f32 only at equality. Return the first required bit beyond the range.

Cost follows words scanned, required hits and optional advances. TopScores uses a separate scorer preserving the threshold transition.

**Compared paths** · ReqOptSumScorer.java:49–78,242–258 and bulk_scorer.rs:1581–1629, exec/bulk.rs:2101–2146

**Commits** · `7aa95ff72`, `ccb9ae7c5`

- bulk_scorer.rs L1581 (`crates/lucene-search/src/bulk_scorer.rs#L1581`) · M72504

<a id="maxscore-max-vote-cost"></a>
## Max vote cost

For minimum m, sum the cheapest n minus m plus one costs. Java streams into a bounded max queue. Rust can partition a disposable slice at the selected rank and saturating-sum its prefix. The iterator adapter first collects the costs. The stored m is read back as usize.

Selection avoids fully sorting the slice. The adapter holds O(n) temporary values where Java keeps O(n minus m plus one). Degenerate counts clamp to the valid slice.

**Compared paths** · ScorerUtil.java:38–61 and bulk_scorer.rs:1671–1703, exec/bulk.rs:216–219

**Commits** · `72afa2036`, `774c47c43`

- bulk_scorer.rs L1671 (`crates/lucene-search/src/bulk_scorer.rs#L1671`) · M72505, M72506, M72507

<a id="maxscore-max-vote-split"></a>
## Max vote split

Rust sorts by cost once, keeping n minus m plus one cheap leads and an expensive-first tail of m minus one. At least one lead must match. Tail cost divided by four exceeding lead cost enables sparse enumeration before a competitive minimum exists.

O(n log n) setup and O(n) indices. Java TopScores uses WAND for m greater than one, while exhaustive disjunctions may use BooleanScorer.

**Compared paths** · BooleanScorer.java:94–119, BooleanScorerSupplier.java:297–327, WANDScorer.java:155–255 and bulk_scorer.rs:1721–1737,1892–1935, exec/bulk.rs:1872–1882

**Commits** · `bc63fc6ad`, `0551e5061`

- bulk_scorer.rs L1721 (`crates/lucene-search/src/bulk_scorer.rs#L1721`) · M72509

<a id="maxscore-max-vote-window"></a>
## Max vote window

When a threshold exists at window entry, compute lead and tail maxima and reverse suffix sums. Accumulate lead matches into 4096 slots. For each candidate stop when remaining votes or score cannot suffice. A threshold first published mid-window does not activate missing bounds.

O(width plus visited lead postings plus candidate-tail probes) per active window, with bounded slot storage. Threshold timing and score addition order differ from dynamic WAND.

**Compared paths** · WANDScorer.java:328–380,436–535, BooleanScorer.java:226–264 and bulk_scorer.rs:1744–1888

**Commits** · `0551e5061`

- bulk_scorer.rs L1744 (`crates/lucene-search/src/bulk_scorer.rs#L1744`) · M72510

<a id="maxscore-max-dismax-window"></a>
## Max dismax window

The term-only variant tracks document presence, maximum f32 score and f64 remainder over 4096 slots, replays in order and clears touched entries. A zero tie allows the previous published threshold to reach children. Java uses the child-bulk queue for zero-tie TopScores.

The term loop visits the leg array to locate and fill each window. Mixed child bulk scoring is a different route. Extreme boost ranges may make summation order relevant.

**Compared paths** · DisjunctionMaxQuery.java:161–171, DisjunctionMaxBulkScorer.java:74–116, DisjunctionMaxScorer.java:59–73 and bulk_scorer.rs:2032–2123, exec/bulk.rs:1574–1595,1686–1709

**Commits** · `eadc7c786`, `ccb9ae7c5`

- bulk_scorer.rs L2032 (`crates/lucene-search/src/bulk_scorer.rs#L2032`) · M72512, M72513

<a id="maxscore-max-state"></a>
## Max state

Whole-segment scoring short-circuits zero legs. State captures current docs, initializes all legs essential, allocates index and prefix-sum scratch, obtains a score buffer and optionally records maxDoc. Java stores summed cost at construction. Rust Bulk computes the saturating sum when requested.

O(width) state plus fixed inner-window buffers. Unknown segment length uses the terminal sentinel. Cost access takes a pass over the Rust legs.

**Compared paths** · MaxScoreBulkScorer.java:57–88,570–573 and bulk_scorer.rs:2171–2219, exec/bulk.rs:193–220

**Commits** · `7867edc49`, `a3e670e82`, `dbb3e19d3`

- MaxScoreBulkScorer.java L570 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L570`) · M20702
- bulk_scorer.rs L2171 (`crates/lucene-search/src/bulk_scorer.rs#L2171`) · M72514, M72515, M72516

<a id="maxscore-max-mask-plan"></a>
## Max mask plan

Both use a filter mask for at least 4096 docs when the minimum leg cost covers the filter or more than four legs together cover it. Rust can additionally enable a cached point-range mask only until a positive minimum appears. The flag also controls preparation of term tables.

Heuristic based on estimated costs. The range extension depends on the stored representation, summed optional cost and query shape.

**Compared paths** · MaxScoreBulkScorer.java:73–87 and bulk_scorer.rs:2221–2259, exec/bulk.rs:1892–1943

**Commits** · `875e0df3f`, `1d63ce32b`, `6ca522043`

- bulk_scorer.rs L2221 (`crates/lucene-search/src/bulk_scorer.rs#L2221`) · M72517, M72518, M72519

<a id="maxscore-max-outer-loop"></a>
## Max outer loop

With pruning, advance the required filter first, shrink the window until stable, partition by maximum over cost and skip windows without essentials. Move essential cursors, process inner windows and repartition as the competitive minimum rises. Rust bypasses bounds and partitions for exhaustive collectors.

Threshold mode pays per-window scans and stable sorting. Rust precomputes ratio keys. Exhaustive dispatch has different scheduling from Java BooleanScorer.

**Compared paths** · MaxScoreBulkScorer.java:99–178,474–551, BooleanScorerSupplier.java:304–327 and bulk_scorer.rs:2265–2380,2697–2752

**Commits** · `a3e670e82`, `ed0f96664`, `332ffa68d`, `7aa95ff72`

- MaxScoreBulkScorer.java L99 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L99`) · M20684
- bulk_scorer.rs L2265 (`crates/lucene-search/src/bulk_scorer.rs#L2265`) · M72521

<a id="maxscore-max-resume"></a>
## Max resume

Both return exhaustion when the requested end reaches the segment limit. Any lagging leg forces the range end as the conservative next candidate, otherwise the least current document is returned.

O(width) worst case, with early return for lagging legs. The result need not match a required filter.

**Compared paths** · MaxScoreBulkScorer.java:554–568 and bulk_scorer.rs:2383–2395

**Commits** · `a3e670e82`, `dbb3e19d3`

- MaxScoreBulkScorer.java L554 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L554`) · M20701
- bulk_scorer.rs L2383 (`crates/lucene-search/src/bulk_scorer.rs#L2383`) · M72522

<a id="maxscore-max-filter-leap"></a>
## Max filter leap

Bring the exact essential head up to the filter approximation, then choose a mask or leapfrog over at most 4096 IDs. At equal documents confirm live status and two-phase filter once, advance every tied head and sum matching scores in f64.

Time follows synchronization advances, heap repairs and tied postings. Filter and essential cursors have distinct approximation and exact contracts.

**Compared paths** · MaxScoreBulkScorer.java:199–226,256–291 and bulk_scorer.rs:2400–2466

**Commits** · `a3e670e82`, `7ed0c881e`, `1d63ce32b`

- MaxScoreBulkScorer.java L199 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L199`) · M20686, M20688
- bulk_scorer.rs L2400 (`crates/lucene-search/src/bulk_scorer.rs#L2400`) · M72523

<a id="maxscore-max-filter-bits"></a>
## Max filter bits

Load filter matches into offset bits by a specialized fill or exact loop, then mask live documents. Rust computes visibility by popcount, requests masked batches at up to three quarters visible and otherwise checks bits while accumulating contiguous scored batches. Java passes OffsetBits to each scoring call.

Fixed mask and score window plus batch state. Scorer-specific masking and the aligned buffer boundary determine how many docs are processed before rejection.

**Compared paths** · MaxScoreBulkScorer.java:228–254,299–316 and bulk_scorer.rs:2473–2577

**Commits** · `66e3af80c`, `332ffa68d`, `875e0df3f`

- MaxScoreBulkScorer.java L228 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L228`) · M20687
- bulk_scorer.rs L2473 (`crates/lucene-search/src/bulk_scorer.rs#L2473`) · M72524

<a id="maxscore-max-heap"></a>
## Max heap

Heap slots index cached docs. The root and lesser of its two children yield the first two docs. Rust uses index as a secondary key, builds bottom-up, and repairs only the moving root. Java inserts scorers after partition and compares doc IDs.

O(width) heapify, O(log width) repair and O(1) top-two access. Equal-doc iteration order can differ.

**Compared paths** · MaxScoreBulkScorer.java:519–522, DisiPriorityQueueN.java:49–69,172–182,202–224 and bulk_scorer.rs:2581–2636

**Commits** · `7ed0c881e`

- bulk_scorer.rs L2581 (`crates/lucene-search/src/bulk_scorer.rs#L2581`) · M72525, M72526, M72527, M72528, M72529, M72530

<a id="maxscore-max-window-bounds"></a>
## Max window bounds

Essential scorers at least as costly as the filter supply inclusive shallow boundaries converted to exclusive ends. With multiple potential leads, target 32 candidates per clause per window by doubling the floor up to 4096 or resetting it. Clear bounds for absent legs and query all others through end minus one.

O(width) plus shallow decoding and impact lookups per pass. Larger floors amortize work but can loosen bounds.

**Compared paths** · MaxScoreBulkScorer.java:398–445 and bulk_scorer.rs:2642–2695

**Commits** · `7867edc49`, `eadc7c786`, `ccb9ae7c5`

- MaxScoreBulkScorer.java L398 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L398`) · M20697, M20698
- bulk_scorer.rs L2642 (`crates/lucene-search/src/bulk_scorer.rs#L2642`) · M72531, M72532

<a id="maxscore-max-single"></a>
## Max single

If there is one essential or the second doc lies at least 2048 IDs later, stream the first directly up to the next leg or outer bound. Rust requests exact batches and may combine the first competitive filter with the copy, preserving the original candidate count.

Avoids bitset staging for isolated streams. Re-reading the collector between batches makes concrete batch sizes relevant.

**Compared paths** · MaxScoreBulkScorer.java:180–197,337–353 and bulk_scorer.rs:2754–2811

**Commits** · `7867edc49`, `dee585650`, `2ae134e63`, `ccb9ae7c5`

- MaxScoreBulkScorer.java L180 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L180`) · M20685, M20691
- bulk_scorer.rs L2754 (`crates/lucene-search/src/bulk_scorer.rs#L2754`) · M72534, M72535

<a id="maxscore-max-multiple"></a>
## Max multiple

Drain each essential head through the clipped 4096-ID inner window, mark relative slots, accumulate f32 contributions in f64 and repair the heap once per drained leg. Rust begins each pooled window with a dirty-state check.

Work follows matching postings and active-leg repairs. Membership bits preserve hits whose score is zero.

**Compared paths** · MaxScoreBulkScorer.java:299–317,355–368 and bulk_scorer.rs:2813–2847, bulk_scorer/window.rs:79–92

**Commits** · `7867edc49`, `6c63b4782`, `7ed0c881e`

- MaxScoreBulkScorer.java L299 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L299`) · M20689, M20692
- bulk_scorer.rs L2813 (`crates/lucene-search/src/bulk_scorer.rs#L2813`) · M72536

<a id="maxscore-max-flush"></a>
## Max flush

Replay marked slots in order, resetting touched scores. With no deferred scorers Rust sends final scores directly, staging sparse hits in a reused vector or expanding four words per group once at least 1024 matches exist. Otherwise it retains doubles for deferred additions.

Fixed window storage and ordered replay. Java stages all matches in its double accumulator.

**Compared paths** · MaxScoreBulkScorer.java:320–335,468–471 and bulk_scorer.rs:2851–2881, bulk_scorer/window.rs:97–172

**Commits** · `6c63b4782`, `1fe7f5923`

- MaxScoreBulkScorer.java L320 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L320`) · M20690
- bulk_scorer.rs L2851 (`crates/lucene-search/src/bulk_scorer.rs#L2851`) · M72537

<a id="maxscore-max-deferred"></a>
## Max deferred

Count incoming candidates before filtering, process nonessentials in reverse order, filter by prefix score bounds and apply required or optional clauses. Refresh cached docs, collect survivors and read the new minimum. The fused first test is skipped only when already applied.

Work follows the surviving batch at each deferred clause. A late threshold increase changes future batches.

**Compared paths** · MaxScoreBulkScorer.java:447–472 and bulk_scorer.rs:2883–2925

**Commits** · `7867edc49`, `dee585650`

- MaxScoreBulkScorer.java L447 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L447`) · M20699
- bulk_scorer.rs L2883 (`crates/lucene-search/src/bulk_scorer.rs#L2883`) · M72538, M72539

<a id="maxscore-max-required-test-counter"></a>
## Max required test counter

Rust test-only instrumentation increments a thread-local hit counter after collection and returns the old value while resetting it to zero.

Constant overhead in instrumented code. No Java runtime counterpart was needed. Static review only.

**Compared paths** · ReqOptSumScorer.java:242–258 and bulk_scorer.rs:1622–1624,2928–2944

**Commits** · `7aa95ff72`, `ccb9ae7c5`

- bulk_scorer.rs L2937 (`crates/lucene-search/src/bulk_scorer.rs#L2937`) · M72540, M72541

<a id="maxscore-max-compact-tests"></a>
## Max compact tests

One test checks equality retained at the cutoff, preserved pairing and order, empty and fully rejected cases. The second compares fused copy with separate compaction at four cutoffs and three prior buffer lengths.

Static test reading only. The reference uses local compaction, so shared implementation errors require other evidence.

**Compared paths** · ScorerUtil.java:155–168 and bulk_scorer.rs:2946–2992

**Commits** · `7aa95ff72`, `dee585650`

- bulk_scorer.rs L2954 (`crates/lucene-search/src/bulk_scorer.rs#L2954`) · M72542, M72543

<a id="maxscore-max-vote-test"></a>
## Max vote test

The test compares selected cost sums with a sorted prefix across lengths through 4096, checks zero work when no selection is needed, bounds comparison counts otherwise and checks a saturating extreme.

Static test reading only. The listed deterministic sequences do not prove a bound for every input.

**Compared paths** · ScorerUtil.java:38–61 and bulk_scorer.rs:2995–3016

**Commits** · `774c47c43`

- bulk_scorer.rs L2997 (`crates/lucene-search/src/bulk_scorer.rs#L2997`) · M72544

