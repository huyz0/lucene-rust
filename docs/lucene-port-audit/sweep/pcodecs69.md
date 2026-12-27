# SimpleText doc-values reading and fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs69-pc69_fixture"></a>
## Pc69 fixture

Construct six fields over six documents, including absent numeric values, an empty binary value and two multivalued fields. Text conversion copies the generated file for mutations.

Writer and reader share a Rust implementation. The UTF-8 helper would reject arbitrary non-UTF-8 raw sorted terms. Separate integration fixtures check Java manifests.

**Compared paths** · simpletext/doc_values_reader/tests.rs:9–68 ↔ SimpleTextDocValuesReader.java:100–196 and SimpleTextDocValuesWriter.java:114–133,284–314

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L9`) · M55660, M55661, M55662

<a id="pcodecs69-pc69_single_test"></a>
## Pc69 single test

Test the metadata predicate on nonempty numeric and sorted, empty numeric, multivalued numeric and set, then inject unknown count manually.

No actual one-value sorted set or sorted numeric column is inspected through the consumer API.

**Compared paths** · simpletext/doc_values_reader/tests.rs:73–88 ↔ SimpleTextDocValuesReader.java:675–695,768–783

**Commits** · `44f1daa17`, `03b6c7c59`

- tests.rs L73 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L73`) · M55663

<a id="pcodecs69-pc69_rebind_test"></a>
## Pc69 rebind test

Detach headers, position all five custom iterators against original live bytes and check sample values and ordinals. Empty direct reads and integrity checks must fail.

Same-file lifetime adapter test. Supplying bytes from another generation is outside the API contract.

**Compared paths** · simpletext/doc_values_reader/tests.rs:91–119 ↔ SimpleTextDocValuesReader.java:239–245,375–389,557–570,675–688,768–783

**Commits** · `ac04e49f8`, `03b6c7c59`

- tests.rs L91 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L91`) · M55664

<a id="pcodecs69-pc69_numeric_test"></a>
## Pc69 numeric test

Compare full numeric iteration, targeted movement and exact presence for sparse signed values through i64 maximum. Exercise empty and unknown field handling.

The delta exceeds signed long range. The fixture does not cover all extreme origins or enforce exact cost.

**Compared paths** · simpletext/doc_values_reader/tests.rs:122–144 ↔ SimpleTextDocValuesReader.java:280–316,327–372

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L122 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L122`) · M55665

<a id="pcodecs69-pc69_binary_test"></a>
## Pc69 binary test

Exercise embedded newline and empty binary values separately from missing documents. Check two sorted numbers through sequential and targeted reads.

Values are small. A present empty byte slice is represented by brackets and a true marker.

**Compared paths** · simpletext/doc_values_reader/tests.rs:147–179 ↔ SimpleTextDocValuesReader.java:395–425,491–551,698–764

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L147 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L147`) · M55666

<a id="pcodecs69-pc69_sorted_test"></a>
## Pc69 sorted test

Check a two-term dictionary in reverse document order, invalid ordinals, exact hits, insertion points before, between and after terms, enumeration and seeks.

Short ASCII keys leave byte ordering and long shared prefixes to other fixtures.

**Compared paths** · simpletext/doc_values_reader/tests.rs:182–220 ↔ SimpleTextDocValuesReader.java:575–670 and SortedDocValues.java:70–99

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L182 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L182`) · M55667

<a id="pcodecs69-pc69_set_test"></a>
## Pc69 set test

Read two ordinals on one document and one on another. Check lookup, in-between insertion and ceiling, exact misses and advancement across a gap.

One multivalued field. No all-singleton set or high ordinal count.

**Compared paths** · simpletext/doc_values_reader/tests.rs:223–248 ↔ SimpleTextDocValuesReader.java:798–891

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L223 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L223`) · M55668

<a id="pcodecs69-pc69_skip_test"></a>
## Pc69 skip test

Check initial, positioned and exhausted IDs for a partial interval, global numeric bounds and sorted dictionary extrema.

Three populated documents form one interval. Separate integration fixtures compare interval sequences against Java manifests.

**Compared paths** · simpletext/doc_values_reader/tests.rs:251–275 ↔ SimpleTextDocValuesReader.java:965–1046

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L251 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L251`) · M55669

<a id="pcodecs69-pc69_bad_headers"></a>
## Pc69 bad headers

Mutate type, prefix, sizes and intervals, test short input and arithmetic bounds, and remove optional maxvaluecount headers to check legacy defaults.

Open parses headers independently of checksum. Selected malformed sizes are resealed, whereas the legacy variant checks parsing only.

**Compared paths** · simpletext/doc_values_reader/tests.rs:278–338 ↔ SimpleTextDocValuesReader.java:108–235

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L278 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L278`) · M55670

<a id="pcodecs69-pc69_bad_records"></a>
## Pc69 bad records

Reopen mutated records and require errors on numeric, binary and second set ordinal reads. A separate document count mutation checks checksum failure.

Combined calls accept an error at any stage. The binary length error occurs during positioning.

**Compared paths** · simpletext/doc_values_reader/tests.rs:341–377 ↔ SimpleTextDocValuesReader.java:310–315,491–519,849–850,923–944

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L341 (`crates/lucene-codecs/src/simpletext/doc_values_reader/tests.rs#L341`) · M55671, M55672

<a id="pcodecs69-pc69_header_state"></a>
## Pc69 header state

Initialize per-field state and treat counts zero and one as single-valued. Unknown minus one is excluded.

Metadata parity does not establish equivalent wrapper shape for callers.

**Compared paths** · simpletext/doc_values_reader.rs:78–103 ↔ SimpleTextDocValuesReader.java:80–93,143–153,694–696

**Commits** · `e4c7ec1f6`, `44f1daa17`

- doc_values_reader.rs L78 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L78`) · M55673, M55674

<a id="pcodecs69-pc69_widths"></a>
## Pc69 widths

Reconstruct numeric, binary, dictionary and ordinal strides using UTF-16 lengths and the same delimiter and padding constants.

Rust counts UTF-16 units from the stored string each time. The longest set ordinal list determines the largest pattern.

**Compared paths** · simpletext/doc_values_reader.rs:106–138 ↔ SimpleTextDocValuesReader.java:163–194,595–599,816–820

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L106 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L106`) · M55675, M55676, M55677, M55678, M55679, M55680

<a id="pcodecs69-pc69_seek"></a>
## Pc69 seek

Checked signed multiplication, addition and file bounds reject backward or overflowing offsets. Reject maximum lengths below minus one.

An empty sorted dictionary legitimately uses minus one. Java uses ordinary integer expressions before widening.

**Compared paths** · simpletext/doc_values_reader.rs:145–166 ↔ SimpleTextDocValuesReader.java:163–195 and SimpleTextDocValuesWriter.java:376–390

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L145 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L145`) · M55681, M55682

<a id="pcodecs69-pc69_open"></a>
## Pc69 open

Walk field headers, infer absent count metadata, seek across fixed-width record sections and parse optional interval lists. Both maps replace duplicate names.

Rust validates negative dictionary sizes, missing prefixes and empty files eagerly. Checksum and actual value decoding are separate.

**Compared paths** · simpletext/doc_values_reader.rs:184–264 ↔ SimpleTextDocValuesReader.java:100–204

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L184 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L184`) · M55683

<a id="pcodecs69-pc69_bind"></a>
## Pc69 bind

Expose segment size and fields by hash lookup. Start cursors at minus one with fresh scratch and borrowed headers. Rebind the header map under a new data lifetime.

Unknown names return explicit errors or absence. Rebinding clones all fields including skip vectors. Subsequent cursor creation borrows them.

**Compared paths** · simpletext/doc_values_reader.rs:267–306 ↔ SimpleTextDocValuesReader.java:95–107,281–291,327–333

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- doc_values_reader.rs L267 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L267`) · M55684, M55685, M55686, M55687, M55688, M55689

<a id="pcodecs69-pc69_basic_values"></a>
## Pc69 basic values

Both stored and explicitly supplied bytes build numeric and binary cursors after checking the decimal pattern. Java clones input and constructs formatters for value access.

Field types and byte identity are caller preconditions. Rust limits accepted patterns to writer-compatible zero runs.

**Compared paths** · simpletext/doc_values_reader.rs:313–353 ↔ SimpleTextDocValuesReader.java:239–245,280–294,375–389

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- doc_values_reader.rs L313 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L313`) · M55690, M55691, M55692, M55693

<a id="pcodecs69-pc69_sorted_values"></a>
## Pc69 sorted values

Check length and scalar ordinal patterns for sorted values. Sorted numeric starts from a binary cursor. Sorted set uses only the length pattern and tracks list ranges.

The set ordinal pattern describes line width, not a decimal format. Java exposes singleton wrappers conditionally.

**Compared paths** · simpletext/doc_values_reader.rs:359–430 ↔ SimpleTextDocValuesReader.java:557–571,675–700,768–796

**Commits** · `e4c7ec1f6`, `ac04e49f8`, `44f1daa17`

- doc_values_reader.rs L359 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L359`) · M55694, M55695, M55696, M55697, M55698, M55699

<a id="pcodecs69-pc69_skipper"></a>
## Pc69 skipper

Borrow the preloaded field intervals and start before the first one. The supplied type selects numeric or ordinal bounds.

O(1) setup after field lookup. SegmentReader separately gates usage by skip-index metadata.

**Compared paths** · simpletext/doc_values_reader.rs:436–443 ↔ SimpleTextDocValuesReader.java:950–965

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L436 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L436`) · M55700

<a id="pcodecs69-pc69_integrity"></a>
## Pc69 integrity

Scan escaped lines to the fixed footer offset and verify the checksum. Java streams a checksummed input, Rust reads a borrowed byte slice.

Linear file work. A valid checksum does not ensure each value or marker is semantically valid.

**Compared paths** · simpletext/doc_values_reader.rs:450–453 and simpletext/util.rs:157–175 ↔ SimpleTextDocValuesReader.java:923–945

**Commits** · `e4c7ec1f6`, `dec2598cf`

- doc_values_reader.rs L450 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L450`) · M55701

<a id="pcodecs69-pc69_header_lines"></a>
## Pc69 header lines

Read escaped header strings and repeated five-value interval records until the end prefix. Rust turns missing prefixes into explicit errors where Java often asserts.

O(interval count) retained. Values are parsed as integers without rechecking monotonicity or agreement with records.

**Compared paths** · simpletext/doc_values_reader.rs:456–501 ↔ SimpleTextDocValuesReader.java:206–235,900–915

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L456 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L456`) · M55702, M55703, M55704, M55705

<a id="pcodecs69-pc69_length"></a>
## Pc69 length

Parse the decimal length with integer conversion, reject negative lengths, validate the endpoint and lend the corresponding byte range.

File bounds are checked. Length is trusted within those bounds and need not agree with header maximum on malformed data.

**Compared paths** · simpletext/doc_values_reader.rs:505–524 ↔ SimpleTextDocValuesReader.java:406–424,647–664

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L505 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L505`) · M55706, M55707, M55708

<a id="pcodecs69-pc69_movement"></a>
## Pc69 movement

Check document range, saturate the next target and scan from a target until the presence predicate succeeds or the sentinel is reached.

Linear in the gap. Rust handles repeated next after exhaustion and rejects out-of-range exact advances.

**Compared paths** · simpletext/doc_values_reader.rs:538–551,593–608 ↔ SimpleTextDocValuesReader.java:301–305,336–369

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L538 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L538`) · M55709, M55710, M55714

<a id="pcodecs69-pc69_presence"></a>
## Pc69 presence

Use fixed-width offsets. Read numeric value and flag, or skip the binary payload and read padding and flag. Ordinals start beyond the dictionary.

Both scan binary padding. Rust avoids a payload copy on a direct binary presence check. The higher reader adapter behaves differently.

**Compared paths** · simpletext/doc_values_reader.rs:554–589 ↔ SimpleTextDocValuesReader.java:352–369,492–551,595–601

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L554 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L554`) · M55711, M55712, M55713

<a id="pcodecs69-pc69_numeric"></a>
## Pc69 numeric

Expose document and maxDoc cost, scan markers or position directly. On value access seek again, parse an exact integral delta and add the origin with long wrapping.

Java uses BigDecimal and BigInteger. Rust emulates the conversion in decimal_format. Generic numeric adapters preload the value.

**Compared paths** · simpletext/doc_values_reader.rs:620–675 ↔ SimpleTextDocValuesReader.java:245–275,295–318,335–370

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L620 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L620`) · M55715, M55716, M55717, M55718, M55719, M55720

<a id="pcodecs69-pc69_binary"></a>
## Pc69 binary

Report maxDoc cost and position through markers. Reread the current record on demand and convert the textual hex list to owned bytes.

O(encoded length) parsing and output. A present empty list differs from a missing document. EX349 concerns the generic adapter.

**Compared paths** · simpletext/doc_values_reader.rs:686–743 ↔ SimpleTextDocValuesReader.java:395–460,475–551

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L686 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L686`) · M55721, M55722, M55723, M55724, M55725, M55726

<a id="pcodecs69-pc69_lookup"></a>
## Pc69 lookup

Check ordinal domain and decode a fixed-stride term. Binary search with safe midpoint and bytewise order returns either the ordinal or the insertion point. Sorted counts narrow to i32.

O(log dictionary size) probes. Direct lookup borrows term bytes. The generic ordinal getter returns an owned copy.

**Compared paths** · simpletext/doc_values_reader.rs:747–787,858–886 ↔ SimpleTextDocValuesReader.java:636–670 and SortedDocValues.java:70–88

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L747 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L747`) · M55727, M55728, M55736, M55737, M55738

<a id="pcodecs69-pc69_ordinals"></a>
## Pc69 ordinals

Scan or seek to a document, parse the shifted ordinal, narrow to i32 and subtract one with wrapping. Nonnegative values indicate presence. Retain the last ordinal for retrieval.

Both charge maxDoc. A valid record is assumed within dictionary range until lookup.

**Compared paths** · simpletext/doc_values_reader.rs:798–851 ↔ SimpleTextDocValuesReader.java:573–631

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L798 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L798`) · M55729, M55730, M55731, M55732, M55733, M55734, M55735

<a id="pcodecs69-pc69_terms"></a>
## Pc69 terms

Create a term cursor over the same dictionary and count without copying the dictionary. Start before ordinal zero.

O(1) initialization. Later term enumeration stages current bytes. No postings methods in this dedicated API.

**Compared paths** · simpletext/doc_values_reader.rs:889–891,1134–1143 ↔ SortedDocValues.java:91–99 and SortedDocValuesTermsEnum.java:32–45

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L889 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L889`) · M55739

