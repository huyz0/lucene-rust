# Term-vector reconstruction, writer callbacks and dictionary fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs83-pc83_offsets"></a>
## Pc83 offsets

Sum final positions and offsets per term, calculate a per-field float predictor using double division, subtract predicted movement with wrapping arithmetic and pack lengths relative to full term size.

Rust keys predictor presence off positive occurrence count to handle flagged empty fields. Java emits whenever the offset flag is set. Complete residual vectors replace Java’s bounded block scratch.

**Compared paths** · term_vectors.rs:2174–2310 ↔ Lucene90CompressingTermVectorsWriter.java:626–703

**Commits** · `8ce2a61de`, `eb76a889c`

- term_vectors.rs L2174 (`crates/lucene-codecs/src/term_vectors.rs#L2174`) · M56778

<a id="pcodecs83-pc83_payload_write"></a>
## Pc83 payload write

Flatten occurrence payload lengths in document and field order. Encode a nonempty stream through 64-value blocks.

Rust collects a complete i64 column. Java feeds its reusable block writer directly from the existing integer buffer.

**Compared paths** · term_vectors.rs:2313–2323 ↔ Lucene90CompressingTermVectorsWriter.java:705–717

**Commits** · `8ce2a61de`, `eb76a889c`

- term_vectors.rs L2313 (`crates/lucene-codecs/src/term_vectors.rs#L2313`) · M56779

<a id="pcodecs83-pc83_write"></a>
## Pc83 write

Apply native chunk thresholds while adding every document and return the completed data, index and metadata files.

Convenience API holds the whole output and takes a complete input slice. Chunking bounds only pending document state.

**Compared paths** · term_vectors.rs:2335–2345 ↔ Lucene90TermVectorsFormat.java:170 and Lucene90CompressingTermVectorsWriter.java:321–335,720–735

**Commits** · `1dd4f1117`, `eb76a889c`, `56efe64f5`

- term_vectors.rs L2335 (`crates/lucene-codecs/src/term_vectors.rs#L2335`) · M56780

<a id="pcodecs83-pc83_literal"></a>
## Pc83 literal

Test-only literal sequence builder encodes the high length nibble, repeated extension bytes, terminal remainder and original bytes.

No match or dictionary coding. Production flush calls the compressor. The helper is not evidence of uncompressed production output.

**Compared paths** · term_vectors.rs:2353–2371 ↔ LZ4.java:150–174 and Lucene90CompressingTermVectorsWriter.java:426–429

**Commits** · `1dd4f1117`, `56efe64f5`

- term_vectors.rs L2353 (`crates/lucene-codecs/src/term_vectors.rs#L2353`) · M56781

<a id="pcodecs83-pc83_field"></a>
## Pc83 field

Check ranges before slicing each flattened stream. Restore term bytes from the preceding prefix and current suffix, accumulate position deltas, undo float offset corrections and rebuild owned payload lists.

Logical arithmetic matches normal input but Java defers term expansion to iteration and retains shared payload bytes. Cost grows with expanded keys and occurrence count.

**Compared paths** · term_vectors.rs:2397–2613 ↔ Lucene90CompressingTermVectorsReader.java:590–646,670–686,1115–1131,1276–1284

**Commits** · `7a99dbaf7`, `eb76a889c`

- term_vectors.rs L2397 (`crates/lucene-codecs/src/term_vectors.rs#L2397`) · M56782

<a id="pcodecs83-pc83_slice"></a>
## Pc83 slice

Read a vint length, advance with input bounds checks and return a borrowed slice of packed field metadata.

Callers can copy the borrowed region. The helper does not establish zero-copy document decoding.

**Compared paths** · term_vectors.rs:2621–2626 ↔ Lucene90CompressingTermVectorsReader.java:446–461,475–476

**Commits** · `7a99dbaf7`, `83d4d9810`

- term_vectors.rs L2621 (`crates/lucene-codecs/src/term_vectors.rs#L2621`) · M56783

<a id="pcodecs83-pc83_fixture"></a>
## Pc83 fixture

Supply an in-memory state and a binary term at frequency two. Build enabled occurrence axes, including one absent payload, and close the term, field and document scopes.

One field and term do not establish ordering or spare-buffer behavior on variable document shapes.

**Compared paths** · term_vectors_writer/tests.rs:9–47 ↔ TermVectorsWriter.java:63–105

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L9`) · M56784, M56785, M56786

<a id="pcodecs83-pc83_flags_test"></a>
## Pc83 flags test

Exercise six legal flag combinations with two suffixes. Check the active memory counter, encoded files, integrity, reopening, repeated close and forbidden post-finish calls.

Both expected document and expected bytes derive from the adapter’s buffered state. This limits independence of the oracle.

**Compared paths** · term_vectors_writer/tests.rs:50–127 ↔ Lucene90CompressingTermVectorsWriter.java:321–380,720–735 and Lucene90CompressingTermVectorsReader.java:748–757

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L50 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L50`) · M56787

<a id="pcodecs83-pc83_empty_test"></a>
## Pc83 empty test

Exercise counts zero, one and 129, alternating no fields and one fully flagged empty field. Reopen output, check integrity and inspect each document.

The test crosses the normal cap but does not assert exact boundaries, dirty counters or returned flags on the empty field.

**Compared paths** · term_vectors_writer/tests.rs:130–164 ↔ Lucene90CompressingTermVectorsWriter.java:382–403,626–659 and Lucene90CompressingTermVectorsReader.java:382–413,590–601

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L130 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L130`) · M56788

<a id="pcodecs83-pc83_scope_test"></a>
## Pc83 scope test

Reject invalid states and counts, ensure rejected calls permit recovery and require consistency between nonempty payloads, axes and occurrence counts. Distinguish absent and empty payloads from nonempty values.

Checks these particular misuse sequences. The constructor format path and all custom geometry combinations are outside this fixture.

**Compared paths** · term_vectors_writer/tests.rs:167–223,260–281 ↔ TermVectorsWriter.java:63–105 and Lucene90CompressingTermVectorsWriter.java:351–380

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L167 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L167`) · M56789, M56791

<a id="pcodecs83-pc83_wrapping_test"></a>
## Pc83 wrapping test

Exercise extreme signed positions and offsets and compare all three emitted files with direct encoding of the captured document.

No independent Java output or readback is checked here. The same wrapping arithmetic drives both sides.

**Compared paths** · term_vectors_writer/tests.rs:226–257 ↔ Lucene90CompressingTermVectorsWriter.java:375–377,673–676 and Lucene90CompressingTermVectorsReader.java:605–624

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L226 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L226`) · M56790

<a id="pcodecs83-pc83_acquire_test"></a>
## Pc83 acquire test

Inject an existing one-byte file for each output in turn. Check AlreadyExists, retained contents and zero length for other listed files.

A loop over listed names alone cannot distinguish no earlier outputs from correctly closed empty outputs.

**Compared paths** · term_vectors_writer/tests.rs:284–303 ↔ Lucene90CompressingTermVectorsWriter.java:258–305

**Commits** · `5b3583383`, `03b6c7c59`

- tests.rs L284 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L284`) · M56792

<a id="pcodecs83-pc83_mock"></a>
## Pc83 mock

Mock creation checks state and logs acquisition, operations and close. It can fail on acquisition or close and reports zero memory.

Event logging discards field, term and occurrence arguments. This double checks sequencing only.

**Compared paths** · term_vectors_writer/tests.rs:315–393 ↔ TermVectorsFormat.java:36–39 and TermVectorsWriter.java:63–105,331

**Commits** · `5b3583383`, `03b6c7c59`, `8d85cb797`

- tests.rs L315 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L315`) · M56793, M56794, M56795, M56796, M56797, M56798, M56799, M56800, M56801, M56802, M56803, M56804

<a id="pcodecs83-pc83_lifecycle_test"></a>
## Pc83 lifecycle test

Exercise close after success and error, primary error precedence, failed acquisition, unfinished close and callback order through finish.

The lifecycle mock checks returned errors. The unfinished close fixture inspects file lengths rather than capacity or retained spare objects.

**Compared paths** · term_vectors_writer/tests.rs:396–466 ↔ Lucene90CompressingTermVectorsWriter.java:310–317,720–735 and IOUtils.java:80–94,113–130

**Commits** · `5b3583383`, `03b6c7c59`, `8d85cb797`

- tests.rs L396 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L396`) · M56805, M56806, M56807

<a id="pcodecs83-pc83_sink"></a>
## Pc83 sink

Expose the nested document, field, term and occurrence callbacks, a final count, explicit close, memory reporting and a shared factory with per-operation sink lifetime.

Rust drivers supply explicit occurrences. Java also exposes an encoded proximity callback. The factory route is optional.

**Compared paths** · term_vectors_writer.rs:37–68 ↔ TermVectorsWriter.java:63–105,331 and TermVectorsFormat.java:36–39

**Commits** · `5b3583383`

- term_vectors_writer.rs L37 (`crates/lucene-codecs/src/term_vectors_writer.rs#L37`) · M56808, M56809, M56810, M56811, M56812, M56813, M56814, M56815, M56816, M56817, M56818

<a id="pcodecs83-pc83_helper"></a>
## Pc83 helper

Acquire a boxed sink, run the traversal and close after ordinary success or error. Propagate the traversal error ahead of a close failure, and translate invalid input into an I/O error.

No close callback is guaranteed on panic. The public wrapper states its returned-error scope. Java can attach suppressed failures.

**Compared paths** · term_vectors_writer.rs:74–105 ↔ TermVectorsFormat.java:36–39 and IOUtils.java:80–94,113–130

**Commits** · `5b3583383`

- term_vectors_writer.rs L74 (`crates/lucene-codecs/src/term_vectors_writer.rs#L74`) · M56819, M56820, M56821

<a id="pcodecs83-pc83_reuse"></a>
## Pc83 reuse

Drain completed fields into separate LIFO pools, retaining term buffers, and clear enabled occurrence vectors while dropping disabled ones.

Reusing high-water capacities avoids steady allocations but can accumulate different maxima at different slots. Nested payload data is dropped only when cleared or released.

**Compared paths** · term_vectors_writer.rs:154–170 ↔ Lucene90CompressingTermVectorsWriter.java:194–216,326–334,432–435

**Commits** · `83d4d9810`

- term_vectors_writer.rs L154 (`crates/lucene-codecs/src/term_vectors_writer.rs#L154`) · M56822, M56823

<a id="pcodecs83-pc83_create"></a>
## Pc83 create

Check segment cap and suffix, create the correct encoder and acquire three named outputs. Close earlier outputs on failure. Gate subsequent writes on finished and closed flags.

Java writes headers during acquisition and opens temporary index outputs. The Rust installer or caller handles cleanup. Custom geometry reaches assertions in the underlying encoder.

**Compared paths** · term_vectors_writer.rs:176–231 ↔ Lucene90CompressingTermVectorsWriter.java:257–305 and Lucene90CompressingTermVectorsFormat.java:71–90

**Commits** · `5b3583383`, `fbe0f2264`

- term_vectors_writer.rs L176 (`crates/lucene-codecs/src/term_vectors_writer.rs#L176`) · M56824, M56825

<a id="pcodecs83-pc83_doc"></a>
## Pc83 doc

Validate nesting and declared field count, bound documents by maxDoc and hand a complete buffered document to the encoder before recycling its storage.

Java accumulates terms directly in the pending chunk state. The Rust callback path can hold separate operation and encoder copies.

**Compared paths** · term_vectors_writer.rs:235–274 ↔ Lucene90CompressingTermVectorsWriter.java:321–335

**Commits** · `5b3583383`, `83d4d9810`

- term_vectors_writer.rs L235 (`crates/lucene-codecs/src/term_vectors_writer.rs#L235`) · M56826, M56827

<a id="pcodecs83-pc83_field_scope"></a>
## Pc83 field scope

Require an open document with capacity, a nonnegative term count and field number, and positions for payloads. Reuse a field slot and commit only after all declared terms close.

The adapter does not enforce increasing field order or a unique number per document.

**Compared paths** · term_vectors_writer.rs:276–332 ↔ Lucene90CompressingTermVectorsWriter.java:338–348 and TermVectorsWriter.java:74–83

**Commits** · `5b3583383`, `83d4d9810`

- term_vectors_writer.rs L276 (`crates/lucene-codecs/src/term_vectors_writer.rs#L276`) · M56828, M56829

<a id="pcodecs83-pc83_term_scope"></a>
## Pc83 term scope

Require positive frequency and a complete occurrence count for enabled axes. Copy term bytes and optional payloads, append signed occurrences and finish into the current field.

Ordering and duplicate terms are outside these checks. Empty payloads and absent payloads become empty byte vectors. Numeric ranges are preserved rather than normalized.

**Compared paths** · term_vectors_writer.rs:334–424 ↔ Lucene90CompressingTermVectorsWriter.java:351–380 and TermVectorsWriter.java:85–97

**Commits** · `5b3583383`, `83d4d9810`

- term_vectors_writer.rs L334 (`crates/lucene-codecs/src/term_vectors_writer.rs#L334`) · M56830, M56831, M56832

<a id="pcodecs83-pc83_finish"></a>
## Pc83 finish

Enforce the final document count, take and finish the encoder, then write all three byte vectors. Close clears active state and attempts all named outputs, preserving the first error.

Unlike Java chunk writes, data emission occurs at finish. Sink failures can surface only at close. Spare objects remain until writer destruction.

**Compared paths** · term_vectors_writer.rs:426–468 ↔ Lucene90CompressingTermVectorsWriter.java:310–317,720–735

**Commits** · `5b3583383`

- term_vectors_writer.rs L426 (`crates/lucene-codecs/src/term_vectors_writer.rs#L426`) · M56833, M56834

<a id="pcodecs83-pc83_memory"></a>
## Pc83 memory

Count adapter shallow bytes, active field and term vector capacities, primitive arrays and each nested payload capacity with saturating sums.

Linear in active terms and payload count. The documented estimate excludes encoded outputs and opaque chunks. Recycled spare capacities are also absent.

**Compared paths** · term_vectors_writer.rs:473–526 ↔ Lucene90CompressingTermVectorsWriter.java:1001–1014

**Commits** · `5b3583383`, `83d4d9810`

- term_vectors_writer.rs L473 (`crates/lucene-codecs/src/term_vectors_writer.rs#L473`) · M56835, M56836, M56837

<a id="pcodecs83-pc83_dict_basics"></a>
## Pc83 dict basics

Construct raw vints and short literal LZ4 bodies. Verify an empty dictionary and a single apple key without a compressed body.

Synthetic entries omit index data. The literal helper supports lengths below fifteen only.

**Compared paths** · terms_dict/tests.rs:8–71 ↔ DataOutput.java:198–206, LZ4.java:150–174 and Lucene90DocValuesProducer.java:1795–1802,1945–1955

**Commits** · `091d6f9f8`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/terms_dict/tests.rs#L8`) · M56838, M56839, M56840, M56841

<a id="pcodecs83-pc83_dict_prefix"></a>
## Pc83 dict prefix

Build a prefix-compressed block with three related keys, compare emitted values and repeated end results and exercise both length extensions with a manually encoded long literal.

These single-block cases cannot check indexed seeking or matches into the LZ4 preset dictionary.

**Compared paths** · terms_dict/tests.rs:76–179 ↔ Lucene90DocValuesProducer.java:1795–1816,1945–1968

**Commits** · `091d6f9f8`, `536939dfa`, `03b6c7c59`

- tests.rs L76 (`crates/lucene-codecs/src/terms_dict/tests.rs#L76`) · M56842, M56843, M56844, M56845

<a id="pcodecs83-pc83_dict_bounds"></a>
## Pc83 dict bounds

Reject a prefix longer than the previous term, an out-of-region first length and an overlong body vint. Accept a five-byte signed maximum.

The pinned Java vint loop lacks a five-byte guard. First-key tests exceed the available data as well as the declared maximum.

**Compared paths** · terms_dict/tests.rs:186–256 ↔ Lucene90DocValuesProducer.java:1804–1814,1948–1949 and DataInput.java:127–135

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L186 (`crates/lucene-codecs/src/terms_dict/tests.rs#L186`) · M56846, M56847, M56848

<a id="pcodecs83-pc83_dict_meta"></a>
## Pc83 dict meta

Build synthetic term and reverse-index metadata, verify selected fixed fields and byte consumption, and expect errors for bad shifts and large counts.

Most index coordinates are all zero and malformed-case assertions accept unrelated later errors. The valid fixture uses a synthetic reverse shift of four.

**Compared paths** · terms_dict/tests.rs:259–327 ↔ Lucene90DocValuesProducer.java:469–490 and DirectMonotonicReader.java:67–82

**Commits** · `091d6f9f8`, `eb76a889c`, `03b6c7c59`

- tests.rs L259 (`crates/lucene-codecs/src/terms_dict/tests.rs#L259`) · M56849, M56850, M56851

<a id="pcodecs83-pc83_dict_invalid"></a>
## Pc83 dict invalid

Reject negative or overflowing data ranges, declared block sizes beyond the maximum and invalid extension lengths. One block length case distinguishes the reason by message.

No joint inflation of both the metadata maximum and declared size is exercised. These are error checks rather than a memory measurement.

**Compared paths** · terms_dict/tests.rs:333–437 ↔ Lucene90DocValuesProducer.java:1771–1791,1803–1814,1945–1968

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L333 (`crates/lucene-codecs/src/terms_dict/tests.rs#L333`) · M56852, M56853, M56854

<a id="pcodecs83-pc83_dict_builders"></a>
## Pc83 dict builders

Encode unsigned shifts from a signed fixture value and emit 21-byte zero-valued monotonic headers at shift two.

Only fixture layout. A negative raw value is intentionally outside the regular Java writeVLong contract. No nonconstant block pointer is constructed.

**Compared paths** · terms_dict/tests.rs:439–465 ↔ DataOutput.java:236–252 and DirectMonotonicReader.java:67–82

**Commits** · `091d6f9f8`, `03b6c7c59`

- tests.rs L439 (`crates/lucene-codecs/src/terms_dict/tests.rs#L439`) · M56855, M56856

<a id="pcodecs83-pc83_dict_entry"></a>
## Pc83 dict entry

Compute checked ceiling counts for 64-term blocks and the reverse index with its sentinel. Read both monotonic metadata streams and the file coordinates. Reject a negative block maximum or a reverse shift outside zero through 62.

Metadata cost scales with the number of address blocks. Actual byte regions are checked when opened. The declared maximum term length is retained without validation here.

**Compared paths** · terms_dict.rs:71–150 ↔ Lucene90DocValuesProducer.java:469–490

**Commits** · `091d6f9f8`, `eb76a889c`, `b658a5c64`

- terms_dict.rs L71 (`crates/lucene-codecs/src/terms_dict.rs#L71`) · M56857

