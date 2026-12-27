# Interval iterators

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qinterval-qinterval_doc_heap"></a>
## Qinterval doc heap

Zero-based heap of child indices parallels document IDs starting at −1 and equal-doc links. Parent and left-child shifts, strict ordering and left tie retention implement logarithmic sifts. Total cost sums child estimates.

Linear heap state. Estimates do not predict positional work.

**Compared paths** · intervals/iterators.rs:371–405,467–509 ↔ intervals/DisiPriorityQueue.java:32–56,97–157

**Commits** · `e6a886daa`

- iterators.rs L371 (`crates/lucene-search/src/intervals/iterators.rs#L371`) · M77159, M77160, M77161, M77162, M77163, M77167, M77168

<a id="qinterval-qinterval_doc_ties"></a>
## Qinterval doc ties

Prepend matching descendants of the minimum recursively. Rust gathers equal indices in reusable scratch or selects the pair directly for tiny queues. Work follows ties and their boundary, with logarithmic recursion depth.

Requires valid heap order. Equivalent tie collections do not generally ensure identical later traversal.

**Compared paths** · intervals/iterators.rs:409–465 ↔ intervals/DisiPriorityQueue.java:61–94

**Commits** · `e6a886daa`, `2e2170b21`, `f68e9613f`

- iterators.rs L409 (`crates/lucene-search/src/intervals/iterators.rs#L409`) · M77164, M77165, M77166

<a id="qinterval-qinterval_union_approx"></a>
## Qinterval union approx

Next moves every root still on the previous doc. Advance skips all roots below target. Each moved child updates its doc key and sifts down.

Underlying skip costs plus at most logarithmic work per moved child.

**Compared paths** · intervals/iterators.rs:512–546 ↔ DisjunctionDISIApproximation.java:33–72

**Commits** · `e6a886daa`

- iterators.rs L512 (`crates/lucene-search/src/intervals/iterators.rs#L512`) · M77169, M77170

<a id="qinterval-qinterval_intersection"></a>
## Qinterval intersection

Sort by cost, alternate the two cheapest leads until equal, then advance each lagging follower. On overshoot restart the first lead at that document. Doc and cost come from the lead.

O(n log n) setup and at most linear probes per aligned lead pair. Positional checks are separate.

**Compared paths** · intervals/iterators.rs:564–612 ↔ ConjunctionIntervalIterator.java:31–68, core ConjunctionDISI.java:157–213

**Commits** · `e6a886daa`

- iterators.rs L564 (`crates/lucene-search/src/intervals/iterators.rs#L564`) · M77171, M77172, M77173, M77174, M77175, M77176

<a id="qinterval-qinterval_costs"></a>
## Qinterval costs

Sum child match costs. Term estimate combines a fixed 256 with seven times average frequency computed from total frequency and document frequency.

Linear aggregation, constant per term. Heuristics for available position statistics.

**Compared paths** · intervals/iterators.rs:616–633 ↔ ConjunctionIntervalIterator.java:31–68, TermIntervalsSource.java:272–293

**Commits** · `e6a886daa`

- iterators.rs L616 (`crates/lucene-search/src/intervals/iterators.rs#L616`) · M77177, M77178

<a id="qinterval-qinterval_term_doc"></a>
## Qinterval term doc

Document movement resets position bookkeeping, with −1 before a position and exhaustion sentinel at end. Single-position bounds coincide and gaps are zero. Exposes document frequency and match cost.

Constant metadata per cursor. Position storage depends on access mode.

**Compared paths** · intervals/iterators.rs:671–681,756–784,803–805 ↔ TermIntervalsSource.java:73–133

**Commits** · `e6a886daa`, `2e2170b21`

- iterators.rs L671 (`crates/lucene-search/src/intervals/iterators.rs#L671`) · M77179, M77182, M77183, M77184, M77185, M77186, M77187, M77188, M77190

<a id="qinterval-qinterval_term_position"></a>
## Qinterval term position

Inline available block deltas, fall back to one-position reads for cursors or load a document vector once for the alternate representation. Filtered terms seek successive eligible payloads. Java calls nextPosition on demand.

Per-document iteration scales with frequency and predicate cost. Storage depends on backing postings.

**Compared paths** · intervals/iterators.rs:686–751,789–802 ↔ TermIntervalsSource.java:114–133, PayloadFilteredTermIntervalsSource.java:117–139

**Commits** · `e6a886daa`, `2e2170b21`, `1561bf12a`

- iterators.rs L686 (`crates/lucene-search/src/intervals/iterators.rs#L686`) · M77180, M77181, M77189

<a id="qinterval-qinterval_term_open"></a>
## Qinterval term open

Check position capability, distinguish absent fields and terms, look up postings and initialize the cursor and costs. Rust chooses a streaming path for eligible nonsingletons and a separate representation otherwise.

Leaf-local decisions. Payload capability and actual payload presence differ.

**Compared paths** · intervals/iterators.rs:810–876 ↔ TermIntervalsSource.java:49–70, PayloadFilteredTermIntervalsSource.java:46–72

**Commits** · `e6a886daa`, `2e2170b21`

- iterators.rs L810 (`crates/lucene-search/src/intervals/iterators.rs#L810`) · M77191, M77192, M77193

<a id="qinterval-qinterval_heap_order"></a>
## Qinterval heap order

Disjunction orders by earlier ends then later starts. Unordered uses earlier starts then later ends. The secondary tests admit equal boundaries.

Constant comparisons for constant-cost endpoint access. Equal bounds do not supply a stable ordinal.

**Compared paths** · intervals/iterators.rs:910–923 ↔ DisjunctionIntervalsSource.java:163–175, UnorderedIntervalsSource.java:108–115

**Commits** · `e6a886daa`

- iterators.rs L910 (`crates/lucene-search/src/intervals/iterators.rs#L910`) · M77194, M77195

<a id="qinterval-qinterval_union_doc"></a>
## Qinterval union doc

Union document heap supplies cost and matching children. Rust defers positional reset until the first requested interval, primes qualifying children and tracks the current child by index. Java locates the current child by lookup. Both sum child iterator costs here.

Deferral avoids priming skipped documents. Additional state scales with children.

**Compared paths** · intervals/iterators.rs:926–990,1057–1059 ↔ DisjunctionIntervalsSource.java:163–215,251–271

**Commits** · `e6a886daa`, `f68e9613f`

- iterators.rs L926 (`crates/lucene-search/src/intervals/iterators.rs#L926`) · M77196, M77197, M77198, M77199, M77200, M77201, M77202, M77207

<a id="qinterval-qinterval_union_positions"></a>
## Qinterval union positions

Expose current endpoints and gaps, advancing candidates that contain the prior emitted interval. Rust handles a sole remaining candidate in place and reorders larger queues after advancement.

Logarithmic heap work per changed candidate outside the single-candidate case. Read bounds only in the iterator's defined states.

**Compared paths** · intervals/iterators.rs:994–1056 ↔ DisjunctionIntervalsSource.java:190–201,224–247

**Commits** · `e6a886daa`, `1561bf12a`, `f68e9613f`

- iterators.rs L994 (`crates/lucene-search/src/intervals/iterators.rs#L994`) · M77203, M77204, M77205, M77206

<a id="qinterval-qinterval_conj_state"></a>
## Qinterval conj state

Bundle child cursors, conjunction approximation and aggregate cost. Kind hooks supply reset, endpoints, gaps and advancement. Inclusive width defaults to wrapping end minus start plus one.

Linear child storage. Concrete kinds determine positional work.

**Compared paths** · intervals/iterators.rs:1074–1097,1148–1156 ↔ ConjunctionIntervalIterator.java:25–74, IntervalIterator.java:38–96

**Commits** · `e6a886daa`, `80d7887d5`

- iterators.rs L1074 (`crates/lucene-search/src/intervals/iterators.rs#L1074`) · M77208, M77209, M77210, M77211, M77212, M77213, M77214, M77225

<a id="qinterval-qinterval_conj_delegate"></a>
## Qinterval conj delegate

Forward document operations to approximation and reset the kind only after successful movement. Delegate all positional operations to kind and expose saved costs.

Constant wrapper overhead besides underlying operations. Generic child types determine dispatch.

**Compared paths** · intervals/iterators.rs:1108–1145 ↔ ConjunctionIntervalIterator.java:25–74, IntervalIterator.java:38–96

**Commits** · `80d7887d5`, `2f17d2e7f`

- iterators.rs L1108 (`crates/lucene-search/src/intervals/iterators.rs#L1108`) · M77215, M77216, M77217, M77218, M77219, M77220, M77221, M77222, M77223, M77224

<a id="qinterval-qinterval_block"></a>
## Qinterval block

Reset endpoints to −1. Advance subsequent children strictly past their predecessor, require exact adjacency and restart the head on a gap. Return zero gaps over the contiguous span.

Up to one pass through children per failed head in addition to position skips.

**Compared paths** · intervals/iterators.rs:1165–1219 ↔ BlockIntervalsSource.java:92–140

**Commits** · `e6a886daa`, `80d7887d5`

- iterators.rs L1165 (`crates/lucene-search/src/intervals/iterators.rs#L1165`) · M77226, M77227, M77228, M77229, M77230, M77231, M77232

<a id="qinterval-qinterval_ordered"></a>
## Qinterval ordered

Prime the first child, resume the saved follower index, enforce strict order and advance the first child to minimize while bounded by the prior last start. Compute slop from the outer span and member widths and capture submatches before advancing.

Linear width work per candidate plus monotone cursor movement. Callback expense depends on consumer.

**Compared paths** · intervals/iterators.rs:1231–1335 ↔ OrderedIntervalsSource.java:101–192

**Commits** · `e6a886daa`, `f68e9613f`

- iterators.rs L1231 (`crates/lucene-search/src/intervals/iterators.rs#L1231`) · M77233, M77234, M77235, M77236, M77237, M77238, M77239

<a id="qinterval-qinterval_unordered"></a>
## Qinterval unordered

Prime all children, maintain a min-start heap and maximum end, advance tied prior starts and minimize until the right edge changes or a cursor ends. Snapshot matches and compute gaps from widths.

O(k) width aggregation with O(log k) heap repairs for k children, plus submatch capture.

**Compared paths** · intervals/iterators.rs:1348–1458 ↔ UnorderedIntervalsSource.java:100–189

**Commits** · `e6a886daa`, `80d7887d5`

- iterators.rs L1348 (`crates/lucene-search/src/intervals/iterators.rs#L1348`) · M77240, M77241, M77242, M77243, M77244, M77245, M77246, M77247

<a id="qinterval-qinterval_pair_filter"></a>
## Qinterval pair filter

Prime the right cursor, then test inclusive relations with the left. Containment moves earlier right intervals, contained-by seeks a sufficient right end, overlap seeks an end reaching the left start. Accepted bounds and gaps come from the left.

Linear combined cursor advances within a common document. Each child may itself be composite.

**Compared paths** · intervals/iterators.rs:1478–1567 ↔ FilteringIntervalIterator.java:23–59, ContainingIntervalsSource.java:43–63, ContainedByIntervalsSource.java:43–64, OverlappingIntervalsSource.java:41–60

**Commits** · `e6a886daa`, `80d7887d5`

- iterators.rs L1478 (`crates/lucene-search/src/intervals/iterators.rs#L1478`) · M77248, M77249, M77250, M77251, M77252, M77253, M77254

<a id="qinterval-qinterval_msm_doc"></a>
## Qinterval msm doc

Union the document approximations and reset the positional queues at a new document. Seed active children by end, promote the required earliest ends to the start-ordered proximity heap and retain the maximum end. Expose stored span, gaps and aggregate costs.

Linear queue capacity. Documents can lack enough positional witnesses.

**Compared paths** · intervals/iterators.rs:1591–1641,1660–1684,1744–1746 ↔ MinimumShouldMatchIntervalsSource.java:156–213,273–328

**Commits** · `e6a886daa`

- iterators.rs L1591 (`crates/lucene-search/src/intervals/iterators.rs#L1591`) · M77255, M77256, M77257, M77259, M77260, M77261, M77262, M77263, M77264, M77265, M77267

<a id="qinterval-qinterval_msm_position"></a>
## Qinterval msm position

Discard previous equal starts, snapshot candidate slop and rotate the lead through the background queue until the right edge changes. Current witnesses include the lead and eligible ends. Rust gathers indices in a new vector while Java clears a collection.

Width work scales with selected children. Queue updates are logarithmic and witness collection depends on active entries.

**Compared paths** · intervals/iterators.rs:1645–1656,1685–1743 ↔ MinimumShouldMatchIntervalsSource.java:217–270

**Commits** · `e6a886daa`

- iterators.rs L1645 (`crates/lucene-search/src/intervals/iterators.rs#L1645`) · M77258, M77266

<a id="qinterval-qinterval_repeat_window"></a>
## Qinterval repeat window

Keep a circular buffer of endpoint pairs. Clear it per document, prime all copies, then slide a pair per step until exhaustion. Document and match costs follow the underlying iterator.

Linear startup and memory in copies. One inner movement per steady-state slide.

**Compared paths** · intervals/iterators.rs:1765–1807,1838–1858 ↔ RepeatingIntervalsSource.java:128–140,171–225

**Commits** · `e6a886daa`

- iterators.rs L1765 (`crates/lucene-search/src/intervals/iterators.rs#L1765`) · M77268, M77269, M77270, M77271, M77272, M77273, M77274, M77279, M77280

<a id="qinterval-qinterval_repeat_width"></a>
## Qinterval repeat width

Read the oldest start and newest end across wraparound. Both compute width by summing start minus end plus one for each pair, and gaps as outer span less this width.

O(copies) width and gap computation. The subtraction order is inherited and may matter for wider members.

**Compared paths** · intervals/iterators.rs:1808–1837 ↔ RepeatingIntervalsSource.java:144–167

**Commits** · `e6a886daa`

- iterators.rs L1808 (`crates/lucene-search/src/intervals/iterators.rs#L1808`) · M77275, M77276, M77277, M77278

<a id="qinterval-qinterval_predicate"></a>
## Qinterval predicate

Forward document and interval accessors and repeatedly advance until gaps or inclusive endpoint length passes its configured maximum. Rust also supports a script predicate.

One predicate evaluation per candidate, with script cost dependent on user logic.

**Compared paths** · intervals/iterators.rs:1879–1937 ↔ IntervalFilter.java:27–87, FilteredIntervalsSource.java:38–73,97–105

**Commits** · `e6a886daa`, `8b9f839a0`

- iterators.rs L1879 (`crates/lucene-search/src/intervals/iterators.rs#L1879`) · M77281, M77282, M77283, M77284, M77285, M77286, M77287, M77288, M77289, M77290, M77291

<a id="qinterval-qinterval_difference_doc"></a>
## Qinterval difference doc

First cursor leads and supplies bounds, gaps and document cost. Align a lagging second cursor on reset and retain whether it matches. Match cost combines both children.

Constant wrapper state. Secondary advance cost depends on gaps.

**Compared paths** · intervals/iterators.rs:1962–2004,2048–2050 ↔ RelativeIterator.java:22–80

**Commits** · `e6a886daa`

- iterators.rs L1962 (`crates/lucene-search/src/intervals/iterators.rs#L1962`) · M77292, M77293, M77294, M77295, M77296, M77297, M77298, M77299, M77300, M77302

<a id="qinterval-qinterval_difference_position"></a>
## Qinterval difference position

Return first intervals directly on a missing secondary doc. Otherwise advance the secondary to the corresponding containment or overlap boundary and suppress positive relations.

Combined linear cursor movement on ordered interval streams. Inclusive overlap includes touching endpoints.

**Compared paths** · intervals/iterators.rs:2005–2047 ↔ NotContainingIntervalsSource.java:70–85, NotContainedByIntervalsSource.java:70–84, NonOverlappingIntervalsSource.java:65–80

**Commits** · `e6a886daa`

- iterators.rs L2005 (`crates/lucene-search/src/intervals/iterators.rs#L2005`) · M77301

<a id="qinterval-qinterval_extend"></a>
## Qinterval extend

Track whether a position has been requested on this document. Keep initial and exhausted sentinels, clamp extension at zero and cap overflowing right boundaries below exhaustion. Delegate child gaps and costs.

Constant arithmetic per bound, separate from offset metadata reported by Matches.

**Compared paths** · intervals/iterators.rs:2066–2132 ↔ ExtendedIntervalIterator.java:46–117

**Commits** · `e6a886daa`

- iterators.rs L2066 (`crates/lucene-search/src/intervals/iterators.rs#L2066`) · M77303, M77304, M77305, M77306, M77307, M77308, M77309, M77310, M77311, M77312

<a id="qinterval-qinterval_offset"></a>
## Qinterval offset

Delegate movement and costs, project a single point before the start or after the end, clip lower and upper endpoints, preserve sentinel states and report zero gaps.

Constant wrapper state. Returned points can lie outside actual token occurrences.

**Compared paths** · intervals/iterators.rs:2143–2201 ↔ OffsetIntervalsSource.java:37–132

**Commits** · `e6a886daa`

- iterators.rs L2143 (`crates/lucene-search/src/intervals/iterators.rs#L2143`) · M77313, M77314, M77315, M77316, M77317, M77318, M77319, M77320, M77321, M77322

<a id="qinterval-qinterval_root"></a>
## Qinterval root

A generic sink accepts specialized block, ordered, unordered and paired filter roots. Rust selects concrete term or mixed children where possible and otherwise falls back to boxed iterators. Java obtains an IntervalIterator from each source.

Shape selection and initialization depend on the source tree. No measured dispatch savings inferred.

**Compared paths** · intervals/iterators.rs:2212–2303 ↔ IntervalQuery.java:189–196, ConjunctionIntervalsSource.java:47–59

**Commits** · `80d7887d5`, `b97c527f0`, `2f17d2e7f`

- iterators.rs L2212 (`crates/lucene-search/src/intervals/iterators.rs#L2212`) · M77323, M77324, M77325

<a id="qinterval-qinterval_shapes"></a>
## Qinterval shapes

Track root choices using a thread-local array of seventeen counters and expose the instrumentation snapshot separately from iteration.

Fixed counter count per participating thread. Local counts are not corpus-wide usage evidence.

**Compared paths** · intervals/iterators.rs:2379–2397 ↔ IntervalQuery.java:189–196, no Java counter counterpart

**Commits** · `2f17d2e7f`

- iterators.rs L2379 (`crates/lucene-search/src/intervals/iterators.rs#L2379`) · M77326, M77327

<a id="qinterval-qinterval_dispatch"></a>
## Qinterval dispatch

Dispatch source variants recursively. Check position and payload capability, expand matching terms with a limit check, prune absent children by operator and minimum cardinality, and compose unary transforms, fixed fields, positive pairs and differences.

Work depends on visited source nodes and dictionary expansion. An expansion bound does not bound postings volume.

**Compared paths** · intervals/iterators.rs:2402–2562 ↔ MultiTermIntervalsSource.java:58–81, PayloadFilteredTermIntervalsSource.java:46–67, MinimumShouldMatchIntervalsSource.java:51–62

**Commits** · `e6a886daa`, `15bddfec0`

- iterators.rs L2402 (`crates/lucene-search/src/intervals/iterators.rs#L2402`) · M77328

<a id="qinterval-qinterval_leaf_specialize"></a>
## Qinterval leaf specialize

Recognize all-term or term-disjunction leaves, collect term references for eligible alternatives, skip absent disjuncts and preserve boxed fallback for other shapes. Mixed shapes may inspect alternatives twice.

Linear classification in inspected children plus postings setup. Rejection of a specialization does not imply absence.

**Compared paths** · intervals/iterators.rs:2566–2649 ↔ DisjunctionIntervalsSource.java:70–81, MinimizingConjunctionIntervalsSource.java:42–51

**Commits** · `1561bf12a`, `f68e9613f`, `2f17d2e7f`

- iterators.rs L2566 (`crates/lucene-search/src/intervals/iterators.rs#L2566`) · M77329, M77330, M77331

<a id="qinterval-qinterval_child_presence"></a>
## Qinterval child presence

Require every child for intersections and both for positive binary operations. Return the first child unchanged for difference against an absent second. Stop construction when required children are absent.

Linear in children opened before the first decisive absence.

**Compared paths** · intervals/iterators.rs:2653–2700 ↔ ConjunctionIntervalsSource.java:47–56, DifferenceIntervalsSource.java:39–48

**Commits** · `e6a886daa`

- iterators.rs L2653 (`crates/lucene-search/src/intervals/iterators.rs#L2653`) · M77332, M77333, M77334

<a id="qinterval-qinterval_fixture"></a>
## Qinterval fixture

Test helpers build a one-document term fixture with payloads and offsets, supply a fallback query, and collect reported endpoints at document five.

Fixture intent only. No index I/O or timing claim.

**Compared paths** · intervals/matches/tests.rs:5–67 ↔ IntervalQuery.java:171–185, TermIntervalsSource.java:164–223

**Commits** · `4d828c1f2`

- tests.rs L5 (`crates/lucene-search/src/intervals/matches/tests.rs#L5`) · M77335, M77336, M77337, M77338, M77339, M77340

<a id="qinterval-qinterval_leaf_contract"></a>
## Qinterval leaf contract

Checks term attribution and refusal of a query for filtered leaves with adapter fallback.

Source intent only, no tests run.

**Compared paths** · intervals/matches/tests.rs:70–91 ↔ TermIntervalsSource.java:164–223, PayloadFilteredTermIntervalsSource.java:181–241

**Commits** · `4d828c1f2`

- tests.rs L70 (`crates/lucene-search/src/intervals/matches/tests.rs#L70`) · M77341

<a id="qinterval-qinterval_combination_contract"></a>
## Qinterval combination contract

Checks conjunction bounds, offsets and submatches and exercises phrase, missing children, at-least and containment combinations.

Small fixture assertions only. No tests run.

**Compared paths** · intervals/matches/tests.rs:94–141 ↔ ConjunctionMatchesIterator.java:86–126, MinimumShouldMatchIntervalsSource.java:51–62

**Commits** · `4d828c1f2`

- tests.rs L94 (`crates/lucene-search/src/intervals/matches/tests.rs#L94`) · M77342

<a id="qinterval-qinterval_repeat_contract"></a>
## Qinterval repeat contract

Checks current disjunct attribution and width, gaps and delegation for repeated occurrences.

Test intent only. No tests run.

**Compared paths** · intervals/matches/tests.rs:144–174 ↔ DisjunctionIntervalsSource.java:190–201, RepeatingIntervalsSource.java:144–167

**Commits** · `4d828c1f2`

- tests.rs L144 (`crates/lucene-search/src/intervals/matches/tests.rs#L144`) · M77343

<a id="qinterval-qinterval_wrapper_contract"></a>
## Qinterval wrapper contract

Checks reported offsets when extension hides source offsets, and behavior through offset and fixed-field wrappers.

Source assertions only. No tests run.

**Compared paths** · intervals/matches/tests.rs:177–205 ↔ ExtendedIntervalIterator.java:46–117, OffsetIntervalsSource.java:37–132

**Commits** · `4d828c1f2`

- tests.rs L177 (`crates/lucene-search/src/intervals/matches/tests.rs#L177`) · M77344

<a id="qinterval-qinterval_wrap_contract"></a>
## Qinterval wrap contract

Exercises exposing a Matches iterator as an iterator confined to one document and checks exhausted state transitions.

Source assertions only. No tests run.

**Compared paths** · intervals/matches/tests.rs:208–226 ↔ IntervalMatches.java:92–189

**Commits** · `4d828c1f2`

- tests.rs L208 (`crates/lucene-search/src/intervals/matches/tests.rs#L208`) · M77345

<a id="qinterval-qinterval_matches_interface"></a>
## Qinterval matches interface

Expose movement, positional and byte offsets, submatches and query plus width and gaps. Rust shares one mutable cursor via reference counting with runtime borrow checks.

Interface declarations and constant-size shared handle only. Child ownership determines retained data.

**Compared paths** · intervals/matches.rs:40–57 ↔ IntervalMatchesIterator.java:28–42, core MatchesIterator.java:27–94

**Commits** · `e6a886daa`

- matches.rs L40 (`crates/lucene-search/src/intervals/matches.rs#L40`) · M77346, M77347, M77348, M77349, M77350, M77351, M77352, M77353, M77354, M77355

<a id="qinterval-qinterval_matches_adapter"></a>
## Qinterval matches adapter

Adapt interval matches to ordinary Matches. Delegate movement, bounds, offsets and children while preserving a captured query for the plain interface. Provide explicit unsupported-query error construction.

Wrapper operations share child state. Query metadata is fixed when adapted.

**Compared paths** · intervals/matches.rs:67–98 ↔ IntervalQuery.java:171–185, core FilterMatchesIterator.java:27–71

**Commits** · `e6a886daa`

- matches.rs L67 (`crates/lucene-search/src/intervals/matches.rs#L67`) · M77356, M77357, M77358, M77359, M77360, M77361, M77362, M77363, M77364

<a id="qinterval-qinterval_matches_singleton"></a>
## Qinterval matches singleton

Prefer existing submatches. Otherwise expose the positioned child as a one-shot singleton without advancing its underlying interval. Delegate positional and attribution information to the held view.

One-shot state is constant. Consume while the underlying match remains positioned.

**Compared paths** · intervals/matches.rs:109–150 ↔ ConjunctionMatchesIterator.java:86–126

**Commits** · `e6a886daa`

- matches.rs L109 (`crates/lucene-search/src/intervals/matches.rs#L109`) · M77365, M77366, M77367, M77368, M77369, M77370, M77371, M77372

<a id="qinterval-qinterval_matches_term"></a>
## Qinterval matches term

Advance an occurrence index over a shared list. Apply optional payload filtering, expose current offsets and coincident endpoints, no child, width one and gaps zero. Filtered cases can refuse attribution. Java consumes positions from postings.

Traversal scales with occurrences examined. Construction of the shared list happens outside the cursor.

**Compared paths** · intervals/matches.rs:169–222 ↔ TermIntervalsSource.java:164–223, PayloadFilteredTermIntervalsSource.java:181–241

**Commits** · `e6a886daa`

- matches.rs L169 (`crates/lucene-search/src/intervals/matches.rs#L169`) · M77373, M77374, M77375, M77376, M77377, M77378, M77379, M77380, M77381, M77382

<a id="qinterval-qinterval_matches_multi"></a>
## Qinterval matches multi

Delegate movement, endpoints, offsets and children to disjunctive matches. Expose the enclosing query with unit width and zero gaps. Rust clones the clause into a shared query handle.

Movement depends on active expansions. Query cloning cost depends on clause shape.

**Compared paths** · intervals/matches.rs:232–258 ↔ MultiTermIntervalsSource.java:105–153

**Commits** · `e6a886daa`

- matches.rs L232 (`crates/lucene-search/src/intervals/matches.rs#L232`) · M77383, M77384, M77385, M77386, M77387, M77388, M77389, M77390, M77391

<a id="qinterval-qinterval_matches_wrap"></a>
## Qinterval matches wrap

One-document adapter tracks pre-document, active, positions exhausted and documents exhausted states. Cost one, advance accepts the target document and position access switches to the exhaustion sentinel after intervals.

Only the assigned document and bound accessors are covered here. Inner advancement is separate.

**Compared paths** · intervals/matches.rs:284–329 ↔ IntervalMatches.java:92–189

**Commits** · `e6a886daa`

- matches.rs L284 (`crates/lucene-search/src/intervals/matches.rs#L284`) · M77392, M77393, M77394, M77395, M77396, M77397, M77398

