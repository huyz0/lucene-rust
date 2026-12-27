# Payload checks and span positions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries23-pqueries23-payload-supplier"></a>
## Pqueries23 payload supplier

The scorer checks the reported field for positions before fetching payload spans. Rust selects the applicable weight from score mode, builds filtered spans through a sink and attaches similarity and norms for scoring.

Java explicitly returns null for a fieldless weight. Rust separates optional field lookup and span creation.

**Compared paths** · SpanPayloadCheckQuery.java:174–197 and exec/spans.rs:222–267,329–389, spans/mod.rs:1693–1697

**Commits** · `4f1a01cc0`, `80d7887d5`, `d7b8ec5d0`

- SpanPayloadCheckQuery.java L174 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L174`) · M33708

<a id="pqueries23-pqueries23-payload-cache"></a>
## Pqueries23 payload cache

Java delegates cacheability to the underlying weight. Rust's extended span variant takes the general cacheable branch for the supported postings-based sources.

Separate from admission policy and whether a cache is enabled.

**Compared paths** · SpanPayloadCheckQuery.java:199–202 and segment_cacheable.rs:38–55,79–95, exec/build.rs:1397–1414

**Commits** · `e54b44e37`, `4f1a01cc0`

- SpanPayloadCheckQuery.java L199 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L199`) · M33709

<a id="pqueries23-pqueries23-payload-check"></a>
## Pqueries23 payload check

Both reset the cursor and success flag per candidate, stop after failure, distinguish absent payloads and require exact list length. Rust carries a comparison error until collection returns and stores an Arc built from the expected list.

Payload access uses either a streaming cursor or an occurrence list.

**Compared paths** · SpanPayloadCheckQuery.java:212–244 and spans/payloads.rs:330–369,382–445, spans/mod.rs:281–302

**Commits** · `4f1a01cc0`, `2507b57b2`

- SpanPayloadCheckQuery.java L212 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L212`) · M33710, M33711, M33712

<a id="pqueries23-pqueries23-payload-text"></a>
## Pqueries23 payload text

Both render inner query, payloads in order, operation and type. Rust writes null explicitly for an absent expected payload, documented in the original port commit.

Display work scales with payload content.

**Compared paths** · SpanPayloadCheckQuery.java:247–261, Term.java:108–123 and spans/payloads.rs:281–299, spans/mod.rs:2455–2464

**Commits** · `4f1a01cc0`

- SpanPayloadCheckQuery.java L247 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L247`) · M33713

<a id="pqueries23-pqueries23-payload-identity"></a>
## Pqueries23 payload identity

Equality considers the wrapped span, expected payloads, type and operation. Java hashes all four. Rust indexes using payloads and wrapped span and verifies full equality within each bucket.

The internal fingerprint is only a candidate selector.

**Compared paths** · SpanPayloadCheckQuery.java:263–281 and spans/payloads.rs:241–250, query/partial.rs:17–41,399–402

**Commits** · `4f1a01cc0`, `3f59e1f06`

- SpanPayloadCheckQuery.java L263 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L263`) · M33714, M33715

<a id="pqueries23-pqueries23-sum-score"></a>
## Pqueries23 sum score

Both add the decoded payload to the accumulator in single precision, returning the sum for positive counts and one otherwise. One addition per collected payload.

Document scoring precedes scorer-level clamping or span multiplication.

**Compared paths** · SumPayloadFunction.java:26–41 and spans/payloads.rs:73–104,468–476,592–602

**Commits** · `4f1a01cc0`

- SumPayloadFunction.java L26 (`java/queries/src/java/org/apache/lucene/queries/payloads/SumPayloadFunction.java#L26`) · M33716, M33717

<a id="pqueries23-pqueries23-sum-identity"></a>
## Pqueries23 sum identity

Java uses the concrete function class for equality and hash. Rust uses the Sum enum variant with derived Eq and Hash. The containing query compares the function separately from its internal search fingerprint.

Function and query identity are separate layers.

**Compared paths** · SumPayloadFunction.java:43–63 and spans/payloads.rs:15–26,161–168, query/partial.rs:403–406

**Commits** · `4f1a01cc0`, `3f59e1f06`

- SumPayloadFunction.java L43 (`java/queries/src/java/org/apache/lucene/queries/payloads/SumPayloadFunction.java#L43`) · M33718, M33719

<a id="pqueries23-pqueries23-conj-init"></a>
## Pqueries23 conj init

Java assembles iterator and verification lists for ConjunctionUtils. Rust preserves child order for positional work and sorts indices by document cost to select two leads and followers. Near construction checks arity after opening children.

Two or more live iterators are assumed. Setup includes the index sort.

**Compared paths** · ConjunctionSpans.java:34–41,114–135 and spans/mod.rs:431–448,493–501,1811–1837

**Commits** · `4f1a01cc0`, `1561bf12a`

- ConjunctionSpans.java L34 (`java/queries/src/java/org/apache/lucene/queries/spans/ConjunctionSpans.java#L34`) · M33720, M33732, M33733

<a id="pqueries23-pqueries23-conj-step"></a>
## Pqueries23 conj step

Rust reads doc and cost from the cheapest child, leapfrogs two leads and catches up followers. Java's exact next and advance loop until positional acceptance. Rust exposes approximation with matches as a separate call by the consumer.

Approximate movement alone does not establish a hit.

**Compared paths** · ConjunctionSpans.java:43–73 and spans/mod.rs:57–72,450–491,636–649, exec/bulk.rs:978–986

**Commits** · `4f1a01cc0`

- ConjunctionSpans.java L43 (`java/queries/src/java/org/apache/lucene/queries/spans/ConjunctionSpans.java#L43`) · M33721, M33722, M33723, M33724, M33725

<a id="pqueries23-pqueries23-conj-confirm"></a>
## Pqueries23 conj confirm

Both expose a two-phase check with summed child verification or positional costs. Rust precomputes the sum and short-circuits child confirmation in source order before each concrete positional test.

Java's separate positionsCost throws here. Rust exposes one cost method.

**Compared paths** · ConjunctionSpans.java:75–108 and spans/mod.rs:66–72,446,493–501,648–656,827–835,969–985

**Commits** · `4f1a01cc0`

- ConjunctionSpans.java L75 (`java/queries/src/java/org/apache/lucene/queries/spans/ConjunctionSpans.java#L75`) · M33726, M33727, M33728, M33729, M33730

<a id="pqueries23-pqueries23-conj-view"></a>
## Pqueries23 conj view

Java returns the query-ordered child array. Rust keeps equivalent ordering in private vectors even when traversal uses cost-ordered indices.

No public child-array getter on the Rust Spans trait.

**Compared paths** · ConjunctionSpans.java:110–112 and spans/mod.rs:576–599,716–741,889–911

**Commits** · `4f1a01cc0`, `1561bf12a`

- ConjunctionSpans.java L110 (`java/queries/src/java/org/apache/lucene/queries/spans/ConjunctionSpans.java#L110`) · M33731

<a id="pqueries23-pqueries23-contain-state"></a>
## Pqueries23 contain state

Both retain big and little iterators in that order, taking endpoints and width from the chosen source. Rust selects by a boolean. Before exposing the first match endpoints are minus one, after exhaustion the position sentinel.

The source is big for containing and little for within.

**Compared paths** · ContainSpans.java:28–52 and spans/mod.rs:900–919,969–1019,1680–1691

**Commits** · `4f1a01cc0`

- ContainSpans.java L28 (`java/queries/src/java/org/apache/lucene/queries/spans/ContainSpans.java#L28`) · M33734, M33735, M33736, M33737

<a id="pqueries23-pqueries23-contain-collect"></a>
## Pqueries23 contain collect

Both collect first from big then from little regardless of which iterator supplies the returned endpoints. Work follows both participating subtrees.

Collector semantics depend on all reported leaves. Confirmed by conjunction. For a single a with payload byte 7, payload-only Sum on containing(a,a) or within(a,a) collects twice for 14. Compare SpanContainingQuery.java:78 and SpanWithinQuery.java:77 with ContainSpans.java:54–58 and spans/payloads.rs:469–475. Shared documentation ambiguity, no port regression.

**Compared paths** · ContainSpans.java:54–58 and spans/mod.rs:1020–1023

**Commits** · `4f1a01cc0`

- ContainSpans.java L54 (`java/queries/src/java/org/apache/lucene/queries/spans/ContainSpans.java#L54`) · M33738

<a id="pqueries23-pqueries23-mask-constructor"></a>
## Pqueries23 mask constructor

Both retain the inner span query and report the supplied mask field. Rust owns a boxed node and String with pattern matching for access to the child.

The reported field can differ from the postings field.

**Compared paths** · FieldMaskingSpanQuery.java:71–83 and spans/mod.rs:1970–1971,2089–2095,2117–2126

**Commits** · `4f1a01cc0`

- FieldMaskingSpanQuery.java L71 (`java/queries/src/java/org/apache/lucene/queries/spans/FieldMaskingSpanQuery.java#L71`) · M33739, M33740, M33741

<a id="pqueries23-pqueries23-mask-weight"></a>
## Pqueries23 mask weight

Java delegates weight creation to the child. Rust resolves a weight node through successive masks, with scorer specialization selected separately. Nested masks forward child span construction.

Top-level scoring, nested spans and unscored identity have separate dispatch.

**Compared paths** · FieldMaskingSpanQuery.java:88–92 and spans/mod.rs:1693,1893–1909, exec/spans.rs:354–389

**Commits** · `4f1a01cc0`, `80d7887d5`, `198bbebd0`

- FieldMaskingSpanQuery.java L88 (`java/queries/src/java/org/apache/lucene/queries/spans/FieldMaskingSpanQuery.java#L88`) · M33742

<a id="pqueries23-pqueries23-mask-rewrite"></a>
## Pqueries23 mask rewrite

Both recurse through the child retaining the mask label. Java conditionally replaces a changed child, Rust builds an owned subtree when running the expansion rewrite.

Automatic reader rewrite is gated by nested multi-term sources.

**Compared paths** · FieldMaskingSpanQuery.java:94–102 and spans/mod.rs:2136–2141,2155–2166,2265–2268

**Commits** · `4f1a01cc0`, `aa6b74bca`

- FieldMaskingSpanQuery.java L94 (`java/queries/src/java/org/apache/lucene/queries/spans/FieldMaskingSpanQuery.java#L94`) · M33743

<a id="pqueries23-pqueries23-mask-visitor"></a>
## Pqueries23 mask visitor

Java checks acceptance of the reported field then requests a required child visitor. Rust walks the cloned inner clause with the incoming visitor and lets the inner node handle its own field.

Visitor and execution paths are separate.

**Compared paths** · FieldMaskingSpanQuery.java:104–109 and query_visitor.rs:646–653,699

**Commits** · `2e0ed42ae`

- FieldMaskingSpanQuery.java L104 (`java/queries/src/java/org/apache/lucene/queries/spans/FieldMaskingSpanQuery.java#L104`) · M33744

<a id="pqueries23-pqueries23-mask-identity"></a>
## Pqueries23 mask identity

Both use the mask field and child for equality, hashing and mask-as display. Java combines class and child hashes using XOR. Rust hashes the variant, field and recursive child.

No cross-language hash value contract. Rust Display does not take a default field argument.

**Compared paths** · FieldMaskingSpanQuery.java:111–134 and spans/mod.rs:1932–1935,1970–1971,2410, query/partial.rs:391–394

**Commits** · `4f1a01cc0`, `3f59e1f06`

- FieldMaskingSpanQuery.java L111 (`java/queries/src/java/org/apache/lucene/queries/spans/FieldMaskingSpanQuery.java#L111`) · M33745, M33746, M33747, M33748

<a id="pqueries23-pqueries23-filter-init"></a>
## Pqueries23 filter init

Java wraps a child in an abstract filter. Rust pairs the child with a generic filter implementing the same three acceptance states. Both start before the first position.

Concrete predicates determine the check cost.

**Compared paths** · FilterSpans.java:36–44 and spans/mod.rs:1333–1364,1471–1485

**Commits** · `4f1a01cc0`, `1561bf12a`

- FilterSpans.java L36 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L36`) · M33749, M33750

<a id="pqueries23-pqueries23-filter-docs"></a>
## Pqueries23 filter docs

Both use the inner document and cost. Java's exact methods continue until acceptance or exhaustion. Rust forwards approximation movement and lets the consumer call matches for acceptance.

Use the Rust two-phase contract when comparing document sequences.

**Compared paths** · FilterSpans.java:46–74,121–124 and spans/mod.rs:57–72,1391–1406, exec/bulk.rs:978–986

**Commits** · `4f1a01cc0`

- FilterSpans.java L46 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L46`) · M33751, M33752, M33753, M33759

<a id="pqueries23-pqueries23-filter-positions"></a>
## Pqueries23 filter positions

Both verify by reading until acceptance or a terminal response, hide the first accepted position until next and skip rejected candidates thereafter. Start and end return the position sentinel after exhaustion.

Position work depends on the number inspected before acceptance or early termination.

**Compared paths** · FilterSpans.java:76–109,185–206 and spans/mod.rs:1365–1388,1413–1453

**Commits** · `4f1a01cc0`

- FilterSpans.java L76 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L76`) · M33754, M33755, M33756, M33769

<a id="pqueries23-pqueries23-filter-forward"></a>
## Pqueries23 filter forward

Width and collection forward to the underlying spans. Rust also forwards start-of-document and per-span scorer hooks.

No independent accumulation in this wrapper.

**Compared paths** · FilterSpans.java:111–119 and spans/mod.rs:1455–1466

**Commits** · `4f1a01cc0`

- FilterSpans.java L111 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L111`) · M33757, M33758

<a id="pqueries23-pqueries23-filter-confirm"></a>
## Pqueries23 filter confirm

Java exposes two wrappers depending on inner approximation support. Rust always calls inner matches first, which trivially succeeds on a plain term. Both take the inner cost estimate and expose a two-phase view.

Rust uses one match_cost interface for both branches. Filter predicate time is not separately estimated.

**Compared paths** · FilterSpans.java:131–145,153–164,174–177 and spans/mod.rs:66–72,326–334,1404–1412

**Commits** · `4f1a01cc0`

- FilterSpans.java L131 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L131`) · M33761, M33762, M33763, M33765, M33766, M33768

<a id="pqueries23-pqueries23-filter-view"></a>
## Pqueries23 filter view

Java formats the filter cursor and the two approximation wrappers with inner details. Rust provides display on query nodes and uses a single generic cursor without the corresponding string methods.

Diagnostic scope only.

**Compared paths** · FilterSpans.java:126–129,147–150,166–169 and spans/mod.rs:56–103,1347–1353,2377–2418

**Commits** · `4f1a01cc0`

- FilterSpans.java L126 (`java/queries/src/java/org/apache/lucene/queries/spans/FilterSpans.java#L126`) · M33760, M33764, M33767

<a id="pqueries23-pqueries23-ordered-init"></a>
## Pqueries23 ordered init

Both retain allowed slop, initialize endpoint state and verify by advancing the first clause until the ordering stretch succeeds within budget. Java asserts all children are unpositioned. Rust specializes the all-term vector.

These are the general span iterators. Eligible root pairs may use a different execution path.

**Compared paths** · NearSpansOrdered.java:56–79 and spans/mod.rs:587–599,620–632,648–656,1768–1795

**Commits** · `4f1a01cc0`, `1561bf12a`

- NearSpansOrdered.java L56 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansOrdered.java#L56`) · M33770, M33771, M33772

<a id="pqueries23-pqueries23-ordered-next"></a>
## Pqueries23 ordered next

Both expose the saved first match, then stretch successive leads by advancing followers to the previous end. Sum of intervening distances supplies the slop test. Gap children skip directly to the requested position.

Followers advance only forward. Inner exhaustion ends the current search.

**Compared paths** · NearSpansOrdered.java:81–131 and spans/mod.rs:81–89,184–186,563–567,603–618,657–673

**Commits** · `4f1a01cc0`, `3d126e452`

- NearSpansOrdered.java L81 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansOrdered.java#L81`) · M33773, M33774, M33775

<a id="pqueries23-pqueries23-ordered-state"></a>
## Pqueries23 ordered state

Both hide the first endpoints until consumed, expose accumulated slop as width and collect each child in query order.

Width is independent of the outer endpoint distance.

**Compared paths** · NearSpansOrdered.java:133–153 and spans/mod.rs:674–702

**Commits** · `4f1a01cc0`

- NearSpansOrdered.java L133 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansOrdered.java#L133`) · M33776, M33777, M33778, M33779

<a id="pqueries23-pqueries23-unordered-init"></a>
## Pqueries23 unordered init

Both hold one priority queue slot per child, ordered by start then end with strict comparison. Rust stores indices and tracks the total lengths and maximum end on the enclosing cursor.

This is the general span heap, independent of the compact unordered implementation.

**Compared paths** · NearSpansUnordered.java:33–52,102–108 and spans/mod.rs:705–745, intervals/iterators.rs:252–274

**Commits** · `4f1a01cc0`, `2507b57b2`

- NearSpansUnordered.java L33 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L33`) · M33780, M33781, M33782

<a id="pqueries23-pqueries23-unordered-step"></a>
## Pqueries23 unordered step

Both advance the heap head, remove its previous length, add the new length, raise the maximum end if needed and repair the heap. The slop test subtracts all lengths from the outer distance.

A heap update is logarithmic in width. The right edge is a running maximum.

**Compared paths** · NearSpansUnordered.java:72–93 and spans/mod.rs:767–796

**Commits** · `4f1a01cc0`, `2507b57b2`

- NearSpansUnordered.java L72 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L72`) · M33784, M33785

<a id="pqueries23-pqueries23-unordered-confirm"></a>
## Pqueries23 unordered confirm

Both initialize the window with each child's first position then check slop, moving the earliest entry until the window passes or a child exhausts. Success saves the first matching window.

Children must confirm the candidate document before positional initialization.

**Compared paths** · NearSpansUnordered.java:110–124 and spans/mod.rs:747–765,798–811,827–829

**Commits** · `4f1a01cc0`

- NearSpansUnordered.java L110 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L110`) · M33787

<a id="pqueries23-pqueries23-unordered-state"></a>
## Pqueries23 unordered state

Both return minus one before consuming the first hit and the position sentinel on exhaustion. A live window uses the queue head start and stored maximum end in constant time.

These reads do not reposition a child.

**Compared paths** · NearSpansUnordered.java:145–158 and spans/mod.rs:851–874

**Commits** · `4f1a01cc0`

- NearSpansUnordered.java L145 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L145`) · M33789, M33790

