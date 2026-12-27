# Span construction, rewrite and payload predicates

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qnode-span_not"></a>
## Span not

Advance exclusion to include doc, caching approximation result even when previously parked. Skip exclusions ending before the left edge, accept if next starts beyond right edge. Wrapping subtraction mirrors signed Java arithmetic.

Monotone exclusion walk amortizes checks. Negative distances permit overlap.

**Compared paths** · spans/mod.rs:1499–1532 and SpanNotQuery.java:162–217

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L1499 (`crates/lucene-search/src/spans/mod.rs#L1499`) · M81534

<a id="qnode-span_context"></a>
## Span context

Boxed span access accepts leaf or builds a view from segment inputs, preserving postings, points and similarity without installing live mask or cache.

Raw spans access leaves live-doc filtering to caller.

**Compared paths** · spans/mod.rs:1548–1581 and SpanWeight.java getSpans

**Commits** · `4f1a01cc0`, `80d7887d5`

- mod.rs L1548 (`crates/lucene-search/src/spans/mod.rs#L1548`) · M81535, M81536

<a id="qnode-span_sink"></a>
## Span sink

Generic sink specializes term and already boxed inputs. Boxing stores terms directly and passes through existing box. Range layer wraps concrete inner before delegation.

Avoids extra dynamic dispatch in common shapes at cost of generic specializations.

**Compared paths** · spans/mod.rs:1587–1615,1719–1725 and SpanPositionCheckQuery.java getSpans

**Commits** · `80d7887d5`, `b97c527f0`, `1561bf12a`

- mod.rs L1587 (`crates/lucene-search/src/spans/mod.rs#L1587`) · M81537, M81538, M81539, M81540, M81541, M81542, M81544

<a id="qnode-root_spans"></a>
## Root spans

OR drops absent children and unwraps singletons. Exclusion requires include only, containment requires both. Mask passes through. Payload wrappers request payloads. Ranges use concrete sink. Multi-term must be rewritten. Term and near can stay specialized.

Construction scales with opened children. Exact payload checking costs discussed in EX171.

**Compared paths** · spans/mod.rs:1625–1707,1734–1760 and SpanOrQuery.java:167–184, SpanNotQuery.java:150–162, SpanNearQuery.java:211–238, SpanPayloadCheckQuery.java:160–169

**Commits** · `80d7887d5`, `b97c527f0`, `1561bf12a`

- mod.rs L1625 (`crates/lucene-search/src/spans/mod.rs#L1625`) · M81543, M81545

<a id="qnode-near_terms"></a>
## Near terms

Ordered plain terms use temporary field and byte references to open concrete cursors. Mixed and unordered paths use boxed children. Common helper gates on field, requires every child and at least two spans.

Extra temporary list linear in arity trades for static dispatch. See EX169 for field inference.

**Compared paths** · spans/mod.rs:1768–1837 and SpanNearQuery.java:211–238

**Commits** · `1561bf12a`, `80d7887d5`

- mod.rs L1768 (`crates/lucene-search/src/spans/mod.rs#L1768`) · M81546, M81547, M81548

<a id="qnode-span_terms"></a>
## Span terms

Weight walk skips exclusion while complete walk includes both sides. Traverse both containment inputs, unwrap ranges, masks and payloads, skip gap and unresolved multi-term leaves.

Clones field and bytes for each emitted occurrence. Duplicate removal belongs to consumer.

**Compared paths** · spans/mod.rs:1842–1891 and SpanNotQuery.java:145–146, SpanContainQuery.java

**Commits** · `4f1a01cc0`, `2e0ed42ae`

- mod.rs L1842 (`crates/lucene-search/src/spans/mod.rs#L1842`) · M81549, M81550

<a id="qnode-span_weights"></a>
## Span weights

Strip outer masks for effective scoring query and recursively strip payload scores for no-score weights.

Borrowed references. Work follows wrapper depth.

**Compared paths** · spans/mod.rs:1895–1910 and FieldMaskingSpanQuery.java createWeight, PayloadScoreQuery.java createWeight

**Commits** · `198bbebd0`, `38325150f`

- mod.rs L1895 (`crates/lucene-search/src/spans/mod.rs#L1895`) · M81551, M81552

<a id="qnode-span_freq"></a>
## Span freq

Start callbacks once then add reciprocal of one plus width using double intermediate and narrow after each addition. Invoke current-spans callback per occurrence.

Scored frequency consumes positions. Java no-score early exit is a separate path.

**Compared paths** · spans/mod.rs:1914–1924 and SpanScorer.java:89–116

**Commits** · `4f1a01cc0`, `80d7887d5`

- mod.rs L1914 (`crates/lucene-search/src/spans/mod.rs#L1914`) · M81553

<a id="qnode-span_children_build"></a>
## Span children build

Own term bytes or move clause vector after verifying non-null fields against first defined field. Preserve order and signed slop.

Field check can recurse into wrappers. Later field accessor differs, see EX169.

**Compared paths** · spans/mod.rs:1988–2016,2293–2309 and SpanNearQuery.java:122–125, SpanOrQuery.java:49–54

**Commits** · `4f1a01cc0`

- mod.rs L1988 (`crates/lucene-search/src/spans/mod.rs#L1988`) · M81554, M81555, M81556, M81574

<a id="qnode-span_bounds_build"></a>
## Span bounds build

Box unary ranges. Check differing known fields in exclusion and retain signed pre and post. Symmetric constructor supplies same distance twice.

No positional scanning during construction.

**Compared paths** · spans/mod.rs:2019–2063 and SpanFirstQuery.java, SpanPositionRangeQuery.java, SpanNotQuery.java:47–76

**Commits** · `4f1a01cc0`

- mod.rs L2019 (`crates/lucene-search/src/spans/mod.rs#L2019`) · M81557, M81558, M81559, M81560

<a id="qnode-span_contain_build"></a>
## Span contain build

Both directions box big and little after comparing optional fields. Java also requires both fields non-null.

Both-absent fields are a construction boundary. No claim of a matching document in that case.

**Compared paths** · spans/mod.rs:2069–2087,2312–2319 and SpanContainQuery.java:36–47

**Commits** · `4f1a01cc0`

- mod.rs L2069 (`crates/lucene-search/src/spans/mod.rs#L2069`) · M81561, M81562, M81575

<a id="qnode-span_other_build"></a>
## Span other build

Store overriding field, signed gap, explicit field-carrying empty result or deferred multi-term source. Mask owns child.

No dictionary access until rewrite.

**Compared paths** · spans/mod.rs:2090–2115 and FieldMaskingSpanQuery.java, SpanNearQuery.java SpanGapQuery, SpanMultiTermQueryWrapper.java

**Commits** · `4f1a01cc0`, `3d126e452`

- mod.rs L2090 (`crates/lucene-search/src/spans/mod.rs#L2090`) · M81563, M81564, M81565, M81566

<a id="qnode-span_meta"></a>
## Span meta

Field lookup delegates to selected child except direct fields and masks. Collect borrowed child vectors for recursive rewrite detection and count. Exclusions count too. Gap and no-match each count one.

Temporary child vectors scale with fanout. First-child field can be absent in nonempty groups, EX169.

**Compared paths** · spans/mod.rs:2118–2176 and SpanOrQuery.java:49–65, SpanNearQuery.java:122–150, SpanNotQuery.java visit

**Commits** · `4f1a01cc0`, `677b9fbec`

- mod.rs L2118 (`crates/lucene-search/src/spans/mod.rs#L2118`) · M81567, M81568, M81569, M81570

<a id="qnode-span_rewrite"></a>
## Span rewrite

Rebuild tree with shared cell for held expansions. Checked entry also counts final leaves. Java usually reuses unchanged children. Rust copies term bytes and reconstructs wrappers.

A plain tree costs proportional to copied contents. Nested payload wrappers introduce EX170.

**Compared paths** · spans/mod.rs:2187–2288 and SpanOrQuery.java:69–81, PayloadScoreQuery.java:91–96, SpanPayloadCheckQuery.java:120–126

**Commits** · `4f1a01cc0`, `677b9fbec`, `aa6b74bca`

- mod.rs L2187 (`crates/lucene-search/src/spans/mod.rs#L2187`) · M81571, M81572, M81573

<a id="qnode-span_expansion"></a>
## Span expansion

Stream ordered terms into a distinct BTreeSet. At capacity break each sorted leaf on noncompetitive terms, exclude duplicates before eviction and check shared expansion budget. Move retained terms into ordered OR.

For equal boosts, later bytes cannot improve full set. Logarithmic insertion. Frequency ranking uses another implementation. See EX108 for regexp enumeration.

**Compared paths** · spans/mod.rs:2324–2375 and SpanMultiTermQueryWrapper.java:149–239

**Commits** · `aa6b74bca`, `774c47c43`

- mod.rs L2324 (`crates/lucene-search/src/spans/mod.rs#L2324`) · M81576, M81577

<a id="qnode-span_print"></a>
## Span print

Render recursively with separators and source-specific patterns. Range uses open wildcard and escapes literal star. Binary helper falls back to hex while raw term formatting uses lossy UTF-8.

Diagnostic formatting allocates by output size. Binary labels alone cannot establish equality.

**Compared paths** · spans/mod.rs:2379–2473 and SpanNearQuery.java:154–171, Term.java toString, TermRangeQuery.java

**Commits** · `4f1a01cc0`, `3d126e452`

- mod.rs L2379 (`crates/lucene-search/src/spans/mod.rs#L2379`) · M81578, M81579, M81580, M81581

<a id="qnode-span_convert"></a>
## Span convert

Recursively clone legacy terms and groups, clamp unsigned slop to signed maximum and box native tree into extended clause. Direct enum construction bypasses checked group builders.

Cost follows full legacy tree. No claim of validating mixed fields.

**Compared paths** · spans/mod.rs:2477–2500 and SpanNearQuery.java:122–125, SpanOrQuery.java:49–54

**Commits** · `4f1a01cc0`

- mod.rs L2477 (`crates/lucene-search/src/spans/mod.rs#L2477`) · M81582, M81583

<a id="qnode-payload_tests_math"></a>
## Payload tests math

Fixtures cover NaN propagation, signed zero, first value, no-payload identity, averaging, sum and explanation clipping for negative or NaN scores.

Source inspection only. No runtime result inferred.

**Compared paths** · spans/payloads/tests.rs:5–59 and MinPayloadFunction.java, MaxPayloadFunction.java, PayloadScoreQuery.java

**Commits** · `4f1a01cc0`

- tests.rs L5 (`crates/lucene-search/src/spans/payloads/tests.rs#L5`) · M81584, M81585

<a id="qnode-payload_tests_match"></a>
## Payload tests match

Fixtures specify signed first byte, absent and empty defaults, custom identity, raw equality, numeric inequalities, malformed lengths, UTF-16 order and formatted query names.

Short numeric slices and empty payload defaults specify Rust policy. Java uses backing-array offsets.

**Compared paths** · spans/payloads/tests.rs:64–165 and PayloadDecoder.java:29, PayloadMatcherFactory.java:105–254, SpanPayloadCheckQuery.java toString

**Commits** · `4f1a01cc0`

- tests.rs L64 (`crates/lucene-search/src/spans/payloads/tests.rs#L64`) · M81586, M81587, M81588

<a id="qnode-payload_extrema"></a>
## Payload extrema

Implement Math min and max handling either NaN and selecting negative zero for minimum and positive zero for maximum in mixed-sign ties.

Constant scalar work. NaN bit identity not asserted.

**Compared paths** · spans/payloads.rs:29–60 and MinPayloadFunction.java:34, MaxPayloadFunction.java:37

**Commits** · `4f1a01cc0`

- payloads.rs L29 (`crates/lucene-search/src/spans/payloads.rs#L29`) · M81589, M81590

<a id="qnode-payload_reduce"></a>
## Payload reduce

Initialize extrema on first value. Accumulate sum and average as float and divide only at document end for average. Nonpositive count yields one. Explain with named function.

Constant state per reduction. Float accumulation sensitive to collection order in both.

**Compared paths** · spans/payloads.rs:64–112 and MinPayloadFunction.java, MaxPayloadFunction.java, SumPayloadFunction.java, AveragePayloadFunction.java, PayloadFunction.java

**Commits** · `4f1a01cc0`

- payloads.rs L64 (`crates/lucene-search/src/spans/payloads.rs#L64`) · M81591, M81592, M81593, M81594

<a id="qnode-payload_decode"></a>
## Payload decode

Default reads signed first byte or one when absent. Empty slice also falls back in Rust. Custom decoder uses shared callback identity with generic debug representation.

No four-byte float interpretation here. Custom cost external.

**Compared paths** · spans/payloads.rs:132–158 and PayloadDecoder.java:29

**Commits** · `4f1a01cc0`

- payloads.rs L132 (`crates/lucene-search/src/spans/payloads.rs#L132`) · M81595, M81596, M81597

<a id="qnode-payload_score_init"></a>
## Payload score init

Move child, function, decoder and inclusion flag. Display includes function and inclusion but omits decoder identity.

Printed query is insufficient for callback equality.

**Compared paths** · spans/payloads.rs:173–198 and PayloadScoreQuery.java:56–96

**Commits** · `4f1a01cc0`

- payloads.rs L173 (`crates/lucene-search/src/spans/payloads.rs#L173`) · M81598, M81599

<a id="qnode-payload_check_init"></a>
## Payload check init

Render type and operation names. Default to string equality. Explicit constructor stores ordered optional bytes and operation. Display iterates expected entries.

List owned in Rust versus Java reference. Formatting follows expected bytes.

**Compared paths** · spans/payloads.rs:220–298 and SpanPayloadCheckQuery.java:73–98,250–268

**Commits** · `4f1a01cc0`

- payloads.rs L220 (`crates/lucene-search/src/spans/payloads.rs#L220`) · M81600, M81601, M81602, M81603, M81604

<a id="qnode-payload_compare"></a>
## Payload compare

Equality compares raw bytes regardless of type. Inequalities compare observed to expected using big-endian first four bytes for numeric types or UTF-16 order after UTF-8 decoding. Short numeric slices error in Rust.

Java reads backing array at offset. Rust avoids Java substring copies for valid UTF-8. Malformed sequence replacement parity not assumed.

**Compared paths** · spans/payloads.rs:302–369 and PayloadMatcherFactory.java:105–254

**Commits** · `4f1a01cc0`

- payloads.rs L302 (`crates/lucene-search/src/spans/payloads.rs#L302`) · M81605, M81606, M81607, M81608

<a id="qnode-payload_filter"></a>
## Payload filter

Reset per candidate, reject excess, compare nulls explicitly, defer comparison errors until collection returns and require exact length. Stop reading payloads after first mismatch.

Collector still receives traversal callbacks from composite. See EX171 for setup.

**Compared paths** · spans/payloads.rs:383–445 and SpanPayloadCheckQuery.java:160–169,205–248

**Commits** · `4f1a01cc0`, `1561bf12a`

- payloads.rs L383 (`crates/lucene-search/src/spans/payloads.rs#L383`) · M81609, M81610, M81611, M81612

<a id="qnode-payload_collect"></a>
## Payload collect

Read optional leaf payload, call decoder, update running function with prior count then increment with Java-width wrapping.

One callback per collected leaf including absent payloads.

**Compared paths** · spans/payloads.rs:469–477 and PayloadScoreQuery.java PayloadSpans.collectLeaf

**Commits** · `4f1a01cc0`

- payloads.rs L469 (`crates/lucene-search/src/spans/payloads.rs#L469`) · M81613

