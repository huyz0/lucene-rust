# Stored-field writer, merge and cursor fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs76-sf_cases_paged_shapes"></a>
## Sf cases paged shapes

Generate 6000 deterministic text and integer records with periodic long text. Use batches of the first 2000 to train an optional dictionary. Verify codec, presence, count, alignment, per-document values, one chunk membership and the relative .fdt sizes.

Paged Zstd is Rust-specific. The size comparison is for this corpus. The packing predicate permits a chunk starting on a page boundary to span multiple pages.

**Compared paths** · stored_fields/tests.rs:919–1019, stored_fields.rs:2373–2429 vs Lucene90StoredFieldsFormat.java:106–182, Lucene90CompressingStoredFieldsWriter.java:237–273

**Commits** · `37f8609e2`, `03b6c7c59`

- tests.rs L919 (`crates/lucene-codecs/src/stored_fields/tests.rs#L919`) · M56222, M56223, M56224

<a id="pcodecs76-sf_cases_stream_identity"></a>
## Sf cases stream identity

Compare all three output files byte for byte between buffered and streamed writers for 20000 paged records and 3000 high-entropy binary records under both Lucene modes. The latter requires a file larger than three spill thresholds. Inspect the last document via the buffered output.

The stock Java writer uses directory outputs. Equality of the Rust outputs does not establish the number of intermediate spills.

**Compared paths** · stored_fields/tests.rs:1022–1048,1990–2048 vs Lucene90CompressingStoredFieldsWriter.java:237–273,477–494

**Commits** · `37f8609e2`, `90780484f`, `03b6c7c59`

- tests.rs L1022 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1022`) · M56225, M56266

<a id="pcodecs76-sf_cases_single_doc"></a>
## Sf cases single doc

Use the fixed test segment ID to write a string, int, long, float, double and binary payload as one document. Reopen and compare every field number and typed value in order in each mode.

Uses the matching Rust reader as the decoder. Neither helper generates a Java file.

**Compared paths** · stored_fields/tests.rs:1050–1094,1392–1431 vs Lucene90CompressingStoredFieldsWriter.java:276–333, Lucene90CompressingStoredFieldsReader.java:292–314,695–725

**Commits** · `7a36b1c92`, `b60995ded`, `03b6c7c59`

- tests.rs L1050 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1050`) · M56226, M56227, M56243

<a id="pcodecs76-sf_cases_varying_counts"></a>
## Sf cases varying counts

For each standard mode encode a three-document chunk with one, two and zero fields. Compare counts and explicit field values, then separately open output for a zero-document segment and check maxDoc.

Tests distinguish a document with no fields from an empty segment. The empty-segment case does not probe document retrieval.

**Compared paths** · stored_fields/tests.rs:1341–1389,1434–1482 vs Lucene90CompressingStoredFieldsWriter.java:202–228,477–494, Lucene90CompressingStoredFieldsReader.java:512–534,585–591

**Commits** · `7a36b1c92`, `b60995ded`, `03b6c7c59`

- tests.rs L1341 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1341`) · M56241, M56242, M56244, M56245

<a id="pcodecs76-sf_cases_visitor_selection"></a>
## Sf cases visitor selection

Build one document with six distinct field types. Select each number separately and compare with full retrieval, then request fields one and four and check delivery order.

The binary value is last. The partial visit shares parsing machinery with full retrieval.

**Compared paths** · stored_fields/tests.rs:1100–1127,1199–1228 vs Lucene90CompressingStoredFieldsReader.java:292–339,695–725

**Commits** · `a09566a8c`, `03b6c7c59`

- tests.rs L1100 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1100`) · M56228, M56237

<a id="pcodecs76-sf_cases_visitor_stop"></a>
## Sf cases visitor stop

StopAfter records requested numbers, returns STOP on its configured number and appends a number for every typed callback. The fixture expects requests 0 through 2 and delivery of only 0 and 1. A second visitor keeps only field zero.

All callback implementations ignore the supplied value. The second visit uses a complete valid document.

**Compared paths** · stored_fields/tests.rs:1134–1194, stored_fields.rs:1321–1351 vs Lucene90CompressingStoredFieldsReader.java:695–725

**Commits** · `a09566a8c`, `03b6c7c59`

- tests.rs L1134 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1134`) · M56229, M56230, M56231, M56232, M56233, M56234, M56235, M56236

<a id="pcodecs76-sf_cases_flush_geometry"></a>
## Sf cases flush geometry

Exercise a document count of twice the speed-mode cap plus 37 short records, then 40 text records with each body one eighth of the byte limit. Check maxDoc and returned values throughout both segments.

The inputs target different flush rules. The assertions here measure retrieval. Separate small-record tests inspect physical chunk positions.

**Compared paths** · stored_fields/tests.rs:1231–1270,1316–1338 vs Lucene90StoredFieldsFormat.java:160–182, Lucene90CompressingStoredFieldsWriter.java:187–199,231–254

**Commits** · `e705169ba`, `03b6c7c59`

- tests.rs L1231 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1231`) · M56238, M56240

<a id="pcodecs76-sf_cases_chunk_locations"></a>
## Sf cases chunk locations

Check that the ranges for ordered document IDs collapse to three contiguous blocks. Verify selected boundary and out-of-range lookups, a mixed list containing invalid IDs, and base and start pointers of another three-chunk corpus. Invoke prefetch on memory input.

Java prefetch is per ID with a block-ID cache. The assertions cover logical offsets and no physical I/O.

**Compared paths** · stored_fields/tests.rs:1277–1313,2293–2311 vs FieldsIndexReader.java:119–143, Lucene90CompressingStoredFieldsReader.java:657–671

**Commits** · `9d58af5b8`, `eb76a889c`, `03b6c7c59`

- tests.rs L1277 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1277`) · M56239, M56277

<a id="pcodecs76-sf_cases_compression_blocks"></a>
## Sf cases compression blocks

Use an 88000-byte repeated text plus an int and a second document for DEFLATE. Walk all positions in a 400-record LZ4 chunk and a 300-record DEFLATE chunk. Compare indexed text values and available numeric IDs after reading.

The preset formats differ in dictionary fraction and compressed length placement. These loops check returned content without counting skipped sub-blocks.

**Compared paths** · stored_fields/tests.rs:1485–1525,1754–1810 vs LZ4WithPresetDictCompressionMode.java:88–145,173–200, DeflateWithPresetDictCompressionMode.java:108–150,204–224

**Commits** · `b60995ded`, `eb76a889c`, `03b6c7c59`

- tests.rs L1485 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1485`) · M56246, M56255, M56256

<a id="pcodecs76-sf_cases_int_long"></a>
## Sf cases int long

Round-trip signed integer extrema and time-scaled long values through their compact encodings. Compare the one-day tag and size with an adjacent unscaled value to distinguish equivalent but longer encodings.

Hour and second examples compare values. The separate encoding-size assertion addresses whole days.

**Compared paths** · stored_fields/tests.rs:1528–1584 vs Lucene90CompressingStoredFieldsWriter.java:276–290,446–474, Lucene90CompressingStoredFieldsReader.java:300–310,390–418

**Commits** · `7a36b1c92`, `eb76a889c`, `03b6c7c59`

- tests.rs L1528 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1528`) · M56247, M56248, M56249

<a id="pcodecs76-sf_cases_float_double"></a>
## Sf cases float double

Check sign preservation at zero, finite extremes and the compact integer boundaries. Assert sizes for positive and negative raw forms and the double-as-float branch. Test that decoded NaN remains NaN.

The chosen NaN cases check classification only. The round trips use the port's own encoding and decoding routines.

**Compared paths** · stored_fields/tests.rs:1587–1684 vs Lucene90CompressingStoredFieldsWriter.java:361–418, Lucene90CompressingStoredFieldsReader.java:345–383

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1587 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1587`) · M56250, M56251, M56252, M56253

<a id="pcodecs76-sf_cases_sliced"></a>
## Sf cases sliced

Encode a deterministic 230000-byte binary value and trailing string, followed by another document. Inspect the first chunk token for its sliced bit and compare the entire first payload, trailing marker and next document.

The writer can stream this large value directly in slices. The test establishes the flag and recovered content, without inspecting individual compressed units.

**Compared paths** · stored_fields/tests.rs:1694–1746 vs Lucene90CompressingStoredFieldsWriter.java:252–267, Lucene90CompressingStoredFieldsReader.java:507–514,539–558

**Commits** · `eb76a889c`, `d21bc9b4c`, `03b6c7c59`

- tests.rs L1694 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1694`) · M56254

<a id="pcodecs76-sf_cases_zero_headers"></a>
## Sf cases zero headers

Replace the three-byte metadata chunk size with another encoding of zero and refresh the CRC. Exercise the preset reader directly with zero block length, oversized dictionary or negative compressed dictionary length. Check rejection at open or decompression.

For an empty requested range the Rust helper still reads length framing for skip support. Java returns before reading that framing.

**Compared paths** · stored_fields/tests.rs:1818–1859,2740–2759, compression.rs:701–770 vs Lucene90CompressingStoredFieldsReader.java:182, LZ4WithPresetDictCompressionMode.java:73–107

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1818 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1818`) · M56257, M56258, M56259, M56298

<a id="pcodecs76-sf_cases_bulk_ints"></a>
## Sf cases bulk ints

Write and read sequences of 127 through 300 values with maxima forcing unsigned widths 8, 16 and 32. Smaller cases cover constant encoding and values above signed 32-bit range. Compare decoded arrays with input.

Full transposed blocks and tails are involved. The helper also accepts synthetic positive i64 values outside normal signed Java document lengths.

**Compared paths** · stored_fields/tests.rs:1862–1904 vs StoredFieldsInts.java:26–137,138–196

**Commits** · `7a36b1c92`, `e705169ba`, `03b6c7c59`

- tests.rs L1862 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1862`) · M56260, M56261

<a id="pcodecs76-sf_cases_literal_lz4"></a>
## Sf cases literal lz4

Encode zero, short and 5000-byte payloads as literal runs, decompress into a requested-size destination and compare bytes. The last case uses extended length octets.

No back-reference or compressor ratio claim. The test does not assert consumed input length.

**Compared paths** · stored_fields/tests.rs:1907–1919 vs LZ4.java:87–105,159–169

**Commits** · `7a36b1c92`, `03b6c7c59`

- tests.rs L1907 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1907`) · M56262

<a id="pcodecs76-sf_cases_copy_whole"></a>
## Sf cases copy whole

Generate identifiable string and long pairs per source. Confirm both readers allow bulk copy, combine their complete ranges and compare all expected field values, total documents and total number of chunks.

Source numbering and field types align. The count comparison does not compare the compressed chunk bodies.

**Compared paths** · stored_fields/tests.rs:1926–1987 vs Lucene90CompressingStoredFieldsWriter.java:524–603,684–704

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1926 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1926`) · M56263, M56264, M56265

<a id="pcodecs76-sf_cases_partial_copy"></a>
## Sf cases partial copy

Copy a run across three source chunks with partial ends, a ten-document run inside one source chunk, and a full source after buffering three records. Assert returned values and lower bounds for dirty documents and chunks in the last case.

These are direct codec calls with source ranges supplied by the test. Java uses per-reader loaded state during merge.

**Compared paths** · stored_fields/tests.rs:2051–2122 vs Lucene90CompressingStoredFieldsWriter.java:514–604

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2051 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2051`) · M56267, M56268, M56269

<a id="pcodecs76-sf_cases_serialized"></a>
## Sf cases serialized

Copy only even IDs of 300 documents through serialized data and verify order. Compare a nonsequential field-number document to freshly serialized bytes and check that an empty document has zero bytes and fields.

This simulates deletion filtering by selection. It does not build actual deletion masks.

**Compared paths** · stored_fields/tests.rs:2125–2184 vs Lucene90CompressingStoredFieldsWriter.java:514–522, Lucene90CompressingStoredFieldsReader.java:566–590,673–679

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2125 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2125`) · M56270, M56271, M56272

<a id="pcodecs76-sf_cases_dirty_gate"></a>
## Sf cases dirty gate

Repeat a one-document dirty chunk 1025 times and check counters and the resulting rejection by the bulk-copy gate. Separately demonstrate mode incompatibility and recovery by copying the serialized records between compression modes.

The repeated source has a dirty fraction of one at both sizes. Java also checks broader merge eligibility outside this codec-level helper.

**Compared paths** · stored_fields/tests.rs:2187–2248 vs Lucene90CompressingStoredFieldsWriter.java:666–671,684–704

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2187 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2187`) · M56273, M56274

<a id="pcodecs76-sf_cases_copy_bounds"></a>
## Sf cases copy bounds

Exercise an excessive upper bound, reversed endpoints, and incompatible output mode. Require typed errors. An empty range inside a source produces zero output documents and chunks.

The Rust method is public. Java establishes some preconditions in merge dispatch and asserts them inside its private copy method.

**Compared paths** · stored_fields/tests.rs:2251–2290 vs Lucene90CompressingStoredFieldsWriter.java:524–547,684–704

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2251 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2251`) · M56275, M56276

<a id="pcodecs76-sf_cases_cursor_walk"></a>
## Sf cases cursor walk

Compare forward cursor results to random serialized bytes and parsed documents, jump backward in steps of seven, reset and revisit doc zero. Check chunk membership and out-of-range behavior and five all-empty records.

One source per cursor. Java associates its BlockState with one reader. No decompression-call count is observed by the assertions.

**Compared paths** · stored_fields/tests.rs:2314–2395 vs Lucene90CompressingStoredFieldsReader.java:443–473,538–591,673–692

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2314 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2314`) · M56278, M56279, M56280

<a id="pcodecs76-sf_cases_copy_corrupt"></a>
## Sf cases copy corrupt

Patch a second chunk base from 1024 to 1025, its count to zero, or a first chunk count to 2048 for a 1024-document run. Preserve vint widths to reach the bulk copy bounds check and require CorruptChunkBounds.

The data CRC remains stale. Full integrity verification is separate. Only the error is examined after a failed copy.

**Compared paths** · stored_fields/tests.rs:2401–2480 vs Lucene90CompressingStoredFieldsWriter.java:556–586, Lucene90CompressingStoredFieldsReader.java:190–194

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2401 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2401`) · M56281, M56282, M56283, M56284

<a id="pcodecs76-sf_cases_fdm_mutations"></a>
## Sf cases fdm mutations

Compute the maxDoc and maxPointer byte locations for a fixed single-chunk metadata fixture. Recompute the CRC after negative values and separately build a maximum-vlong chunk count. Verify expected open errors.

Offsets depend on the fixture's block shift, headers and empty suffix. Java takes its stored-field reader document count from SegmentInfo.

**Compared paths** · stored_fields/tests.rs:2492–2557 vs FieldsIndexReader.java:59–77, Lucene90CompressingStoredFieldsReader.java:154–181,215–240

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2492 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2492`) · M56285, M56286, M56287, M56288, M56289, M56290

<a id="pcodecs76-sf_cases_large_claims"></a>
## Sf cases large claims

Construct headers with bare single-document counts or repeated values and matching file framing. Probe a two-million document claim, the 1024 limit and limit plus one, negative lengths, inconsistent empty-document pairs and impossible decompression sizes for one document and a whole chunk.

Rust adds explicit ceilings for the format and expansion. The fixtures check returned errors and do not instrument memory reservations.

**Compared paths** · stored_fields/tests.rs:2562–2699 vs Lucene90CompressingStoredFieldsReader.java:490–559, StoredFieldsInts.java:118–137

**Commits** · `eb76a889c`, `ce530a8ef`, `03b6c7c59`

- tests.rs L2562 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2562`) · M56291, M56292, M56293, M56294, M56295

<a id="pcodecs76-sf_cases_field_lengths"></a>
## Sf cases field lengths

Build a binary field declaring one million or negative one bytes without a body. Expect a corruption error. Feed very large declared field counts to the direct parser with zero or one available byte and require an error.

Java passes a lazy StoredFieldDataInput for binary data. These Rust probes cover whole-document parsing.

**Compared paths** · stored_fields/tests.rs:2702–2737 vs Lucene90CompressingStoredFieldsReader.java:292–299,695–725

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2702 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2702`) · M56296, M56297

<a id="pcodecs76-sf_cases_resigned_index"></a>
## Sf cases resigned index

Clone the three files, flip one selected bit of a pre-footer byte and restore checksums. Count failures from open, integrity, cursor parsing and occasional random reads. The three-chunk case requires rejection floors of 90 percent for metadata and 80 percent for the index.

Masks are 1 and 128. Random access uses a stride of 1021. The reader's own maxDoc determines the number of records visited.

**Compared paths** · stored_fields/tests.rs:2767–2849 vs Lucene90CompressingStoredFieldsReader.java:161–241,673–679,828–831 and FieldsIndexReader.java:59–91

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2767 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2767`) · M56299, M56300, M56301

