# Interval factories, scoring and minimum matches

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries16-pq16_sigmoid_key"></a>
## Pq16 sigmoid key

Java compares and hashes pivot and exponent and formats both. Rust derives comparison and debug rendering including the double-precision derived power.

For validated inputs the power is derived from the other two fields. Function identity and enclosing query identity are distinct.

**Compared paths** · IntervalScoreFunction.java:149–165 ↔ intervals/mod.rs:1252–1259,1273–1292,1332–1351,1364–1369

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L149 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L149`) · M33228, M33229, M33230

<a id="pqueries16-pq16_score_state"></a>
## Pq16 score state

Carry the iterator, minimum extent, boost and scoring model. Cache frequency by docID starting at the first confirmed interval. Add each reciprocal of max(1,length−extent+1) in double precision then round the running sum to float. Maximum score is boost.

Rust dispatches the full sum to the iterator type. Cost scales with emitted intervals and their traversal. Subsequent reads reuse the sum.

**Compared paths** · IntervalScorer.java:36–69,91–94 ↔ exec/intervals.rs:16–60,79–86,103–112 and intervals/iterators.rs:46–60

**Commits** · `e6a886daa`, `2507b57b2`, `80d7887d5`

- IntervalScorer.java L36 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScorer.java#L36`) · M33231, M33232, M33233, M33234, M33235, M33240

<a id="pqueries16-pq16_two_phase"></a>
## Pq16 two phase

Java wraps the approximation with a TwoPhaseIterator and an exact iterator view. Rust forwards raw movement and exact_next calls confirm. Confirmation asks for one interval and match cost is delegated.

Confirmation advances position state. Scoring relies on confirmation having taken place.

**Compared paths** · IntervalScorer.java:71–89 ↔ exec/intervals.rs:57–78 and exec/mod.rs:469–481

**Commits** · `e6a886daa`, `80d7887d5`

- IntervalScorer.java L71 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScorer.java#L71`) · M33236, M33237, M33238, M33239

<a id="pqueries16-pq16_term_factory"></a>
## Pq16 term factory

Java's utility constructor is private. Rust groups associated factories on a unit type. String and byte overloads map to owned bytes. The payload variant stores a shared predicate over an optional payload.

Payload and position availability are checked when opening a field. Payload filtering occurs during iteration.

**Compared paths** · Intervals.java:66–92 ↔ intervals/mod.rs:60–83,768–787 and intervals/iterators.rs:2409–2428

**Commits** · `e6a886daa`, `2e2170b21`

- Intervals.java L66 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L66`) · M33241, M33242, M33243, M33244, M33245

<a id="pqueries16-pq16_phrase_factory"></a>
## Pq16 phrase factory

One term or source returns directly. Otherwise map terms to leaves, pull disjunctions up through lists of alternatives, flatten nested blocks and build an OR. Expansion checks product size.

Cost depends on the number and size of combinations. The initial expansion product contains one empty list.

**Compared paths** · Intervals.java:97–116 and BlockIntervalsSource.java:34–55 ↔ intervals/mod.rs:726–755,789–807,1205–1215

**Commits** · `e6a886daa`

- Intervals.java L97 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L97`) · M33246, M33247

<a id="pqueries16-pq16_or_factory"></a>
## Pq16 or factory

Array and list overloads default rewrite to true. Simplify nested disjunctions, remove duplicates and unwrap a sole child. Java uses a HashSet and Rust preserves encounter order in a vector.

The rewrite flag controls later pull-up. A child with rewrite disabled can remain nested, and equality cost depends on nesting.

**Compared paths** · Intervals.java:123–152 and DisjunctionIntervalsSource.java:42–67,145–151 ↔ intervals/mod.rs:555–559,615–624,809–832,1238–1250

**Commits** · `e6a886daa`

- Intervals.java L123 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L123`) · M33248, M33249, M33250, M33251

<a id="pqueries16-pq16_prefix_wildcard"></a>
## Pq16 prefix wildcard

Java compiles prefix and wildcard automatons at construction. Rust stores pattern, limit and label and builds the matcher on leaves with the field. Prefix appends a star only to the label.

The Java overload supplies 128 by default. Rust accepts an explicit limit with 128 exposed as a constant.

**Compared paths** · Intervals.java:160–211 ↔ intervals/mod.rs:54–55,145–154,834–864 and exec/extended.rs:2442–2457

**Commits** · `e6a886daa`, `f272cb854`

- Intervals.java L160 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L160`) · M33252, M33253, M33254, M33255

<a id="pqueries16-pq16_regexp_range"></a>
## Pq16 regexp range

Java constructs regular-expression and binary range automatons. Rust validates regex text and saves it for leaf intersection. Range traversal seeks to the lower endpoint and stops at the upper. Inclusion flags are separate from displayed bounds.

Open bounds use null or None. Per-leaf regex parsing is distinct from the codec's compiled pattern cache.

**Compared paths** · Intervals.java:222–298 ↔ intervals/mod.rs:155–169,866–906 and exec/extended.rs:2458–2499

**Commits** · `e6a886daa`, `f272cb854`

- Intervals.java L222 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L222`) · M33256, M33257, M33258, M33259

<a id="pqueries16-pq16_fuzzy_automaton"></a>
## Pq16 fuzzy automaton

Validate edits zero through two and nonnegative prefix length, split by code points with prefix clipped to length, then build the requested Levenshtein automaton. The expert factory accepts an automaton. Java stores compiled form. Rust shares the automaton and binary flag and compiles for eligible leaves.

Enumeration requests one term past the expansion limit. Term count and automaton state count are separate.

**Compared paths** · Intervals.java:310–372 and MultiTermIntervalsSource.java:43–65 ↔ intervals/mod.rs:170–176,834–850,908–967, intervals/iterators.rs:2530–2559 and exec/extended.rs:2551–2560

**Commits** · `e6a886daa`, `b1446c567`, `15bddfec0`

- Intervals.java L310 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L310`) · M33260, M33261, M33262, M33263

<a id="pqueries16-pq16_width_gaps"></a>
## Pq16 width gaps

Maximum width uses inclusive endpoint distance. Maximum gaps filters pulled-up alternatives against reported gaps. Extension widens endpoints, clipping start to zero and reserving the maximum integer sentinel for exhaustion.

Reported gaps and outer width are distinct. Filters inspect intervals until acceptance or exhaustion.

**Compared paths** · Intervals.java:380–414, FilteredIntervalsSource.java:38–74 and ExtendedIntervalIterator.java:52–90 ↔ intervals/mod.rs:969–998 and intervals/iterators.rs:1888–1933,2094–2128

**Commits** · `e6a886daa`, `8b9f839a0`

- Intervals.java L380 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L380`) · M33264, M33265, M33266

<a id="pqueries16-pq16_order_factories"></a>
## Pq16 order factories

Ordered sources group consecutive equal runs. Unordered groups all equal children in encounter order with counts. Counts above one become repeats, named if the sole remaining child. No-overlap joins both orderings with OR.

Java retains child references and uses a linked hash map for unordered counts. Rust ordered grouping clones a representative and unordered grouping searches its vector.

**Compared paths** · Intervals.java:423–448, OrderedIntervalsSource.java:29–56 and UnorderedIntervalsSource.java:32–55 ↔ intervals/mod.rs:1000–1070,1217–1234

**Commits** · `e6a886daa`

- Intervals.java L423 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L423`) · M33267, M33268, M33269

<a id="pqueries16-pq16_field_overlap"></a>
## Pq16 field overlap

Fixing a field switches the field supplied to the child. Non-overlap advances on the minuend, preserving intervals when the other side has no matching doc. Overlap requires both document streams and checks inclusive endpoints.

The first operand supplies the emitted intervals. Cost includes advancing the reference as endpoints move.

**Compared paths** · Intervals.java:456–481 ↔ intervals/mod.rs:1072–1097 and intervals/iterators.rs:1477–1548,1944–2047,2470–2510

**Commits** · `e6a886daa`

- Intervals.java L456 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L456`) · M33270, M33271, M33272

<a id="pqueries16-pq16_within"></a>
## Pq16 within

Extend the reference symmetrically. notWithin applies non-overlap to that reference. within applies contained-by and follows the larger operand's pull-up rules.

Clipping and disjunction expansion follow the delegated implementations. No separate proximity score.

**Compared paths** · Intervals.java:494–512 ↔ intervals/mod.rs:1099–1115,1150–1157 and intervals/iterators.rs:2094–2128

**Commits** · `e6a886daa`

- Intervals.java L494 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L494`) · M33273, M33274

<a id="pqueries16-pq16_containment"></a>
## Pq16 containment

Pull up alternatives from the larger operand, grouping unit-extent alternatives together. Rebuild one predicate per alternative and combine by OR. Positive forms require both doc streams. Negative forms drive from their minuend.

Rust owns branch operands. Similar constructors do not establish that positive and negative positional predicates are complements at every boundary.

**Compared paths** · Intervals.java:522–562 and Disjunctions.java:66–95 ↔ intervals/mod.rs:704–722,757–766,1117–1157 and intervals/iterators.rs:1499–1548,2005–2046

**Commits** · `e6a886daa`

- Intervals.java L522 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L522`) · M33275, M33276, M33277, M33278

<a id="pqueries16-pq16_threshold_none"></a>
## Pq16 threshold none

A minimum equal to arity uses unordered conjunction. A larger minimum returns a no-match source with a diagnostic listing children. Otherwise retain threshold and ordered children. Explicit noIntervals records the reason.

The diagnostic formats all children. The factories compare against arity without checking a positive lower bound.

**Compared paths** · Intervals.java:567–579,599–601 ↔ intervals/mod.rs:1159–1179,1199–1202

**Commits** · `e6a886daa`

- Intervals.java L567 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L567`) · M33279, M33282

<a id="pqueries16-pq16_before_after"></a>
## Pq16 before after

Construct a one-position offset before the reference start or after its end, extend toward the chosen edge by the maximum signed integer, then test containment of the source.

The initial position and last non-sentinel endpoint are clipped. The factory delegates comparison to containment.

**Compared paths** · Intervals.java:582–592 and OffsetIntervalsSource.java:51–84 ↔ intervals/mod.rs:1181–1197 and intervals/iterators.rs:2094–2128,2164–2191

**Commits** · `e6a886daa`

- Intervals.java L582 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L582`) · M33280, M33281

<a id="pqueries16-pq16_analysis"></a>
## Pq16 analysis

The analyzer overload obtains a stream for text and field. Java uses a caching token filter as needed. Rust buffers token attributes, chooses no-match, one term, graph, synonyms or plain terms then combines with ordering and gap policy.

Storage scales with the token stream. Graph expansion has a separate cost. Rust's extra no-overlap mode is outside the boolean overload.

**Compared paths** · Intervals.java:618–647 ↔ intervals/builder.rs:41–107,139–184

**Commits** · `e6a886daa`, `8caa14ffc`, `d738eacf3`

- Intervals.java L618 (`java/queries/src/java/org/apache/lucene/queries/intervals/Intervals.java#L618`) · M33283, M33284

<a id="pqueries16-pq16_source_operations"></a>
## Pq16 source operations

Java provides segment intervals, document matches and visitation. Rust dispatches the enum, specializing common scorer roots and building document matches from gathered occurrences. Missing sources use None. The default extended-query visitor arm reports an opaque leaf.

Abstract declarations reviewed through concrete callers. Scorer and match setup have different storage requirements.

**Compared paths** · IntervalsSource.java:44–61 and IntervalQuery.java:127–132 ↔ intervals/iterators.rs:2220–2285,2402–2562, intervals/matches.rs:977–1209,1310–1337 and query_visitor.rs:585

**Commits** · `e6a886daa`, `80d7887d5`, `2e0ed42ae`

- IntervalsSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalsSource.java#L44`) · M33285, M33286, M33287

<a id="pqueries16-pq16_source_extent_pull"></a>
## Pq16 source extent pull

Rust dispatches minimum extent and pull-up by source variant. Conjunctions sum, disjunctions minimize, filtering generally delegates and binary predicates follow the emitted side. Pull-up distributes permitted alternatives and checks Cartesian product size.

Arithmetic follows signed wrapping and source-specific clipping. Minimum extent affects scoring and grouping of unit-length alternatives.

**Compared paths** · IntervalsSource.java:63–71 and Disjunctions.java:33–95 ↔ intervals/mod.rs:561–766

**Commits** · `e6a886daa`

- IntervalsSource.java L64 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalsSource.java#L64`) · M33288, M33289

<a id="pqueries16-pq16_source_key"></a>
## Pq16 source key

Java sources define equality, hash and text per class. Rust compares enum variants structurally including ordered lists and mutual membership for disjunctions. Structural hashing sorts and deduplicates disjunction child hashes while preserving length. Printed disjunction entries use Java-style order.

Hashing supports bucket selection. Exact equality still traverses operands. A source's text alone is not its identity.

**Compared paths** · IntervalsSource.java:73–80 and DisjunctionIntervalsSource.java:106–125 ↔ intervals/mod.rs:320–461,470–552 and query/partial.rs:227–230,412–524

**Commits** · `e6a886daa`, `3f59e1f06`

- IntervalsSource.java L73 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalsSource.java#L73`) · M33290, M33291, M33292

<a id="pqueries16-pq16_minimizing_intervals"></a>
## Pq16 minimizing intervals

Java asserts more than one child and calls the subclass combination function. Rust assembles ordered or unordered state on a common conjunction. Both open children in order, stop at a missing iterator and use a no-op callback when scoring.

One iterator slot per child. Empty arity and an absent field are distinct cases.

**Compared paths** · MinimizingConjunctionIntervalsSource.java:33–52 ↔ intervals/iterators.rs:1073–1083,1148–1156,1321–1335,1442–1458,2229–2259,2430–2434,2653–2665

**Commits** · `e6a886daa`, `2f17d2e7f`, `f68e9613f`

- MinimizingConjunctionIntervalsSource.java L33 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimizingConjunctionIntervalsSource.java#L33`) · M33293, M33294, M33295

<a id="pqueries16-pq16_minimizing_matches"></a>
## Pq16 minimizing matches

Each child supplies a caching match iterator. A callback captures current submatches as the minimizing iterator settles on a candidate. Require successful document advance and a first interval before returning the adapter.

Each callback visits all child caches. Rust uses shared mutable handles and starts with gathered occurrences.

**Compared paths** · MinimizingConjunctionIntervalsSource.java:54–76,87–101 ↔ intervals/iterators.rs:228–238 and intervals/matches.rs:537–545,1147–1175

**Commits** · `e6a886daa`

- MinimizingConjunctionIntervalsSource.java L54 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimizingConjunctionIntervalsSource.java#L54`) · M33296, M33298, M33299

<a id="pqueries16-pq16_source_visits"></a>
## Pq16 source visits

Java creates a parent interval query and requests a MUST visitor for minimizing conjunction or a SHOULD visitor for the threshold source. Each visits all children. Rust retains child structure while the extended interval query takes the leaf visitor arm.

Visitor traversal is separate from scorer construction. Internal sources do not each get a query visitor callback in this path.

**Compared paths** · MinimizingConjunctionIntervalsSource.java:78–85 and MinimumShouldMatchIntervalsSource.java:93–100 ↔ query_visitor.rs:525–585 and intervals/mod.rs:307–310

**Commits** · `e6a886daa`, `2e0ed42ae`

- MinimizingConjunctionIntervalsSource.java L78 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimizingConjunctionIntervalsSource.java#L78`) · M33297
- MinimumShouldMatchIntervalsSource.java L93 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L93`) · M33303

<a id="pqueries16-pq16_msm_intervals"></a>
## Pq16 msm intervals

Keep ordered sources and threshold. Open all children, omit missing ones and require at least the threshold before constructing disjunction and proximity queues. Rust reserves slots for all inputs before filtering.

Ordinary minimum is positive and below arity. Rust converts negative minima to zero. Iterator advancement is separate.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:44–63 ↔ intervals/mod.rs:1160–1178 and intervals/iterators.rs:1590–1612,2511–2529

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L44`) · M33300, M33301

<a id="pqueries16-pq16_msm_matches"></a>
## Pq16 msm matches

Java associates wrapped intervals with caching matches by identity map. Rust retains parallel indexed handles and wrapped iterators. Discard missing sources, verify minimum, install a caching callback then probe the document and first interval.

Storage depends on available children and cached submatches. Identity-map iteration and source order can differ on ties.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:65–91 ↔ intervals/matches.rs:538–545,761–824,1176–1208

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L65 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L65`) · M33302

<a id="pqueries16-pq16_msm_extent"></a>
## Pq16 msm extent

Collect and sort child minimum extents then sum the smallest requested number. Pull-up retains the threshold expression as one source. Rust clones it into the returned vector.

Extent calculation uses one temporary integer per source and a full sort. Pull-up keeps the threshold intact even with disjunctive children.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:102–119 ↔ intervals/mod.rs:599–611,699–700

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L102 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L102`) · M33304, M33305

<a id="pqueries16-pq16_msm_identity"></a>
## Pq16 msm identity

Format AtLeast with comma-joined child descriptions and a tilde before the threshold. Compare minimum and ordered child array preserving multiplicity. Structural hashing incorporates threshold and visits children in order.

Traversal and rendering costs depend on nested source size. Reordering sources can change identity even for the same minimum.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:121–136 ↔ intervals/mod.rs:438–447,470–476,545–548 and query/partial.rs:489–497

**Commits** · `e6a886daa`, `3f59e1f06`

- MinimumShouldMatchIntervalsSource.java L121 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L121`) · M33306, M33307

