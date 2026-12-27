# Postings cursor and metadata fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs58-postings_impact_deltas"></a>
## Postings impact deltas

The vectors check implicit and explicit norm steps through the signed long maximum, incomplete frequency or norm data and wrapping when the unsigned frequency step reaches the sign bit.

The overflow case exercises arithmetic behavior outside ordinary writer output.

**Compared paths** · postings/tests.rs:474–492,551–589 vs Lucene104PostingsReader.java:1449–1471 and Lucene104PostingsWriter.java:543–558

**Commits** · `bfc0af08a`, `eb76a889c`

- tests.rs L474 (`crates/lucene-codecs/src/postings/tests.rs#L474`) · M54822, M54825, M54826, M54827

<a id="pcodecs58-postings_impact_reference"></a>
## Postings impact reference

A slice cursor supplies the reference loop. Four hundred constructed sequences compare visitor outputs and every byte prefix exercises partial final entries.

The two Rust implementations compare pairs on success and rejection status on errors. This does not require identical partial callbacks.

**Compared paths** · postings/tests.rs:496–548 vs Lucene104PostingsReader.java:1449–1471

**Commits** · `4e24fe93c`

- tests.rs L496 (`crates/lucene-codecs/src/postings/tests.rs#L496`) · M54823, M54824

<a id="pcodecs58-postings_headers"></a>
## Postings headers

Helpers supply independent headers and empty-sink footers for doc, positions and payload inputs. An unexpected codec must fail to open.

These are framing fixtures. No checksum of a completed body is established.

**Compared paths** · postings/tests.rs:591–606,2669–2683 vs Lucene104PostingsReader.java:125–160

**Commits** · `620d7c108`, `e6a1b00fd`

- tests.rs L591 (`crates/lucene-codecs/src/postings/tests.rs#L591`) · M54828, M54829, M54897, M54898

<a id="pcodecs58-postings_tail_cases"></a>
## Postings tail cases

Hand-built group tails exercise explicit and implicit frequencies, unshifted document-only deltas, and 255 nonunit entries just below the full block threshold.

Examples target tail arithmetic independent of the production writer.

**Compared paths** · postings/tests.rs:609–677,746–775 vs Lucene104PostingsReader.java:640–662 and lucene104/PostingsUtil.java:31–73

**Commits** · `620d7c108`

- tests.rs L609 (`crates/lucene-codecs/src/postings/tests.rs#L609`) · M54830, M54831, M54832, M54835

<a id="pcodecs58-postings_flag_dispatch"></a>
## Postings flag dispatch

Custom frequencies and ordinary frequencies share tail decoding. The custom case compares eager documents and frequencies and walks lazy documents. Unindexed inputs exercise both opening paths.

Coverage depends on frequency flags actually encoded in these examples.

**Compared paths** · postings/tests.rs:679–743 vs Lucene104PostingsReader.java:640–662 and lucene104/PostingsUtil.java:39–70

**Commits** · `31b491c6e`

- tests.rs L686 (`crates/lucene-codecs/src/postings/tests.rs#L686`) · M54833, M54834

<a id="pcodecs58-postings_singleton_dispatch"></a>
## Postings singleton dispatch

The standalone singleton helper reconstructs document 9 and frequency 4 and checks for a missing ID. The general eager and lazy constructors reject singleton input.

Java places singleton handling inside the postings reader. The Rust tests exercise separate entry points.

**Compared paths** · postings/tests.rs:778–792,1332–1351,1462–1476 vs Lucene104PostingsReader.java:640–646

**Commits** · `620d7c108`, `082f85bf1`

- tests.rs L778 (`crates/lucene-codecs/src/postings/tests.rs#L778`) · M54836, M54852, M54853, M54865

<a id="pcodecs58-postings_docs_span"></a>
## Postings docs span

A document-only level-one header gives the terminal delta and span length. Tests cover an 8192-document span plus eight tail entries and check how much header input remains.

The document-only header has no frequency or position extras.

**Compared paths** · postings/tests.rs:798–801,831–862,1039–1052 vs Lucene104PostingsReader.java:676–697 and Lucene104PostingsWriter.java:501–540

**Commits** · `327e42f53`

- tests.rs L798 (`crates/lucene-codecs/src/postings/tests.rs#L798`) · M54837, M54839, M54843

<a id="pcodecs58-postings_impacts_span"></a>
## Postings impacts span

A synthetic frequency span embeds a short skip region and an encoded impact list. The materialized cursor exposes impact levels at the first and last blocks and then the tail.

Probes concern lookup in stored impact lists. They do not compare scores or exercise every jump.

**Compared paths** · postings/tests.rs:810–828,916–989 vs Lucene104PostingsWriter.java:501–540 and Lucene104PostingsReader.java:676–716,1378–1400

**Commits** · `f89f2fe76`

- tests.rs L810 (`crates/lucene-codecs/src/postings/tests.rs#L810`) · M54838, M54841

<a id="pcodecs58-postings_span_positions"></a>
## Postings span positions

The isolated level-one parser example checks positional and payload pointers, byte state, skip-region end and three impacts.

No positional block traversal follows this header.

**Compared paths** · postings/tests.rs:992–1036 vs Lucene104PostingsReader.java:697–715

**Commits** · `327e42f53`

- tests.rs L992 (`crates/lucene-codecs/src/postings/tests.rs#L992`) · M54842

<a id="pcodecs58-postings_local_impacts"></a>
## Postings local impacts

Block helpers emit consecutive documents, optional encoded impacts and equal-value frequency bodies. Probes at 0, 255 and 256 test block-boundary selection.

Impact values are supplied independently of frequencies and norms.

**Compared paths** · postings/tests.rs:865–913,1070–1124 vs Lucene104PostingsWriter.java:392–478 and Lucene104PostingsReader.java:741–765

**Commits** · `f89f2fe76`, `e6a1b00fd`

- tests.rs L865 (`crates/lucene-codecs/src/postings/tests.rs#L865`) · M54840, M54844, M54845

<a id="pcodecs58-postings_full_and_tail"></a>
## Postings full and tail

Consecutive blocks of 256 exercise exact exhaustion and a following document 260 with frequency 7. The docs-only case omits frequencies.

The document-only input here spans one full block.

**Compared paths** · postings/tests.rs:1127–1206 vs Lucene104PostingsReader.java:590–674

**Commits** · `e6a1b00fd`

- tests.rs L1127 (`crates/lucene-codecs/src/postings/tests.rs#L1127`) · M54846, M54847, M54848

<a id="pcodecs58-postings_bitset_packed"></a>
## Postings bitset packed

An eight-word bitmap yields every even member, and zero or 320 set bits exercise rejection. A packed block uses alternating gaps of one and three and checks reconstructed IDs.

Hand-selected encodings check their decoders in isolation.

**Compared paths** · postings/tests.rs:1209–1329 vs Lucene104PostingsWriter.java:438–476 and Lucene104PostingsReader.java:590–627

**Commits** · `e6a1b00fd`, `7867edc49`

- tests.rs L1209 (`crates/lucene-codecs/src/postings/tests.rs#L1209`) · M54849, M54850, M54851

<a id="pcodecs58-postings_materialized_cursor"></a>
## Postings materialized cursor

An in-memory fixture pairs document and frequency slices with empty impacts. Tests cover initial state, ordered iteration, exact and gap advances, continuation, empty and exhausted sets, and sentinel targets.

Repeated or backward advances have an explicit Rust behavior where Java leaves target at or before current undefined.

**Compared paths** · postings/tests.rs:1353–1459 vs DocIdSetIterator.java:134–163

**Commits** · `18247f259`

- tests.rs L1353 (`crates/lucene-codecs/src/postings/tests.rs#L1353`) · M54854, M54855, M54856, M54857, M54858, M54859, M54860, M54861, M54862, M54863, M54864

<a id="pcodecs58-postings_lazy_span"></a>
## Postings lazy span

A sequential traversal compares 8192 documents plus eight tail entries. Target 8195 can skip a damaged earlier span while an in-span target of 100 checks the damaged body.

The skip witness uses a document-only span.

**Compared paths** · postings/tests.rs:1479–1585 vs Lucene104PostingsReader.java:676–719

**Commits** · `327e42f53`

- tests.rs L1479 (`crates/lucene-codecs/src/postings/tests.rs#L1479`) · M54866, M54867

<a id="pcodecs58-postings_lazy_flags"></a>
## Postings lazy flags

Sequential lazy traversal compares two blocks and a three-entry tail to eager results. A separate three-block cursor compares modes with and without impacts and checks a no-impacts checkpoint at 300.

Mode agreement uses shared low-level decoders.

**Compared paths** · postings/tests.rs:1588–1681 vs Lucene104PostingsReader.java:640–674,834–940

**Commits** · `082f85bf1`, `935b3d46e`

- tests.rs L1588 (`crates/lucene-codecs/src/postings/tests.rs#L1588`) · M54868, M54869

<a id="pcodecs58-postings_shallow_transition"></a>
## Postings shallow transition

Following document zero and shallow target 300, next begins with 256 then 257. Advancing to the sentinel terminates from initial, pending and decoded states and preserves exhaustion.

The shallow transition checks block selection independently of normal target advance.

**Compared paths** · postings/tests.rs:1684–1760 vs Lucene104PostingsReader.java:881–940 and DocIdSetIterator.java:141–159

**Commits** · `eb76a889c`, `a44df076c`

- tests.rs L1684 (`crates/lucene-codecs/src/postings/tests.rs#L1684`) · M54870, M54871

<a id="pcodecs58-postings_level_one_errors"></a>
## Postings level one errors

A one-byte discrepancy in the short skip region and a negative signed impact length exercise explicit rejection. The control header defers failure until later input.

Header controls are partial streams.

**Compared paths** · postings/tests.rs:1763–1849 vs Lucene104PostingsReader.java:693–716

**Commits** · `eb76a889c`

- tests.rs L1763 (`crates/lucene-codecs/src/postings/tests.rs#L1763`) · M54872, M54873

<a id="pcodecs58-postings_local_lengths"></a>
## Postings local lengths

Malformed local lengths include negative impact metadata, a signed-high block length and a body one byte shorter than advertised. The examples distinguish structured decoder errors from successful reads.

Local range checks do not prove full-file integrity.

**Compared paths** · postings/tests.rs:1855–1910,2089–2133 vs Lucene104PostingsReader.java:741–765,834–868

**Commits** · `eb76a889c`

- tests.rs L1855 (`crates/lucene-codecs/src/postings/tests.rs#L1855`) · M54874, M54875, M54880

<a id="pcodecs58-postings_cursor_consistency"></a>
## Postings cursor consistency

Overstated terminal IDs can leave an apparent 344-entry tail or make a unary block fall below the target. Nonascending packed examples exercise advance after a prior hit and on a fresh cursor.

These intentionally inconsistent streams check defensive behavior outside the sorted postings contract.

**Compared paths** · postings/tests.rs:1925–1961,2220–2310 vs Lucene104PostingsReader.java:640–641,935–955

**Commits** · `eb76a889c`, `7867edc49`

- tests.rs L1925 (`crates/lucene-codecs/src/postings/tests.rs#L1925`) · M54876, M54883, M54884

<a id="pcodecs58-postings_positions_bounds"></a>
## Postings positions bounds

Checks distinguish negative total term frequency from counts above 32 bits, compare inline payload length with available input and require positional indexing for selected document reads.

The count case exercises validation boundaries without constructing a complete large postings stream.

**Compared paths** · postings/tests.rs:1969–2086 vs Lucene104PostingsReader.java:1178–1215

**Commits** · `7b4f189ad`, `eb76a889c`

- tests.rs L1969 (`crates/lucene-codecs/src/postings/tests.rs#L1969`) · M54877, M54878, M54879

<a id="pcodecs58-postings_shifted_alignment"></a>
## Postings shifted alignment

A per-bit reference checks signed word and partial-word shifts from four input words into three output words, including clipped boundaries.

The reference starts with zero destination words.

**Compared paths** · postings/tests.rs:2139–2169 vs DocIdSetIterator.java:186–201 and Lucene104PostingsReader.java:971–1020

**Commits** · `7aa95ff72`

- tests.rs L2139 (`crates/lucene-codecs/src/postings/tests.rs#L2139`) · M54881

<a id="pcodecs58-postings_lazy_impact_bounds"></a>
## Postings lazy impact bounds

A damaged second local header is placed behind a preceding block. The probe advances past the first block and checks an impact-related error.

The error category alone does not identify the byte offset.

**Compared paths** · postings/tests.rs:2177–2217 vs Lucene104PostingsReader.java:834–868

**Commits** · `7aa95ff72`

- tests.rs L2177 (`crates/lucene-codecs/src/postings/tests.rs#L2177`) · M54882

<a id="pcodecs58-postings_lazy_skipped_body"></a>
## Postings lazy skipped body

A malformed zero-bit first body precedes a valid block. Target 300 can skip over it while target 10 requires decoding it.

The example isolates local skipping.

**Compared paths** · postings/tests.rs:2313–2370 vs Lucene104PostingsReader.java:834–940

**Commits** · `082f85bf1`

- tests.rs L2313 (`crates/lucene-codecs/src/postings/tests.rs#L2313`) · M54885

<a id="pcodecs58-postings_lazy_tail_sequence"></a>
## Postings lazy tail sequence

Tail-only cursor examples check no rewind, advancing beyond the final hit, initial iteration and stable exhaustion.

Java leaves some repeated calls unspecified.

**Compared paths** · postings/tests.rs:2373–2442 vs Lucene104PostingsReader.java:834–940 and DocIdSetIterator.java:134–163

**Commits** · `082f85bf1`

- tests.rs L2373 (`crates/lucene-codecs/src/postings/tests.rs#L2373`) · M54886, M54887, M54888

<a id="pcodecs58-postings_metadata_base"></a>
## Postings metadata base

A delta moves the document pointer from ten to fifteen. Absolute decoding checks replacement of stale document and positional pointers.

Fields read depend on configured index options.

**Compared paths** · postings/tests.rs:2445–2515 vs Lucene104PostingsReader.java:215–253 and Lucene104PostingsWriter.java:660–698

**Commits** · `620d7c108`, `e6a1b00fd`

- tests.rs L2445 (`crates/lucene-codecs/src/postings/tests.rs#L2445`) · M54889, M54890

<a id="pcodecs58-postings_metadata_pulsing"></a>
## Postings metadata pulsing

A singleton absolute ID of seven precedes a zigzag delta of three with a stable pointer. Other inputs supply a delta in absolute mode or lack a preceding singleton.

The cases isolate term metadata from postings body decoding.

**Compared paths** · postings/tests.rs:2518–2588 vs Lucene104PostingsReader.java:215–253

**Commits** · `620d7c108`

- tests.rs L2518 (`crates/lucene-codecs/src/postings/tests.rs#L2518`) · M54891, M54892, M54893

<a id="pcodecs58-postings_metadata_position_options"></a>
## Postings metadata position options

Payloads or offsets request a pay pointer. Position counts of 256 and 257 distinguish the conditional last block offset.

The probes inspect metadata without seeking corresponding positions.

**Compared paths** · postings/tests.rs:2591–2667 vs Lucene104PostingsReader.java:215–253 and Lucene104PostingsWriter.java:660–698

**Commits** · `e6a1b00fd`

- tests.rs L2591 (`crates/lucene-codecs/src/postings/tests.rs#L2591`) · M54894, M54895, M54896

