# Scored join collectors and block joins

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin5-terms_scored_sv"></a>
## Terms scored sv

Single-valued collection uses an empty term for a missing join key, merges terms and replaces positive zero before applying Total or an extremum. Rust groups pending ordinals and preserves input order within a key while growing sums and counts.

10.6 double-precision path. Key numbering can follow drain order.

**Compared paths** · TermsWithScoreCollector.java:108–160 vs join/query_time.rs:492–579,624–658,675–709

**Commits** · `5c90b6bee`, `faebd37bb`, `e36f1e0b8`, `8f84e60f4`

- TermsWithScoreCollector.java L108 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L108`) · M29615, M29616

<a id="pjoin5-terms_scored_sv_avg"></a>
## Terms scored sv avg

Average scoring tracks sum and count, resetting count to one when the previous sum compares equal to positive zero. Export divides then narrows to float. The empty key and an absent field share one accumulator.

Only emitted terms are consumed. Host compatibility switches govern summation precision.

**Compared paths** · TermsWithScoreCollector.java:166–206 vs join/query_time.rs:495–509,542–555,605–616,631–638

**Commits** · `5c90b6bee`, `8f84e60f4`, `765f4159c`

- TermsWithScoreCollector.java L166 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L166`) · M29617, M29618, M29619

<a id="pjoin5-terms_scored_mv_mode"></a>
## Terms scored mv mode

Multi-value constructors choose score mode, including average, and request exhaustive scoring. Average results are ratios of per-key sums and counts. Rust selects behavior by mode and returns terms, ordinal ordering and scores together.

Constructor and export review only. The two multi-value collect implementations are outside these pending keys.

**Compared paths** · TermsWithScoreCollector.java:213–215,259–261,283–297 vs join/query_time.rs:495–509,580–627

**Commits** · `5c90b6bee`, `8f84e60f4`, `765f4159c`

- TermsWithScoreCollector.java L213 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L213`) · M29620, M29622, M29624, M29625

<a id="pjoin5-to_child_config"></a>
## To child config

Constructs a parent query with a boundary producer. The query visitor sees a leaf, and the enclosed parent query is accessible separately. Rust owns a boxed clause and shared producer.

Query visitation and internal reader preparation are separate traversals.

**Compared paths** · ToChildBlockJoinQuery.java:63–72,86–88 vs join/query.rs:92–109,query_visitor.rs:585

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L63 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L63`) · M29626, M29627, M29629

<a id="pjoin5-to_child_weight"></a>
## To child weight

Both first obtain a parent scorer using the caller’s mode and boost, then request the parent bitmap and skip the leaf if either is absent. Score demand controls caching of the parent score.

Parent boundaries include deleted parents. Normal live-document filtering occurs at child collection.

**Compared paths** · ToChildBlockJoinQuery.java:74–83,94–123 vs exec/extended.rs:222,exec/join.rs:576–597

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L74 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L74`) · M29628, M29630, M29631

<a id="pjoin5-to_child_explain_count"></a>
## To child explain count

Explanations advance the child iterator to the requested document and include the matching parent’s explanation with its global ID. Java reports unknown count and the ordinary Rust fallback counts unscored hits.

The explanation path rebuilds a scorer with selected leaf inputs. Count assumes valid closed blocks.

**Compared paths** · ToChildBlockJoinQuery.java:125–142 vs exec/join.rs:1064–1092,1137–1152,weight_count.rs:317–331,lib.rs:2395–2410

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L125 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L125`) · M29632, M29633

<a id="pjoin5-to_child_scorer_state"></a>
## To child scorer state

The iterator starts before child zero and remembers parent ID, child ID and the current parent score. It exposes an infinite score bound. Java reports one BLOCK_JOIN child scorer and Rust keeps that scorer internally.

The parent score is meaningful only in scoring modes.

**Compared paths** · ToChildBlockJoinQuery.java:156–175,291–308 vs exec/join.rs:589–608,622–631,701–706

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L156 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L156`) · M29634, M29635, M29637, M29642, M29643, M29644, M29645

<a id="pjoin5-to_child_next"></a>
## To child next

Stepping inside a family increments one child ID. Crossing a boundary advances and validates the parent, skips parent zero and empty blocks, finds the first child from the previous boundary and caches the score once per selected family.

The bitmap must identify every parent. Boundary lookup cost depends on the gap and representation.

**Compared paths** · ToChildBlockJoinQuery.java:168–234,285–289 vs exec/join.rs:69–80,610–620,632–662

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L168 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L168`) · M29636, M29638, M29641

<a id="pjoin5-to_child_seek"></a>
## To child seek

Seeking beyond the block advances the exact parent iterator to at least child target plus one, skips childless parents and lands at the greater of the target and first child. Inside a block it assigns the target directly. Cost delegates to the parent iterator.

The estimate counts candidate parents without separately accounting for child fan-out.

**Compared paths** · ToChildBlockJoinQuery.java:236–280 vs exec/join.rs:663–700

**Commits** · `e54b44e37`

- ToChildBlockJoinQuery.java L236 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L236`) · M29639, M29640

<a id="pjoin5-to_child_rewrite_identity"></a>
## To child rewrite identity

Java rewrites the parent and rewraps changed queries with equality and hashing over query and producer. Rust compares parent clauses and producer pointer or key and includes both in debug text. Reader preflight visits nested clauses with concrete rewrite dispatch by wrapper type.

No public hash method on the Rust wrapper. Different block joins have separate reader rewrite routes.

**Compared paths** · ToChildBlockJoinQuery.java:311–342 vs join/query.rs:42–46,111–125,rescorer.rs:914–919,989–1002,query.rs:869–875

**Commits** · `e54b44e37`, `aa6b74bca`

- ToChildBlockJoinQuery.java L311 (`java/join/src/java/org/apache/lucene/search/join/ToChildBlockJoinQuery.java#L311`) · M29646, M29647, M29648, M29649, M29650

<a id="pjoin5-to_parent_config"></a>
## To parent config

The join records child query, producer and aggregation mode. Visitation reports a leaf. The underlying child query is accessible separately.

The child selector must exclude parents.

**Compared paths** · ToParentBlockJoinQuery.java:81–92,126–128 vs join/query.rs:48–72,query_visitor.rs:585

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L81 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L81`) · M29651, M29652, M29654

<a id="pjoin5-to_parent_modes"></a>
## To parent modes

A parent that needs no scores forces None and a constant child with zero boost. Max permits the caller’s mode while other reductions request Complete. Rust constructs an owned constant wrapper per leaf and borrows scored children.

Query construction depends on mode.

**Compared paths** · ToParentBlockJoinQuery.java:94–123,134–139 vs exec/join.rs:191–244

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L94 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L94`) · M29653, M29655

<a id="pjoin5-to_parent_supply"></a>
## To parent supply

A missing child scorer or bitmap skips the leaf. Both estimate child cost. Java forwards top-level status for Max. Rust builds the scalar child with top-level false and forwards eligible thresholds.

Scalar path only. Bulk construction is separate.

**Compared paths** · ToParentBlockJoinQuery.java:143–164,177–189 vs exec/join.rs:224–255,377–379,409–414

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L143 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L143`) · M29656, M29657, M29659, M29660

<a id="pjoin5-to_parent_bulk_choice"></a>
## To parent bulk choice

None uses ordinary parent iteration so one matching child can establish a hit. Scored modes can wrap a child bulk scorer and reduce ordered hits by family.

Bulk eligibility depends on surrounding clauses.

**Compared paths** · ToParentBlockJoinQuery.java:165–175 vs exec/bulk.rs:1613–1616,exec/join.rs:257–285

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L165 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L165`) · M29658

<a id="pjoin5-to_parent_explain_gate"></a>
## To parent explain gate

Both advance exactly to the requested parent before explaining its children. A missing scorer, bitmap or parent match produces a no-match explanation.

Rust rebuilds the explanation context separately from ordinary search.

**Compared paths** · ToParentBlockJoinQuery.java:191–198 vs exec/join.rs:1008–1026,1137–1152

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L191 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L191`) · M29661

<a id="pjoin5-to_parent_matches_count"></a>
## To parent matches count

Matches verifies the parent through an exact seek with any two-phase confirmation and emits no term positions. Java declines a count shortcut and ordinary Rust fallback counts unscored hits.

Single-document matches ignore deletions at scorer level.

**Compared paths** · ToParentBlockJoinQuery.java:200–224 vs matches.rs:627–630,646–671,lib.rs:2395–2410

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L200 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L200`) · M29662, M29663

<a id="pjoin5-to_parent_approximation"></a>
## To parent approximation

Advance finds the preceding boundary, advances to the first possible child and selects the first parent strictly after that candidate. Next uses parent plus one and cost delegates to the child.

Boundary probes can span multiple words.

**Compared paths** · ToParentBlockJoinQuery.java:233–267 vs exec/join.rs:64–94,310–332,366–379

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L233 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L233`) · M29664, M29665, M29666, M29667, M29668

<a id="pjoin5-to_parent_confirmation"></a>
## To parent confirmation

Confirmation tests child candidates before the parent until the first true match and leaves that child positioned for scoring. Both estimate child match cost plus ten.

Rejection may test every candidate in a block.

**Compared paths** · ToParentBlockJoinQuery.java:276–298 vs exec/join.rs:380–396

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L276 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L276`) · M29669, M29670, M29671

<a id="pjoin5-parent_reduction"></a>
## Parent reduction

The first child resets a double accumulator and frequency. Subsequent children update the total or extrema, preserving Java signed zeros and NaN. Average divides before narrowing to float.

None uses zero. Valid block size bounds frequency.

**Compared paths** · ToParentBlockJoinQuery.java:306–346 vs exec/join.rs:96–182

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L306 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L306`) · M29672, M29673, M29674, M29675

<a id="pjoin5-parent_scorer"></a>
## Parent scorer

The parent scorer records its child, boundaries, aggregate and doc position. Child two-phase status determines whether the parent approximation needs confirmation.

Java exposes a BLOCK_JOIN child descriptor. Rust stores the child directly.

**Compared paths** · ToParentBlockJoinQuery.java:359–400 vs exec/join.rs:287–308,366–396

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L359 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L359`) · M29676, M29677, M29678, M29679, M29680

<a id="pjoin5-parent_score_walk"></a>
## Parent score walk

Scoring consumes remaining confirmed child hits up to the parent and reuses the aggregate when the cursor has already passed. Both check for a matching parent at the boundary.

None can leave the child cursor behind the parent, limiting validation.

**Compared paths** · ToParentBlockJoinQuery.java:402–405,422–454 vs exec/join.rs:334–356,397–399

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L402 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L402`) · M29681, M29684

<a id="pjoin5-parent_score_bounds"></a>
## Parent score bounds

None delegates the maximum score. Other modes report infinity. Minimum competitive scores reach the child for None or Max.

Threshold forwarding assumes a compatible collector.

**Compared paths** · ToParentBlockJoinQuery.java:407–420 vs exec/join.rs:400–414

**Commits** · `e54b44e37`, `1fff90f5e`

- ToParentBlockJoinQuery.java L407 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L407`) · M29682, M29683

<a id="pjoin5-parent_child_details"></a>
## Parent child details

Both explain each document in the parent block, count matches and report global boundaries. Min selects the worst child detail, other modes the best. Rust clones a new best explanation.

Total work depends on the explanation cost of every probed child.

**Compared paths** · ToParentBlockJoinQuery.java:460–501 vs exec/join.rs:358–363,970–986,1026–1063

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L460 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L460`) · M29685, M29686

<a id="pjoin5-parent_bulk_state"></a>
## Parent bulk state

Bulk collection owns the child scorer and parent mask, delegates cost and keeps a per-batch accumulator. The final pending parent is flushed at batch end.

The Rust collector uses a concrete forwarding wrapper around its parent collector.

**Compared paths** · ToParentBlockJoinQuery.java:505–523,553–556 vs exec/join.rs:417–431,492–531

**Commits** · `e54b44e37`, `ea3011c85`, `72afa2036`

- ToParentBlockJoinQuery.java L505 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L505`) · M29687, M29688, M29689, M29692

<a id="pjoin5-parent_bulk_ranges"></a>
## Parent bulk ranges

Both extend scoring to complete families using preceding boundaries at each end, skip empty intervals and report exhaustion at the bitmap length. Rust checks the collector error after child scoring and before final flush.

The requested upper bound is exclusive. Child scoring can span multiple families per call.

**Compared paths** · ToParentBlockJoinQuery.java:525–551 vs exec/join.rs:433–489

**Commits** · `e54b44e37`, `ea3011c85`

- ToParentBlockJoinQuery.java L525 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L525`) · M29690, M29691

<a id="pjoin5-parent_bulk_score"></a>
## Parent bulk score

Ordered child hits accumulate within each parent. A boundary change emits the previous score and resets the accumulator. Rust receives scores directly and forwards competitive thresholds for Max.

None uses ordinary iteration. The Rust callback records a parent collision for later propagation.

**Compared paths** · ToParentBlockJoinQuery.java:558–615 vs exec/join.rs:511–574

**Commits** · `e54b44e37`

- ToParentBlockJoinQuery.java L558 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L558`) · M29693, M29694, M29695, M29696

