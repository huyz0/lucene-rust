# Legacy vectors, FST and postings

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs3-binary-access"></a>
## Binary access

Resolve field and borrow checked data region. Missing centroid yields None. Validate float encoding before scoring.

Unknown field errors instead of null. Copies centroid and sparse metadata per values object. Java also constructs direct readers.

**Compared paths** · Lucene102BinaryQuantizedVectorsReader.java:220–241,265–295,362–368 OffHeapBinarizedVectorValues.java:265–293 and backward_codecs/binary_quantized_vectors.rs:227–280

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L227 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L227`) · M50516, M50517, M50518

<a id="pcodecs3-binary-field"></a>
## Binary field

Decode encoding, similarity, dimension, extent and count. Nonempty fields carry centroid and dot product. Verify rounded bytes plus 14 per record.

Checked extent. Similarity validation separate.

**Compared paths** · Lucene102BinaryQuantizedVectorsReader.java:184–211,411–425,527–565 and backward_codecs/binary_quantized_vectors.rs:284–350

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L284 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L284`) · M50519

<a id="pcodecs3-binary-layout"></a>
## Binary layout

Expose dimensions, size, similarity, centroid and packed width. Round to 64 bits before byte conversion.

Empty values use empty centroid instead of null.

**Compared paths** · OffHeapBinarizedVectorValues.java:63–82,109–116,138–140 and backward_codecs/binary_quantized_vectors.rs:370–402

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L370 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L370`) · M50520, M50521, M50522, M50523, M50524, M50525, M50526

<a id="pcodecs3-binary-record"></a>
## Binary record

Checked ordinal times stride gives borrowed code and little-endian corrections with unsigned sum.

Confirmed by cache. Java vectorValue(0), getCorrectiveTerms(1), getCorrectiveTerms(0) can return stale corrections since only vectorValue updates lastOrd. Rust immutable reads avoid this. Ordinary Java scoring pairs same ordinal.

**Compared paths** · OffHeapBinarizedVectorValues.java:96–130 and backward_codecs/binary_quantized_vectors.rs:404–437

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L404 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L404`) · M50527, M50528, M50529

<a id="pcodecs3-binary-mapping"></a>
## Binary mapping

Delegate ordinal and reverse access to shared sparse or dense mapping.

Caller owns reverse cursor. Cost depends on density.

**Compared paths** · OffHeapBinarizedVectorValues.java:265–293 and backward_codecs/binary_quantized_vectors.rs:440–447

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L440 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L440`) · M50530, M50531

<a id="pcodecs3-binary-score"></a>
## Binary score

Combine int4 bit dot with intervals and sums in Java order. Euclidean reciprocal, maximum inner product scaling or shifted similarity. Explicit NaN and signed-zero maximum.

Formula review only. No cross-architecture bit claim.

**Compared paths** · Lucene102BinaryFlatVectorsScorer.java:158–198 and backward_codecs/binary_quantized_vectors.rs:451–495

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L451 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L451`) · M50532, M50533

<a id="pcodecs3-binary-target"></a>
## Binary target

Copy input, normalize cosine, center and quantize to four bits, transpose to padded planes and retain corrections. Validate length.

Linear scratch per dimension.

**Compared paths** · Lucene102BinaryFlatVectorsScorer.java:60–85 and backward_codecs/binary_quantized_vectors.rs:501–556

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L501 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L501`) · M50534, M50535, M50536, M50537

<a id="pcodecs3-binary-scorer"></a>
## Binary scorer

Forward node with fixed query data. Size supplies ordinal limit.

No repeated query quantization per node.

**Compared paths** · Lucene102BinaryFlatVectorsScorer.java:79–86,158–198 and backward_codecs/binary_quantized_vectors.rs:560–572

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L560 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L560`) · M50538, M50539

<a id="pcodecs3-binary-query-array"></a>
## Binary query array

Split flat input on dimension and narrow sums as unsigned shorts.

Java streams temporary output. Rust standalone helper materializes encoded rows. See EX513.

**Compared paths** · Lucene102BinaryQuantizedVectorsReader.java:437–523 and backward_codecs/binary_quantized_vectors.rs:578–598

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L578 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L578`) · M50540

<a id="pcodecs3-binary-ordinal"></a>
## Binary ordinal

Select query row, require selection before scoring and use target size as max ordinal.

Borrowed query rows replace file cursors. Selection checks query length separately.

**Compared paths** · Lucene102BinaryFlatVectorsScorer.java:112–154 and backward_codecs/binary_quantized_vectors.rs:611–650

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L611 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L611`) · M50541, M50542, M50543, M50544

<a id="pcodecs3-frame-test"></a>
## Frame test

Check first-group-high 300, old encoding, frame flags, negative pointer and overly long input.

Two encodings distinguished by multibyte examples. Does not enumerate all pointer values.

**Compared paths** · FieldReader.java:112–118 SegmentTermsEnum.java:246–260 and backward_codecs/blocktree/tests.rs:7–48

**Commits** · `03b6c7c59`

- tests.rs L7 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L7`) · M50545, M50546

<a id="pcodecs3-fixture-test"></a>
## Fixture test

Extract ID from 9.0 header and parse real field infos. Check body count, present and absent terms, debug index type and lookup through clone.

Debug label alone cannot prove no allocations.

**Compared paths** · Lucene90BlockTreeTermsReader.java:170–251 FieldReader.java:88–92 and backward_codecs/blocktree/tests.rs:52–108

**Commits** · `31cb1cb9a`, `03b6c7c59`

- tests.rs L52 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L52`) · M50547, M50548, M50549, M50550

<a id="pcodecs3-seek-test"></a>
## Seek test

Compare full iteration against exact and ceiling seeks including appended zero byte.

Successor assertion depends on this fixture lacking a zero-extension successor.

**Compared paths** · SegmentTermsEnum.java:477–514,760–791 and backward_codecs/blocktree/tests.rs:115–149

**Commits** · `31cb1cb9a`

- tests.rs L115 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L115`) · M50551

<a id="pcodecs3-index-test"></a>
## Index test

Exercise deferred index errors and missing lookups after altered body. Synthetic nonfinal node has no frame while root has explicit code.

Some missed lookups count alongside explicit errors. No guarantee every alteration is diagnosed.

**Compared paths** · SegmentTermsEnum.java:238–260,477–514 and backward_codecs/blocktree/tests.rs:156–233

**Commits** · `31cb1cb9a`

- tests.rs L156 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L156`) · M50552, M50553

<a id="pcodecs3-headers-test"></a>
## Headers test

Reject mismatched Lucene104 field attribute, truncated metadata, wrong ID and altered index length.

Format attribute check belongs to shared Rust entry path.

**Compared paths** · Lucene90BlockTreeTermsReader.java:170–251 and backward_codecs/blocktree/tests.rs:236–264

**Commits** · `03b6c7c59`

- tests.rs L236 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L236`) · M50554, M50555

<a id="pcodecs3-record-test"></a>
## Record test

Locate variable-length metadata ranges, patch sizes and frequencies, check expected value in error.

Checks representative bounds before footer verification. No assertions about all malformed records.

**Compared paths** · Lucene90BlockTreeTermsReader.java:178–225 and backward_codecs/blocktree/tests.rs:271–355

**Commits** · `c7fb7416e`

- tests.rs L271 (`crates/lucene-codecs/src/backward_codecs/blocktree/tests.rs#L271`) · M50556, M50557

<a id="pcodecs3-frame-code"></a>
## Frame code

Select MSB or conventional vlong by version. Extract shifted pointer, has-terms flag and floor tail start.

Ten-group bound and negative code rejection. Floor data read later.

**Compared paths** · FieldReader.java:112–118 SegmentTermsEnum.java:246–260 and backward_codecs/blocktree.rs:87–142

**Commits** · `ee9ad583c`, `31cb1cb9a`

- blocktree.rs L87 (`crates/lucene-codecs/src/backward_codecs/blocktree.rs#L87`) · M50558, M50559, M50560

<a id="pcodecs3-fst-root"></a>
## Fst root

Rebuild light FST view over shared bytes. Explicit root and final arcs identify blocks. Include field context in debug and errors.

No whole-index conversion. Rust retains separate root code.

**Compared paths** · FieldReader.java:88–92 SegmentTermsEnum.java:90–103 and backward_codecs/blocktree.rs:161–212

**Commits** · `31cb1cb9a`

- blocktree.rs L161 (`crates/lucene-codecs/src/backward_codecs/blocktree.rs#L161`) · M50561, M50562, M50563, M50564, M50565

<a id="pcodecs3-fst-child"></a>
## Fst child

Find target byte from parent arc, propagate missing edge and concatenate accumulated output.

Rust clones parent output bytes on descent, Java uses arc scratch. Cost depends on accumulated output size.

**Compared paths** · SegmentTermsEnum.java:477–514 and backward_codecs/blocktree.rs:216–231

**Commits** · `31cb1cb9a`

- blocktree.rs L216 (`crates/lucene-codecs/src/backward_codecs/blocktree.rs#L216`) · M50566

<a id="pcodecs3-fst-block"></a>
## Fst block

Combine arc output and final suffix or use root code. Reject nonfinal frame requests and expose optional pointer.

Block helper reuses supplied buffer. Pointer-only convenience creates fresh buffer.

**Compared paths** · SegmentTermsEnum.java:238–260 FieldReader.java:112–118 and backward_codecs/blocktree.rs:236–256

**Commits** · `31cb1cb9a`

- blocktree.rs L236 (`crates/lucene-codecs/src/backward_codecs/blocktree.rs#L236`) · M50567, M50568

<a id="pcodecs3-fst-open"></a>
## Fst open

Verify matching headers, block size, field totals and dictionary extents. Hold FST metadata and reference body in place. Verify footer and recorded file lengths.

Whole body deferred. Field number and duplicate checks can dominate wide schemas. See EX514.

**Compared paths** · Lucene90BlockTreeTermsReader.java:170–268 FieldReader.java:73–98 and backward_codecs/blocktree.rs:261–418

**Commits** · `ee9ad583c`, `31cb1cb9a`

- blocktree.rs L261 (`crates/lucene-codecs/src/backward_codecs/blocktree.rs#L261`) · M50569

<a id="pcodecs3-for-test-input"></a>
## For test input

Build packed input by collapsing lanes and distributing residual bits. Force maximum width value in seeded sequence.

Inverse shares lane choices with implementation and can mask paired errors.

**Compared paths** · lucene90/ForUtil.java:211–243 lucene101/ForUtil.java:161–193 and backward_codecs/for_util/tests.rs:10–85

**Commits** · `03b6c7c59`

- tests.rs L10 (`crates/lucene-codecs/src/backward_codecs/for_util/tests.rs#L10`) · M50570, M50571

<a id="pcodecs3-for-test-roundtrip"></a>
## For test roundtrip

Read assertions for 32 widths, two words and three primitive policies, consumed length, zero and 33 rejection.

Synthetic full blocks only.

**Compared paths** · lucene90/ForUtil.java:321–420 lucene101/ForUtil.java:249–316 and backward_codecs/for_util/tests.rs:88–112

**Commits** · `03b6c7c59`

- tests.rs L88 (`crates/lucene-codecs/src/backward_codecs/for_util/tests.rs#L88`) · M50572, M50573

<a id="pcodecs3-for-test-exceptions"></a>
## For test exceptions

Check constant base with exception, skip length and invalid exception index. Prefix ones from nine to 137.

Checks endpoints rather than every intermediate prefix.

**Compared paths** · lucene90/PForUtil.java:120–178 and backward_codecs/for_util/tests.rs:115–150

**Commits** · `03b6c7c59`

- tests.rs L115 (`crates/lucene-codecs/src/backward_codecs/for_util/tests.rs#L115`) · M50574, M50575

<a id="pcodecs3-for-format"></a>
## For format

Choose 32 or 64 bit word. Breakpoints for 8 and 16 bit lanes vary between generic and delta blocks.

Must select matching generation. Primitive width differs from input word width.

**Compared paths** · lucene90/ForUtil.java:321–420 lucene912/ForDeltaUtil.java:285–318 lucene101/ForDeltaUtil.java:216–259 and backward_codecs/for_util.rs:49–83

**Commits** · `ee9ad583c`

- for_util.rs L49 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L49`) · M50576, M50577

<a id="pcodecs3-for-masks"></a>
## For masks

Compute 16 bytes per bit of width, use replicated constants or lane loop for masks. Wrap malformed widths in store errors.

Mask construction assumes supported primitive and word combinations.

**Compared paths** · lucene101/ForUtil.java:161–193 lucene90/ForUtil.java:211–243 and backward_codecs/for_util.rs:91–132

**Commits** · `3f186c055`

- for_util.rs L91 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L91`) · M50578, M50579, M50580, M50581

<a id="pcodecs3-for-decode"></a>
## For decode

Dispatch constants for common combinations. Bulk little-endian read, shift full lanes, combine residual bits across words, scatter lane groups in order.

Fixed scratch per block. Commit 3f186c055 cites per-word reads and mask rebuilding as profile costs. Source alone cannot confirm current compiler specialization.

**Compared paths** · lucene101/ForUtil.java:165–193,249–316 lucene90/ForUtil.java:215–243,321–420 and backward_codecs/for_util.rs:143–309

**Commits** · `3f186c055`, `31cb1cb9a`

- for_util.rs L143 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L143`) · M50582, M50583, M50584

<a id="pcodecs3-for-prefix"></a>
## For prefix

Wrapping accumulation over expanded deltas from previous doc.

Java narrow blocks can sum packed lanes first. See EX515.

**Compared paths** · lucene101/ForDeltaUtil.java:39–76,216–230 lucene90/PForUtil.java:136–168 and backward_codecs/for_util.rs:369–375

**Commits** · `ee9ad583c`

- for_util.rs L369 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L369`) · M50587

<a id="pcodecs3-graph-test-fixture"></a>
## Graph test fixture

Read fixture metadata, raw vectors and graph. Feed ID and suffix from metadata to open.

Trust fixture header in helper.

**Compared paths** · Lucene95HnswVectorsReader.java:94–120 and backward_codecs/hnsw_vectors/tests.rs:27–60

**Commits** · `03b6c7c59`

- tests.rs L27 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors/tests.rs#L27`) · M50588, M50589

<a id="pcodecs3-graph-test-walk"></a>
## Graph test walk

Walk neighbors at every level and read every vector. Exercise searches and floating vector reverse mapping. Require 200 nodes and reject unknown fields.

No independent ranking oracle. Explicitly recognizes Lucene90 ordinal behavior.

**Compared paths** · Lucene90HnswVectorsReader.java:246–275 Lucene95HnswVectorsReader.java:299–353,520–530 and backward_codecs/hnsw_vectors/tests.rs:65–101,130–148

**Commits** · `7d2a9fec2`, `03b6c7c59`

- tests.rs L65 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors/tests.rs#L65`) · M50590, M50592

<a id="pcodecs3-graph-test-format"></a>
## Graph test format

Check historical format spelling, level and node bounds, single-level legacy shape and top entry for later formats.

Higher level shape depends on fixture contents.

**Compared paths** · Lucene90HnswVectorsReader.java:475–485 Lucene95HnswVectorsReader.java:356–378,520–530 and backward_codecs/hnsw_vectors/tests.rs:104–127,153–187

**Commits** · `03b6c7c59`

- tests.rs L104 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors/tests.rs#L104`) · M50591, M50593

<a id="pcodecs3-graph-test-search"></a>
## Graph test search

Exercise zero k, short mask, even ordinal selection, descending scores, early visit cap and seeded search.

Seeded case checks count only. Mask is ordinal-based.

**Compared paths** · Lucene90HnswVectorsReader.java:246–275 Lucene95HnswVectorsReader.java:299–325 and backward_codecs/hnsw_vectors/tests.rs:190–237

**Commits** · `03b6c7c59`

- tests.rs L190 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors/tests.rs#L190`) · M50594

<a id="pcodecs3-graph-test-input"></a>
## Graph test input

Rebuild footer after selected bit changes, try open and walk. Check ID mismatch, truncated files and slice endpoints.

Only two bits per metadata byte and one per graph byte on two formats. Aggregate rejection threshold concerns metadata alone.

**Compared paths** · Lucene95HnswVectorsReader.java:94–120,158–186,238–245 and backward_codecs/hnsw_vectors/tests.rs:243–312

**Commits** · `03b6c7c59`

- tests.rs L243 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors/tests.rs#L243`) · M50595, M50596, M50597

