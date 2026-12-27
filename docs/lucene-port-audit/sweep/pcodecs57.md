# Point writing, document IDs and postings batches

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs57-pc57_54742"></a>
## Pc57 54742

Preflight one byte per ID then accumulate wrapping VInt deltas like Java int addition.

Minimum byte check cannot establish continuation validity.

**Compared paths** · points.rs:2735–2748 vs DocIdsWriter.java:293–300

**Commits** · `ee9ad583c`, `7867edc49`, `ed0f96664`

- points.rs L2735 (`crates/lucene-codecs/src/points.rs#L2735`) · M54742

<a id="pcodecs57-pc57_54743"></a>
## Pc57 54743

Validate offset and extent then borrow LE words and strip lowest set bits in order. Java loads scratch and advances a bit iterator.

Rust verifies expanded cardinality after enumeration. Java asserts count. Invalid extra bits can still incur enumeration.

**Compared paths** · points.rs:2750–2847 vs DocIdsWriter.java:273–286,303–310

**Commits** · `ee9ad583c`, `7867edc49`, `ed0f96664`

- points.rs L2750 (`crates/lucene-codecs/src/points.rs#L2750`) · M54743, M54744, M54745, M54746, M54747

<a id="pcodecs57-pc57_54748"></a>
## Pc57 54748

LE load and mask rounding support packed groups. Legacy 24-bit groups reconstruct eight lanes from three longs and shift tail shorts before low byte.

Keep the legacy tail separate from current little endian triples.

**Compared paths** · points.rs:2852–2909 vs DocIdsWriter.java:414–433

**Commits** · `ee9ad583c`, `7867edc49`, `ed0f96664`

- points.rs L2852 (`crates/lucene-codecs/src/points.rs#L2852`) · M54748, M54749, M54750

<a id="pcodecs57-pc57_54751"></a>
## Pc57 54751

Decode upper 24 bits then recombine spare bytes by thirds with little endian tail. Java also dispatches constant 512.

Generic loop has identical output intent. Source alone cannot determine unrolling or vectorization.

**Compared paths** · points.rs:2911–2964 vs DocIdsWriter.java:378–411

**Commits** · `ee9ad583c`, `7867edc49`, `ed0f96664`

- points.rs L2911 (`crates/lucene-codecs/src/points.rs#L2911`) · M54751

<a id="pcodecs57-pc57_54752"></a>
## Pc57 54752

Convenience API infers maxDoc and repacks all fields into parallel ID and value vectors before delegation.

Extra input copy scales with aggregate values. Normal packed flush bypasses wrapper.

**Compared paths** · points.rs:2998–3048 vs Lucene90PointsWriter.java:149–188

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L2998 (`crates/lucene-codecs/src/points.rs#L2998`) · M54752

<a id="pcodecs57-pc57_54753"></a>
## Pc57 54753

Header trio then nonempty field plans then sentinel and final index/data lengths including footers then metadata footer match wire order.

Three growable output vectors persist until handoff unlike direct IndexOutput writes.

**Compared paths** · points.rs:3074–3118 vs Lucene90PointsWriter.java:60–115,163–186,302–318

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L3074 (`crates/lucene-codecs/src/points.rs#L3074`) · M54753, M54754, M54755

<a id="pcodecs57-pc57_54756"></a>
## Pc57 54756

Derive BKD configuration and move flat inputs into mutable tree using segment maxDoc for document tracking.

Ownership transfer avoids another value copy inside this handoff.

**Compared paths** · points.rs:3123–3179 vs Lucene90PointsWriter.java:149–188

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L3123 (`crates/lucene-codecs/src/points.rs#L3123`) · M54756, M54757

<a id="pcodecs57-pc57_54758"></a>
## Pc57 54758

Default and explicit mode delegate to common output builder. Streaming fetches one field per callback before finalizing files.

Bounds concurrent inputs by widest field on default path. Encoded buffers survive each iteration.

**Compared paths** · points.rs:3221–3331 vs Lucene90PointsWriter.java:204–299

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L3221 (`crates/lucene-codecs/src/points.rs#L3221`) · M54758, M54759, M54760, M54761

<a id="pcodecs57-pc57_54762"></a>
## Pc57 54762

Validate source strides before native single dimension merge or generic add and finish with configurable splits.

Source geometry checked upstream in merge.rs:4199–4217. No ordinary geometry mismatch demonstrated.

**Compared paths** · points.rs:3335–3445 vs Lucene90PointsWriter.java:204–299

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L3335 (`crates/lucene-codecs/src/points.rs#L3335`) · M54762, M54763

<a id="pcodecs57-pc57_54764"></a>
## Pc57 54764

Validate nonempty packed lengths and dimension and byte bounds. Raw field number is outside geometry checks.

Direct caller can supply the reserved terminator. Normal field assignment is a separate boundary.

**Compared paths** · points.rs:3448–3509 vs FieldInfos.java:92–95

**Commits** · `4f9b072e8`, `ed17246aa`, `b0438ab70`, `18cc9f6ab`, `fbe0f2264`

- points.rs L3448 (`crates/lucene-codecs/src/points.rs#L3448`) · M54764, M54765

<a id="pcodecs57-pc57_54766"></a>
## Pc57 54766

Two documents with repeated ID exercise suffix, order and buffered flush bytes against native encoding. Finish is terminal and close repeatable.

Shared encoder oracle covers routing and lifecycle only.

**Compared paths** · points_writer/tests.rs:10–77 vs Lucene90PointsWriter.java:60–115,149–188

**Commits** · `03b6c7c59`, `276351589`, `fbe0f2264`

- tests.rs L10 (`crates/lucene-codecs/src/points_writer/tests.rs#L10`) · M54766, M54767, M54768, M54769, M54770

<a id="pcodecs57-pc57_54771"></a>
## Pc57 54771

Identity mismatch rejected before buffering while invalid packed length fails during finish and prevents retry.

Different failure timing from eager Java field writes.

**Compared paths** · points_writer/tests.rs:80–106 vs Lucene90PointsWriter.java:149–188

**Commits** · `03b6c7c59`, `276351589`, `fbe0f2264`

- tests.rs L80 (`crates/lucene-codecs/src/points_writer/tests.rs#L80`) · M54771

<a id="pcodecs57-pc57_54772"></a>
## Pc57 54772

Native and generic merge fixtures include all deleted and inflated count. Mixed operations fail. Collision preserves prior file and closes created handles.

Two points under nine point budget cannot distinguish spill thresholds. Partial files reflect deferred headers.

**Compared paths** · points_writer/tests.rs:109–190 vs Lucene90PointsWriter.java:66–109,204–318

**Commits** · `03b6c7c59`, `276351589`, `fbe0f2264`

- tests.rs L109 (`crates/lucene-codecs/src/points_writer/tests.rs#L109`) · M54772, M54773, M54774

<a id="pcodecs57-pc57_54775"></a>
## Pc57 54775

Four point leaves with 1 MB policy and forced dimension one give seven callbacks for 32 points. Two source halves reproduce sorted flush values and eight leaves.

Different index bytes from default isolate split choice. Small resident example only.

**Compared paths** · points_writer/tests.rs:198–308 vs Lucene90PointsWriter.java:149–188,204–299

**Commits** · `03b6c7c59`, `276351589`, `fbe0f2264`

- tests.rs L198 (`crates/lucene-codecs/src/points_writer/tests.rs#L198`) · M54775, M54776, M54777, M54778, M54779

<a id="pcodecs57-pc57_54780"></a>
## Pc57 54780

Recording factory checks segment and sink ordering for flush and merge. Open failure bypasses callback and primary failure wins over close.

Result based lifecycle exercised separately from native encoding and unwinding.

**Compared paths** · points_writer/tests.rs:321–410 vs PointsWriter.java:125–157

**Commits** · `03b6c7c59`, `276351589`, `fbe0f2264`

- tests.rs L321 (`crates/lucene-codecs/src/points_writer/tests.rs#L321`) · M54780, M54781, M54782, M54783, M54784, M54785

<a id="pcodecs57-pc57_54786"></a>
## Pc57 54786

Factory returns scoped sink. Operation helper closes after either Result and preserves earlier error over close error.

Explicit lifecycle for flush or self finishing merge. Panic cleanup is outside this helper contract.

**Compared paths** · points_writer.rs:33–69 vs PointsWriter.java:125–157

**Commits** · `276351589`, `fbe0f2264`

- points_writer.rs L33 (`crates/lucene-codecs/src/points_writer.rs#L33`) · M54786, M54787, M54788, M54789, M54790, M54791, M54792

<a id="pcodecs57-pc57_54793"></a>
## Pc57 54793

Policy supplies leaf limit, heap budget and optional per field split override at add and finish.

Custom route can intentionally produce another tree with the same points.

**Compared paths** · points_writer.rs:78–81 vs Lucene90PointsWriter.java:149–188

**Commits** · `276351589`, `fbe0f2264`

- points_writer.rs L78 (`crates/lucene-codecs/src/points_writer.rs#L78`) · M54793, M54794, M54795

<a id="pcodecs57-pc57_54796"></a>
## Pc57 54796

Open data then metadata then index and close partial construction on failure. Optional policy delegates to added path and writable checks guard publication.

Headers and bodies deferred to successful encode so leftover bytes on collision differ before cleanup.

**Compared paths** · points_writer.rs:102–186 vs Lucene90PointsWriter.java:66–109

**Commits** · `276351589`, `fbe0f2264`

- points_writer.rs L102 (`crates/lucene-codecs/src/points_writer.rs#L102`) · M54796, M54797, M54798, M54799, M54800

<a id="pcodecs57-pc57_54801"></a>
## Pc57 54801

Buffer identity checked fields. Merge rejects buffered flush input and becomes terminal before native or policy encode.

Policy can bypass native optimization even on one dimensional fields.

**Compared paths** · points_writer.rs:190–229 vs Lucene90PointsWriter.java:149–188,204–299

**Commits** · `276351589`, `fbe0f2264`

- points_writer.rs L190 (`crates/lucene-codecs/src/points_writer.rs#L190`) · M54801, M54802

<a id="pcodecs57-pc57_54803"></a>
## Pc57 54803

Finish takes buffered fields as policy sources or packed tree and publishes. Close drops pending inputs and tries all handles returning first failure.

Deferred shape errors surface at finish. Repeated close has no remaining handles.

**Compared paths** · points_writer.rs:231–281 vs Lucene90PointsWriter.java:302–328

**Commits** · `276351589`, `fbe0f2264`

- points_writer.rs L231 (`crates/lucene-codecs/src/points_writer.rs#L231`) · M54803, M54804

<a id="pcodecs57-pc57_54805"></a>
## Pc57 54805

Unbounded wrapper delegates. Full positioned frequency bitset can be intersected before expansion with shifted mask and original rank popcount for frequencies.

Decline leaves cursor untouched. Empty intersection still consumes eligible block. Savings depend on mask.

**Compared paths** · postings/batch.rs:23–104 vs Lucene104PostingsReader.java:1037–1088

**Commits** · `1d63ce32b`

- batch.rs L23 (`crates/lucene-codecs/src/postings/batch.rs#L23`) · M54805, M54806

<a id="pcodecs57-pc57_54807"></a>
## Pc57 54807

Clear outputs and clamp maximum to at least one. Borrow within block through exclusive end and move to first unreturned ID. Pending refill accepted unlike Java assertion.

Materializes retained bitsets even for short prefixes. Borrowed callback can avoid output copies.

**Compared paths** · postings/batch.rs:110–182 vs Lucene104PostingsReader.java:1037–1088

**Commits** · `1d63ce32b`

- batch.rs L110 (`crates/lucene-codecs/src/postings/batch.rs#L110`) · M54807, M54808, M54809

<a id="pcodecs57-pc57_54810"></a>
## Pc57 54810

Nested versus flat oracle checks per document offsets, payload lengths and bytes, empty documents and wrapping signed deltas with document resets.

Shared decoder equivalence does not validate negative frequencies as legal postings.

**Compared paths** · postings/tests.rs:11–147 vs Lucene104PostingsReader.java:1295–1346

**Commits** · `03b6c7c59`

- tests.rs L11 (`crates/lucene-codecs/src/postings/tests.rs#L11`) · M54810, M54811

<a id="pcodecs57-pc57_54812"></a>
## Pc57 54812

Truncated VInts, bad totals, pointers and payload lengths compare errors. Mutated private spans and absent columns return None.

Flat slice boundaries are Rust specific. No Java exception text parity implied.

**Compared paths** · postings/tests.rs:150–223 vs Lucene104PostingsReader.java:1295–1346

**Commits** · `03b6c7c59`

- tests.rs L150 (`crates/lucene-codecs/src/postings/tests.rs#L150`) · M54812, M54813

<a id="pcodecs57-pc57_54814"></a>
## Pc57 54814

Open manifest and raw dense skip fixture then round position total down to a block multiple. Both scalar and bulk loops demand totalTermFreq error.

Checks empty refill termination by inspection of expected outcome. No timing measurement.

**Compared paths** · postings/tests.rs:230–323 vs Lucene104PostingsReader.java:1295–1320

**Commits** · `03b6c7c59`

- tests.rs L230 (`crates/lucene-codecs/src/postings/tests.rs#L230`) · M54814, M54815

<a id="pcodecs57-pc57_54816"></a>
## Pc57 54816

Seeded five skip and prefix patterns compare against whole document positions with counters for skipped docs, remaining positions and exact block boundary.

Shared fixture and cursor constrain oracle independence.

**Compared paths** · postings/tests.rs:336–387 vs Lucene104PostingsReader.java:1295–1320

**Commits** · `03b6c7c59`

- tests.rs L336 (`crates/lucene-codecs/src/postings/tests.rs#L336`) · M54816

<a id="pcodecs57-pc57_54817"></a>
## Pc57 54817

Mutate current frequency to zero and skipped frequency negative then require distinct errors. Check payload absent before first position across docs with real payloads.

Pre-position state is stronger than relying on last returned payload after nextPosition.

**Compared paths** · postings/tests.rs:393–434 vs Lucene104PostingsReader.java:1295–1346

**Commits** · `03b6c7c59`

- tests.rs L393 (`crates/lucene-codecs/src/postings/tests.rs#L393`) · M54817, M54818

<a id="pcodecs57-pc57_54819"></a>
## Pc57 54819

Test encoder subtracts previous plus one and flags explicit ZLong. Empty input and frequency five norm one check empty and one byte implicit cases.

Reader counterpart Lucene104PostingsReader.java:1449–1472. No unsigned extreme exercised by these cases.

**Compared paths** · postings/tests.rs:440–471 vs Lucene104PostingsWriter.java:543–557

**Commits** · `03b6c7c59`

- tests.rs L440 (`crates/lucene-codecs/src/postings/tests.rs#L440`) · M54819, M54820, M54821

