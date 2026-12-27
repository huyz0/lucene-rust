# Conjunction and required, optional and excluded clauses

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="conjunction-conj_assembly"></a>
## Conj assembly

Java unpacks recognized conjunction iterators and two-phase views, verifies aligned cursors and caches iterator cost in its DocsAndFreqs holder. Rust assembles required and scoring children as one stable cost sort, retains scoring indices and splits nonleaders by access capability. Sorting C children costs O(C log C) comparisons, with O(C) routing state.

Java's constructor rejects misaligned iterators. Rust assumes newly built children. Structural flattening during query rewrite and iterator flattening have different scopes.

**Compared paths** · ConjunctionDISI.java:43–164, ConjunctionScorer.java:34–39,109–112 ↔ exec/conjunction.rs:31–74, exec/build.rs:1683–1731

**Commits** · `a3e670e82`, `774c47c43`

- ConjunctionDISI.java L43 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L43`) · M19472, M19473, M19474, M19476, M19477
- ConjunctionScorer.java L34 (`java/core/src/java/org/apache/lucene/search/ConjunctionScorer.java#L34`) · M19491, M19500

<a id="conjunction-conj_leap"></a>
## Conj leap

Both report the cheapest lead's doc and use monotone forward advancement. A follower beyond the candidate advances the lead and restarts. Java handles the two lowest costs separately and asserts agreement. Rust uses an index list. Up to C−1 follower checks occur per pass plus seeks.

Cost is an estimate, not a run-time bound. Relies on legal increasing target calls and positioned followers.

**Compared paths** · ConjunctionDISI.java:165–224, ConjunctionScorer.java:46–54 ↔ exec/conjunction.rs:77–134

**Commits** · `a3e670e82`, `66e3af80c`

- ConjunctionDISI.java L202 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L202`) · M19479, M19480, M19481
- ConjunctionScorer.java L46 (`java/core/src/java/org/apache/lucene/search/ConjunctionScorer.java#L46`) · M19493, M19494
- conjunction.rs L118 (`crates/lucene-search/src/exec/conjunction.rs#L118`) · M74437, M74438, M74439, M74440

<a id="conjunction-conj_mask"></a>
## Conj mask

Java orders masks by cost, stops at minimum bit length and synchronizes bitset cursor IDs. For dense lead transfer it masks reusable window scratch, otherwise delegates. Rust's generic non-scoring path tests membership and may fall back to advancing the follower. Membership work scales with candidates × eligible masks.

The Rust scorer interface separates random access and scoring cursor state. A transfer into a Java destination bitset is a separate caller contract.

**Compared paths** · ConjunctionDISI.java:235–340 ↔ exec/conjunction.rs:44–59,92–111, exec/cache.rs:1260–1270

**Commits** · `a3e670e82`, `66e3af80c`

- ConjunctionDISI.java L235 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L235`) · M19482, M19483, M19484, M19485, M19486, M19487

<a id="conjunction-conj_confirmation"></a>
## Conj confirmation

Both prepare two-phase confirmations cheapest first, sum their match costs and short-circuit the first rejection. At most P checks per approximation hit after sorting P two-phase children.

Estimated aggregate cost need not predict actual work when early rejection is frequent. Nonnegative finite match costs assumed.

**Compared paths** · ConjunctionDISI.java:349–382, ConjunctionScorer.java:41–44 ↔ exec/conjunction.rs:61–66,136–151

**Commits** · `a3e670e82`

- ConjunctionDISI.java L349 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L349`) · M19488, M19489, M19490
- ConjunctionScorer.java L41 (`java/core/src/java/org/apache/lucene/search/ConjunctionScorer.java#L41`) · M19492
- conjunction.rs L136 (`crates/lucene-search/src/exec/conjunction.rs#L136`) · M74441, M74442, M74443

<a id="conjunction-conj_score"></a>
## Conj score

Scoring and bounds accumulate in double precision and return floats. Bounds skip children past upTo. A lone scoring child receives the minimum and supplies the shallow boundary. Other scoring children each get shallow advancement. Java lists required children as MUST.

The Rust traversal follows cost-sorted indices. Java retains the supplied scoring order. No exact floating equivalence for arbitrary magnitudes or child inspection API claim.

**Compared paths** · ConjunctionScorer.java:56–102 ↔ exec/conjunction.rs:153–187

**Commits** · `a3e670e82`

- ConjunctionScorer.java L56 (`java/core/src/java/org/apache/lucene/search/ConjunctionScorer.java#L56`) · M19495, M19496, M19497, M19498, M19499
- conjunction.rs L153 (`crates/lucene-search/src/exec/conjunction.rs#L153`) · M74444, M74445, M74446, M74447

<a id="conjunction-block_conj_prepare"></a>
## Block conj prepare

Sort scorers by iterator cost, initialize shallow state at zero, order confirmations by match cost. Both expose an approximation and short-circuit verification. Construction uses O(C) auxiliary state and O(C log C) comparisons.

Java's two-phase wrapper caches the aggregate estimate. Rust sums when asked. This comparison covers the generic scorer route.

**Compared paths** · BlockMaxConjunctionScorer.java:38–95 ↔ exec/conjunction.rs:205–221,297–315

**Commits** · `a3e670e82`

- BlockMaxConjunctionScorer.java L38 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionScorer.java#L38`) · M19250, M19251, M19252, M19253, M19254
- conjunction.rs L205 (`crates/lucene-search/src/exec/conjunction.rs#L205`) · M74448, M74456, M74457, M74458

<a id="conjunction-block_conj_move"></a>
## Block conj move

At zero threshold the current target gets an infinite bound. Otherwise both skip blocks strictly below the minimum and re-evaluate if a follower or the lead jumps past the current block. Up to C bound reads per new block and C−1 follower probes per alignment attempt.

A finite bound must dominate scores through its inclusive last doc. Rust saturates next-target arithmetic. Bound quality depends on child implementation.

**Compared paths** · BlockMaxConjunctionScorer.java:97–199 ↔ exec/conjunction.rs:223–295

**Commits** · `a3e670e82`

- BlockMaxConjunctionScorer.java L97 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionScorer.java#L97`) · M19255, M19256, M19257, M19258, M19259, M19260, M19261
- conjunction.rs L223 (`crates/lucene-search/src/exec/conjunction.rs#L223`) · M74449, M74450, M74451, M74452, M74453, M74454, M74455

<a id="conjunction-block_conj_scores"></a>
## Block conj scores

Cost-ordered scorer scores and maxima use double sums. The first scorer defines the shallow end after all children receive the shallow call. Setting the threshold updates the outer scorer. Each aggregate loops over C scorers. Java child enumeration labels every child MUST.

Other child boundaries do not shorten this particular block. Input bound correctness and diagnostic graph fidelity remain separate.

**Compared paths** · BlockMaxConjunctionScorer.java:201–245 ↔ exec/conjunction.rs:317–344

**Commits** · `a3e670e82`

- BlockMaxConjunctionScorer.java L201 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionScorer.java#L201`) · M19262, M19263, M19264, M19265, M19266
- conjunction.rs L317 (`crates/lucene-search/src/exec/conjunction.rs#L317`) · M74459, M74460, M74461, M74462

<a id="conjunction-term_conj_prepare"></a>
## Term conj prepare

For a term-only scorer tree Rust specializes the cost-ordered intersection to static term legs. It marks scoring slots, respects followers already ahead after batching, uses cheap exact checks when available and keeps adjacent advancement sequential for an opted-in pair of scoring legs. Setup O(C log C), auxiliary metadata O(C).

Sequential pair requires two scoring terms. The cheap check is disabled for the scoring leg using impacts. Inspect batches independently of scalar iteration.

**Compared paths** · ConjunctionDISI.java:157–214, ConjunctionScorer.java:34–54 ↔ exec/conjunction.rs:369–509, exec/bulk.rs:2243–2277

**Commits** · `a3e670e82`, `f9296f058`, `d6d888cc2`

- conjunction.rs L369 (`crates/lucene-search/src/exec/conjunction.rs#L369`) · M74463, M74464, M74465, M74466, M74467, M74468, M74469, M74470

<a id="conjunction-term_conj_score"></a>
## Term conj score

The concrete term path sums scoring legs in double, excludes filters and omits legs beyond the requested bound. A positive threshold only enables impact traversal for a lone scoring leg in top-scores mode. Cost follows the number of scoring legs.

These calls do not define how term-level upper bounds are calculated. Input order and cost order can differ.

**Compared paths** · ConjunctionScorer.java:56–93 ↔ exec/conjunction.rs:511–548

**Commits** · `a3e670e82`

- conjunction.rs L511 (`crates/lucene-search/src/exec/conjunction.rs#L511`) · M74471, M74472, M74473, M74474

<a id="conjunction-term_conj_batch"></a>
## Term conj batch

With impacts, iterate individual matches. Otherwise batch the lead up to remaining capacity, probe each candidate against followers, sum accepted scores and realign the lead before returning. O(64 × C) candidate probes per full lead batch with reused buffers. Rejected candidates can require many lead batches per output batch.

The final cursor must denote an intersection even when the next match lies beyond upTo. Cheap exact membership and ordinary advancement have distinct cursor effects.

**Compared paths** · ConjunctionScorer.java:46–63, Scorer.java:118–132 ↔ exec/conjunction.rs:553–618

**Commits** · `bc63fc6ad`, `d6d888cc2`

- conjunction.rs L553 (`crates/lucene-search/src/exec/conjunction.rs#L553`) · M74475

<a id="conjunction-term_bits_cursor"></a>
## Term bits cursor

The specialized top-scores required-plus-optional route owns a term cursor and an Arc to a bitset. The cursor reports min(term cost, set cost), advances the term and probes one bit per visited candidate with a length guard. Java uses the minimum-cost iterator as lead.

Only eligible with a constant bit source and the specific optional-term shape. Representation and posting distribution affect candidate counts.

**Compared paths** · ConjunctionDISI.java:107–139,235–330, BooleanScorerSupplier.java:165–171,522–539 ↔ exec/bulk.rs:2192–2231, exec/conjunction.rs:634–682

**Commits** · `0bd17818a`

- conjunction.rs L634 (`crates/lucene-search/src/exec/conjunction.rs#L634`) · M74476, M74477, M74478, M74479, M74480, M74481, M74482

<a id="conjunction-term_bits_score"></a>
## Term bits score

Only the scoring term contributes to score and bounds. It receives the threshold and shallow target. A term already past upTo contributes zero to the bound. Constant extra work per call beyond term scoring.

Applies after the selected bitset has been built. Does not model its collection or cache cost.

**Compared paths** · ConjunctionScorer.java:56–93 ↔ exec/conjunction.rs:684–702

**Commits** · `0bd17818a`

- conjunction.rs L684 (`crates/lucene-search/src/exec/conjunction.rs#L684`) · M74483, M74484, M74485, M74486

<a id="conjunction-conj_batch_test"></a>
## Conj batch test

The inline Rust regression compares scalar doc and score bits with batches over three pairs and windows 1, 3 and 7, checking the next position at boundaries. It stores expected hits and observed batches proportional to hits.

Test code read only. No Java execution or general proof for live masks, arbitrary shapes or corpus sizes.

**Compared paths** · ConjunctionScorer.java:46–63 ↔ exec/conjunction.rs:718–787

**Commits** · `d6d888cc2`

- conjunction.rs L718 (`crates/lucene-search/src/exec/conjunction.rs#L718`) · M74487

<a id="conjunction-conj_partition_test"></a>
## Conj partition test

Inline instrumentation counts exactly one partition step per nonlead at widths 2 through 1024 for all, half or no scoring legs. First match and summed score are asserted.

Read only. The counter excludes sorting cost, per-document advancing and cache behavior.

**Compared paths** · ConjunctionDISI.java:107–139 ↔ exec/conjunction.rs:792–809

**Commits** · `774c47c43`

- conjunction.rs L792 (`crates/lucene-search/src/exec/conjunction.rs#L792`) · M74488

<a id="conjunction-bulk_conj_setup"></a>
## Bulk conj setup

The plain Java bulk scorer sorts iterators, exposes required children, sums scoring children and reports the lead cost. Rust can drive all term legs through the doc-first portion of the shared conjunction kernel, reusing a norm when compatible. O(C) scorer state and checks per aligned match.

Java can append a collector's competitive iterator. General field-sort acceleration is a separate route. Rust's shared kernel also has a score-first mode.

**Compared paths** · ConjunctionBulkScorer.java:38–78,82–177 ↔ exec/bulk.rs:1991–2015, bulk_scorer/conjunction.rs:24–53,170–238

**Commits** · `a3e670e82`, `9f5c469df`

- ConjunctionBulkScorer.java L38 (`java/core/src/java/org/apache/lucene/search/ConjunctionBulkScorer.java#L38`) · M19467, M19468, M19469, M19471

<a id="conjunction-bulk_block_setup"></a>
## Bulk block setup

Use the cheapest scorer's shallow boundary, cap the window and clip to maxDoc. Fill backward suffix sums of maxima with O(C) doubles and O(C) work per bounded window. The lead cost estimates the intersection.

Only when a positive threshold exists does score-first processing apply. Comparison assumes valid nonnegative scores and correct child bounds.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:50–110,209–212 ↔ exec/bulk.rs:194–206,1991–2015, bulk_scorer/conjunction.rs:24–76

**Commits** · `a3e670e82`, `9f5c469df`

- BlockMaxConjunctionBulkScorer.java L50 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionBulkScorer.java#L50`) · M19244, M19246, M19249

<a id="conjunction-bulk_block_doc"></a>
## Bulk block doc

Until the first competitive threshold, both match all clauses before scoring and advance the lead after publishing it. Rust recognizes some shared norms and cached filter masks and can probe dense followers cheaply. O(C) setup for filter descriptors and per-agreement score work.

Mask-set probing is limited to available cached bitsets. Live documents are checked before matching followers. Match density determines the number of probes.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:116–151 ↔ bulk_scorer/conjunction.rs:132–238

**Commits** · `9f5c469df`, `e33fb6064`

- BlockMaxConjunctionBulkScorer.java L116 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionBulkScorer.java#L116`) · M19247

<a id="conjunction-bulk_block_score"></a>
## Bulk block score

Both filter candidates against remaining score bounds, apply other clauses in sequence and advance the lead to the furthest follower after a window. Rust folds the first filter into a buffer copy. Reuses scores and accumulators, with up to C clause passes per batch.

Equal consecutive suffix bounds skip redundant filtering. Bound rounding and batch sizes require separate inspection of shared helpers.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:161–207 ↔ bulk_scorer/conjunction.rs:76–127

**Commits** · `9f5c469df`, `e33fb6064`

- BlockMaxConjunctionBulkScorer.java L161 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionBulkScorer.java#L161`) · M19248

<a id="conjunction-dense_conj_setup"></a>
## Dense conj setup

Java wraps plain and two-phase inputs, ordering by phase then cost and confirmation cost. Rust's all-term route orders term legs by cost and uses the same 4096-document admission size and maxDoc/32 gate for eligible no-score conjunctions. O(C log C) sorting.

Java class supports additional two-phase and constant-scored uses. Separate Rust scorer paths handle those shapes.

**Compared paths** · DenseConjunctionBulkScorer.java:35–124,425–428 ↔ exec/bulk.rs:485–514,1991–2015

**Commits** · `ed0f96664`, `4bc4af6b8`

- DenseConjunctionBulkScorer.java L35 (`java/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java#L35`) · M19573, M19574, M19575, M19576, M19577, M19578, M19579, M19585

<a id="conjunction-dense_conj_window"></a>
## Dense conj window

Advance candidate base across ordered clauses, identify runs covering the leading half-window and cap at the earliest run end. Rust can count a common run by length or live cardinality. Both bound partial windows at 4096 IDs. Setup scans clauses per window.

Java can add a collector iterator and check the constant score against a threshold. Rust comparison limited to no-score term legs.

**Compared paths** · DenseConjunctionBulkScorer.java:126–161,171–257 ↔ exec/bulk.rs:522–590,629–638

**Commits** · `ed0f96664`, `4bc4af6b8`

- DenseConjunctionBulkScorer.java L126 (`java/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java#L126`) · M19580, M19582

<a id="conjunction-dense_conj_transfer"></a>
## Dense conj transfer

Java masks the lead then chooses bulk intersection or individual probes according to remaining cardinality. Its two-phase leapfrog confirms survivors. Rust's term window combines two fixed 64-word arrays, skips spanning runs, exits on empty and applies the live mask before popcount or ordered emission. The generic Rust scorer separately handles two-phase confirmation.

Cost depends on overlap, density and deletion history. Generic and term-only execution are separate dispatches. Exact comparator or collector choices are outside this transfer.

**Compared paths** · DenseConjunctionBulkScorer.java:163–169,259–423 ↔ exec/bulk.rs:492–514,589–629, exec/conjunction.rs:77–151

**Commits** · `ed0f96664`, `4bc4af6b8`

- DenseConjunctionBulkScorer.java L163 (`java/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java#L163`) · M19581, M19583, M19584

<a id="conjunction-req_excl_bulk_open"></a>
## Req excl bulk open

Java's three constructors store the positive bulk scorer with a plain or two-phase exclusion approximation. Rust wraps the positive scorer once and composes one or several exclusions, optionally using an eligible cached set. Cost follows the positive bulk scorer.

The positive-cost cutoff and possible earlier specialization determine whether this wrapper exists. See existing S24 and S25 for separate dispatch concerns.

**Compared paths** · ReqExclBulkScorer.java:31–51,95–98 ↔ exec/bulk.rs:191–233,2370–2407

**Commits** · `539a5dcf3`, `eafce08e1`

- ReqExclBulkScorer.java L31 (`java/core/src/java/org/apache/lucene/search/ReqExclBulkScorer.java#L31`) · M21144, M21145, M21146, M21148

<a id="conjunction-req_excl_window"></a>
## Req excl window

Java uses an offset WindowBits view with an intersection of mask and target intervals. Rust checks the excluded position for each interval, can use the original live bits on empty windows and otherwise forms accepted bits at document coordinates. Both cap the complement to the valid live range. Window width is 4096 docs with up to 65 absolute words touched when unaligned.

The extent of scratch allocation and number of nonempty windows differ from logical interval width. A separate exact filter-only branch may combine two masks directly.

**Compared paths** · ReqExclBulkScorer.java:61–145 ↔ exec/bulk.rs:1450–1548

**Commits** · `539a5dcf3`, `fe1398d96`

- ReqExclBulkScorer.java L106 (`java/core/src/java/org/apache/lucene/search/ReqExclBulkScorer.java#L106`) · M21149, M21150, M21151, M21152

<a id="conjunction-req_excl_cursor"></a>
## Req excl cursor

Drive approximation and cost from the required iterator. Java provides an exact iterator adapter, Rust separates advancement from mandatory confirmation and can specialize concrete child types. Constant additional state besides children.

A consumer must honor the two-phase contract. Bulk mask execution has separate semantics.

**Compared paths** · ReqExclScorer.java:42–71,139–148 ↔ exec/req.rs:24–73

**Commits** · `a3e670e82`, `2181828bc`

- ReqExclScorer.java L42 (`java/core/src/java/org/apache/lucene/search/ReqExclScorer.java#L42`) · M21153, M21155, M21156
- req.rs L55 (`crates/lucene-search/src/exec/req.rs#L55`) · M75361, M75362, M75363, M75364, M75365

<a id="conjunction-req_excl_verify"></a>
## Req excl verify

Both estimate two comparisons plus required confirmation and a ratio-weighted exclusion advance of ten plus its match cost. Both handle zero costs and choose cheaper confirmation first on overlaps. Rust can probe a cheap exact exclusion bit. Constant comparisons plus child advance and confirmation work.

The ratio uses iterator costs, not measured overlap. On an exclusion miss only the required two-phase check remains.

**Compared paths** · ReqExclScorer.java:59–61,106–193 ↔ exec/req.rs:24–51,75–103,149–151

**Commits** · `a3e670e82`, `2181828bc`, `66e3af80c`

- ReqExclScorer.java L59 (`java/core/src/java/org/apache/lucene/search/ReqExclScorer.java#L59`) · M21154, M21162, M21163, M21164, M21165, M21166, M21167
- req.rs L24 (`crates/lucene-search/src/exec/req.rs#L24`) · M75360, M75368

<a id="conjunction-req_excl_score"></a>
## Req excl score

Forward score, shallow advancement, maximum and minimum threshold to the required scorer. Java reports one MUST child. No excluded score participates and delegation adds constant work.

Applies to confirmed required hits. An inspector's view of a scorer tree is outside score delegation.

**Compared paths** · ReqExclScorer.java:73–97 ↔ exec/req.rs:153–167

**Commits** · `a3e670e82`, `2181828bc`

- ReqExclScorer.java L73 (`java/core/src/java/org/apache/lucene/search/ReqExclScorer.java#L73`) · M21157, M21158, M21159, M21160, M21161
- req.rs L153 (`crates/lucene-search/src/exec/req.rs#L153`) · M75369, M75370, M75371, M75372

<a id="conjunction-req_excl_run"></a>
## Req excl run

For a constant-score requirement and two plain children, Rust skips excluded runs, intersects the remainder with live docs and fills up to 64 scores. Otherwise it uses the scalar path. Cost follows visited live-mask positions and exclusion runs, with bounded output scratch.

The optimized route relies on honest exclusive run ends, exact cursor positioning and no two-phase child. A long run with many deleted IDs still checks live bits.

**Compared paths** · ReqExclScorer.java:63–76,139–193 ↔ exec/req.rs:105–147

**Commits** · `fe1398d96`

- req.rs L105 (`crates/lucene-search/src/exec/req.rs#L105`) · M75367

<a id="conjunction-req_opt_advance"></a>
## Req opt advance

Outside top scores only the required cursor drives advancement. Top scores computes a global required maximum, tests block maxima and can temporarily or permanently require the optional clause. Both align optional and required within bounds and restart past a local block when needed. Constant additional state and work per block or probe, excluding child seeks.

Assumes valid nonnegative bounds and increasing targets. Threshold zero avoids impact work. Separate exhaustive bulk specializations can override this path.

**Compared paths** · ReqOptSumScorer.java:49–165,227–239 ↔ exec/req.rs:190–304

**Commits** · `a3e670e82`, `2181828bc`

- ReqOptSumScorer.java L80 (`java/core/src/java/org/apache/lucene/search/ReqOptSumScorer.java#L80`) · M21169, M21170, M21171, M21172, M21173, M21177, M21178
- req.rs L190 (`crates/lucene-search/src/exec/req.rs#L190`) · M75373, M75375, M75377, M75378, M75379, M75380

<a id="conjunction-req_opt_confirmation"></a>
## Req opt confirmation

Either two-phase child triggers confirmation. Check required first. If optional became required, align before checking. On a failed optional confirmation advance it beyond the current document to prevent reuse. Cost model adds one plus both available match costs.

Optional positioning may originally lag and the competitive threshold can change between approximation and confirmation. The estimate does not encode correlation.

**Compared paths** · ReqOptSumScorer.java:169–225 ↔ exec/req.rs:306–345

**Commits** · `a3e670e82`, `2181828bc`

- ReqOptSumScorer.java L175 (`java/core/src/java/org/apache/lucene/search/ReqOptSumScorer.java#L175`) · M21174, M21175, M21176
- req.rs L306 (`crates/lucene-search/src/exec/req.rs#L306`) · M75381, M75382, M75383

<a id="conjunction-req_opt_scores"></a>
## Req opt scores

Optional scoring is delayed until needed and uses float addition. An optional cursor already ahead constrains the shallow boundary. Its maximum is counted only in range. A minimum above the global required maximum makes the optional side mandatory and is forwarded completely when the required maximum is zero. Java reports MUST and SHOULD children.

Constant work plus child operations. The branch uses strict inequality, so equality permits required-only matches. Validate score arithmetic separately under custom similarities.

**Compared paths** · ReqOptSumScorer.java:241–305 ↔ exec/req.rs:347–393

**Commits** · `a3e670e82`, `2181828bc`

- ReqOptSumScorer.java L241 (`java/core/src/java/org/apache/lucene/search/ReqOptSumScorer.java#L241`) · M21179, M21180, M21181, M21182, M21183
- req.rs L347 (`crates/lucene-search/src/exec/req.rs#L347`) · M75384, M75385, M75386, M75387

