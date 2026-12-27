# Payload functions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries22-pq22_mlt_leaf"></a>
## Pq22 mlt leaf

The unrevised similarity-text query emits one visitLeaf event via the extended-query fallback in Rust. No analyzer or dictionary traversal during that event.

A rewritten Boolean query has a different visitor tree. This row concerns the original wrapper.

**Compared paths** · MoreLikeThisQuery.java:184–187 ↔ extended_query.rs:90,query_visitor.rs:509–510,585,mlt.rs:670–695

**Commits** · `ec5be733e`, `2e0ed42ae`

- MoreLikeThisQuery.java L184 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThisQuery.java#L184`) · M33628

<a id="pqueries22-pq22_average"></a>
## Pq22 average

Accumulate one binary32 addition per factor, divide by positive count at the document boundary and otherwise return one.

Constant state. Float addition order matters for long streams.

**Compared paths** · AveragePayloadFunction.java:26–41 ↔ spans/payloads.rs:75–103

**Commits** · `4f1a01cc0`

- AveragePayloadFunction.java L26 (`java/queries/src/java/org/apache/lucene/queries/payloads/AveragePayloadFunction.java#L26`) · M33629, M33630

<a id="pqueries22-pq22_extrema"></a>
## Pq22 extrema

Seed from the first factor. Subsequent factors use Java min or max semantics including signed zeros and NaN. Return the extremum if any factors were seen, one otherwise.

Constant state per accumulator. The enclosing scorer applies its own final score check.

**Compared paths** · MaxPayloadFunction.java:25–44 and MinPayloadFunction.java:22–41 ↔ spans/payloads.rs:28–60,75–104

**Commits** · `4f1a01cc0`

- MaxPayloadFunction.java L25 (`java/queries/src/java/org/apache/lucene/queries/payloads/MaxPayloadFunction.java#L25`) · M33633, M33634
- MinPayloadFunction.java L22 (`java/queries/src/java/org/apache/lucene/queries/payloads/MinPayloadFunction.java#L22`) · M33637, M33638

<a id="pqueries22-pq22_function_identity"></a>
## Pq22 function identity

Java uses class identity and class-derived hash for stateless functions. Rust derives equality and hash over the discriminant.

Comparison is constant for built-ins. No cross-language numerical hash equivalence assumed.

**Compared paths** · AveragePayloadFunction.java:43–63, MaxPayloadFunction.java:46–66 and MinPayloadFunction.java:43–63 ↔ spans/payloads.rs:15–26

**Commits** · `4f1a01cc0`

- AveragePayloadFunction.java L43 (`java/queries/src/java/org/apache/lucene/queries/payloads/AveragePayloadFunction.java#L43`) · M33631, M33632
- MaxPayloadFunction.java L46 (`java/queries/src/java/org/apache/lucene/queries/payloads/MaxPayloadFunction.java#L46`) · M33635, M33636
- MinPayloadFunction.java L43 (`java/queries/src/java/org/apache/lucene/queries/payloads/MinPayloadFunction.java#L43`) · M33639, M33640

<a id="pqueries22-pq22_decoder"></a>
## Pq22 decoder

The decoder callback maps optional bytes to a float. FLOAT_DECODER widens one signed byte and yields one for a missing payload. Rust also dispatches caller decoders behind shared ownership.

Constant built-in work for nonempty payloads. A separate present but empty byte view is outside this comparison.

**Compared paths** · PayloadDecoder.java:26–29 ↔ spans/payloads.rs:115–159

**Commits** · `4f1a01cc0`

- PayloadDecoder.java L26 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadDecoder.java#L26`) · M33641

<a id="pqueries22-pq22_function_contract"></a>
## Pq22 function contract

Java specifies per-factor and per-document hooks, default explanation by function name, and abstract identity. Rust selects a built-in by enum and feeds its accumulator count, running score and factor. Both produce a named docScore explanation.

Abstract Java signatures were checked as contracts. The Rust callback for decoding has a separate signature.

**Compared paths** · PayloadFunction.java:44–74 ↔ spans/payloads.rs:16–26,62–113,468–475

**Commits** · `4f1a01cc0`

- PayloadFunction.java L44 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadFunction.java#L44`) · M33642, M33643, M33644, M33645, M33646

<a id="pqueries22-pq22_matcher_dispatch"></a>
## Pq22 matcher dispatch

The factory selects a matcher for operation and payload type. Rust dispatches inline. Equality bypasses decoding and compares logical slices byte for byte, with work bounded by their length.

Rust uses exhaustive enums. Java also handles a null operation or unknown type with equality.

**Compared paths** · PayloadMatcher.java:31 and PayloadMatcherFactory.java:85–107 ↔ spans/payloads.rs:201–217,330–340

**Commits** · `4f1a01cc0`

- PayloadMatcher.java L31 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadMatcher.java#L31`) · M33647
- PayloadMatcherFactory.java L85 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadMatcherFactory.java#L85`) · M33648, M33649

<a id="pqueries22-pq22_string_relations"></a>
## Pq22 string relations

Order actual payload against threshold by decoded UTF-16 units. Strict and inclusive predicates inspect the sign of that order. Java copies the two slices before decoding. Rust uses lossy UTF-8 conversion and compares two UTF-16 iterators.

Linear input bound. Ordering compared on well-formed text. Replacement counts for malformed byte sequences remain unverified. Confirmed by disjunction. One million STRING GTE comparisons of valid 128-byte ASCII pairs involve 256 MB of logical Java slice copies at PayloadMatcherFactory.java:112–122,156–160. Rust spans/payloads.rs:319–321,359–366 borrows valid UTF-8 for UTF-16 iteration. Excludes EQ, malformed input and JIT effects.

**Compared paths** · PayloadMatcherFactory.java:112–160 ↔ spans/payloads.rs:317–322,359–368

**Commits** · `4f1a01cc0`

- PayloadMatcherFactory.java L112 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadMatcherFactory.java#L112`) · M33650, M33651, M33652, M33653, M33654, M33655, M33656

<a id="pqueries22-pq22_int_relations"></a>
## Pq22 int relations

Read the first signed big-endian 32-bit word of each operand from the offset or slice origin. Compare actual to threshold for LT, LTE, GT or GTE in constant time.

Assumes four available bytes. Rust checks slice length while the Java VarHandle reads the backing array.

**Compared paths** · PayloadMatcherFactory.java:165–207 ↔ spans/payloads.rs:301–307,341–349

**Commits** · `4f1a01cc0`

- PayloadMatcherFactory.java L165 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadMatcherFactory.java#L165`) · M33657, M33658, M33659, M33660, M33661, M33662, M33663

<a id="pqueries22-pq22_float_relations"></a>
## Pq22 float relations

Read a big-endian binary32 at both starts and compare the actual value with the threshold. Unordered NaN fails the four relational predicates. The two signed zeros satisfy both inclusive predicates.

Requires four available bytes. EQ follows the distinct raw-byte dispatch.

**Compared paths** · PayloadMatcherFactory.java:212–254 ↔ spans/payloads.rs:309–315,350–358

**Commits** · `4f1a01cc0`

- PayloadMatcherFactory.java L212 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadMatcherFactory.java#L212`) · M33664, M33665, M33666, M33667, M33668, M33669, M33670

<a id="pqueries22-pq22_score_constructor"></a>
## Pq22 score constructor

Carry the wrapped span, scoring function, decoder and inclusion flag, forwarding the wrapped field. Java's short constructor sets true and Rust takes the explicit flag.

Ownership transfers at construction. Field lookup follows the wrapped chain.

**Compared paths** · PayloadScoreQuery.java:63–88 ↔ spans/payloads.rs:161–186,spans/mod.rs:2132

**Commits** · `4f1a01cc0`

- PayloadScoreQuery.java L63 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L63`) · M33671, M33672, M33673

<a id="pqueries22-pq22_score_rewrite_visit"></a>
## Pq22 score rewrite visit

A wrapped rewrite preserves function, decoder and inclusion. Visits request a MUST child and rendering names the child, function and inclusion flag. Rust uses a cloned wrapper and constructs a clause for recursive visitation.

Java can retain the wrapper by identity when the child is unchanged. Rust work depends on subtree size. Rendering omits decoder identity.

**Compared paths** · PayloadScoreQuery.java:90–115 ↔ spans/mod.rs:2282–2285,2417,query_visitor.rs:648,724–726,spans/payloads.rs:188–199

**Commits** · `4f1a01cc0`, `b9f8ad9a0`

- PayloadScoreQuery.java L90 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L90`) · M33674, M33675, M33676

<a id="pqueries22-pq22_score_identity"></a>
## Pq22 score identity

Equality considers the inner query, function, decoder and inclusion. Rust uses shared-pointer identity for custom decoders. The structural index uses the inner query and inclusion for bucket selection, followed by full equality.

Comparison cost depends on subtree size and bucket occupancy. The structural index is internal.

**Compared paths** · PayloadScoreQuery.java:127–142 ↔ spans/payloads.rs:151–168,query/partial.rs:17–41,283,403–406

**Commits** · `4f1a01cc0`, `3f59e1f06`

- PayloadScoreQuery.java L127 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L127`) · M33678, M33679, M33680

<a id="pqueries22-pq22_score_weight"></a>
## Pq22 score weight

Java passes through the wrapped weight without scores. With scores it stores the wrapped weight, forwards term extraction and cacheability and requests at least PAYLOADS. Rust selects the scoring mode while building the leaf scorer and forwards the term walk and posting requirements.

Java parent weight starts with null term states. Rust reconstructs similarity from the inner tree. Cache eligibility in Rust is external to these methods.

**Compared paths** · PayloadScoreQuery.java:117–125,148–167 ↔ exec/spans.rs:182–205,222–244,spans/mod.rs:1698–1700,1854,1902–1910

**Commits** · `4f1a01cc0`, `80d7887d5`

- PayloadScoreQuery.java L117 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L117`) · M33677, M33681, M33682, M33683, M33684

<a id="pqueries22-pq22_score_supplier"></a>
## Pq22 score supplier

An absent span iterator yields no scorer. Otherwise attach payload state and norms to a span scorer, starting with no scored doc. Java exposes a default supplier while Rust returns a boxed scorer.

Similarity and norms are optional. Cost includes opening the underlying span tree and obtaining statistics.

**Compared paths** · PayloadScoreQuery.java:188–198,252–256 ↔ exec/spans.rs:93–114,182–214,329–356,spans/payloads.rs:482–498

**Commits** · `4f1a01cc0`, `80d7887d5`

- PayloadScoreQuery.java L188 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L188`) · M33686, M33693

<a id="pqueries22-pq22_score_collect"></a>
## Pq22 score collect

The filter accepts every returned span, resets per-document totals and calls collect for each contributing span. Each leaf decodes an optional payload, updates the score, then increments its counter. The collector reset itself is empty.

Scalar accounting is constant per factor beyond decoding and underlying position access. A composite span can yield multiple leaves.

**Compared paths** · PayloadScoreQuery.java:207–245 ↔ spans/payloads.rs:447–526,567–587,spans/mod.rs:1914–1923

**Commits** · `4f1a01cc0`, `2507b57b2`

- PayloadScoreQuery.java L207 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L207`) · M33687, M33688, M33689, M33690, M33691, M33692

<a id="pqueries22-pq22_score_result"></a>
## Pq22 score result

Use the document aggregate if nonnegative, otherwise zero including NaN. Return the factor alone or multiply it by the span score calculated from frequency and norm. Frequency is memoized by docID.

The payload-only return path uses no similarity multiplier. Scoring still enters the frequency path.

**Compared paths** · PayloadScoreQuery.java:258–265,284–294 ↔ spans/payloads.rs:590–603,exec/spans.rs:103–128,153–170

**Commits** · `4f1a01cc0`

- PayloadScoreQuery.java L258 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L258`) · M33694, M33696, M33697

<a id="pqueries22-pq22_score_explanation"></a>
## Pq22 score explanation

Seek the requested document, force scoring and build a payload explanation. Distinguish negative truncation from NaN fallback. If configured, report a product with a recursive inner explanation.

The recursive explanation entails another traversal. No scorer or no matching doc returns no match.

**Compared paths** · PayloadScoreQuery.java:169–186,267–282 ↔ exec/spans.rs:469–499,spans/payloads.rs:605–624

**Commits** · `4f1a01cc0`

- PayloadScoreQuery.java L169 (`java/queries/src/java/org/apache/lucene/queries/payloads/PayloadScoreQuery.java#L169`) · M33685, M33695

<a id="pqueries22-pq22_check_constructor"></a>
## Pq22 check constructor

Store one ordered expected list, wrapped query, payload type and comparison operation. The short constructor selects STRING and EQ. Delegate field lookup to the wrapped query.

An absent individual payload is represented by None. Constructor work excludes building the list.

**Compared paths** · SpanPayloadCheckQuery.java:80–105 ↔ spans/payloads.rs:241–279,spans/mod.rs:2131

**Commits** · `4f1a01cc0`

- SpanPayloadCheckQuery.java L80 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L80`) · M33698, M33699, M33700

<a id="pqueries22-pq22_check_rewrite_visit"></a>
## Pq22 check rewrite visit

Rewrite the child while preserving the expected list and comparator configuration. For a named field accepted by the visitor, descend through a MUST subvisitor.

Rust clones the wrapper before rewriting and the child for visitation. Java can reuse an unchanged wrapper.

**Compared paths** · SpanPayloadCheckQuery.java:119–134 ↔ spans/mod.rs:2277–2281,query_visitor.rs:648,715–722

**Commits** · `4f1a01cc0`, `b9f8ad9a0`

- SpanPayloadCheckQuery.java L119 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L119`) · M33702, M33703

<a id="pqueries22-pq22_check_weight"></a>
## Pq22 check weight

Build the underlying matcher, forwarding term states for extraction. Java supplies states to the new weight when scores are needed. Rust collects term statistics from the child for scored execution and checks positions on the effective root.

Unscored execution still needs positional matching. Stats traversal depends on term count.

**Compared paths** · SpanPayloadCheckQuery.java:107–117,141–155 ↔ exec/spans.rs:222–267,354–389,spans/mod.rs:1853

**Commits** · `4f1a01cc0`, `80d7887d5`, `d7b8ec5d0`

- SpanPayloadCheckQuery.java L107 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L107`) · M33701, M33704, M33705

<a id="pqueries22-pq22_check_accept"></a>
## Pq22 check accept

Request payload-capable spans and wrap a present child in a filter. Reset for each candidate, collect in leaf order, reject a mismatch or wrong count, and propagate a Rust comparison error after collection.

One checker per iterator. Work depends on contributing leaves, payload access and comparison type. Rust owns an expected-list copy for the checker.

**Compared paths** · SpanPayloadCheckQuery.java:157–172 ↔ spans/mod.rs:1694–1697,spans/payloads.rs:371–445

**Commits** · `4f1a01cc0`, `2507b57b2`

- SpanPayloadCheckQuery.java L157 (`java/queries/src/java/org/apache/lucene/queries/payloads/SpanPayloadCheckQuery.java#L157`) · M33706, M33707

