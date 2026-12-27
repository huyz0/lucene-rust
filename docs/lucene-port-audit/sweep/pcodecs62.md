# Postings writer fixtures and dictionary checks

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs62-postings_written_regex"></a>
## Postings written regex

A base-36 generator and additional Unicode and arbitrary bytes produce a sorted unique dictionary. Determinized queries compare the ordered keys, document frequency and first posting with a filtered scan. Larger patterns compare returned keys and explicitly require a nonempty match.

The reference shares the pattern implementation. State coverage differs between the eager and lazy automaton branches.

**Compared paths** · postings_writer/tests.rs:292–443 vs CompiledAutomaton.java:168–224,352–373 and lucene103/blocktree/IntersectTermsEnum.java:133–135,208–226

**Commits** · `6ab95984d`, `9d7d0c664`

- tests.rs L301 (`crates/lucene-codecs/src/postings_writer/tests.rs#L301`) · M55123, M55124

<a id="pcodecs62-postings_written_mixed"></a>
## Postings written mixed

A mixture of singleton metadata and short tails verifies document and frequency lists and a missing term. Document-only statistics use total frequency equal to document frequency. One singleton is resolved with no open doc input.

The singleton-only case asserts beta. It does not check every field statistic.

**Compared paths** · postings_writer/tests.rs:453–503,691–776 vs Lucene104PostingsWriter.java:562–580 and Lucene104PostingsReader.java:640–660

**Commits** · `44b4b0165`

- tests.rs L453 (`crates/lucene-codecs/src/postings_writer/tests.rs#L453`) · M55125, M55129, M55130

<a id="pcodecs62-postings_written_singleton_cursor"></a>
## Postings written singleton cursor

A singleton at document four tests next, exhaustion, advances from either side, and frequency handling under two field options and two request flags. The dedicated constructor rejects the nonsingleton term.

The Rust docs-only frequency assertion is a stronger local convention than the Java API requires when frequencies were not requested.

**Compared paths** · postings_writer/tests.rs:505–569 vs Lucene104PostingsReader.java:584–590,640–646,925–966

**Commits** · `7867edc49`

- tests.rs L511 (`crates/lucene-codecs/src/postings_writer/tests.rs#L511`) · M55126, M55127

<a id="pcodecs62-postings_written_bit_advance"></a>
## Postings written bit advance

Five density patterns over twenty thousand documents exercise both posting flags on two field configurations. Advances of eight gap sizes alternate with a next step every third operation and use a partition-point reference for each landed posting and requested frequency.

The assertion concerns returned postings. Block representation depends on the actual gap pattern.

**Compared paths** · postings_writer/tests.rs:571–684 vs Lucene104PostingsWriter.java:426–463 and Lucene104PostingsReader.java:910–966

**Commits** · `7867edc49`

- tests.rs L584 (`crates/lucene-codecs/src/postings_writer/tests.rs#L584`) · M55128

<a id="pcodecs62-postings_written_term_validation"></a>
## Postings written term validation

Empty term input, descending or repeated keys, an empty postings list and an unindexed field check distinct Rust input errors and offending ordinals. Java ordinarily consumes ordered term iterators and can skip a term with no remaining documents.

These are direct materialized-input checks.

**Compared paths** · postings_writer/tests.rs:779–865,1273–1290 vs Lucene103BlockTreeTermsWriter.java:367–399,991–1013 and PushPostingsWriterBase.java:128–168

**Commits** · `44b4b0165`, `3cbe44aed`

- tests.rs L779 (`crates/lucene-codecs/src/postings_writer/tests.rs#L779`) · M55131, M55132, M55133, M55134, M55145

<a id="pcodecs62-postings_written_document_validation"></a>
## Postings written document validation

The first term contains either descending IDs, duplicate IDs or a zero frequency. The helper checks the specific validation category. Java checks positive document deltas and obtains frequencies from a postings enum.

The nonpositive-frequency example selects zero only.

**Compared paths** · postings_writer/tests.rs:868–925 vs Lucene104PostingsWriter.java:259–276 and PushPostingsWriterBase.java:128–145

**Commits** · `44b4b0165`

- tests.rs L868 (`crates/lucene-codecs/src/postings_writer/tests.rs#L868`) · M55135, M55136, M55137

<a id="pcodecs62-postings_written_span_lengths"></a>
## Postings written span lengths

Eager replay compares complete doc and frequency sequences for 8191, 8192, 8193 and 16384 postings and an irregular 8292-entry example. A lazy final-document jump covers the spans at and above the boundary.

The jump checks the landed ID. Traversal work is not measured.

**Compared paths** · postings_writer/tests.rs:927–1003,1114–1154,1240–1270 vs Lucene104PostingsWriter.java:501–540 and Lucene104PostingsReader.java:676–719

**Commits** · `3514640d9`, `8143e018e`

- tests.rs L935 (`crates/lucene-codecs/src/postings_writer/tests.rs#L935`) · M55138, M55139, M55142, M55144

<a id="pcodecs62-postings_written_skip_control"></a>
## Postings written skip control

A generated document-only span plus eight tail entries is altered by overwriting forty initial local header and body bytes. A jump to the final doc is paired with an in-span error control.

This checks skipping damaged local bytes on the unverified-doc-input route. It does not exercise integrity verification.

**Compared paths** · postings_writer/tests.rs:1156–1238 vs Lucene104PostingsReader.java:676–719 and Lucene104PostingsWriter.java:533–540

**Commits** · `8143e018e`

- tests.rs L1168 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1168`) · M55143

<a id="pcodecs62-postings_written_flags"></a>
## Postings written flags

Tests compare eager docs-only output and lazy walks for 300, 512 and 8269 postings, plus a field omitting frequencies and a custom frequency tail with three, one and seven occurrences.

The custom-frequency case here is eager. Matching IDs alone cannot show which frequency bytes were unpacked.

**Compared paths** · postings_writer/tests.rs:1005–1112,1292–1325 vs Lucene104PostingsReader.java:420–428,584–590,640–662 and Lucene104PostingsWriter.java:395–399

**Commits** · `eb76a889c`, `31b491c6e`

- tests.rs L1013 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1013`) · M55140, M55141, M55146

<a id="pcodecs62-postings_written_dictionary_probes"></a>
## Postings written dictionary probes

Twenty five-document terms and twenty-six three-document terms check separate seeks and posting lists. Leading-byte batches of 2, 33, 34 and 40 probe singleton stats. An empty key sorts before m and z and retrieves its own ID.

The block split policy and term bounds determine how far these seeks descend.

**Compared paths** · postings_writer/tests.rs:1327–1526 vs Lucene103BlockTreeTermsWriter.java:217–223,1016–1072 and lucene103/blocktree/SegmentTermsEnum.java:253–258

**Commits** · `44b4b0165`, `b6f54d6a1`, `ad171a67c`, `a48d6037c`, `9d7d0c664`

- tests.rs L1331 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1331`) · M55147, M55148, M55149, M55150, M55151

<a id="pcodecs62-postings_written_position_tail"></a>
## Postings written position tail

Two terms exercise per-document position resets and singleton occurrences. Shape checks distinguish missing positions and an incorrect count. Decreasing positions are refused while two occurrences at position three round-trip.

These examples check lower and equal relative positions using ordinary absolute positions.

**Compared paths** · postings_writer/tests.rs:1528–1707 vs Lucene104PostingsWriter.java:278–280,304–318,594–624 and PushPostingsWriterBase.java:146–160

**Commits** · `a118be3d6`, `bc39e5259`

- tests.rs L1539 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1539`) · M55152, M55153, M55154, M55155

<a id="pcodecs62-postings_written_multi_field"></a>
## Postings written multi field

Shared outputs exercise a repeated term across title and body with distinct IDs and positions, three fields with independent keys and neighboring short and full blocks.

Examples use distinct field numbers.

**Compared paths** · postings_writer/tests.rs:1709–1816,1859–1942,2453–2517 vs Lucene103BlockTreeTermsWriter.java:367–399,1081–1095

**Commits** · `3cbe44aed`, `3514640d9`

- tests.rs L1719 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1719`) · M55156, M55159, M55174

<a id="pcodecs62-postings_written_empty_groups"></a>
## Postings written empty groups

The public field writer rejects no input. The shared postings layer accepts an empty group, avoids dictionary callbacks and checks headers and complete file footers under three stream configurations.

These entry points have different empty-input expectations.

**Compared paths** · postings_writer/tests.rs:1818–1856 vs Lucene103BlockTreeTermsWriter.java:1060–1112 and Lucene104PostingsWriter.java:705–735

**Commits** · `3cbe44aed`, `ac04e49f8`

- tests.rs L1819 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1819`) · M55157, M55158

<a id="pcodecs62-postings_written_position_boundaries"></a>
## Postings written position boundaries

A single document with 256 positions exercises write acceptance. A 259-document field verifies doc and frequency replay. Irregular positive deltas distributed across five documents check the exact 256-occurrence position sequence and per-document resets.

These tests distinguish the total-frequency boundary from the document-frequency boundary.

**Compared paths** · postings_writer/tests.rs:1944–2015,2560–2641 vs Lucene104PostingsWriter.java:342–357,413–415,584–594 and Lucene104PostingsReader.java:741–766

**Commits** · `150b33342`, `eb76a889c`

- tests.rs L1950 (`crates/lucene-codecs/src/postings_writer/tests.rs#L1950`) · M55160, M55161, M55176, M55177

<a id="pcodecs62-postings_written_shapes"></a>
## Postings written shapes

Generators use even IDs with a five-value frequency cycle or repeating gaps through 300 with frequencies through 1000. A direct docs-only encoder helper consumes the length and two compact integers to inspect the signed body token.

The helper returns the token independently of the field writer round trip.

**Compared paths** · postings_writer/tests.rs:2017–2092 vs Lucene104PostingsWriter.java:374–388,435–476

**Commits** · `3514640d9`, `fae2fbf92`

- tests.rs L2022 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2022`) · M55162, M55163, M55164

<a id="pcodecs62-postings_written_encoding_choice"></a>
## Postings written encoding choice

Expected tokens are zero for consecutive IDs, minus five for span 257, minus twelve for span 720, and seven for sparse one-and-one-hundred gaps. Java 10.6.1 compares the next width against the unrounded range as these tests expect.

Shape checks concern docs-only blocks. Separate field writes with frequencies verify document replay.

**Compared paths** · postings_writer/tests.rs:2094–2292 vs Lucene104PostingsWriter.java:435–476 and Lucene104PostingsReader.java:590–636

**Commits** · `fae2fbf92`, `9a5141ee1`

- tests.rs L2101 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2101`) · M55165, M55166, M55167, M55168

<a id="pcodecs62-postings_written_block_threading"></a>
## Postings written block threading

Sequences of 256, 257, 600 and 512 occurrences in distinct documents test full blocks, tails and cross-block bases. A separate 256-ID field omits frequencies. Two terms sharing a dictionary place a short list before one full block plus ten tail entries.

The assertions compare returned postings. Independent verification of field cardinality or each block token requires additional checks.

**Compared paths** · postings_writer/tests.rs:2294–2451,2519–2558 vs Lucene104PostingsWriter.java:392–486,562–580 and Lucene104PostingsReader.java:590–662,741–769

**Commits** · `3514640d9`, `fae2fbf92`

- tests.rs L2300 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2300`) · M55169, M55170, M55171, M55172, M55173, M55175

