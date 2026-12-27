# SimpleText norms, points, segment metadata, skips and stored fields

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs73-pc73_names"></a>
## Pc73 names

Concatenate segment, optional underscore suffix and optional dotted extension. Encode positive generation in base 36 and check signed file offsets against slice length.

Any negative generation yields None, while Java reserves minus one and asserts positive for nonzero alternatives. A position at EOF still needs read checks.

**Compared paths** · simpletext/mod.rs:203–243 ↔ IndexFileNames.java:55–103 and SimpleTextPointsReader.java:108–111

**Commits** · `722d95992`, `a907c09a4`

- mod.rs L203 (`crates/lucene-codecs/src/simpletext/mod.rs#L203`) · M55982, M55983, M55984

<a id="pcodecs73-pc73_norms"></a>
## Pc73 norms

Use the len extension and delegate reading, integrity and numeric encoding to the SimpleText DocValues implementation. Rust accepts document and norm pairs and returns finished bytes.

Underlying numeric widths and missing value behavior carry over. Java obtains iterators through a producer callback.

**Compared paths** · simpletext/norms.rs:18–85 ↔ SimpleTextNormsFormat.java:37–77,93–117

**Commits** · `e4c7ec1f6`

- norms.rs L18 (`crates/lucene-codecs/src/simpletext/norms.rs#L18`) · M55985, M55986, M55987, M55988, M55989, M55990, M55991

<a id="pcodecs73-pc73_norm_test"></a>
## Pc73 norm test

Round trip two signed values through the writer, verify checksum, read the first value and check naming, missing field and empty input errors.

No assertion on the second negative norm or exhaustion inside this test.

**Compared paths** · simpletext/norms.rs:94–108 ↔ SimpleTextNormsFormat.java:66–77,103–111

**Commits** · `e4c7ec1f6`

- norms.rs L94 (`crates/lucene-codecs/src/simpletext/norms.rs#L94`) · M55992

<a id="pcodecs73-pc73_point_open"></a>
## Pc73 point open

Read name and offset pairs, keep the last offset per name, verify index checksum, instantiate each tree and serve typed or direct field lookups. Data integrity is separate.

Linear vector searches preserve input order but compound across many fields. Java uses maps. Direct field access bypasses FieldInfos validation.

**Compared paths** · simpletext/points_reader.rs:43–109 ↔ SimpleTextPointsReader.java:59–103,211–230

**Commits** · `dec2598cf`

- points_reader.rs L43 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L43`) · M55993, M55994, M55995, M55996, M55997

<a id="pcodecs73-pc73_point_index"></a>
## Pc73 point index

Validate BKD geometry and nonnegative array counts, read bounds, totals, leaf pointers and split bytes, and omit the split dimension for one indexed dimension.

Rust grows collections with decoded records and bounds split size. Valid arrays still scale with leaf count. Reading metadata does not walk the leaves.

**Compared paths** · simpletext/points_reader.rs:113–195 ↔ SimpleTextPointsReader.java:107–193

**Commits** · `dec2598cf`

- points_reader.rs L113 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L113`) · M55998, M55999

<a id="pcodecs73-pc73_point_write"></a>
## Pc73 point write

Build one SimpleText BKD per field using default heap settings. Omit empty trees, append completed trees to dim, keep the latest offset by name, then emit dii in emulated Java map order with checksums. Translate BKD and store errors.

Both output files are returned as vectors. Java writes to directory outputs. This pass does not establish byte order equivalence in every collision pattern.

**Compared paths** · simpletext/points_writer.rs:93–205 ↔ SimpleTextPointsWriter.java:61–152

**Commits** · `dec2598cf`

- points_writer.rs L93 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L93`) · M56000, M56001, M56002, M56003, M56004, M56005

<a id="pcodecs73-pc73_point_tests"></a>
## Pc73 point tests

Verify an empty field has no tree, repeated field points resolve to the later minimum and the output passes integrity. Reject width 17 and check conversion of a synthetic store error.

The repeated field leaves previous data in dim. No spill, failed I/O or duplicate lookup at large field counts is asserted.

**Compared paths** · simpletext/points_writer.rs:214–241 ↔ SimpleTextPointsWriter.java:78–83,113–116 and SimpleTextPointsReader.java:211–219

**Commits** · `dec2598cf`

- points_writer.rs L214 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L214`) · M56006, M56007

<a id="pcodecs73-pc73_si_fixture"></a>
## Pc73 si fixture

Construct compound metadata, serialize, split and recompute checksum for later mutations. Confirm si membership, stable raw serialization, ID prefix, null version and escaped bytes.

Raw sort bytes exercise formatting. Typed decoding is absent from this round trip.

**Compared paths** · simpletext/segment_info/tests.rs:6–54 ↔ SimpleTextSegmentInfoFormat.java:187–198,229–252,325–344

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L6 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L6`) · M56008, M56009, M56010, M56011, M56012

<a id="pcodecs73-pc73_si_mutations"></a>
## Pc73 si mutations

Reseal duplicate keys and files, version and count changes, damaged sort/provider and ID lines. Check checksum, truncation, name and line terminator cases.

The variable short at line 125 adds a byte against a fixed expected ID. Lines 159–170 independently exercise the actual 15-byte case.

**Compared paths** · simpletext/segment_info/tests.rs:57–178 ↔ SimpleTextSegmentInfoFormat.java:85–224 and SegmentInfo.java:316–342

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L57 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L57`) · M56013, M56014, M56015, M56016

<a id="pcodecs73-pc73_si_checks"></a>
## Pc73 si checks

Build si names, parse counts and versions and scan the codec filename grammar including Java line terminators.

Matching the regular expression alone leaves out the separate temporary suffix check.

**Compared paths** · simpletext/segment_info.rs:99–101,143–188 ↔ SimpleTextSegmentInfoFormat.java:80–107 and SegmentInfo.java:328–342

**Commits** · `722d95992`

- segment_info.rs L99 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L99`) · M56017, M56018, M56019, M56020, M56021

<a id="pcodecs73-pc73_si_format"></a>
## Pc73 si format

Read and write escaped metadata, keyed diagnostics and attributes, files, segment ID and sort records. Verify identity and footer. Preserve sort provider names, descriptions and opaque bytes for the typed layer.

The Java reader decodes sort fields and calls setFiles. Cross-segment renaming needs review through the Rust adapter.

**Compared paths** · simpletext/segment_info.rs:199–358 ↔ SimpleTextSegmentInfoFormat.java:76–224,229–346

**Commits** · `722d95992`, `ac04e49f8`

- segment_info.rs L199 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L199`) · M56022, M56023

<a id="pcodecs73-pc73_skip_shape"></a>
## Pc73 skip shape

Use an integer base-three logarithm capped at four levels, starting at eight documents. Allocate per-level byte buffers and competitive impact accumulators and clear at term boundaries.

Construction uses segment maxDoc. Only levels populated at this term frequency are serialized. Clearing logical content can retain buffer capacity.

**Compared paths** · simpletext/skip.rs:64–147 ↔ MultiLevelSkipListWriter.java:71–83,94–113 and SimpleTextSkipWriter.java:39–67,112–120

**Commits** · `a907c09a4`

- skip.rs L64 (`crates/lucene-codecs/src/simpletext/skip.rs#L64`) · M56024, M56025, M56026, M56027, M56028, M56029

<a id="pcodecs73-pc73_skip_build"></a>
## Pc73 skip build

Promote every third block, propagate competitive pairs upward, store absolute documents and file pointers plus relative child positions, then serialize nonempty levels in descending order.

The highest interval is 216 documents. All levels are buffered for the term, which makes build space sensitive to both frequency and impact diversity.

**Compared paths** · simpletext/skip.rs:152–240 ↔ SimpleTextSkipWriter.java:71–108,123–158 and MultiLevelSkipListWriter.java:130–179

**Commits** · `a907c09a4`

- skip.rs L152 (`crates/lucene-codecs/src/simpletext/skip.rs#L152`) · M56030, M56031, M56032, M56033

<a id="pcodecs73-pc73_impacts"></a>
## Pc73 impacts

Expose upper bounds and borrowed per-level impacts or a conservative one-level fallback. Return None outside the active level count.

Java uses assertions or array bounds for invalid levels. The returned Rust view borrows the reader and prevents concurrent mutation.

**Compared paths** · simpletext/skip.rs:262–289 ↔ SimpleTextSkipReader.java:69–86 and SlowImpactsEnum.java:32–67

**Commits** · `a907c09a4`

- skip.rs L262 (`crates/lucene-codecs/src/simpletext/skip.rs#L262`) · M56034, M56035, M56036

<a id="pcodecs73-pc73_skip_init"></a>
## Pc73 skip init

Initialize intervals, dummy impacts and cursor state, then locate level streams by reading descending lengths on positive skip pointers. Use checked indices on one byte slice.

No-skip resets bypass base state initialization. Declared pointers must be addressable but membership in the intended level is a separate property.

**Compared paths** · simpletext/skip.rs:317–409 ↔ SimpleTextSkipReader.java:63–87,168–186 and MultiLevelSkipListReader.java:78–93,184–228

**Commits** · `a907c09a4`

- skip.rs L317 (`crates/lucene-codecs/src/simpletext/skip.rs#L317`) · M56037, M56038, M56039, M56040, M56041, M56042

<a id="pcodecs73-pc73_skip_walk"></a>
## Pc73 skip walk

Climb to the highest useful level, advance in document increments with unsigned exhaustion comparison and descend through saved child positions. Restore lower level counters using wrapping arithmetic.

Very distant advances still read linearly many highest-level entries. The direct reader can repeat tail handling after exhaustion.

**Compared paths** · simpletext/skip.rs:416–523 ↔ MultiLevelSkipListReader.java:112–179 and SimpleTextSkipReader.java:91–106

**Commits** · `a907c09a4`

- skip.rs L416 (`crates/lucene-codecs/src/simpletext/skip.rs#L416`) · M56043, M56044, M56045, M56046, M56047

<a id="pcodecs73-pc73_skip_data"></a>
## Pc73 skip data

Read lines to impactsEnd, convert absolute documents to deltas and collect frequency and norm pairs. Parse level lengths and child pointers as long. Calculate the footer only when END is encountered.

Document file pointers pass through a signed 32-bit parse even though writer storage is wider. Successful ordinary entries need no checksum wrapper.

**Compared paths** · simpletext/skip.rs:527–585 ↔ SimpleTextSkipReader.java:110–165

**Commits** · `a907c09a4`

- skip.rs L527 (`crates/lucene-codecs/src/simpletext/skip.rs#L527`) · M56048, M56049, M56050, M56051

<a id="pcodecs73-pc73_skip_access"></a>
## Pc73 skip access

Return the impact view, last decoded document pointer, skip bound or no-more-documents sentinel and availability flag in constant time.

Callers must distinguish a valid skip list from default or previous state. Java exposes the helper only within the package.

**Compared paths** · simpletext/skip.rs:588–608 ↔ SimpleTextSkipReader.java:188–205

**Commits** · `a907c09a4`

- skip.rs L588 (`crates/lucene-codecs/src/simpletext/skip.rs#L588`) · M56052, M56053, M56054, M56055

<a id="pcodecs73-pc73_stored_index"></a>
## Pc73 stored index

Scan and verify the whole fld file once, store byte positions following document headers, and share the offset table across clones and rebinds.

Rust caps initial reservation by file size and rejects document count mismatches. Rebinding assumes the same file contents.

**Compared paths** · simpletext/stored_fields_reader.rs:46–89 ↔ SimpleTextStoredFieldsReader.java:63–115,193–198

**Commits** · `722d95992`

- stored_fields_reader.rs L46 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L46`) · M56056, M56057, M56058

<a id="pcodecs73-pc73_stored_visit"></a>
## Pc73 stored visit

Seek by document offset and decode field headers. Ask the visitor to stop, skip or receive values, dispatching by numeric, string or binary type. The convenience method collects all fields.

Skipping consumes the encoded value. Rust line storage is local per visit and binary callbacks borrow it. Numeric parsing behavior depends on the delegated parsers.

**Compared paths** · simpletext/stored_fields_reader.rs:96–168 ↔ SimpleTextStoredFieldsReader.java:119–189

**Commits** · `722d95992`

- stored_fields_reader.rs L96 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L96`) · M56059, M56060, M56061

