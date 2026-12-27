# UniformSplit block writing and vector kernels

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs88-pc88_state"></a>
## Pc88 state

Serialize the posting pointers and aggregate statistics for one field using the current block bases. Save the first pointer only once and advance the last pointer for every block.

Constant field updates. A generic sink also supports shared terms with a different term state layout.

**Compared paths** · uniformsplit/writer.rs:71–92 ↔ BlockWriter.java:247–252,259–270 and BlockLine.java:167–174

**Commits** · `154b220e1`, `bff714c77`

- writer.rs L71 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L71`) · M57178, M57179

<a id="pcodecs88-pc88_pending"></a>
## Pc88 pending

Reserve target line count, keep reusable term, state and block buffers, add until target plus delta, and repeat the partition on the tail before clearing lastTerm.

Line count is bounded by validated settings. Rust copies the remembered key separately from the pending line. Java retains a reference to the line key.

**Compared paths** · uniformsplit/writer.rs:112–171 ↔ BlockWriter.java:75–99,129–152

**Commits** · `154b220e1`, `83d4d9810`

- writer.rs L112 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L112`) · M57180, M57181, M57182

<a id="pcodecs88-pc88_split"></a>
## Pc88 split

Write the whole tail at or below target minus delta. Otherwise inspect the last twice-delta lines and choose the final shortest distinguishing prefix, then drain the written head and compact the remainder.

Both scan and shift bounded lists. Rust refuses a negative start or zero cut with an error. Nondefault valid settings can still reach those cases.

**Compared paths** · uniformsplit/writer.rs:182–232 ↔ BlockWriter.java:161–190

**Commits** · `154b220e1`, `83d4d9810`

- writer.rs L182 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L182`) · M57183

<a id="pcodecs88-pc88_block"></a>
## Pc88 block

Index the first distinguishing prefix. Write full terms at the first and middle lines, deltas elsewhere, followed by per-term states. Prefix the combined block with its size after the optional encoder and reset serializer bases.

Buffers are reused. Java checks size narrowing while Rust casts to i32. Regular blocks obey both line and ordinary term bounds.

**Compared paths** · uniformsplit/writer.rs:235–311 ↔ BlockWriter.java:194–244,259–287

**Commits** · `154b220e1`, `bff714c77`, `ac04e49f8`

- writer.rs L235 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L235`) · M57184, M57185

<a id="pcodecs88-pc88_terms"></a>
## Pc88 terms

Validate settings and write both headers. Feed supplied postings states to a fresh field dictionary, compute distinguishing lengths, flush the tail and retain statistics and the last key only for nonempty fields.

The field lookup scans a vector. Precomputed document counts avoid a maxDoc bitmap but transfer correctness responsibility to the input builder.

**Compared paths** · uniformsplit/writer.rs:331–430 ↔ UniformSplitTermsWriter.java:188–227,266–279,313–370

**Commits** · `154b220e1`, `83d4d9810`

- writer.rs L331 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L331`) · M57186, M57187

<a id="pcodecs88-pc88_end"></a>
## Pc88 end

Append field count, raw or separately encoded field metadata, a fixed-width back pointer and both file footers. Return the two completed byte vectors.

Blocks move into a growing file buffer in Rust. Java streams each block to an output but also stages field metadata.

**Compared paths** · uniformsplit/writer.rs:437–473 ↔ UniformSplitTermsWriter.java:280–308

**Commits** · `154b220e1`, `ac04e49f8`

- writer.rs L437 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L437`) · M57188, M57189

<a id="pcodecs88-pc88_mask"></a>
## Pc88 mask

Host extension. A shared fallible callback supplies owned presentation bytes. A separate helper formats an invalid-argument error. TermsDict lookup_ord and BinaryReader value_ref apply the callback to selected values.

The underlying order and dictionary comparisons remain raw. Core Java supplies the access interfaces but has no matching host rule here. Callback work depends on the implementation and value size.

**Compared paths** · value_mask.rs:24–42 ↔ SortedDocValues.java:48–54,70–76 and BinaryDocValues.java:37

**Commits** · `60169da32`

- value_mask.rs L31 (`crates/lucene-codecs/src/value_mask.rs#L31`) · M57190, M57191

<a id="pcodecs88-pc88_mask_test"></a>
## Pc88 mask test

A test implementation uppercases a two-byte ASCII sample via a shared trait object. Another assertion checks that the formatted error identifies its operation.

Checks the isolated callback and message. It does not assert lookup order, reader dispatch, non-ASCII processing or propagation of a failing host callback.

**Compared paths** · value_mask.rs:48–68 ↔ SortedDocValues.java:54 and BinaryDocValues.java:37

**Commits** · `60169da32`

- value_mask.rs L52 (`crates/lucene-codecs/src/value_mask.rs#L52`) · M57192, M57193, M57194

<a id="pcodecs88-pc88_patch"></a>
## Pc88 patch

Resign one mutation at a time at bits zero and seven of each body byte. Walk vectors, ordinal mappings, float search and forward cursors. Assert the number of probes and a metadata rejection rate above half.

The helper leaks one full data copy per open. The ordinary three-field seed lacks a ranked dense DISI block. Neither returned mappings nor byte-search results are cross-checked.

**Compared paths** · vectors/tests.rs:8–148,170–175 ↔ Lucene99FlatVectorsReader.java:134–177,215–216 and CodecUtil.java:409–416

**Commits** · `eb76a889c`, `03b6c7c59`, `218e56605`

- tests.rs L12 (`crates/lucene-codecs/src/vectors/tests.rs#L12`) · M57195, M57196, M57197, M57198, M57201

<a id="pcodecs88-pc88_fixture"></a>
## Pc88 fixture

Generate a flattened arithmetic progression of float values and write the specified fields into a pair of owned files using a fixed segment ID.

The progression restarts identically for every source and ignores document IDs, limiting tests of source identity.

**Compared paths** · vectors/tests.rs:150–165 ↔ Lucene99FlatVectorsWriter.java:196–220

**Commits** · `0ccd08708`, `03b6c7c59`

- tests.rs L150 (`crates/lucene-codecs/src/vectors/tests.rs#L150`) · M57199, M57200

<a id="pcodecs88-pc88_numeric_test"></a>
## Pc88 numeric test

For fifteen chosen lengths compare trigonometric input dot products, distances and cosines against wide sums with explicit tolerances. The distance subtraction is performed in f32 before widening.

Useful approximate checks around SIMD boundaries. Only selected remainders and moderate magnitudes are covered. Separate utility tests compare the vectorized and scalar Rust reductions.

**Compared paths** · vectors/tests.rs:179–214 ↔ DefaultVectorUtilSupport.java:39–106,107–140

**Commits** · `eb76a889c`, `7867edc49`, `03b6c7c59`

- tests.rs L179 (`crates/lucene-codecs/src/vectors/tests.rs#L179`) · M57202, M57203

<a id="pcodecs88-pc88_sign_test"></a>
## Pc88 sign test

Check both operand orders for all-zero cosine and one-byte negative values for sign extension. The Rust zero guard is explicit and differs from Java arithmetic.

No coverage of nonzero vectors whose squared norm underflows here. Byte inputs are too short to establish wide-lane behavior.

**Compared paths** · vectors/tests.rs:217–234 ↔ DefaultVectorUtilSupport.java:98–103,203–227 and VectorUtil.java:84–98

**Commits** · `eb76a889c`, `56efe64f5`, `03b6c7c59`

- tests.rs L217 (`crates/lucene-codecs/src/vectors/tests.rs#L217`) · M57204, M57205

<a id="pcodecs88-pc88_score_test"></a>
## Pc88 score test

Check positive and negative maximum inner product, normalization and distance floors, plus float and signed-byte transforms. The byte dot example tests the dimension-dependent denominator.

Selected orthogonal and aligned vectors, with a negative unnormalized dot example. These do not bound ranking sensitivity to cancellation.

**Compared paths** · vectors/tests.rs:237–297 ↔ VectorSimilarityFunction.java:35–98 and VectorUtil.java:408–449

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L237 (`crates/lucene-codecs/src/vectors/tests.rs#L237`) · M57206, M57207, M57208, M57209

<a id="pcodecs88-pc88_dense_test"></a>
## Pc88 dense test

Round-trip no values and a dense field. Check empty search, cursor reset and a dense lookup immediately beyond the field size.

The -2 marker is tested through the matching decoder. Java dense ordToDoc uses direct identity for valid input. Rust checks optional document membership.

**Compared paths** · vectors/tests.rs:302–338 ↔ OrdToDocDISIReaderConfiguration.java:76–85 and OffHeapFloatVectorValues.java:164–166

**Commits** · `0ccd08708`, `eb76a889c`, `03b6c7c59`

- tests.rs L302 (`crates/lucene-codecs/src/vectors/tests.rs#L302`) · M57210, M57211

<a id="pcodecs88-pc88_search_test"></a>
## Pc88 search test

Check exhaustive Euclidean tie order, sparse byte cosine mapping, zero k, and dimension failures for exhaustive search and scorer creation.

The full tie list has both tied documents. The truncated float case checks length only and no probe asks which tied document survives at k one.

**Compared paths** · vectors/tests.rs:341–404 ↔ NeighborQueue.java:90–116 and DefaultFlatVectorScorer.java:56–80,186–188,206–208

**Commits** · `0ccd08708`, `eb76a889c`, `03b6c7c59`

- tests.rs L341 (`crates/lucene-codecs/src/vectors/tests.rs#L341`) · M57212, M57213, M57214

<a id="pcodecs88-pc88_field_test"></a>
## Pc88 field test

Exercise absent field and swapped encoding lookups for two fields and wrong float destination sizes on both sides of the dimension.

The caller-owned destination is a Rust addition to the off-heap retrieval contract. No general schema agreement check follows from these assertions.

**Compared paths** · vectors/tests.rs:407–456 ↔ Lucene99FlatVectorsReader.java:278–302,316–338 and OffHeapFloatVectorValues.java:78–85

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L407 (`crates/lucene-codecs/src/vectors/tests.rs#L407`) · M57215, M57216

<a id="pcodecs88-pc88_ord_test"></a>
## Pc88 ord test

Probe negative and high ordinals and compare complete dense and sparse mappings to both scalar lookup and original document lists. Check explicit mapping for a synthetic values object.

The explicit branch is isolated from vector storage. The small sparse mapping does not cross a monotonic block.

**Compared paths** · vectors/tests.rs:459–514 ↔ OffHeapFloatVectorValues.java:78–85,164–166,225–250

**Commits** · `eb76a889c`, `ce1e62a3a`, `03b6c7c59`

- tests.rs L459 (`crates/lucene-codecs/src/vectors/tests.rs#L459`) · M57217, M57218, M57219

<a id="pcodecs88-pc88_half_test"></a>
## Pc88 half test

OpenSearch extension. Check JDK-derived conversion examples, an aggregate over every 251st float bit pattern, and all non-NaN half patterns on round trip. Resolve external similarity and verify sparse, aligned, owned decoded values.

The aggregate is not individual Java oracle output. The field uses exactly representable values. Core Lucene99 has no half encoding and stores the similarity explicitly.

**Compared paths** · vectors/tests.rs:521–605 ↔ VectorEncoding.java:21–32 and Lucene99FlatVectorsReader.java:409–444

**Commits** · `91f56056b`, `218e56605`, `2a0253c20`

- tests.rs L521 (`crates/lucene-codecs/src/vectors/tests.rs#L521`) · M57220, M57221, M57222

<a id="pcodecs88-pc88_merge_width"></a>
## Pc88 merge width

Merge both precision sources into each width. Separately compare streamed and buffered outputs byte-for-byte with sparse and dense destination maps.

Half precision is an extension. The sources carry identical values and the two output modes share merge logic. Neither comparison supplies independently generated Java files.

**Compared paths** · vectors/tests.rs:608–713 ↔ Lucene99FlatVectorsWriter.java:271–296 and KnnVectorsWriter.java:326–341,369–404

**Commits** · `91f56056b`, `d43e2d1d2`

- tests.rs L608 (`crates/lucene-codecs/src/vectors/tests.rs#L608`) · M57223, M57224

<a id="pcodecs88-pc88_validation"></a>
## Pc88 validation

Reject zero dimensions, data length mismatch, unsorted and out-of-range document IDs, orphan values and three nonfinite float forms. Check byte acceptance and enum identity.

These cover ordinary direct flush input. Finite values becoming infinite on narrowing, or a byte field with a half suffix, require separate cases.

**Compared paths** · vectors/tests.rs:718–801 ↔ KnnFloatVectorField.java:53–55,105,146–151 and Lucene99FlatVectorsWriter.java:407–430

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L718 (`crates/lucene-codecs/src/vectors/tests.rs#L718`) · M57225, M57226, M57227

<a id="pcodecs88-pc88_header"></a>
## Pc88 header

Recompute checksums after mutating data version, encoding and similarity ordinals and the first field number. Verify rejection at open.

The version interval is zero only. Changing version to one exercises range rejection before the cross-file comparison.

**Compared paths** · vectors/tests.rs:806–852 ↔ Lucene99FlatVectorsReader.java:134–177,187–194 and Lucene99HnswVectorsReader.java:235–255

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L806 (`crates/lucene-codecs/src/vectors/tests.rs#L806`) · M57228, M57229, M57230, M57231

<a id="pcodecs88-pc88_geometry"></a>
## Pc88 geometry

Decode variable-length offsets to patch dimension, count, mapping marker and data start. Require errors for inconsistent lengths, zero, negative and out-of-file values, and a short metadata footer.

The data-offset mutation assumes a two-byte vlong, true of 4096. Stock 64 occupies one byte. Java also compares against separate field information.

**Compared paths** · vectors/tests.rs:855–935 ↔ Lucene99FlatVectorsReader.java:409–464 and OrdToDocDISIReaderConfiguration.java:76–95

**Commits** · `eb76a889c`, `03b6c7c59`, `218e56605`

- tests.rs L855 (`crates/lucene-codecs/src/vectors/tests.rs#L855`) · M57232, M57233, M57234

<a id="pcodecs88-pc88_merge_flush"></a>
## Pc88 merge flush

Compare append-order dense and sparse sources to a one-shot flush at file granularity. Separately drop documents one and four from a dense six-document source and check the new positions and survivor values.

Tests small ordinary float arrays. Shared wire encoding can conceal a common implementation error.

**Compared paths** · vectors/tests.rs:943–1075 ↔ Lucene99FlatVectorsWriter.java:196–220,271–296 and KnnVectorsWriter.java:369–404

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L943 (`crates/lucene-codecs/src/vectors/tests.rs#L943`) · M57235, M57236

<a id="pcodecs88-pc88_merge_errors"></a>
## Pc88 merge errors

Exercise mismatched declared encoding, nonpositive and incorrect dimensions, descending, duplicate and short maps. Compare buffered data length on early failures and reopen after recovery.

The source-validation fixture supplies one float source. It cannot isolate an invalid second source or a valid byte merge. Streamed output has different rollback semantics.

**Compared paths** · vectors/tests.rs:1083–1147,1225–1267 ↔ Lucene99FlatVectorsWriter.java:271–296 and KnnVectorsWriter.java:326–350,369–404

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1083 (`crates/lucene-codecs/src/vectors/tests.rs#L1083`) · M57237, M57239

<a id="pcodecs88-pc88_merge_order"></a>
## Pc88 merge order

Map two sources to 0,3 and 1,2. Require ascending mapped document order and compare every output vector to the expected source ordinal.

Both sources are identical at each ordinal. The dense target has no DISI list despite the comment. The oracle distinguishes an ordinal permutation but not every source mix-up.

**Compared paths** · vectors/tests.rs:1160–1218 ↔ KnnVectorsWriter.java:369–404 and Lucene99FlatVectorsWriter.java:271–296

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1160 (`crates/lucene-codecs/src/vectors/tests.rs#L1160`) · M57238

<a id="pcodecs88-pc88_merge_misc"></a>
## Pc88 merge misc

Round-trip no sources, then combine one merged float field and one flushed sparse byte field. Check counts, contents, mapping and offset divisibility.

Float offset is checked modulo 4096. Byte offset is checked modulo four only, weaker than the current default layout.

**Compared paths** · vectors/tests.rs:1273–1334 ↔ Lucene99FlatVectorsWriter.java:196–209,271–296 and OrdToDocDISIReaderConfiguration.java:76–95

**Commits** · `eb76a889c`, `218e56605`, `03b6c7c59`

- tests.rs L1273 (`crates/lucene-codecs/src/vectors/tests.rs#L1273`) · M57240, M57241

<a id="pcodecs88-pc88_membership"></a>
## Pc88 membership

Build membership words for empty, dense, explicit and serialized sparse cases. The 140000-document stream exercises a dense block, an all-documents block and a sparse final block, with a separate short destination.

The dense and explicit cases clip to destination length. The serialized sparse case reports a short destination error. Destination words start at zero, so preserving preexisting bits is untested here.

**Compared paths** · vectors/tests.rs:1337–1377 ↔ OrdToDocDISIReaderConfiguration.java:76–110 and IndexedDISI.java:111–129

**Commits** · `ea3011c85`, `03b6c7c59`

- tests.rs L1337 (`crates/lucene-codecs/src/vectors/tests.rs#L1337`) · M57242

<a id="pcodecs88-pc88_half_select"></a>
## Pc88 half select

OpenSearch extension. Check the exact format prefix, underscore and one or more ASCII digits to select two-byte storage and its different headers.

Suffix recognition is linear in suffix length. Syntactic digits need not fit an integer. Pinned Lucene99 has no equivalent half variant.

**Compared paths** · vectors.rs:114–125 ↔ VectorEncoding.java:21–32 and Lucene99FlatVectorsReader.java:134–177

**Commits** · `91f56056b`

- vectors.rs L114 (`crates/lucene-codecs/src/vectors.rs#L114`) · M57243, M57244

<a id="pcodecs88-pc88_half_convert"></a>
## Pc88 half convert

Model the JDK conversion with exponent rebiasing, sticky bits and nearest-even rounding. Preserve signed zero, widen subnormals and handle infinities and NaN payload bits. Core Lucene99 writes ordinary floats.

A finite magnitude at least 65520 narrows to infinity. Actual file widening may use the SIMD helper. The scalar inverse is not proof of SIMD NaN payload parity.

**Compared paths** · vectors.rs:132–186 ↔ VectorEncoding.java:29–32 and Lucene99FlatVectorsWriter.java:211–219

**Commits** · `91f56056b`, `2a0253c20`

- vectors.rs L132 (`crates/lucene-codecs/src/vectors.rs#L132`) · M57245, M57246

<a id="pcodecs88-pc88_width"></a>
## Pc88 width

Map standard encodings to one and four bytes, or select two for the half extension. Return typed errors for invalid metadata through a generic helper.

Width selection alone trusts the half flag. The reader separately excludes byte encoding in that variant.

**Compared paths** · vectors.rs:235–254 ↔ VectorEncoding.java:29–40 and Lucene99FlatVectorsReader.java:430–444

**Commits** · `0ccd08708`, `91f56056b`

- vectors.rs L235 (`crates/lucene-codecs/src/vectors.rs#L235`) · M57247, M57248, M57249

<a id="pcodecs88-pc88_align"></a>
## Pc88 align

Provide a process-wide one-way switch to the pinned four-byte and 64-byte alignments. The default is a 4096-byte field start targeting page locality.

Per-field padding increases in tiny fields. This changes byte parity while readers locate data by offset. The switch affects later writes across all writers in the process.

**Compared paths** · vectors.rs:269–283 ↔ Lucene99FlatVectorsWriter.java:188–200,275–276

**Commits** · `218e56605`, `c612b166f`

- vectors.rs L269 (`crates/lucene-codecs/src/vectors.rs#L269`) · M57250, M57251

<a id="pcodecs88-pc88_dot"></a>
## Pc88 dot

Forward squared distance and dot product to the SIMD library. Use a short sequential path or parallel lane accumulators and a folded tail. Linear arithmetic and bounded scratch.

Assertions are debug only here. Checked vector scorers validate geometry earlier. Different accumulation orders can change rankings on cancelling inputs.

**Compared paths** · vectors.rs:301–311 ↔ VectorUtil.java:63–72,106–122 and DefaultVectorUtilSupport.java:39–62,107–140

**Commits** · `7867edc49`, `72d1c77fb`

- vectors.rs L301 (`crates/lucene-codecs/src/vectors.rs#L301`) · M57252, M57253

<a id="pcodecs88-pc88_cos"></a>
## Pc88 cos

Accumulate either both norms and the dot product or only the candidate norm plus dot product. Use a double-precision norm product and one square root, returning zero for a zero computed norm.

Reusing a supplied squared norm saves repeated arithmetic. Underflow can also trigger this zero guard on nonzero vectors. Validation of the supplied norm is external.

**Compared paths** · vectors.rs:326–343 ↔ VectorUtil.java:84–90 and DefaultVectorUtilSupport.java:66–103

**Commits** · `eb76a889c`, `72d1c77fb`

- vectors.rs L326 (`crates/lucene-codecs/src/vectors.rs#L326`) · M57254, M57255

<a id="pcodecs88-pc88_bytes"></a>
## Pc88 bytes

Sign-extend stored bytes and compute an i32 dot product or squared distance via the utility kernels. Clip to the shorter length after debug assertions.

The signed accumulator matches Java wraparound on extreme dimensions. The shorter-prefix behavior differs from Java’s checked utility entry points.

**Compared paths** · vectors.rs:358–374 ↔ VectorUtil.java:116–122,225–231 and DefaultVectorUtilSupport.java:203–227

**Commits** · `eb76a889c`, `56efe64f5`

- vectors.rs L358 (`crates/lucene-codecs/src/vectors.rs#L358`) · M57256, M57257

