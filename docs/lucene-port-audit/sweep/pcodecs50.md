# Memory fixtures, monotonic packing and norms fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs50-pc50_model"></a>
## Pc50 model

Build six fields of documents, frequencies, positions, offsets and concatenated payloads. The models and writer inputs coexist for comparisons.

The deterministic corpus has 300 documents, no singleton term and one term covering all documents per field.

**Compared paths** · memory/tests.rs:115–199 ↔ FSTTermsWriter.java:155–184, DirectPostingsFormat.java:287–365

**Commits** · `47281911b`

- tests.rs L115 (`crates/lucene-codecs/src/memory/tests.rs#L115`) · M54181, M54182, M54183, M54184

<a id="pcodecs50-pc50_segment"></a>
## Pc50 segment

Supply matching segment ID, suffix, maxDoc and field definitions to the writer and reader.

The normal path shares the same descriptors.

**Compared paths** · memory/tests.rs:201–217 ↔ FSTTermsWriter.java:121–151, FSTTermsReader.java:71–111

**Commits** · `47281911b`

- tests.rs L201 (`crates/lucene-codecs/src/memory/tests.rs#L201`) · M54185, M54186

<a id="pcodecs50-pc50_automaton"></a>
## Pc50 automaton

Determinize expressions and scan model keys byte by byte for accepted terms strictly above the start.

Shares the automaton but avoids dictionary navigation. Some starts exceed the Java contract requiring acceptance.

**Compared paths** · memory/tests.rs:220–254 ↔ Terms.java:51–65, FSTTermsReader.java:267–273, DirectPostingsFormat.java:651–662

**Commits** · `47281911b`

- tests.rs L220 (`crates/lucene-codecs/src/memory/tests.rs#L220`) · M54187, M54188, M54189, M54190

<a id="pcodecs50-pc50_targets"></a>
## Pc50 targets

Generate exact, extended, shortened and incremented keys. Traverse in modular order and compute the ceiling by linear scan.

Current target counts are coprime to the step 37. A future multiple of 37 would repeat only part of the probes.

**Compared paths** · memory/tests.rs:273–305 ↔ FSTTermsReader.java:395–409, DirectPostingsFormat.java:756–794

**Commits** · `47281911b`

- tests.rs L273 (`crates/lucene-codecs/src/memory/tests.rs#L273`) · M54191, M54192

<a id="pcodecs50-pc50_names"></a>
## Pc50 names

Pin the names FST50 and Direct.

Registration and dispatch are separate.

**Compared paths** · memory/tests.rs:308–311 ↔ FSTPostingsFormat.java:34, DirectPostingsFormat.java:93

**Commits** · `47281911b`

- tests.rs L308 (`crates/lucene-codecs/src/memory/tests.rs#L308`) · M54193

<a id="pcodecs50-pc50_output_share"></a>
## Pc50 output share

Check whole-output sharing, subtraction and addition with equal and differing metadata and the no-output sentinel.

The two populated samples share statistics.

**Compared paths** · memory/tests.rs:315–344 ↔ FSTTermOutputs.java:51–62,128–185

**Commits** · `47281911b`

- tests.rs L315 (`crates/lucene-codecs/src/memory/tests.rs#L315`) · M54194, M54195

<a id="pcodecs50-pc50_output_wire"></a>
## Pc50 output wire

Reverse encoded outputs and verify bytes, document frequency and matching read and skip offsets for short, long and missing arrays.

The flag distinguishes frequencies from docs-only. Only the explicit total of nine is compared in this helper.

**Compared paths** · memory/tests.rs:346–400 ↔ FSTTermOutputs.java:112–114,189–272

**Commits** · `47281911b`

- tests.rs L346 (`crates/lucene-codecs/src/memory/tests.rs#L346`) · M54196, M54197

<a id="pcodecs50-pc50_bad_length"></a>
## Pc50 bad length

Send a negative extended length to both read and skip, requiring errors.

Checks failure without pinning its class or position.

**Compared paths** · memory/tests.rs:403–415 ↔ FSTTermOutputs.java:223–237,253–263

**Commits** · `47281911b`

- tests.rs L403 (`crates/lucene-codecs/src/memory/tests.rs#L403`) · M54198

<a id="pcodecs50-pc50_fst_walk"></a>
## Pc50 fst walk

Write and reopen six fields, compare ordered terms, counts and documents, seek in both directions and compare automaton intersections with the scan.

Ordinary walks compare IDs. Intersections check lengths and cached metadata equality. Java Terms does not promise intersection seeks.

**Compared paths** · memory/tests.rs:420–533 ↔ FSTTermsReader.java:300–324,370–410,523–579

**Commits** · `47281911b`

- tests.rs L420 (`crates/lucene-codecs/src/memory/tests.rs#L420`) · M54199

<a id="pcodecs50-pc50_fst_guard"></a>
## Pc50 fst guard

Check refusal of an automaton simplified away from NORMAL.

One all-matching expression represents unsupported variants.

**Compared paths** · memory/tests.rs:536–551 ↔ FSTTermsReader.java:267–273

**Commits** · `47281911b`

- tests.rs L536 (`crates/lucene-codecs/src/memory/tests.rs#L536`) · M54200

<a id="pcodecs50-pc50_fst_integrity"></a>
## Pc50 fst integrity

Reject a short dictionary, changed body, wrong ID, too-small segment, fewer postings than reported documents and unsorted writer terms.

The inconsistent summary uses a manually supplied doc_count. Java derives it from observed documents.

**Compared paths** · memory/tests.rs:554–605 ↔ FSTTermsReader.java:71–156, FSTTermsWriter.java:155–184

**Commits** · `47281911b`

- tests.rs L554 (`crates/lucene-codecs/src/memory/tests.rs#L554`) · M54201

<a id="pcodecs50-pc50_direct_files"></a>
## Pc50 direct files

Write delegated postings and expose borrowed dictionary, document, position and payload files.

Reuse one complete file set across configurations.

**Compared paths** · memory/tests.rs:614–630 ↔ DirectPostingsFormat.java:98–116

**Commits** · `47281911b`

- tests.rs L614 (`crates/lucene-codecs/src/memory/tests.rs#L614`) · M54202, M54203

<a id="pcodecs50-pc50_direct_postings"></a>
## Pc50 direct postings

Walk all documents and compare frequencies, positions, offsets, payloads and terminal status. Check sentinels with positions disabled.

Frequencies of one to three and small payloads leave long position lists outside this case.

**Compared paths** · memory/tests.rs:635–668 ↔ DirectPostingsFormat.java:836–940,1593–1665,1757–1880,1946–1966,2149–2168

**Commits** · `47281911b`

- tests.rs L635 (`crates/lucene-codecs/src/memory/tests.rs#L635`) · M54204

<a id="pcodecs50-pc50_direct_advance"></a>
## Pc50 direct advance

Compare fresh and repeated advances with the first model document at or above each target. Fresh hits check frequency and first position when available.

Repeated advances check IDs only, without partial position consumption.

**Compared paths** · memory/tests.rs:671–704 ↔ DirectPostingsFormat.java:1593–1602,1665–1674,1757–1768,1880–1890,1946–1968,2149–2168

**Commits** · `47281911b`

- tests.rs L671 (`crates/lucene-codecs/src/memory/tests.rs#L671`) · M54205

<a id="pcodecs50-pc50_direct_model"></a>
## Pc50 direct model

Check fields, ordinals, seeks and postings under defaults and cutoffs one and one thousand. Check invalid ordinals and repeated exhaustion.

The overrides force all model terms to high or low frequency. No singleton term reaches the cutoff of one.

**Compared paths** · memory/tests.rs:706–795 ↔ DirectPostingsFormat.java:83–110,365–371,651–698,756–801

**Commits** · `47281911b`

- tests.rs L706 (`crates/lucene-codecs/src/memory/tests.rs#L706`) · M54206, M54207

<a id="pcodecs50-pc50_direct_intersect"></a>
## Pc50 direct intersect

Compare terms, ordinals, statistics and first posting with the scan for three skip settings. Probe unsupported seeks, an all-matching automaton and a dead start.

Java requires accepted starts. The dead-start refusal is outside that contract.

**Compared paths** · memory/tests.rs:797–872 ↔ DirectPostingsFormat.java:651–664,1062–1098,1471–1526, Terms.java:51–62

**Commits** · `47281911b`

- tests.rs L797 (`crates/lucene-codecs/src/memory/tests.rs#L797`) · M54208, M54209, M54210

<a id="pcodecs50-pc50_direct_damage"></a>
## Pc50 direct damage

Check missing positions, truncation of each file, changed document data and unsorted keys. Reopen nonpositional fields without position or payload files.

The successful case checks field count, one seek and a position sentinel.

**Compared paths** · memory/tests.rs:875–973 ↔ DirectPostingsFormat.java:98–116,343–355

**Commits** · `47281911b`

- tests.rs L875 (`crates/lucene-codecs/src/memory/tests.rs#L875`) · M54211, M54212

<a id="pcodecs50-pc50_packed_init"></a>
## Pc50 packed init

Check power-of-two sizes from 64 through 2^27 and allocate one block of signed 64-bit values. Reader errors use the corruption channel and invalid writer setup panics.

The maximum value buffer alone occupies one GiB in either language.

**Compared paths** · monotonic_block_packed.rs:28–62 ↔ AbstractBlockPackedWriter.java:27–28,54–67, MonotonicBlockPackedWriter.java:60–62

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L28 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L28`) · M54213, M54214, M54215

<a id="pcodecs50-pc50_packed_lifecycle"></a>
## Pc50 packed lifecycle

Flush a full block before adding another value, maintain the ordinal, finish a partial block once and require a panic on further additions.

Nonnegative values are an assertion-level precondition. Java also offers writer reset.

**Compared paths** · monotonic_block_packed.rs:66–94,384–389 ↔ AbstractBlockPackedWriter.java:69–83,103–114, MonotonicBlockPackedWriter.java:65–68

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L66 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L66`) · M54216, M54217, M54218, M54229

<a id="pcodecs50-pc50_packed_line"></a>
## Pc50 packed line

Compute a single-precision slope, lower the intercept in one pass and replace values with residuals in another. O(occupied entries) in place. Zero maximum residual omits packed bytes.

Signed wrap arithmetic follows Java. Large endpoints can invalidate the assumption of nonnegative residuals.

**Compared paths** · monotonic_block_packed.rs:97–131 ↔ MonotonicBlockPackedWriter.java:71–102, MonotonicBlockPackedReader.java:37–39

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L97 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L97`) · M54219

<a id="pcodecs50-pc50_packed_output"></a>
## Pc50 packed output

Reuse a growable byte buffer, zero unused values, run the packed bulk encoder over the complete block and emit only the occupied byte count.

Even a short final block with nonzero width costs work proportional to configured block size in both ports.

**Compared paths** · monotonic_block_packed.rs:134–151 ↔ AbstractBlockPackedWriter.java:118–133

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L134 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L134`) · M54220

<a id="pcodecs50-pc50_packed_load"></a>
## Pc50 packed load

Read intercepts, slopes, widths and packed residual bytes up front. Rust prechecks six bytes per header and the packed payload length before allocation.

Memory scales with block count plus packed bytes. Empty Vecs per zero-width block contribute inline metadata where Java references a shared zero reader.

**Compared paths** · monotonic_block_packed.rs:169–230 ↔ MonotonicBlockPackedReader.java:54–115

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L169 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L169`) · M54221

<a id="pcodecs50-pc50_packed_get"></a>
## Pc50 packed get

Expose size and block widths. Resolve a value by shift and mask, add an MSB-first residual to the predicted value and bypass unpacking for zero width. Constant work per lookup.

Rust uses a 128-bit accumulator for at most nine bytes. Java specializes the first byte and uses a long. Width 64 differs.

**Compared paths** · monotonic_block_packed.rs:233–261, packed_ints.rs:45–88 ↔ MonotonicBlockPackedReader.java:87–110,119–128,141–150

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L233 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L233`) · M54222, M54223, M54224

<a id="pcodecs50-pc50_packed_samples"></a>
## Pc50 packed samples

Check count, byte consumption and every decoded value for three block sizes with empty, linear, constant, noisy and extreme inputs. A perfect line must occupy six bytes.

Java also generates variable lengths and block sizes. The extreme Rust vector ends in three, keeping its slope small.

**Compared paths** · monotonic_block_packed.rs:271–334 ↔ TestPackedInts.java:1292–1333, MonotonicBlockPackedWriter.java:91–98

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L271 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L271`) · M54225, M54226, M54227

<a id="pcodecs50-pc50_packed_errors"></a>
## Pc50 packed errors

Probe a width of 65, excessive count, truncated payload, old version and invalid block size.

Several cases contain multiple invalid conditions and check only that an error was returned.

**Compared paths** · monotonic_block_packed.rs:337–380 ↔ MonotonicBlockPackedReader.java:59–86

**Commits** · `aa3e879ae`

- monotonic_block_packed.rs L337 (`crates/lucene-codecs/src/monotonic_block_packed.rs#L337`) · M54228

<a id="pcodecs50-pc50_norms_fields"></a>
## Pc50 norms fields

Supply synthetic field and norms records to exercise valid noncontiguous field numbers, an unknown number, omitted norms and unindexed fields.

Rust separates validation from parsing. The fixture checks both rejection conditions on small field sets.

**Compared paths** · norms/tests.rs:16–98 ↔ Lucene90NormsProducer.java:215–223

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L16 (`crates/lucene-codecs/src/norms/tests.rs#L16`) · M54230, M54231, M54232, M54233, M54234

<a id="pcodecs50-pc50_norms_build"></a>
## Pc50 norms build

Construct independent metadata and data file bytes with codec headers, empty suffix, little-endian entry fields and checksum footers. Convert entries for direct tests.

The offset helper assumes a one-byte name length. The synthetic dense jump count is zero where Java writes minus one. Dense reads ignore it.

**Compared paths** · norms/tests.rs:118–200,414–425 ↔ Lucene90NormsConsumer.java:47–77,104–137

**Commits** · `a25be12e8`, `6a7cf62bb`, `03b6c7c59`

- tests.rs L118 (`crates/lucene-codecs/src/norms/tests.rs#L118`) · M54235, M54236, M54237, M54238, M54239, M54240, M54241, M54252

<a id="pcodecs50-pc50_norms_empty"></a>
## Pc50 norms empty

Parse an empty directory and reject unsupported width three. Confirm the empty marker returns no value even with no data bytes.

Empty metadata and an explicit empty field are distinct paths.

**Compared paths** · norms/tests.rs:203–233 ↔ Lucene90NormsProducer.java:215–242,378–386

**Commits** · `a25be12e8`, `6a7cf62bb`, `03b6c7c59`

- tests.rs L203 (`crates/lucene-codecs/src/norms/tests.rs#L203`) · M54242, M54243, M54244

<a id="pcodecs50-pc50_norms_offsets"></a>
## Pc50 norms offsets

Check overflow and negative sparse offsets, dense document bounds, overflowing value locations and a negative dense base at document zero.

Java slices by the declared base and length. Rust checks the computed per-value location, so later documents can mask a negative base.

**Compared paths** · norms/tests.rs:246–321 ↔ Lucene90NormsProducer.java:246–283,378–428

**Commits** · `a25be12e8`, `eb76a889c`, `03b6c7c59`

- tests.rs L246 (`crates/lucene-codecs/src/norms/tests.rs#L246`) · M54245, M54246, M54247, M54248

<a id="pcodecs50-pc50_norms_values"></a>
## Pc50 norms values

Read a constant without a data file, decode signed samples at widths one through eight, and use sparse IDs one and three to select values by ordinal.

Sparse input covers a single unranked list with two hits and one miss.

**Compared paths** · norms/tests.rs:324–412 ↔ Lucene90NormsProducer.java:385–431,439–495

**Commits** · `a25be12e8`, `6a7cf62bb`, `03b6c7c59`

- tests.rs L324 (`crates/lucene-codecs/src/norms/tests.rs#L324`) · M54249, M54250, M54251

<a id="pcodecs50-pc50_norms_identity"></a>
## Pc50 norms identity

Check a valid data header and footer version, then reject a mismatched ID on metadata and data files.

The data check inspects footer structure at open separately from recomputing the whole checksum.

**Compared paths** · norms/tests.rs:428–452 ↔ Lucene90NormsProducer.java:63–79,88–105

**Commits** · `a25be12e8`, `03b6c7c59`

- tests.rs L428 (`crates/lucene-codecs/src/norms/tests.rs#L428`) · M54253, M54254, M54255

<a id="pcodecs50-pc50_norms_dense"></a>
## Pc50 norms dense

Round-trip dense values through the Rust writer and reader, verify the selected signed width for all five encodings and reject mismatched input length.

The constant case checks a size upper bound. Java chooses density from the count instead of taking a dense slice.

**Compared paths** · norms/tests.rs:455–475,522–581 ↔ Lucene90NormsConsumer.java:91–115,127–174, Lucene90NormsProducer.java:385–431

**Commits** · `8c41ccc62`, `eb76a889c`, `03b6c7c59`

- tests.rs L455 (`crates/lucene-codecs/src/norms/tests.rs#L455`) · M54256, M54258, M54259, M54260

<a id="pcodecs50-pc50_norms_cursor"></a>
## Pc50 norms cursor

Compare a persistent NormsReader with one-shot lookup in both directions for dense, constant, sparse and empty inputs. Out-of-range probes compare success status.

Only 43 sparse documents in one list and a four-byte wider dense field are used. Several branches share the same fallback helper.

**Compared paths** · norms/tests.rs:483–519 ↔ Lucene90NormsProducer.java:378–495

**Commits** · `7867edc49`, `03b6c7c59`

- tests.rs L483 (`crates/lucene-codecs/src/norms/tests.rs#L483`) · M54257

