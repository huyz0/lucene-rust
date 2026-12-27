# Disjunction, WAND and dismax

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="disjunction-or-state"></a>
## Or state

Both initialize doc to −1, record cursor cost, and use match cost zero for exact iterators. Java retains iterator, approximation and scorer references. Rust uses one boxed scorer plus cached attributes.

Constant wrapper work and space per scorer. Java weight and impact specializations are represented elsewhere.

**Compared paths** · DisiWrapper.java:54–80 and exec/disjunction.rs:27–42

**Commits** · `a3e670e82`

- DisiWrapper.java L54 (`java/core/src/java/org/apache/lucene/search/DisiWrapper.java#L54`) · M19626, M19627
- disjunction.rs L27 (`crates/lucene-search/src/exec/disjunction.rs#L27`) · M74527

<a id="disjunction-or-queue-api"></a>
## Or queue api

Java dispatches at width two. Rust uses a heap for WAND and scans ordinary disjunctions of at most eight clauses. Heap root and size are constant time. Rust reads a borrowed index slice, scanning for a small linear minimum.

Java exposes top2 and clear. The Rust generic scorer queue does not need a corresponding public operation for every Java API. Arrays use O(width) storage.

**Compared paths** · DisiPriorityQueue.java:32–74, DisiPriorityQueueN.java:39–69,185–188,227–229 and exec/disjunction.rs:66–120

**Commits** · `a3e670e82`, `eadc7c786`

- DisiPriorityQueue.java L32 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueue.java#L32`) · M19586, M19587, M19588, M19589, M19596
- DisiPriorityQueueN.java L39 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueueN.java#L39`) · M19610, M19611, M19612, M19613, M19622, M19625
- disjunction.rs L66 (`crates/lucene-search/src/exec/disjunction.rs#L66`) · M74528, M74530, M74531, M74532, M74533, M74534, M74535

<a id="disjunction-or-pair-queue"></a>
## Or pair queue

At most two lead iterators, strict smaller-doc swaps, tied second then first for the top list. Rust can return a fixed pair with a missing sentinel without allocation. Java stores references and exposes pop and clear on the two slots.

Constant work. Pair shortcut excludes any nonleading member. Dynamic queue removal lives in the generic Rust heap.

**Compared paths** · DisiPriorityQueue2.java:28–109 and exec/disi_approx.rs:91–109,147–153,258–268

**Commits** · `b1446c567`, `0bd17818a`

- DisiPriorityQueue2.java L28 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueue2.java#L28`) · M19597, M19598, M19599, M19600, M19601, M19602, M19603, M19604, M19605, M19606
- disi_approx.rs L258 (`crates/lucene-search/src/exec/disi_approx.rs#L258`) · M74506

<a id="disjunction-or-heap-build"></a>
## Or heap build

Both use zero-based children 2i+1 and 2i+2 and bulk heapify N leads from the last parent toward the root. Select the left child on ties and move only for a strictly smaller doc. The pair case adds one at a time.

O(N) heap construction after the cost sort. Java guards oversized bulk additions. Rust sizes its internal lead vector during setup.

**Compared paths** · DisiPriorityQueue.java:56–60, DisiPriorityQueueN.java:24–34,118–159 and exec/disi_approx.rs:118–140,334–336

**Commits** · `b1446c567`

- DisiPriorityQueue.java L56 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueue.java#L56`) · M19592
- DisiPriorityQueueN.java L24 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueueN.java#L24`) · M19607, M19608, M19609, M19618
- disi_approx.rs L118 (`crates/lucene-search/src/exec/disi_approx.rs#L118`) · M74498, M74510

<a id="disjunction-or-heap-maintain"></a>
## Or heap maintain

Heap additions compare parents. Pop moves the last item to the root and repairs downward, replacement overwrites the top. Strict less-than comparisons preserve tied heads. Rust stores indices where Java stores wrapper references.

O(log N) repair and O(N) capacity. Rust linear mode only pushes, scans and updates. Empty and nonempty preconditions differ by operation.

**Compared paths** · DisiPriorityQueueN.java:109–116,162–182,190–224 and exec/disjunction.rs:122–189, exec/disi_approx.rs:142–182

**Commits** · `a3e670e82`, `b1446c567`

- DisiPriorityQueue.java L53 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueue.java#L53`) · M19591, M19593, M19594, M19595
- DisiPriorityQueueN.java L108 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueueN.java#L108`) · M19617, M19619, M19620, M19621, M19623, M19624
- disi_approx.rs L142 (`crates/lucene-search/src/exec/disi_approx.rs#L142`) · M74499, M74500
- disjunction.rs L122 (`crates/lucene-search/src/exec/disjunction.rs#L122`) · M74536, M74537, M74538, M74539, M74540

<a id="disjunction-or-tied-heads"></a>
## Or tied heads

Nonmatching parents prune their descendants. Java prepends during depth-first descent. Rust DisiApprox appends matching heap indices then reverses and prepends matching nonleaders. The generic scorer uses breadth-first scratch or small member-order scans.

Heap traversal proportional to tied members, O(log N) recursion for depth-first. The observed extended.rs:1530 and extended/fusion.rs:33,294 callers pass maximum lead cost. Equality of every possible floating fold is unproven.

**Compared paths** · DisiPriorityQueueN.java:72–106, DisjunctionDISIApproximation.java:197–218, exec/disi_approx.rs:272–331 and exec/disjunction.rs:192–221

**Commits** · `b1446c567`, `a3e670e82`

- DisiPriorityQueue.java L50 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueue.java#L50`) · M19590
- DisiPriorityQueueN.java L71 (`java/core/src/java/org/apache/lucene/search/DisiPriorityQueueN.java#L71`) · M19614, M19615, M19616
- DisjunctionDISIApproximation.java L197 (`java/core/src/java/org/apache/lucene/search/DisjunctionDISIApproximation.java#L197`) · M19635, M19636
- disi_approx.rs L272 (`crates/lucene-search/src/exec/disi_approx.rs#L272`) · M74507, M74508, M74509
- disjunction.rs L192 (`crates/lucene-search/src/exec/disjunction.rs#L192`) · M74541

<a id="disjunction-or-approximation"></a>
## Or approximation

Boxed scorer adapters provide doc, next, advance and cost. Both stably split descending costs around a 1.5× lead-cost budget. If the heap alone leads, step all equal heads, else advance past the minimum. Rust can rebuild from externally moved cursors in O(N).

After O(N log N) setup, advance visits all nonleaders and repairs each lagging lead in logarithmic time. This helper and the generic sum scorer have separate queues.

**Compared paths** · DisjunctionDISIApproximation.java:39–150, exec/disi_approx.rs:13–32,53–115,184–250

**Commits** · `b1446c567`, `bea7bd0ba`

- DisjunctionDISIApproximation.java L39 (`java/core/src/java/org/apache/lucene/search/DisjunctionDISIApproximation.java#L39`) · M19628, M19630, M19631, M19632
- disi_approx.rs L14 (`crates/lucene-search/src/exec/disi_approx.rs#L14`) · M74489, M74490, M74491, M74492, M74493, M74494, M74495, M74496, M74501, M74502, M74503, M74504, M74505

<a id="disjunction-or-window-base"></a>
## Or window base

Java bulk-loads relative bits in a window bounded by output length and 4096 docs. Rust reads at most 4096 docs of ID space with per-child batches, then drains trailing set bits in order. Live masking occurs on drain. It retains the first unconsumed bit or resumes at the minimum child.

Up to 64 union words, extra child buffers and optional score arrays. Check changing bounds during a partially consumed window separately.

**Compared paths** · DisjunctionDISIApproximation.java:152–194 and exec/disjunction.rs:282–300,444–500,524–558,566–575

**Commits** · `fa28d6987`, `cea55bc79`

- DisjunctionDISIApproximation.java L152 (`java/core/src/java/org/apache/lucene/search/DisjunctionDISIApproximation.java#L152`) · M19633, M19634
- disjunction.rs L282 (`crates/lucene-search/src/exec/disjunction.rs#L282`) · M74542, M74550, M74551, M74553, M74555

<a id="disjunction-or-window-gates"></a>
## Or window gates

The unscored preference requires summed cost at least 65536, linear queue, no two-phase checks and no propagator. Scored windows require a simple sum of at most four exact children. Each output combines only marked child scores in double precision.

Up to four arrays of 4096 floats plus bitsets. Preference is a dispatch hint. Calling the unscored batch method directly does not apply the cost threshold.

**Compared paths** · DisjunctionDISIApproximation.java:170–194, DisjunctionSumScorer.java:39–47 and exec/disjunction.rs:504–515,562–564,833–900

**Commits** · `fa28d6987`, `cea55bc79`

- disjunction.rs L504 (`crates/lucene-search/src/exec/disjunction.rs#L504`) · M74552, M74554, M74568, M74569, M74570

<a id="disjunction-or-iterator"></a>
## Or iterator

Java exposes an exact adapter and optional approximation. Rust exposes a two-phase flag, current doc and stored summed cost. Stepping advances all children tied at the current doc once, then chooses the minimum or reads the active window.

Rust scans up to eight members or repairs a heap for each tied member. See S22 for the generic lead-cost dispatch distinction.

**Compared paths** · DisjunctionScorer.java:65–77,169–172, DisjunctionDISIApproximation.java:120–150 and exec/disjunction.rs:595–684

**Commits** · `a3e670e82`, `eadc7c786`

- DisjunctionScorer.java L65 (`java/core/src/java/org/apache/lucene/search/DisjunctionScorer.java#L65`) · M19697, M19698, M19705
- disjunction.rs L595 (`crates/lucene-search/src/exec/disjunction.rs#L595`) · M74557, M74558, M74560, M74561

<a id="disjunction-or-verification"></a>
## Or verification

Both separate verified from pending approximations. An exact matching child can satisfy the disjunction immediately. Otherwise verification starts at low match cost. Scoring completes pending checks. Java also asserts positioned matches and exposes matched children.

Per-candidate state is linear in clause count. Distinguish early acceptance from testing every approximation. Java child enumeration is an additional API.

**Compared paths** · DisjunctionScorer.java:87–180,190–197 and exec/disjunction.rs:578–591,687–720

**Commits** · `a3e670e82`

- DisjunctionScorer.java L87 (`java/core/src/java/org/apache/lucene/search/DisjunctionScorer.java#L87`) · M19699, M19700, M19701, M19702, M19703, M19704, M19706, M19709
- disjunction.rs L578 (`crates/lucene-search/src/exec/disjunction.rs#L578`) · M74556, M74562, M74563

<a id="disjunction-or-scoring"></a>
## Or scoring

Java dispatches to a sum or maximum plus a tie-weighted remainder. Rust branches by Combine, accumulates in double, then narrows once. Exact small sums can bypass construction of the verified list.

Work follows contributing clauses or a bounded scan. Input order, heap order and tied verification can differ. No bitwise guarantee for extreme boosts.

**Compared paths** · DisjunctionScorer.java:182–188, DisjunctionSumScorer.java:33–47, DisjunctionMaxScorer.java:59–73 and exec/disjunction.rs:722–766

**Commits** · `a3e670e82`, `66e3af80c`

- DisjunctionScorer.java L182 (`java/core/src/java/org/apache/lucene/search/DisjunctionScorer.java#L182`) · M19707, M19708
- DisjunctionSumScorer.java L33 (`java/core/src/java/org/apache/lucene/search/DisjunctionSumScorer.java#L33`) · M19710, M19711
- DisjunctionMaxScorer.java L59 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxScorer.java#L59`) · M19689
- disjunction.rs L722 (`crates/lucene-search/src/exec/disjunction.rs#L722`) · M74564

<a id="disjunction-or-run-end"></a>
## Or run end

A conservative one-document run can be extended by matching children. Java restricts inspection to tied heap leaders. Rust scans matching members and returns one document during window replay.

Run discovery trades O(width) inspection against longer reported runs. It describes the approximation, not every confirmed two-phase match.

**Compared paths** · DisjunctionDISIApproximation.java:220–233, exec/disjunction.rs:817–828 and exec/term_dismax.rs:175–183

**Commits** · `a3e670e82`, `bc63fc6ad`, `fa28d6987`

- DisjunctionDISIApproximation.java L220 (`java/core/src/java/org/apache/lucene/search/DisjunctionDISIApproximation.java#L220`) · M19637
- disjunction.rs L817 (`crates/lucene-search/src/exec/disjunction.rs#L817`) · M74567
- term_dismax.rs L175 (`crates/lucene-search/src/exec/term_dismax.rs#L175`) · M75520

<a id="disjunction-or-max-boundary"></a>
## Or max boundary

Both sort by global maximum then cost. Rust computes sort keys once and stores ordered indices. A rising threshold moves the lead past weaker maxima, and stronger future postings can cap the block at doc−1. Separate adapters serve boxed and concrete term scorers.

O(N log N) initial sort with O(N) keys. O(N) worst-case shallow propagation. Lead changes are monotone under the scoring contract.

**Compared paths** · DisjunctionScoreBlockBoundaryPropagator.java:49–109, exec/disjunction.rs:309–400 and exec/term_dismax.rs:48–52,80–83

**Commits** · `8071ba676`

- DisjunctionScoreBlockBoundaryPropagator.java L49 (`java/core/src/java/org/apache/lucene/search/DisjunctionScoreBlockBoundaryPropagator.java#L49`) · M19693, M19694, M19695
- disjunction.rs L311 (`crates/lucene-search/src/exec/disjunction.rs#L311`) · M74543, M74544, M74545, M74546, M74547, M74548
- term_dismax.rs L50 (`crates/lucene-search/src/exec/term_dismax.rs#L50`) · M75510, M75512

<a id="disjunction-or-bounds"></a>
## Or bounds

Both exclude future children from maxima, apply conservative error margins to sums and nonzero tie remainders, and forward a competitive minimum to all dismax children only for zero tie. Rust can consult child boundaries when no dismax propagator is installed.

O(N) propagation or bound evaluation. Sum and max use different error formulas. Safe pruning depends on valid child bounds and scores.

**Compared paths** · DisjunctionMaxScorer.java:75–122, DisjunctionSumScorer.java:49–69, exec/disjunction.rs:768–813,902–916 and exec/term_dismax.rs:140–173,186–196

**Commits** · `a3e670e82`, `8071ba676`, `bc63fc6ad`

- DisjunctionMaxScorer.java L75 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxScorer.java#L75`) · M19690, M19691, M19692
- DisjunctionSumScorer.java L49 (`java/core/src/java/org/apache/lucene/search/DisjunctionSumScorer.java#L49`) · M19712, M19713
- disjunction.rs L768 (`crates/lucene-search/src/exec/disjunction.rs#L768`) · M74565, M74566, M74571
- term_dismax.rs L140 (`crates/lucene-search/src/exec/term_dismax.rs#L140`) · M75518, M75519, M75521

<a id="disjunction-or-term-specialization"></a>
## Or term specialization

The scored all-term specialization stores concrete children, summed cost and the minimum current document. Scalar stepping advances ties, skipping advances lagging terms, and scoring folds max and other scores across terms on this document.

Scalar calls scan the child array. Empty and singleton cases are handled by the builder. This case excludes profiling and mixed clauses.

**Compared paths** · DisjunctionMaxScorer.java:43–73, DisjunctionScorer.java:34–63, exec/build.rs:276–342 and exec/term_dismax.rs:57–138

**Commits** · `bc63fc6ad`, `fe1398d96`

- DisjunctionMaxScorer.java L43 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxScorer.java#L43`) · M19688
- term_dismax.rs L57 (`crates/lucene-search/src/exec/term_dismax.rs#L57`) · M75511, M75513, M75514, M75515, M75516, M75517

<a id="disjunction-or-term-batches"></a>
## Or term batches

The exact batch delegates to scalar scoring. The specialized bulk batch reads term legs below a clipped 4096-doc limit, updates per-doc maxima and double remainders, then enumerates and clears touched slots in document order.

Work follows clauses, postings, words and touched documents. Only callers using this batch method realize the block-read tradeoff.

**Compared paths** · DisjunctionMaxScorer.java:59–73, Scorer.java:118–132 and exec/term_dismax.rs:200–269

**Commits** · `bc63fc6ad`, `ccb9ae7c5`

- term_dismax.rs L200 (`crates/lucene-search/src/exec/term_dismax.rs#L200`) · M75522, M75523

<a id="disjunction-or-bulk-max"></a>
## Or bulk max

Both combine zero-tie children over 4096-doc windows, forward collector thresholds and replay touched maxima in order. Java queues by next doc. Rust can scan, heapify sparse activity, and fall back to a scan after N/floor(log2 N) heap repairs.

O(N) scheduler state plus a fixed window. Sparse scheduling avoids scanning every inactive child. Dedicated all-term bulk dispatch is separate.

**Compared paths** · DisjunctionMaxBulkScorer.java:37–126 and exec/bulk.rs:724–867,1574–1595

**Commits** · `dbb3e19d3`, `774c47c43`

- DisjunctionMaxBulkScorer.java L37 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxBulkScorer.java#L37`) · M19661, M19662, M19663, M19664, M19665, M19666, M19667

<a id="disjunction-or-max-query-input"></a>
## Or max query input

Java stores an ordered list alongside a multiset. Rust stores ordered clauses in a vector with a float tie. Both build parenthesized output in order with an optional tie suffix.

O(N) entry storage plus formatted output. Keyword names, input validation and arbitrary rendering details require their own checks.

**Compared paths** · DisjunctionMaxQuery.java:63–93,323–338 and query.rs:2356–2373, explain.rs:459–472

**Commits** · `7f47ee1f5`, `eb76a889c`

- DisjunctionMaxQuery.java L63 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxQuery.java#L63`) · M19668, M19669, M19670, M19671, M19684

<a id="disjunction-or-max-query-supply"></a>
## Or max query supply

Java collects suppliers, the Rust builder opens children. Both remove absent contributors and specialize a single survivor. The zero-tie TopScores path can use child bulk scorers and propagate top-level skipping. Supplier cost combines child costs.

O(N) storage and visits before child-specific work. Java can defer actual construction to get(leadCost). Separate all-term dispatch in Rust.

**Compared paths** · DisjunctionMaxQuery.java:112–119,133–197,252–256 and exec/build.rs:276–342, exec/bulk.rs:1574–1595

**Commits** · `a3e670e82`, `bc63fc6ad`, `dbb3e19d3`

- DisjunctionMaxQuery.java L112 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxQuery.java#L112`) · M19672, M19674, M19675, M19676, M19677, M19678, M19681

<a id="disjunction-or-max-query-detail"></a>
## Or max query detail

Both combine successful submatches, apply a width threshold plus recursive cacheability, and describe matching children with the best score and tie-weighted remaining sum. A complete miss records failed explanations.

Linear traversal plus child details and retained output. Reader-specific cache restrictions remain relevant. Explanation order may differ.

**Compared paths** · DisjunctionMaxQuery.java:121–131,199–248, matches.rs:1086–1094, segment_cacheable.rs:50–53 and explain.rs:1708–1748

**Commits** · `4f0de322b`, `7995cf37d`, `a870b5fbe`

- DisjunctionMaxQuery.java L121 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxQuery.java#L121`) · M19673, M19679, M19680

<a id="disjunction-or-max-query-rewrite"></a>
## Or max query rewrite

Both collapse empty and singleton disjunctions, translate tie one into SHOULD clauses, remove rewritten no-match children, visit optional subqueries and compare occurrence multiplicity plus tie. Rust hashes sorted child digests for structural identity.

Traversal follows children. Sorting digest keys costs up to O(N log N). This structural comparison is separate from serialized result-cache keys.

**Compared paths** · DisjunctionMaxQuery.java:263–314,347–368, query.rs:788–815,1131–1134, query/equality.rs:99–107 and query_visitor.rs:473–479

**Commits** · `774c47c43`, `3f59e1f06`, `01ac19e45`

- DisjunctionMaxQuery.java L263 (`java/core/src/java/org/apache/lucene/search/DisjunctionMaxQuery.java#L263`) · M19682, M19683, M19685, M19686, M19687

<a id="disjunction-wand-scaling"></a>
## Wand scaling

Both use 24 significant bits for nonnegative float scores, with special factors for zero and infinity. Rust builds the binary power from exponent bits. Minimum rounds down and guarded lead maxima round up. The minimum setter stores the scaled threshold.

Constant arithmetic for ordinary bounds. Assumes monotone legal minimum scores. Java checks a negative scaling-factor input explicitly.

**Compared paths** · WANDScorer.java:69–120,257–267,328–357 and exec/wand.rs:16–65,294–299,474–477

**Commits** · `a3e670e82`, `95484445b`, `cde01152e`

- WANDScorer.java L69 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L69`) · M21824, M21829
- wand.rs L16 (`crates/lucene-search/src/exec/wand.rs#L16`) · M75750, M75751, M75752, M75754, M75766, M75783

<a id="disjunction-wand-init"></a>
## Wand init

Every scorer starts unpositioned on the lead. TopScores obtains a global scale from shallow bounds. Both estimate cost by summing the cheapest N−m+1 costs up to N. Rust partitions a cost vector in place where Java uses a bounded queue.

O(N) wrapper and working storage. Java consistency assertions recompute tail bounds and lead scores. Review assumes suppliers enforce m below N.

**Compared paths** · WANDScorer.java:155–255,383–388, ScorerUtil.java:38–67, exec/wand.rs:67–134 and bulk_scorer.rs:1683–1696

**Commits** · `a3e670e82`, `774c47c43`

- WANDScorer.java L155 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L155`) · M21827, M21828, M21840
- wand.rs L69 (`crates/lucene-search/src/exec/wand.rs#L69`) · M75755, M75756

<a id="disjunction-wand-advance"></a>
## Wand advance

Both wrap a two-phase approximation. Before seeking they transfer leads to the tail, advance evictees exactly and repair the head until its least document reaches the target. TopScores updates blocks when needed. Rust saturates the next-doc increment.

O(log N) heap work per moved child plus its seek. Rust lead vectors append where Java links at the front. Tied processing order need not agree.

**Compared paths** · WANDScorer.java:279–324,391–416,594–597 and exec/wand.rs:145–177,384–409

**Commits** · `a3e670e82`

- WANDScorer.java L279 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L279`) · M21831, M21833, M21834, M21835, M21836, M21841, M21842, M21852
- wand.rs L145 (`crates/lucene-search/src/exec/wand.rs#L145`) · M75758, M75759, M75773, M75774, M75775, M75776, M75777

<a id="disjunction-wand-tail"></a>
## Wand tail

A tail insertion may stay behind if score or vote count cannot compete. The max heap prefers greater scaled bounds and lower cost on ties. Both subtract the removed bound, repair by strict priority comparisons and retain a running sum.

O(log N) insert or pop with O(N) capacity. Equal cost and bound do not impose a unique child ordering.

**Compared paths** · WANDScorer.java:600–688 and exec/wand.rs:301–380

**Commits** · `a3e670e82`

- WANDScorer.java L600 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L600`) · M21853, M21854, M21855, M21856, M21857, M21858
- wand.rs L323 (`crates/lucene-search/src/exec/wand.rs#L323`) · M75768, M75769, M75770, M75771, M75772

<a id="disjunction-wand-block"></a>
## Wand block

Head clauses no more expensive than lead cost drive the internal block. A suitable tail leader supplies a fallback. Both recompute maxima, restore tail order and advance tail entries until they alone cannot compete.

Scanning the head plus tail repairs can take O(N log N) per update. High lead cost and document distributions affect update rate. This internal block differs from the outward shallow API.

**Compared paths** · WANDScorer.java:436–516 and exec/wand.rs:196–261

**Commits** · `a3e670e82`

- WANDScorer.java L436 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L436`) · M21845, M21846
- wand.rs L196 (`crates/lucene-search/src/exec/wand.rs#L196`) · M75762, M75763

<a id="disjunction-wand-confirm"></a>
## Wand confirm

Gather tied head members and advance strongest remaining candidates as needed. Both reject when remaining bounds or possible votes cannot suffice. Rust elides scaled lead evaluation at zero threshold and reports clause count as match cost.

At most the participating tail is probed, each heap operation logarithmic. Competitive score calculations require nonnegative scorer outputs.

**Compared paths** · WANDScorer.java:328–380,418–434,522–535 and exec/wand.rs:136–143,179–194,263–282,411–437

**Commits** · `a3e670e82`, `bc63fc6ad`

- WANDScorer.java L364 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L364`) · M21838, M21839, M21843, M21844, M21847
- wand.rs L136 (`crates/lucene-search/src/exec/wand.rs#L136`) · M75757, M75760, M75761, M75764, M75779

<a id="disjunction-wand-score"></a>
## Wand score

Both finish the tail by reverse array walk before returning a score. TopScores has accumulated on admission. Complete mode sums matching child scores in double at score time. Java child inspection similarly resolves the pending tail.

Linear tail visits plus head updates and contributor scores. Java exposes matching children separately. Floating fold order is not guaranteed.

**Compared paths** · WANDScorer.java:269–277,538–565 and exec/wand.rs:284–292,439–449

**Commits** · `a3e670e82`

- WANDScorer.java L269 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L269`) · M21830, M21848, M21849
- wand.rs L284 (`crates/lucene-search/src/exec/wand.rs#L284`) · M75765, M75780

<a id="disjunction-wand-parent"></a>
## Wand parent

Both propagate shallow requests and conservatively sum eligible child bounds. Java derives a boundary from current and future children. Rust consults the internally tracked block end and otherwise returns the document sentinel.

O(N) per outward call. Parent window choices depend on other essential scorers, filter cost and candidate-density heuristics.

**Compared paths** · WANDScorer.java:567–592, exec/wand.rs:451–472 and bulk_scorer.rs:2642–2695

**Commits** · `a3e670e82`

- WANDScorer.java L567 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L567`) · M21850, M21851
- wand.rs L451 (`crates/lucene-search/src/exec/wand.rs#L451`) · M75781, M75782

<a id="disjunction-or-approx-tests"></a>
## Or approx tests

The inline Rust mock cursor uses ascending lists and a sentinel. Source assertions cover union membership for three lead costs, exact pair order and a seven-member skip including three ties. The walk copies each top list for inspection.

Test helper and test bodies only, read without execution. Sorting the larger tied lists checks members but does not assert fold order.

**Compared paths** · DisjunctionDISIApproximation.java:115–218 and exec/disi_approx.rs:342–436

**Commits** · `b1446c567`

- disi_approx.rs L349 (`crates/lucene-search/src/exec/disi_approx.rs#L349`) · M74511, M74512, M74513, M74514, M74515, M74516, M74517, M74518, M74519

<a id="disjunction-or-heap-tests"></a>
## Or heap tests

A twelve-child overlapping corpus compares heap membership with a scan on each step, repeatedly advancing tied heads and checking an empty queue.

Static test review only. Sorted membership comparison leaves the score accumulation order open.

**Compared paths** · DisiPriorityQueueN.java:72–106 and exec/disjunction/tests.rs:9–55

**Commits** · `cf85e49ba`

- tests.rs L9 (`crates/lucene-search/src/exec/disjunction/tests.rs#L9`) · M74520

<a id="disjunction-or-window-tests"></a>
## Or window tests

Three generated child lists drive scalar and batch walks, mixed jumps, deletions and score-bit comparisons. A separate zero-score collector verifies dense and sparse strategy selection against a sorted deduplicated reference.

Read only. These comparisons use the local scalar implementation. They do not establish cross-language score identity or every partial-window bound.

**Compared paths** · DisjunctionDISIApproximation.java:152–194, DisjunctionSumScorer.java:39–47 and exec/disjunction/tests.rs:57–239

**Commits** · `cf85e49ba`, `cea55bc79`

- tests.rs L57 (`crates/lucene-search/src/exec/disjunction/tests.rs#L57`) · M74521, M74522, M74523, M74524, M74525, M74526

<a id="disjunction-wand-scale-tests"></a>
## Wand scale tests

The inline test compares exponent multiplication with powi on a finite range, then checks zero, overflow and finite small values above exponent 1023.

Test source only. Checks arithmetic primitives rather than end-to-end competitive pruning.

**Compared paths** · WANDScorer.java:69–120 and exec/wand.rs:485–507

**Commits** · `95484445b`, `cde01152e`

- wand.rs L485 (`crates/lucene-search/src/exec/wand.rs#L485`) · M75784

