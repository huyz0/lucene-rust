# Join execution

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="join-join-fixture-boundaries"></a>
## Join fixture boundaries

Fixtures build a shared parent mask and owned child lists, check the predecessor convention for empty, negative and oversized requests, and assert signed zero, NaN, None and Avg arithmetic.

Fixture sizes are fixed. Static review covers intended assertions only.

**Compared paths** · ToParentBlockJoinQuery.java:249–266,301–346 and exec/join/tests.rs:7–41

**Commits** · `cf85e49ba`, `e54b44e37`

- tests.rs L7 (`crates/lucene-search/src/exec/join/tests.rs#L7`) · M74831, M74832, M74833

<a id="join-join-fixture-parent"></a>
## Join fixture parent

Two blocks cover Total, Max and Min, repeat score reads, costs and exhaustion. Separate fixtures exercise the None upper bound and parent overlap error.

Children are synthetic exact lists. No two-phase verification is required here.

**Compared paths** · ToParentBlockJoinQuery.java:398–453 and exec/join/tests.rs:45–75

**Commits** · `cf85e49ba`, `e54b44e37`

- tests.rs L45 (`crates/lucene-search/src/exec/join/tests.rs#L45`) · M74834

<a id="join-join-fixture-bulk"></a>
## Join fixture bulk

Keep appends emitted pairs with a shared optional threshold. A split window must emit three aggregated parents, empty windows preserve the boundary and Max alone receives the threshold among Max and Avg.

Linear storage in fixture outputs. The overlap case expects an error after collecting a child.

**Compared paths** · ToParentBlockJoinQuery.java:526–615 and exec/join/tests.rs:79–141

**Commits** · `cf85e49ba`, `ea3011c85`

- tests.rs L79 (`crates/lucene-search/src/exec/join/tests.rs#L79`) · M74835, M74836, M74837, M74838

<a id="join-join-fixture-child"></a>
## Join fixture child

The parent list contains an initial parent at zero and consecutive parents. The fixture expects two nonempty runs with inherited scores, skips empty trailing blocks, and rejects a child returned by the parent query.

At most eight document positions in these static examples.

**Compared paths** · ToChildBlockJoinQuery.java:178–303 and exec/join/tests.rs:144–173

**Commits** · `cf85e49ba`, `e54b44e37`

- tests.rs L144 (`crates/lucene-search/src/exec/join/tests.rs#L144`) · M74839

<a id="join-join-fixture-select"></a>
## Join fixture select

One list clips to positions 2 through 4. A second limits each of two parents to one returned child, checks constant score without scoring, repeats an advance and detects an invalid parent hit.

The two-parent fixture disables score combination and checks limited versus unlimited costs.

**Compared paths** · ParentChildrenBlockJoinQuery.java:142–199, ParentsChildrenBlockJoinQuery.java:314–445 and exec/join/tests.rs:176–225

**Commits** · `cf85e49ba`, `e54b44e37`

- tests.rs L176 (`crates/lucene-search/src/exec/join/tests.rs#L176`) · M74840, M74841

<a id="join-join-block-bits"></a>
## Join block bits

An OpenSegment borrows the leaf and supplies reader base and maximum to the bit producer. Block start is the previous set bit plus one or zero, and a missing next bit ends iteration. Shared masks avoid copying the parent array.

Boundary search depends on skipped bitmap words. Negative and empty inputs have explicit fallbacks.

**Compared paths** · ToParentBlockJoinQuery.java:144–164,249–266 and exec/join.rs:38–94

**Commits** · `e54b44e37`, `f276c09f1`, `1a6330064`

- join.rs L38 (`crates/lucene-search/src/exec/join.rs#L38`) · M74842, M74843, M74844, M74845, M74846

<a id="join-join-block-fold"></a>
## Join block fold

The first child initializes frequency one. Total and Avg accumulate doubles, Min and Max handle NaN and signed zero like Java, and None records zero. Division for Avg precedes the final float cast.

Constant state per active parent and work proportional to children folded. The frequency increment saturates at the integer limit.

**Compared paths** · ToParentBlockJoinQuery.java:301–346 and exec/join.rs:97–181

**Commits** · `e54b44e37`

- join.rs L97 (`crates/lucene-search/src/exec/join.rs#L97`) · M74847, M74848, M74849, M74850, M74851, M74852

<a id="join-join-block-parent-weight"></a>
## Join block parent weight

A caller without scores forces None, implemented with a zero-boost constant child. Scored folds other than Max require Complete. The scorer needs both child and parent bits and names the offending document on overlap.

Creation cost includes child construction and obtaining the parent mask. Parent and child sets are expected to be disjoint.

**Compared paths** · ToParentBlockJoinQuery.java:95–124,144–187,422–453 and exec/join.rs:184–255

**Commits** · `e54b44e37`

- join.rs L184 (`crates/lucene-search/src/exec/join.rs#L184`) · M74853, M74854, M74855, M74856

<a id="join-join-block-parent-bulk-choice"></a>
## Join block parent bulk choice

The outer option distinguishes declining specialized bulk scoring for None from an eligible bulk path. The inner option represents absence of matching child scorer or parent bits.

Mode selection is constant time before any selected child and bit producer work.

**Compared paths** · ToParentBlockJoinQuery.java:144–178 and exec/join.rs:261–285

**Commits** · `e54b44e37`

- join.rs L261 (`crates/lucene-search/src/exec/join.rs#L261`) · M74857

<a id="join-join-block-parent-approximation"></a>
## Join block parent approximation

Advance finds the first child position for the target block using the previous parent, advances a lagging child, and finds the parent strictly after that child. The final leaf position cannot start another block.

Cost and two-phase status come from the child. Runtime also includes parent bitmap predecessor and successor searches.

**Compared paths** · ToParentBlockJoinQuery.java:227–267,359–401 and exec/join.rs:300–332,367–382

**Commits** · `e54b44e37`

- join.rs L300 (`crates/lucene-search/src/exec/join.rs#L300`) · M74858, M74859, M74862, M74863, M74864, M74865, M74866

<a id="join-join-block-parent-confirm"></a>
## Join block parent confirm

Two-phase confirmation stops at the first verified child or block end. Scoring consumes further verified children below the parent and retains the folded result for repeated reads. None skips aggregation. A verified child on the parent boundary triggers an error.

Match cost adds ten to child cost. None uses the child upper bound, other modes return infinity. Competitive thresholds propagate only in None and Max.

**Compared paths** · ToParentBlockJoinQuery.java:270–298,403–469 and exec/join.rs:335–363,384–414

**Commits** · `e54b44e37`, `1fff90f5e`

- join.rs L335 (`crates/lucene-search/src/exec/join.rs#L335`) · M74860, M74861, M74867, M74868, M74869, M74870, M74871, M74872

<a id="join-join-block-bulk-window"></a>
## Join block bulk window

Parent predecessors align the requested half-open window to whole blocks. Empty or parent-free intervals return early. The child receives the live mask and aligned bounds, then the wrapper reports errors or flushes the final aggregate.

The child supplies the cost estimate. Work spans full child blocks for included parents even when a requested boundary cuts a block.

**Compared paths** · ToParentBlockJoinQuery.java:512–556 and exec/join.rs:429–489

**Commits** · `e54b44e37`, `ea3011c85`, `72afa2036`

- join.rs L429 (`crates/lucene-search/src/exec/join.rs#L429`) · M74873, M74874

<a id="join-join-block-bulk-forward"></a>
## Join block bulk forward

A sized Rust adapter delegates collection, minimum score, score mode and pruning to the outer collector. The concrete child collector type is shared through nested joins.

Constant work per delegation. History attributes this arrangement to avoiding dynamic dispatch on each child.

**Compared paths** · ToParentBlockJoinQuery.java:504–509,558–584 and exec/join.rs:464–476,497–508

**Commits** · `ea3011c85`, `e54b44e37`

- join.rs L497 (`crates/lucene-search/src/exec/join.rs#L497`) · M74875, M74876, M74877, M74878

<a id="join-join-block-bulk-fold"></a>
## Join block bulk fold

The first hit after a parent flushes it and starts the next aggregate. Further children add to that aggregate until the last batch flush. Equality with the active parent stores a deferred error. Only Max exposes the outer competitive threshold to scored children.

One aggregate is retained. Correct block progression requires increasing hits and complete parent boundaries.

**Compared paths** · ToParentBlockJoinQuery.java:558–615 and exec/join.rs:525–573

**Commits** · `e54b44e37`, `ea3011c85`

- join.rs L525 (`crates/lucene-search/src/exec/join.rs#L525`) · M74879, M74880, M74881, M74882, M74883

<a id="join-join-block-child-weight"></a>
## Join block child weight

Parent scorer and shared mask are both required. The scorer remembers current parent and child separately and checks that each nonterminal parent returned by the query is marked.

Constant cursor state apart from the parent scorer and mask. Validation is a bit lookup.

**Compared paths** · ToChildBlockJoinQuery.java:104–137,145–163,285–293 and exec/join.rs:577–631

**Commits** · `e54b44e37`

- join.rs L577 (`crates/lucene-search/src/exec/join.rs#L577`) · M74884, M74885, M74886, M74887

<a id="join-join-block-child-walk"></a>
## Join block child walk

Sequential movement walks the interval before each matched parent. Direct seeks move parents beyond the target and clip to the first child. Parent zero and childless runs are skipped. One parent score serves all emitted children.

The cost estimate tracks parents while output work scales with children. Maximum score is unbounded.

**Compared paths** · ToChildBlockJoinQuery.java:178–304 and exec/join.rs:632–706

**Commits** · `e54b44e37`

- join.rs L632 (`crates/lucene-search/src/exec/join.rs#L632`) · M74888, M74889, M74890, M74891, M74892

<a id="join-join-block-one-parent"></a>
## Join block one parent

Reader base and maximum select the leaf holding the global parent. The previous parent bounds the start. Exact child advances clip to this interval, stop at the parent, and delegate scores to the child.

The estimated cost is the smaller of block length and child cost. Rust treats absent parent bits as an empty result and requires a segment reader.

**Compared paths** · ParentChildrenBlockJoinQuery.java:101–207 and exec/join.rs:711–791

**Commits** · `e54b44e37`

- join.rs L711 (`crates/lucene-search/src/exec/join.rs#L711`) · M74893, M74894, M74895, M74896, M74897, M74898, M74899

<a id="join-join-block-many-align"></a>
## Join block many align

The wrapper obtains an optional combined scorer. Alignment advances a lagging child to the first child of the matched parent, moves a lagging parent to the child, and steps past equality. Landing caches requested scores and increments the child count.

Both cursors move forward, with predecessor bitmap queries on alignment. Exhaustion of either cursor ends both.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:191–232,384–433 and exec/join.rs:795–802,851–910

**Commits** · `e54b44e37`

- join.rs L795 (`crates/lucene-search/src/exec/join.rs#L795`) · M74900, M74902, M74903, M74904, M74905, M74906, M74907

<a id="join-join-block-many-seek"></a>
## Join block many seek

A target already reached preserves state. Otherwise exact child advance and the per-parent limit decide when to reset the counter and seek a new parent. The scorer combines parent and child values when requested and returns one otherwise.

Unlimited cost follows the child. Limited cost caps this by saturating parent cost times the limit. The competitive score bound stays infinite.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:350–382,407–417,437–447 and exec/join.rs:927–961

**Commits** · `e54b44e37`

- join.rs L927 (`crates/lucene-search/src/exec/join.rs#L927`) · M74909, M74910, M74911, M74912

<a id="join-join-block-explain"></a>
## Join block explain

The extended bridge reconstructs a leaf context and dispatches query-time, function and block cases. Parent explanations enumerate the block, count matching children and keep the minimum or best example. Child and paired variants delegate to component explanations with global IDs in the description.

Work for one parent includes an explanation call per child position. The single-parent selection variant returns an unsupported explanation in both ports. Context propagation is separate from normal scorer construction.

**Compared paths** · ToParentBlockJoinQuery.java:460–500, ToChildBlockJoinQuery.java:126–137, ParentChildrenBlockJoinQuery.java:109–113, ParentsChildrenBlockJoinQuery.java:171–187 and exec/join.rs:970–1153

**Commits** · `e54b44e37`, `5c90b6bee`, `951494268`

- join.rs L970 (`crates/lucene-search/src/exec/join.rs#L970`) · M74913, M74914, M74915

<a id="join-join-target-mask"></a>
## Join target mask

The leaf maximum comes from context or reader. A shared scorer implementation seeks set bits, supports checked membership, returns the supplied cost, and multiplies the indexed float by the boost. Missing score slots default to zero.

Membership is constant time, advance can skip many zero words, and maximum score stays infinite. The scorer receives materialized arrays.

**Compared paths** · TermsIncludingScoreQuery.java:200–255, PointInSetIncludingScoreQuery.java:203–231 and exec/query_join.rs:34–84

**Commits** · `5c90b6bee`

- query_join.rs L34 (`crates/lucene-search/src/exec/query_join.rs#L34`) · M75159, M75160, M75161, M75162, M75163, M75164, M75165, M75166

<a id="join-join-target-terms"></a>
## Join target terms

NoScores delegates to the terms query. Otherwise term-order seeks fill a leaf mask and float array, reusing a postings cursor except for singletons. First match wins for multiple values and last match wins for single values.

Work includes dictionary seeks and all matching postings. Storage uses a bit and float per leaf document before live filtering. Cost estimates use maximum documents times dictionary size.

**Compared paths** · TermsIncludingScoreQuery.java:129–139,174–191,207–235,266–289 and exec/query_join.rs:94–172

**Commits** · `5c90b6bee`, `faebd37bb`

- query_join.rs L94 (`crates/lucene-search/src/exec/query_join.rs#L94`) · M75167, M75168

<a id="join-join-target-point-merge"></a>
## Join target point merge

The visitor advances through sorted query points as cell minima and packed index values increase, returning outside or crosses. A value match stores the first score for multiple values or overwrites for single values. A document-only visit marks misuse.

Query cursor motion is monotone. Work scales with query points, visited cells and packed values. The score fallback holds the last value or zero.

**Compared paths** · PointInSetIncludingScoreQuery.java:241–326 and exec/query_join.rs:194–254

**Commits** · `5c90b6bee`

- query_join.rs L194 (`crates/lucene-search/src/exec/query_join.rs#L194`) · M75169, M75170, M75171, M75172, M75173

<a id="join-join-target-point-build"></a>
## Join target point build

Field metadata must describe one dimension of the requested byte width. The point reader intersects once and the result becomes a bit scorer with cost ten and unit boost, consistent with the Java scorer returning unscaled scores.

Both allocate leaf-sized bits and floats. Missing fields or values have an empty-result path and Rust reports unavailable input separately.

**Compared paths** · PointInSetIncludingScoreQuery.java:175–231 and exec/query_join.rs:259–324

**Commits** · `5c90b6bee`

- query_join.rs L259 (`crates/lucene-search/src/exec/query_join.rs#L259`) · M75174, M75175

<a id="join-join-target-ordinal-translate"></a>
## Join target ordinal translate

Rust can move remapping from candidate verification to setup. Four times the approximation cost is compared with dictionary cardinality. Translation visits each local ordinal, sets accepted bits, and optionally records scores by local ordinal.

For V local values the setup uses V iterations, V bits and optionally V floats. Java performs the map lookup while verifying a document.

**Compared paths** · GlobalOrdinalsQuery.java:208–245, GlobalOrdinalsWithScoreQuery.java:250–281 and exec/query_join.rs:364–366,442–470

**Commits** · `faebd37bb`, `107b42380`

- query_join.rs L364 (`crates/lucene-search/src/exec/query_join.rs#L364`) · M75176, M75178

<a id="join-join-target-ordinal-confirm"></a>
## Join target ordinal confirm

Iteration advances through exact target hits. Verification rejects a missing ordinal and dispatches to direct membership, direct collection, local translated arrays or per-document global mapping. Successful boosted scores remain available on the cursor.

Cost inherits target iteration with a fixed verification estimate of 100. Maximum score is infinite. Mapping work depends on the acceptance representation.

**Compared paths** · BaseGlobalOrdinalScorer.java:25–66, GlobalOrdinalsQuery.java:208–267, GlobalOrdinalsWithScoreQuery.java:250–297 and exec/query_join.rs:384–437,473–500

**Commits** · `5c90b6bee`, `faebd37bb`, `107b42380`, `35fed5e71`

- query_join.rs L384 (`crates/lucene-search/src/exec/query_join.rs#L384`) · M75177, M75179, M75180, M75181, M75182, M75183, M75184, M75185, M75186, M75187

<a id="join-join-target-ordinal-batch"></a>
## Join target ordinal batch

Rust takes batches only from a constant-score approximation. It filters the live batch by ordinal, repeats until an accepted batch or exhaustion, then advances to the next matching document. Other approximations use per-document collection.

One reusable scratch batch plus output buffers. Finding the next accepted document can span many rejected candidates.

**Compared paths** · BaseGlobalOrdinalScorer.java:25–66, GlobalOrdinalsWithScoreQuery.java:266–281 and exec/query_join.rs:504–542

**Commits** · `107b42380`

- query_join.rs L504 (`crates/lucene-search/src/exec/query_join.rs#L504`) · M75188, M75189

<a id="join-join-target-ordinal-leaf"></a>
## Join target ordinal leaf

Rust requires a segment reader and looks up its ordinal in a hash table of segment names and IDs, with an error for unknown entries. Java checks the enclosing reader context at weight creation.

Expected constant lookup count plus name copying and hashing. Reader identity and segment membership are distinct checks.

**Compared paths** · GlobalOrdinalsQuery.java:92–103, GlobalOrdinalsWithScoreQuery.java:97–121 and exec/query_join.rs:550–561, join/query_time.rs:1467–1492

**Commits** · `5c90b6bee`, `e36f1e0b8`

- query_join.rs L550 (`crates/lucene-search/src/exec/query_join.rs#L550`) · M75190

<a id="join-join-target-relation-column"></a>
## Join target relation column

An eligible relation term can reuse a core column of document and sorted ordinal pairs. Build ignores deletions, skips missing ordinals and stores no query scores. Each use reapplies acceptance and scores into a DocList. Loops check the memory checkpoint every 1024 rows.

Eligibility includes a cache, reader, at most four million documents, bounded key components and no profiling. Reuse still visits all stored rows and allocates accepted document and score lists.

**Compared paths** · GlobalOrdinalsQuery.java:172–204, GlobalOrdinalsWithScoreQuery.java:212–241 and exec/query_join.rs:567–639

**Commits** · `35fed5e71`

- query_join.rs L567 (`crates/lucene-search/src/exec/query_join.rs#L567`) · M75191

<a id="join-join-target-ordinal-dispatch"></a>
## Join target ordinal dispatch

Both paths open target ordinals, construct a scoreless target and select direct lookup, eligible relation column, translated local membership or per-candidate remapping. Prefix-restricted maps use candidate remapping. NoScores with unrestricted counts can drop score collection at execution.

Plain ordinals wrap the two-phase path in a constant scorer. Scored joins retain min and max occurrence checks through collected membership. Setup depends on the representation selected.

**Compared paths** · GlobalOrdinalsQuery.java:172–197, GlobalOrdinalsWithScoreQuery.java:97–121,212–234 and exec/query_join.rs:645–767

**Commits** · `5c90b6bee`, `faebd37bb`, `35fed5e71`, `1651c7133`

- query_join.rs L645 (`crates/lucene-search/src/exec/query_join.rs#L645`) · M75192, M75193

<a id="join-join-target-explain"></a>
## Join target explain

A term explanation seeks ordered join keys and advances postings to the requested document until the first match. Point explanations rebuild the leaf scorer and seek the document. The ordinal branches check for a reader and otherwise delegate when available.

Term work scales with keys visited. Point explanation includes leaf array setup. This helper consumes the caller's leaf context.

**Compared paths** · TermsIncludingScoreQuery.java:143–170, PointInSetIncludingScoreQuery.java:163–172, GlobalOrdinalsQuery.java:147–169, GlobalOrdinalsWithScoreQuery.java:181–208 and exec/query_join.rs:775–829

**Commits** · `5c90b6bee`

- query_join.rs L775 (`crates/lucene-search/src/exec/query_join.rs#L775`) · M75194

<a id="join-join-target-fixture-mask"></a>
## Join target fixture mask

A ten-position mask fixture verifies membership bounds, two boosted score reads, supplied cost, infinite upper bound, end sentinel and zero fallback.

Static fixture review uses two hits and a fixed array.

**Compared paths** · TermsIncludingScoreQuery.java:237–255 and exec/query_join.rs:836–863

**Commits** · `5c90b6bee`

- query_join.rs L836 (`crates/lucene-search/src/exec/query_join.rs#L836`) · M75195

<a id="join-join-target-fixture-merge"></a>
## Join target fixture merge

Three packed values exercise skipped cells, a crossing cell, first and last score selection, exhausted query cursor, invalid visit mode and an empty score list.

The fixture calls visitor methods directly without a point tree.

**Compared paths** · PointInSetIncludingScoreQuery.java:252–326 and exec/query_join.rs:866–911

**Commits** · `5c90b6bee`

- query_join.rs L866 (`crates/lucene-search/src/exec/query_join.rs#L866`) · M75196

<a id="join-join-target-fixture-column"></a>
## Join target fixture column

A minimum-cache-size leaf fixture specifies a cold miss followed by column reuse, omits one sorted value and changes both the live mask and supplied score function to exercise core-level row reuse.

The test invokes the column helper directly. Its setup scales with the minimum segment size. This is a source review only.

**Compared paths** · GlobalOrdinalsQuery.java:172–204, GlobalOrdinalsWithScoreQuery.java:212–241 and exec/query_join.rs:926–975

**Commits** · `a16e2084a`, `35fed5e71`

- query_join.rs L926 (`crates/lucene-search/src/exec/query_join.rs#L926`) · M75197

