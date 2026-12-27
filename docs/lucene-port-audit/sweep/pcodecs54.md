# Point metadata, packed IDs and traversal fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs54-pc54_callbacks"></a>
## Pc54 callbacks

Compare packed values to inclusive bounds once per point or run. Expand ranges directly and bits with word offsets and a base, checking the bit count. Compare sorted hits on contiguous, spaced and repeated-value inputs of 2,000 points and require each relevant callback.

Order is normalized and the reference uses the same reader.

**Compared paths** · points/intersect_tests.rs:403–483 ↔ PointValues.java:289–330, DocIdsWriter.java:477–510

**Commits** · `e9eaa96de`, `03b6c7c59`

- intersect_tests.rs L403 (`crates/lucene-codecs/src/points/intersect_tests.rs#L403`) · M54501, M54502, M54503, M54504

<a id="pcodecs54-pc54_unknown"></a>
## Pc54 unknown

Write only field zero and expect the public range operation on number seven to return IllegalFieldNumber.

Checks the enclosing range call.

**Compared paths** · points/intersect_tests.rs:487–502 ↔ Lucene90PointsReader.java:136–145

**Commits** · `03b6c7c59`

- intersect_tests.rs L487 (`crates/lucene-codecs/src/points/intersect_tests.rs#L487`) · M54505

<a id="pcodecs54-pc54_input_order"></a>
## Pc54 input order

Generate distinct ascending big-endian integer keys at stride 37. Compare all three files after deterministic input shuffles at nine sizes through 4,097. Read back 5,000 points to compare keys, documents, point count and both extrema.

Exercises output equivalence under permutations.

**Compared paths** · points/intersect_tests.rs:508–573 ↔ BKDWriter.java:462–466,606–616

**Commits** · `eb76a889c`, `b0438ab70`, `03b6c7c59`

- intersect_tests.rs L508 (`crates/lucene-codecs/src/points/intersect_tests.rs#L508`) · M54506, M54507, M54508

<a id="pcodecs54-pc54_extra_and_equal"></a>
## Pc54 extra and equal

Compare three files after permuting 300 two-dimensional records with opposing coordinate order and one indexed axis. Decode 64 records in eight equal-key groups and check document order.

The tie input supplies ascending document IDs.

**Compared paths** · points/intersect_tests.rs:576–627 ↔ BKDWriter.java:462–466,524–544,606–616

**Commits** · `eb76a889c`, `b0438ab70`, `03b6c7c59`

- intersect_tests.rs L576 (`crates/lucene-codecs/src/points/intersect_tests.rs#L576`) · M54509, M54510

<a id="pcodecs54-pc54_index_errors"></a>
## Pc54 index errors

Hand-build a one-byte field and write little groups of seven significant bits with continuation flags. Drive a crossing traversal to assert errors for negative split code, negative left-subtree length and an overflowing right-leaf pointer.

Synthetic packed index records isolate arithmetic checks from file validation.

**Compared paths** · points/intersect_tests.rs:635–751 ↔ BKDReader.java:688–746, DataOutput.java:198–205,236–250

**Commits** · `eb76a889c`, `03b6c7c59`

- intersect_tests.rs L635 (`crates/lucene-codecs/src/points/intersect_tests.rs#L635`) · M54511, M54512, M54513, M54514, M54515, M54516

<a id="pcodecs54-pc54_argument_checks"></a>
## Pc54 argument checks

Exercise lower-bound length mismatches with a valid range control, both estimate entry points on an unknown field and a range estimate with incompatible widths.

Checks errors at public codec boundaries.

**Compared paths** · points/intersect_tests.rs:758–780,890–916 ↔ Lucene90PointsReader.java:136–145, PointRangeQuery.java:134–146,250–265

**Commits** · `eb76a889c`, `536939dfa`, `03b6c7c59`

- intersect_tests.rs L758 (`crates/lucene-codecs/src/points/intersect_tests.rs#L758`) · M54517, M54524, M54525

<a id="pcodecs54-pc54_tree_inputs"></a>
## Pc54 tree inputs

Generate sortable long values for 200 IDs not divisible by three in 0 through 299, with four per leaf. Separately provide a synthetic metadata-only shape for subtree arithmetic.

Only the first helper constructs the three files.

**Compared paths** · points/intersect_tests.rs:786–825 ↔ BKDWriter.java:606–616, BKDReader.java:526–551

**Commits** · `536939dfa`, `03b6c7c59`

- intersect_tests.rs L786 (`crates/lucene-codecs/src/points/intersect_tests.rs#L786`) · M54518, M54519

<a id="pcodecs54-pc54_tree_counts"></a>
## Pc54 tree counts

Check node totals in a three-leaf tree with a short last leaf, two exactly full leaves and a single short leaf. Check positive results at two nodes using hand-assigned maximum signed 32-bit counts.

Checks subtree arithmetic independently of traversal and metadata parsing.

**Compared paths** · points/intersect_tests.rs:837–885 ↔ BKDReader.java:526–551

**Commits** · `536939dfa`, `03b6c7c59`

- intersect_tests.rs L837 (`crates/lucene-codecs/src/points/intersect_tests.rs#L837`) · M54520, M54521, M54522, M54523

<a id="pcodecs54-pc54_suffix_matrix"></a>
## Pc54 suffix matrix

For five intervals and six signed bases compare 259 suffix bytes against full sortable-value comparisons, check each inclusive pair of bounds, and expect fallback for a short prefix.

Uses the scalar matcher as the local reference.

**Compared paths** · points/intersect_tests.rs:919–947 ↔ PointRangeQuery.java:134–146,403–407

**Commits** · `170fa36f9`

- intersect_tests.rs L919 (`crates/lucene-codecs/src/points/intersect_tests.rs#L919`) · M54526

<a id="pcodecs54-pc54_count_matrix"></a>
## Pc54 count matrix

Reuse scratch across 55 ordered bound pairs and compare whole-cell counts plus accepted boundary documents with range enumeration. Require positive contributions of both kinds and reject number 99.

Uses one value per document.

**Compared paths** · points/intersect_tests.rs:954–991 ↔ PointRangeQuery.java:383–447

**Commits** · `6ef8ef556`, `170fa36f9`

- intersect_tests.rs L954 (`crates/lucene-codecs/src/points/intersect_tests.rs#L954`) · M54527

<a id="pcodecs54-pc54_cross_estimate"></a>
## Pc54 cross estimate

Classify every comparison as crossing, reject value or document callbacks and compare the estimate with per-leaf size rounded up after halving. Require a positive comparison count.

The expected count uses the same reader's subtree sizes.

**Compared paths** · points/intersect_tests.rs:1002–1030 ↔ PointValues.java:414–439

**Commits** · `536939dfa`, `03b6c7c59`

- intersect_tests.rs L1002 (`crates/lucene-codecs/src/points/intersect_tests.rs#L1002`) · M54528, M54529, M54530, M54531

<a id="pcodecs54-pc54_metadata"></a>
## Pc54 metadata

Check the metadata codec, version, ID and suffix. Read each numbered BKD record up to the signed minus-one terminator, reject other negative numbers, consume two sidecar lengths and verify the metadata footer.

Returns field numbers, counts and bounds without requiring tree bytes.

**Compared paths** · points/metadata.rs:18–49 ↔ Lucene90PointsReader.java:88–121

**Commits** · `3bd3c71de`

- metadata.rs L18 (`crates/lucene-codecs/src/points/metadata.rs#L18`) · M54532

<a id="pcodecs54-pc54_fixed_keys"></a>
## Pc54 fixed keys

Convert each four- or eight-byte indexed key to an unsigned big-endian integer and compare inclusively. Conversion reads only the indexed leading bytes, preserving the packed lexicographic order.

One indexed dimension. Unsupported widths or short slices signal fallback.

**Compared paths** · points/packed.rs:23–57 ↔ PointRangeQuery.java:134–146

**Commits** · `170fa36f9`

- packed.rs L23 (`crates/lucene-codecs/src/points/packed.rs#L23`) · M54533, M54534, M54535

<a id="pcodecs54-pc54_suffix_matching"></a>
## Pc54 suffix matching

Own the bounds and cache fixed-width keys. For a matching prefix length derive an inclusive final-byte interval, using inverted bounds for disjoint prefixes. Count a full interval by length and other runs with the byte-range kernel.

One indexed dimension and one suffix byte. Other shapes request ordinary visits.

**Compared paths** · points/packed.rs:61–97 ↔ BKDReader.java:937–966, PointRangeQuery.java:134–146,403–407

**Commits** · `170fa36f9`

- packed.rs L61 (`crates/lucene-codecs/src/points/packed.rs#L61`) · M54536, M54537, M54538

<a id="pcodecs54-pc54_tree_count"></a>
## Pc54 tree count

Allocate or reuse traversal scratch, validate the field and single dimension, initialize from the root pointer and restore scratch after traversal. The result sums fully accepted subtrees while the visitor handles crossing leaves.

Counts points. Query-level conversion to live document counts depends on uniqueness and deletion checks.

**Compared paths** · points/packed.rs:118–150, points.rs:1870–1937 ↔ PointRangeQuery.java:362–366,383–447

**Commits** · `170fa36f9`, `6ef8ef556`

- packed.rs L118 (`crates/lucene-codecs/src/points/packed.rs#L118`) · M54539, M54540

<a id="pcodecs54-pc54_packed_visitor"></a>
## Pc54 packed visitor

Pass a reusable vector to the visitor for a fully accepted leaf. Decode 16-bit deltas in storage order or split 21-bit words, triples and residual values after checking their byte slices. Leave other markers available to the regular decoder.

Requires a visitor accepting unordered IDs. Crossing leaves preserve value association.

**Compared paths** · points/packed_ids.rs:13–82, points.rs:1949–1954 ↔ DocIdsWriter.java:443–473,497–510

**Commits** · `4defc30d8`, `cea55bc79`

- packed_ids.rs L13 (`crates/lucene-codecs/src/points/packed_ids.rs#L13`) · M54541, M54542

<a id="pcodecs54-pc54_delta16"></a>
## Pc54 delta16

Read the base and two bytes per document. Split output at half count, place each word's upper and lower deltas into corresponding halves and add the odd final unsigned short to the base.

Wrapping addition follows signed Java integer arithmetic.

**Compared paths** · points/packed_ids.rs:84–108 ↔ DocIdsWriter.java:312–335

**Commits** · `4defc30d8`

- packed_ids.rs L84 (`crates/lucene-codecs/src/points/packed_ids.rs#L84`) · M54543, M54544

<a id="pcodecs54-pc54_packed21"></a>
## Pc54 packed21

Round one third of the count down to a multiple of 16. Expand two lanes of upper 21 bits and combine paired low fields for the third using borrowed bytes. Decode residual triples by logical shifts and remaining singles by short plus byte.

A conservative size precheck precedes precise reads. Output storage is linear in leaf size.

**Compared paths** · points/packed_ids.rs:111–191 ↔ DocIdsWriter.java:337–377

**Commits** · `4defc30d8`, `cea55bc79`

- packed_ids.rs L111 (`crates/lucene-codecs/src/points/packed_ids.rs#L111`) · M54545, M54546, M54547

<a id="pcodecs54-pc54_refill"></a>
## Pc54 refill

Compare source and destination after dimension copies and three refill options for widths one through eight and sixteen.

Checks contents under reuse and replacement settings without inspecting allocation counts.

**Compared paths** · points/tests.rs:10–28 ↔ BKDReader.java:405–428,486–505,704–710

**Commits** · `2b1ed367c`, `03b6c7c59`

- tests.rs L10 (`crates/lucene-codecs/src/points/tests.rs#L10`) · M54548

<a id="pcodecs54-pc54_variable_words"></a>
## Pc54 variable words

Emit low seven-bit groups using logical shifts until the remaining bits are zero. The integer wrapper delegates to the same fixture encoder.

Test helpers for raw bytes.

**Compared paths** · points/tests.rs:30–56,576–578 ↔ DataOutput.java:198–205,236–250

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L30 (`crates/lucene-codecs/src/points/tests.rs#L30`) · M54549, M54550, M54576

<a id="pcodecs54-pc54_doc_markers"></a>
## Pc54 doc markers

Check continuous IDs from 100, bit sets spanning three words, raw 32-bit IDs and cumulative legacy deltas including zero entries. Require rejection of an unsupported marker and a short bit cardinality.

Hand-encoded layouts isolate individual marker semantics.

**Compared paths** · points/tests.rs:59–85,120–161,498–513 ↔ DocIdsWriter.java:240–310,435–437

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L59 (`crates/lucene-codecs/src/points/tests.rs#L59`) · M54551, M54552, M54555, M54556, M54557, M54558, M54572

<a id="pcodecs54-pc54_delta_cases"></a>
## Pc54 delta cases

Check upper and lower half ordering of paired deltas and a single unpaired short relative to a base.

Small even and odd counts.

**Compared paths** · points/tests.rs:88–117 ↔ DocIdsWriter.java:312–335

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L88 (`crates/lucene-codecs/src/points/tests.rs#L88`) · M54553, M54554

<a id="pcodecs54-pc54_pointer_cases"></a>
## Pc54 pointer cases

Reconstruct a single multibyte root pointer and a three-leaf sequence with inherited left baselines and independent right deltas. Expect 100, 107 and 150 in visit order.

Checks the sequential leaf pointer decoder.

**Compared paths** · points/tests.rs:166–238 ↔ BKDReader.java:688–746

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L166 (`crates/lucene-codecs/src/points/tests.rs#L166`) · M54559, M54560

<a id="pcodecs54-pc54_leaf_layouts"></a>
## Pc54 leaf layouts

Provide a small field shape and assemble continuous-ID leaves with a fully shared value, two low-cardinality runs, a compressed dimension with three residual bytes or two dimensions and explicit box bytes. Compare decoded values and selected ID sequences.

The two-dimensional fixture uses placeholder bounds to test byte alignment.

**Compared paths** · points/tests.rs:240–369 ↔ BKDReader.java:818–885,898–967

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L240 (`crates/lucene-codecs/src/points/tests.rs#L240`) · M54561, M54562, M54563, M54564, M54565

<a id="pcodecs54-pc54_leaf_errors"></a>
## Pc54 leaf errors

Require errors when a compressed dimension exceeds the field shape or a sparse or compressed run exceeds the declared total.

Deliberately malformed leaf inputs.

**Compared paths** · points/tests.rs:372–433 ↔ BKDReader.java:898–927,937–982

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L372 (`crates/lucene-codecs/src/points/tests.rs#L372`) · M54566, M54567, M54568

<a id="pcodecs54-pc54_packed21_cases"></a>
## Pc54 packed21 cases

Build 21-bit words from grouped IDs and compare decoded order for 100 inputs spanning a 96-ID grouped prefix, one residual triple and a final single.

Local test encoder mirrors grouping.

**Compared paths** · points/tests.rs:436–446,517–544 ↔ DocIdsWriter.java:115–145,342–377

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L436 (`crates/lucene-codecs/src/points/tests.rs#L436`) · M54569, M54573

<a id="pcodecs54-pc54_legacy24"></a>
## Pc54 legacy24

Pack eight IDs across three 64-bit words and append three scalar tails. Compare version nine decoding, require a different result from current decoding and reject truncation.

Targets the older layout explicitly.

**Compared paths** · points/tests.rs:454–483 ↔ DocIdsWriter.java:415–432,461–466

**Commits** · `1b30c482d`, `03b6c7c59`

- tests.rs L454 (`crates/lucene-codecs/src/points/tests.rs#L454`) · M54570

<a id="pcodecs54-pc54_current24"></a>
## Pc54 current24

Combine the first three quarters with bytes of the final quarter and append the two remaining values as little-endian triples. Check 42 decoded IDs.

Checks a local round trip.

**Compared paths** · points/tests.rs:486–495,547–570 ↔ DocIdsWriter.java:378–413

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L486 (`crates/lucene-codecs/src/points/tests.rs#L486`) · M54571, M54574

<a id="pcodecs54-pc54_empty_files"></a>
## Pc54 empty files

Construct a fixed segment ID, length-prefixed codec names, big-endian magic and version and a CRC footer per file. Use a little-endian field terminator and two zero lengths in the empty metadata stream.

Hand-built fixture independent of the actual writer.

**Compared paths** · points/tests.rs:572–574,582–616 ↔ Lucene90PointsReader.java:65–121, CodecUtil.java:545–557

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L572 (`crates/lucene-codecs/src/points/tests.rs#L572`) · M54575, M54577, M54578, M54579, M54580

