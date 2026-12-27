# Fixed-gap navigation and BlockTerms reader

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs9-fixed_gap_index_open"></a>
## Fixed gap index open

Checks version, whole index footer, positive interval and directory counts. Copies distinguishing bytes, opens two monotonic packed readers per field and expands prefix ranges and absolute dictionary pointers. Field lookup by number precedes insertion into a sorted name map.

Java stores packed readers. Rust checks prefix storage before allocating the expanded tables. Costs depend on sampled terms, field count and retained prefix bytes.

**Compared paths** · blockterms/fixed_gap.rs:264–390 vs FixedGapTermsIndexReader.java:63–148,254–285

**Commits** · `ab8b69af9`

- fixed_gap.rs L264 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L264`) · M50918

<a id="pcodecs9-fixed_gap_index_fields"></a>
## Fixed gap index fields

Advertises ordinal support, exposes fixed interval, enumerates indexed names in key order and creates a cursor at ordinal zero with an empty range for a known field.

Only the index is involved. Absent fields return None.

**Compared paths** · blockterms/fixed_gap.rs:393–415 vs FixedGapTermsIndexReader.java:154–160,236–238,314–317

**Commits** · `ab8b69af9`

- fixed_gap.rs L393 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L393`) · M50919, M50920, M50921, M50922

<a id="pcodecs9-fixed_gap_cursor_storage"></a>
## Fixed gap cursor storage

The cursor holds an ordinal and two byte offsets. Filling and resolving a pointer use checked direct indexing into expanded arrays, and term borrows the indexed prefix bytes.

Java resolves offsets from packed tables before filling a BytesRef. No complete term reconstruction here.

**Compared paths** · blockterms/fixed_gap.rs:430–456 vs FixedGapTermsIndexReader.java:154–177,194–200,218–221

**Commits** · `ab8b69af9`

- fixed_gap.rs L430 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L430`) · M50923, M50924, M50925, M50926

<a id="pcodecs9-fixed_gap_cursor_navigation"></a>
## Fixed gap cursor navigation

Binary search returns the last sampled prefix at or below target, clamped to index zero. The next block increments by the interval. Seeking by ordinal divides by the interval and returns that floor block.

Byte comparisons depend on common prefix lengths. The final partial interval is bounded by the field term count in the outer cursor.

**Compared paths** · blockterms/fixed_gap.rs:466–527 vs FixedGapTermsIndexReader.java:167–233

**Commits** · `ab8b69af9`

- fixed_gap.rs L466 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L466`) · M50927, M50928, M50929

<a id="pcodecs9-blockterms_status_and_state"></a>
## Blockterms status and state

Corruption gets a message-bearing error. Initial block state has zero document frequency and block slot, empty metadata, and minus one for ordinal and total frequency.

Initialization and error construction only. No decoding.

**Compared paths** · blockterms/mod.rs:165–167,201–210 vs BlockTermsReader.java:126–175,345–358

**Commits** · `ab8b69af9`

- mod.rs L165 (`crates/lucene-codecs/src/blockterms/mod.rs#L165`) · M50930, M50931

<a id="pcodecs9-blockterms_index_write_contract"></a>
## Blockterms index write contract

These five trait declarations cover opening a field, selecting sampled terms, adding a term with its block pointer, finishing the field and consuming the writer to return files. Java separates its per-field interface.

Signatures only. Costs are in the fixed or variable implementations.

**Compared paths** · blockterms/mod.rs:225–248 vs TermsIndexWriterBase.java:31–47, BlockTermsWriter.java:145–167,228–260

**Commits** · `ab8b69af9`

- mod.rs L225 (`crates/lucene-codecs/src/blockterms/mod.rs#L225`) · M50932, M50933, M50934, M50935, M50936

<a id="pcodecs9-blockterms_group_write"></a>
## Blockterms group write

Derives segment options, invokes the postings writer with a field-state callback, then closes the dictionary and returns the three output groups. The callback consumes field-wide statistics and metadata slices.

Java interleaves posting and dictionary work by term. This is the standalone BlockTerms write route.

**Compared paths** · blockterms/mod.rs:269–292, writer.rs:96–152 vs BlockTermsWriter.java:116–145,223–261

**Commits** · `ab8b69af9`

- mod.rs L269 (`crates/lucene-codecs/src/blockterms/mod.rs#L269`) · M50937

<a id="pcodecs9-blockterms_directory_offsets"></a>
## Blockterms directory offsets

Locates the eight-byte directory address before the footer and converts a signed address to a checked slice offset before seeking.

Bounds checks concern the containing input. The caller verifies the file header and footer.

**Compared paths** · blockterms/mod.rs:295–315 vs BlockTermsReader.java:184–189, FixedGapTermsIndexReader.java:321–326

**Commits** · `ab8b69af9`

- mod.rs L295 (`crates/lucene-codecs/src/blockterms/mod.rs#L295`) · M50938, M50939

<a id="pcodecs9-blockterms_index_reader_dispatch"></a>
## Blockterms index reader dispatch

Converts fixed or variable index readers to an enum and dispatches ordinal capability and per-field cursor lookup. Missing fields remain optional.

One branch before delegating. Actual field storage and navigation belong to the selected implementation.

**Compared paths** · blockterms/reader.rs:36–64 vs TermsIndexReaderBase.java:35–46, FixedGapTermsIndexReader.java:236,314–317 and VariableGapTermsIndexReader.java:151–163

**Commits** · `ab8b69af9`

- reader.rs L36 (`crates/lucene-codecs/src/blockterms/reader.rs#L36`) · M50940, M50941, M50942, M50943

<a id="pcodecs9-blockterms_index_cursor_dispatch"></a>
## Blockterms index cursor dispatch

Dispatches term, floor seek and next across both cursor types. Variable gap defaults an unset term to an empty slice and rejects ord and seek by ord. End of the index uses None.

No fallback scan for unsupported ordinals. Term slices follow cursor lifetime.

**Compared paths** · blockterms/reader.rs:76–113 vs TermsIndexReaderBase.java:49–72, FixedGapTermsIndexReader.java:162–233 and VariableGapTermsIndexReader.java:108–147

**Commits** · `ab8b69af9`

- reader.rs L76 (`crates/lucene-codecs/src/blockterms/reader.rs#L76`) · M50944, M50945, M50946, M50947, M50948

<a id="pcodecs9-blockterms_directory_open"></a>
## Blockterms directory open

Owns dictionary bytes and index via shared handles, checks both headers, block size and footer structure, seeks the directory, validates term and postings counts and rejects duplicate field names. Field numbers resolve via FieldInfos before descriptors enter a sorted map.

Java retains IndexInput. The Rust reader shares the same byte array with every field descriptor. Whole dictionary checksum is separate.

**Compared paths** · blockterms/reader.rs:157–249 vs BlockTermsReader.java:99–183

**Commits** · `ab8b69af9`

- reader.rs L157 (`crates/lucene-codecs/src/blockterms/reader.rs#L157`) · M50950

<a id="pcodecs9-blockterms_reader_navigation_and_description"></a>
## Blockterms reader navigation and description

Field lookup and ordered iteration use the reader map. Size reads its length. Debug prints field, count and start pointer, while display identifies index variant from the first field and labels the postings delegate.

An empty reader has no first field and shows a placeholder. No search ordering claim.

**Compared paths** · blockterms/reader.rs:137–143,252–264,284–297 vs BlockTermsReader.java:65,208–220,863–871

**Commits** · `ab8b69af9`

- reader.rs L137 (`crates/lucene-codecs/src/blockterms/reader.rs#L137`) · M50949, M50951, M50952, M50953, M50955

<a id="pcodecs9-blockterms_integrity"></a>
## Blockterms integrity

Subtracts footer length with underflow handling and validates the complete dictionary checksum. Work is linear in dictionary bytes.

The API documents a separate postings check by the caller. Java invokes the delegate as part of its integrity method.

**Compared paths** · blockterms/reader.rs:271–279 vs BlockTermsReader.java:873–879

**Commits** · `ab8b69af9`

- reader.rs L271 (`crates/lucene-codecs/src/blockterms/reader.rs#L271`) · M50954

<a id="pcodecs9-blockterms_field_cursor"></a>
## Blockterms field cursor

Exposes borrowed field information and opens a cursor at the terms start pointer with optional index, ordinal capability, empty suffix, frequency and metadata blobs and cleared seek state.

No term bytes are reconstructed until movement. Field lookup costs are separate.

**Compared paths** · blockterms/reader.rs:302–326 vs BlockTermsReader.java:234–258,345–358

**Commits** · `ab8b69af9`

- reader.rs L302 (`crates/lucene-codecs/src/blockterms/reader.rs#L302`) · M50956, M50957

<a id="pcodecs9-blockterms_field_features"></a>
## Blockterms field features

Reads frequency support from non-DOCS indexing, positions and offsets from index options and payload support from FieldInfo. Term count, totals and document count return stored directory values in constant time.

Values are segment statistics including documents still present in the underlying postings.

**Compared paths** · blockterms/reader.rs:329–366 vs BlockTermsReader.java:261–300

**Commits** · `ab8b69af9`

- reader.rs L329 (`crates/lucene-codecs/src/blockterms/reader.rs#L329`) · M50958, M50959, M50960, M50961, M50962, M50963, M50964, M50965

<a id="pcodecs9-blockterms_blob_decoding"></a>
## Blockterms blob decoding

Small vInts consume one byte directly. Longer vInts and vLongs use a temporary bounded slice input at the current cursor and update its position. Length conversion, bounds-checked peek and consuming read partition the blob.

The fast path covers nonnegative one-byte values. Corrupt lengths propagate as errors.

**Compared paths** · blockterms/reader.rs:377–425 vs BlockTermsReader.java:330–344,630–655,817–858 and ByteArrayDataInput.java:58–169

**Commits** · `ab8b69af9`

- reader.rs L377 (`crates/lucene-codecs/src/blockterms/reader.rs#L377`) · M50966, M50967, M50968, M50969, M50970, M50971

<a id="pcodecs9-blockterms_cursor_preconditions"></a>
## Blockterms cursor preconditions

An indexed seek requires a loaded cursor. Reconstruction reads exactly one suffix, verifies that the previous term covers the common prefix, truncates and appends the suffix.

Suffix bytes copied into a reusable term vector. No postings access.

**Compared paths** · blockterms/reader.rs:463–485 vs BlockTermsReader.java:367–380,630–655

**Commits** · `ab8b69af9`

- reader.rs L463 (`crates/lucene-codecs/src/blockterms/reader.rs#L463`) · M50972, M50973

<a id="pcodecs9-blockterms_lexical_seek"></a>
## Blockterms lexical seek

A repeated current target succeeds immediately. A later target tests a cached next index prefix before choosing a forward scan or floor seek. Scanning compares common prefix and suffix slices and reconstructs a landed term or a block boundary. Exact seek tests the resulting status.

Rust owns its lookahead prefix. Seek work includes index navigation and the terms scanned within the block. This does not imply reuse for ordinal seek.

**Compared paths** · blockterms/reader.rs:500–683 vs BlockTermsReader.java:367–590

**Commits** · `ab8b69af9`

- reader.rs L500 (`crates/lucene-codecs/src/blockterms/reader.rs#L500`) · M50974, M50975

<a id="pcodecs9-blockterms_sequential_walk"></a>
## Blockterms sequential walk

Pending saved-state positions first reload the containing block and replay to the saved term slot, restoring ordinal. Ordinary movement decodes a suffix, updates slot and ordinal and returns a borrowed term. A zero block ends iteration.

Saved-state replay costs the saved depth within its block. Ordinary sequential traversal does not request frequencies.

**Compared paths** · blockterms/reader.rs:693–742 vs BlockTermsReader.java:595–659

**Commits** · `ab8b69af9`

- reader.rs L693 (`crates/lucene-codecs/src/blockterms/reader.rs#L693`) · M50976, M50977, M50978

<a id="pcodecs9-blockterms_metadata_decoding"></a>
## Blockterms metadata decoding

Frequency getters catch up statistics and posting metadata only to the current term. DOCS infers total frequency from document count. Other fields add the stored difference. Metadata starts absolute then follows relative pointers.

Already decoded positions and pending supplied states require no further metadata reads. Work depends on the undecoded block prefix.

**Compared paths** · blockterms/reader.rs:748–760,914–948 vs BlockTermsReader.java:662–674,817–858

**Commits** · `ab8b69af9`

- reader.rs L748 (`crates/lucene-codecs/src/blockterms/reader.rs#L748`) · M50979, M50980, M50987

<a id="pcodecs9-blockterms_postings_access"></a>
## Blockterms postings access

Checks the positioned state after metadata catch-up. Singleton state supplies one result directly. Other terms request owned posting arrays with field options, payload setting and flags passed to the document reader.

Direct BlockTerms API with caller-supplied input. The Java reader returns a delegated cursor with reuse support.

**Compared paths** · blockterms/reader.rs:767–787, postings.rs:954–1083 vs BlockTermsReader.java:676–681 and Lucene104PostingsReader.java:256–289

**Commits** · `ab8b69af9`, `327e42f53`

- reader.rs L767 (`crates/lucene-codecs/src/blockterms/reader.rs#L767`) · M50981

<a id="pcodecs9-blockterms_saved_term_state"></a>
## Blockterms saved term state

Snapshot requests decode current metadata first. Restoring copies state and target, clears current-index validity and defers input repositioning until traversal resumes.

Assumes a compatible saved state for the same field and target. This is independent of cache lookup.

**Compared paths** · blockterms/reader.rs:791–806 vs BlockTermsReader.java:690–708

**Commits** · `ab8b69af9`

- reader.rs L791 (`crates/lucene-codecs/src/blockterms/reader.rs#L791`) · M50982, M50983

<a id="pcodecs9-blockterms_ordinal_seek"></a>
## Blockterms ordinal seek

Checks field bounds and ordinal support, seeks the sampled floor address and decodes from the beginning of that block through the requested ordinal. Ord reads the maintained position when supported.

Both implementations replay the in-block prefix on each ordinal seek. Cost depends on configured interval.

**Compared paths** · blockterms/reader.rs:819–858 vs BlockTermsReader.java:711–751

**Commits** · `ab8b69af9`

- reader.rs L819 (`crates/lucene-codecs/src/blockterms/reader.rs#L819`) · M50984, M50985

<a id="pcodecs9-blockterms_block_load"></a>
## Blockterms block load

Reads count and common prefix, creates bounded views over suffix, frequency and metadata blobs and records the next pointer. Resets per-block counters and invalidates current index state. A zero count signals EOF.

Rust borrows the three blobs from already owned bytes. Java reads them into reusable buffers. Excludes dictionary acquisition. Confirmed by conjunction. At interval 1M with 128 byte keys and empty prior term Rust borrows blobs, avoiding Java BlockTermsReader:780–806 copying 128MB suffix bytes before first key. Excludes initial file acquisition.

**Compared paths** · blockterms/reader.rs:864–906 vs BlockTermsReader.java:763–815

**Commits** · `ab8b69af9`

- reader.rs L864 (`crates/lucene-codecs/src/blockterms/reader.rs#L864`) · M50986

<a id="pcodecs9-blockterms_dictionary_conversion"></a>
## Blockterms dictionary conversion

Enumerates each field and each term, copies the term bytes and records frequency and posting metadata in a dictionary transfer structure. Output grows with the full term vocabulary.

Used for foreign dictionary conversion. Java exposes the underlying field and term cursors directly.

**Compared paths** · blockterms/reader.rs:957–985, lucene-test-framework/src/codecs/blockterms.rs:88–104,229–252 vs BlockTermsReader.java:208–220,595–659,702–708

**Commits** · `359f5273c`

- reader.rs L957 (`crates/lucene-codecs/src/blockterms/reader.rs#L957`) · M50988

<a id="pcodecs9-blockterms_fixture_states"></a>
## Blockterms fixture states

Constructs matching read and write states with DOCS and DOCS_AND_FREQS fields. Generated terms have a repeating one to three document pattern and unit frequencies.

Fixture setup only. No position or payload stream is supplied.

**Compared paths** · blockterms/tests.rs:50–87 vs BlockTermsWriter.java:116–145 and BlockTermsReader.java:99–155

**Commits** · `ab8b69af9`

- tests.rs L50 (`crates/lucene-codecs/src/blockterms/tests.rs#L50`) · M50989, M50990, M50991, M50992

<a id="pcodecs9-blockterms_fixture_files"></a>
## Blockterms fixture files

Builds one or two fields over three document IDs, choosing fixed-gap, every-N or document-frequency-based selection. Reopens the matching index and passes cloned dictionary bytes with the same segment metadata to its reader.

Rust-generated fixture groups. No Java cross-read or test execution inferred.

**Compared paths** · blockterms/tests.rs:91–179 vs BlockTermsWriter.java:116–145,223–261, FixedGapTermsIndexReader.java:63–148, VariableGapTermsIndexReader.java:61–102 and BlockTermsReader.java:99–183

**Commits** · `ab8b69af9`

- tests.rs L91 (`crates/lucene-codecs/src/blockterms/tests.rs#L91`) · M50993, M50994, M50995

<a id="pcodecs9-blockterms_fixture_seek_targets"></a>
## Blockterms fixture seek targets

Builds sorted distinct terms with empty strings, shared prefixes, nested keys and high bytes. Probes include exact values, appended zero, decremented final byte with high suffix, partial prefixes and outlying boundaries.

Test input selection only. These helpers do not themselves check outcomes or cache behavior.

**Compared paths** · blockterms/tests.rs:183–230 vs BlockTermsReader.java:367–590

**Commits** · `ab8b69af9`

- tests.rs L183 (`crates/lucene-codecs/src/blockterms/tests.rs#L183`) · M50996, M50997

