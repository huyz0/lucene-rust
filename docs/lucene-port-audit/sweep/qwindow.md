# Span position windows, containment and disjunction

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qwindow-ordered_position"></a>
## Ordered position

Confirm child approximations before stretching. Replay first position once then advance the lead until the ordered gaps fit or a child exhausts. Both bounds hidden before replay and exhausted together. Return gap width and collect every subspan.

Two-phase match cost delegated to conjunction. Work depends on positions traversed, collection on child count.

**Compared paths** · spans/mod.rs:648–702 and NearSpansOrdered.java:63–152

**Commits** · `4f1a01cc0`

- mod.rs L648 (`crates/lucene-search/src/spans/mod.rs#L648`) · M81454, M81455, M81456, M81457, M81458, M81459, M81460, M81461

<a id="qwindow-unordered_window"></a>
## Unordered window

Seed one entry per child ordered by start then end. Advance only the minimum, updating total length and increasing maximum end. Compare enclosing length less total child lengths with slop using Java-width wrapping arithmetic.

Logarithmic heap repair. Both retain a running maximum even for a later shorter span.

**Compared paths** · spans/mod.rs:706–811 and NearSpansUnordered.java:45–122

**Commits** · `4f1a01cc0`, `2507b57b2`

- mod.rs L706 (`crates/lucene-search/src/spans/mod.rs#L706`) · M81462, M81463, M81464, M81465, M81466, M81467, M81468

<a id="qwindow-unordered_docs"></a>
## Unordered docs

Delegate candidate navigation and cost to conjunction. Require child confirmation then a matching window. Advertise two-phase unconditionally.

Rejected candidate avoids positional walk when a child fails.

**Compared paths** · spans/mod.rs:815–835 and ConjunctionSpans.java, NearSpansUnordered.java:111–123

**Commits** · `4f1a01cc0`

- mod.rs L815 (`crates/lucene-search/src/spans/mod.rs#L815`) · M81469, M81470, M81471, M81472, M81473, M81474, M81475

<a id="qwindow-unordered_output"></a>
## Unordered output

Return first window from confirmation then step to each accepted minimum. Bounds use pending and exhausted sentinels. Width is enclosing length and collection visits every child.

Width differs intentionally from ordered gap width in both implementations.

**Compared paths** · spans/mod.rs:836–884 and NearSpansUnordered.java:127–169

**Commits** · `4f1a01cc0`

- mod.rs L836 (`crates/lucene-search/src/spans/mod.rs#L836`) · M81476, M81477, M81478, M81479, M81480

<a id="qwindow-contain_walk"></a>
## Contain walk

Keep big then little. Containing advances little until its start catches up and checks end. Within advances big until its end catches up and checks start. Direction selects returned source.

One shared Rust loop per direction for confirmation and next match. Both cursors advance monotonically.

**Compared paths** · spans/mod.rs:901–953 and SpanContainingQuery.java:91–134, SpanWithinQuery.java:90–131

**Commits** · `4f1a01cc0`, `2507b57b2`

- mod.rs L901 (`crates/lucene-search/src/spans/mod.rs#L901`) · M81481, M81482, M81483

<a id="qwindow-contain_docs"></a>
## Contain docs

Use conjunction doc movement and match cost. After child success clear exhaustion and remember first accepted source position.

Two-phase confirmation can stop after one match per candidate.

**Compared paths** · spans/mod.rs:957–985 and ConjunctionSpans.java, ContainSpans.java

**Commits** · `4f1a01cc0`

- mod.rs L957 (`crates/lucene-search/src/spans/mod.rs#L957`) · M81484, M81485, M81486, M81487, M81488, M81489, M81490

<a id="qwindow-contain_output"></a>
## Contain output

Expose chosen source after first replay. Hide coordinates until then and set both exhausted together. Width follows chosen source but both contribute to collection in big then little order.

No need to buffer every enclosing pair.

**Compared paths** · spans/mod.rs:986–1023 and ContainSpans.java:36–59, SpanWithinQuery.java:113–130

**Commits** · `4f1a01cc0`

- mod.rs L986 (`crates/lucene-search/src/spans/mod.rs#L986`) · M81491, M81492, M81493, M81494, M81495

<a id="qwindow-or_heap"></a>
## Or heap

Store doc IDs, links and match markers in parallel arrays. Heap uses strict doc comparisons and prefers left on ties. Sum costs and weight confirmation by at least one per approximate child, falling back to all position costs when none approximate.

Linear state per union. Rust computes costs up front. Heap repair logarithmic.

**Compared paths** · spans/mod.rs:1054–1143 and SpanOrQuery.java:180–276, SpanDisiPriorityQueue.java

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- mod.rs L1054 (`crates/lucene-search/src/spans/mod.rs#L1054`) · M81496, M81497, M81498, M81499

<a id="qwindow-or_list"></a>
## Or list

Follow equal-doc heap descendants and prepend links including the last unpaired child. Rust then copies linked indices into a reusable list in traversal order.

Additional pass over ties versus Java links. Buffer reuse avoids allocating on each ordinary successful call.

**Compared paths** · spans/mod.rs:1147–1187 and SpanDisiPriorityQueue.java topList

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- mod.rs L1147 (`crates/lucene-search/src/spans/mod.rs#L1147`) · M81500, M81501

<a id="qwindow-or_fill"></a>
## Or fill

Use start then end order. Respect negative markers and verify previously untested approximations before advancing included children to their first positions.

Queue fill follows contributing alternatives. Java uses the same delayed confirmation.

**Compared paths** · spans/mod.rs:1189–1224 and SpanOrQuery.java:303–336, SpanPositionQueue.java

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- mod.rs L1189 (`crates/lucene-search/src/spans/mod.rs#L1189`) · M81502, M81503

<a id="qwindow-or_docs"></a>
## Or docs

Invalidate position leader and repair heap after advancing each tied minimum for next doc or every minimum below target for advance. Cost is precomputed sum.

Assumes forward targets. Each advanced child incurs at most logarithmic heap work.

**Compared paths** · spans/mod.rs:1228–1258 and SpanOrQuery.java:180–225

**Commits** · `4f1a01cc0`

- mod.rs L1228 (`crates/lucene-search/src/spans/mod.rs#L1228`) · M81504, M81505, M81506, M81507

<a id="qwindow-or_confirm"></a>
## Or confirm

Stop on exact child or first confirmed approximation. Mark failed and successful approximations by document and defer other checks until position demand. Expose precomputed phase and cost.

Early success saves confirmations though the tied list is assembled first.

**Compared paths** · spans/mod.rs:1261–1290 and SpanOrQuery.java:227–257,281–301

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- mod.rs L1261 (`crates/lucene-search/src/spans/mod.rs#L1261`) · M81508, M81509, M81510

<a id="qwindow-or_positions"></a>
## Or positions

Fill once then advance winning span and repair position heap. Delegate bounds, width and collection to winner. Unpositioned bounds are minus one. Rust supplies zero width without a winner.

Pre-position width outside normal caller contract. No deduplication of coincident spans.

**Compared paths** · spans/mod.rs:1291–1326 and SpanOrQuery.java:338–367

**Commits** · `4f1a01cc0`

- mod.rs L1291 (`crates/lucene-search/src/spans/mod.rs#L1291`) · M81511, M81512, M81513, M81514, M81515

<a id="qwindow-filter_contract"></a>
## Filter contract

Generic predicate over concrete spans. Confirmation loops until acceptance, exhaustion or terminal rejection and retains first accepted position.

Static dispatch possible. Number of calls follows candidates examined.

**Compared paths** · spans/mod.rs:1344–1388 and FilterSpans.java:31–47,184–207

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L1344 (`crates/lucene-search/src/spans/mod.rs#L1344`) · M81516, M81517, M81518

<a id="qwindow-filter_docs"></a>
## Filter docs

Rust exposes inner approximation movement and explicitly combines inner confirmation with position filtering. Java two-phase view does likewise, with separate exact doc navigation.

Callers must honor two-phase contract. Estimate inherits inner cost without separately pricing predicate.

**Compared paths** · spans/mod.rs:1392–1412 and FilterSpans.java:132–169

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L1392 (`crates/lucene-search/src/spans/mod.rs#L1392`) · M81519, M81520, M81521, M81522, M81523, M81524, M81525

<a id="qwindow-filter_output"></a>
## Filter output

Replay first accepted start, stop at terminal reject or exhaustion and delegate valid end, width and collection. Rust also forwards scoring callbacks where Java FilterSpans inherits empty hooks.

Only matters for inners with custom hooks. No observable nested scoring difference established here.

**Compared paths** · spans/mod.rs:1413–1466 and FilterSpans.java:77–123, Spans.java:105–108

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L1413 (`crates/lucene-search/src/spans/mod.rs#L1413`) · M81526, M81527, M81528, M81529, M81530, M81531, M81532

<a id="qwindow-range_accept"></a>
## Range accept

Stop document at start at or beyond upper bound. Otherwise require start at least lower and end at most upper.

Constant comparisons exploit ordered starts.

**Compared paths** · spans/mod.rs:1477–1485 and SpanPositionRangeQuery.java:39–47

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L1477 (`crates/lucene-search/src/spans/mod.rs#L1477`) · M81533

