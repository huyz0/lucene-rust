# Vector scoring and storage

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs89-flat_byte_scores"></a>
## Flat byte scores

Compute signed-byte cosine with integer accumulators, a double product before square root and an explicit zero-norm result. Shift and normalize inner products or invert squared distance. Byte dot normalization preserves Java int multiplication width.

Expect matching nonzero dimensions. Floating maximum on NaN differs between languages.

**Compared paths** · vectors.rs:378–415 vs DefaultVectorUtilSupport.java:203–216, VectorUtil.java:94–98,408–449

**Commits** · `eb76a889c`, `463052801`

- vectors.rs L378 (`crates/lucene-codecs/src/vectors.rs#L378`) · M57258, M57259, M57260, M57261, M57262

<a id="pcodecs89-flat_score_dispatch"></a>
## Flat score dispatch

Select four similarity formulas by encoding. Byte cosine lacks the float clamp and byte dot rescales its sum by dimension times 32768. Both use reciprocal negative and additive nonnegative maximum inner product branches.

This dispatch alone does not establish SIMD summation identity.

**Compared paths** · vectors.rs:427–462 vs VectorSimilarityFunction.java:35–98

**Commits** · `0ccd08708`, `eb76a889c`

- vectors.rs L427 (`crates/lucene-codecs/src/vectors.rs#L427`) · M57263, M57264

<a id="pcodecs89-flat_ord_parse"></a>
## Flat ord parse

Distinguish negative empty and dense markers and sparse offsets. Sparse metadata includes two ranges and block headers. Conversion to slice bounds rejects negative offsets and overflow.

Range checks are deferred until the corresponding data is requested.

**Compared paths** · vectors.rs:511–560 vs OrdToDocDISIReaderConfiguration.java:125–149,191–226

**Commits** · `aa3e879ae`, `eb76a889c`

- vectors.rs L511 (`crates/lucene-codecs/src/vectors.rs#L511`) · M57265, M57266, M57267, M57268

<a id="pcodecs89-flat_ord_write"></a>
## Flat ord write

Emit constant headers for zero or all documents. Otherwise encode IndexedDISI and monotonic addresses with shift 16. Compute offsets relative to spilled bytes and current output length.

Expects a complete, strictly ascending document slice.

**Compared paths** · vectors.rs:568–616 vs OrdToDocDISIReaderConfiguration.java:68–112, Lucene99FlatVectorsFormat.java:85

**Commits** · `eb76a889c`, `536939dfa`, `aa3e879ae`, `d43e2d1d2`

- vectors.rs L568 (`crates/lucene-codecs/src/vectors.rs#L568`) · M57269

<a id="pcodecs89-flat_hamming"></a>
## Flat hamming

The binary suffix selects inverse one-plus-Hamming-distance for bytes. Other instances dispatch through the recorded metric.

Host binary format extension absent from Java core.

**Compared paths** · vectors.rs:662–670,1177–1183 vs VectorSimilarityFunction.java:35–98

**Commits** · `91f56056b`

- vectors.rs L662 (`crates/lucene-codecs/src/vectors.rs#L662`) · M57270, M57271, M57297

<a id="pcodecs89-flat_reader_identity"></a>
## Flat reader identity

Carry optional nonzero owner identity through an immutable reader builder and accessor to bind rewrites to the search context.

Standalone readers have no identity. Checking occurs outside these accessors.

**Compared paths** · vectors.rs:674–682 vs DocAndScoreQuery.java:92, AbstractKnnVectorQuery.java:76

**Commits** · `d584d7192`

- vectors.rs L674 (`crates/lucene-codecs/src/vectors.rs#L674`) · M57272, M57273

<a id="pcodecs89-flat_open_integrity"></a>
## Flat open integrity

Check header names, version, segment identity and suffix. Verify the metadata file, inspect the data footer and parse descriptors until minus one. Explicit integrity scans the data file.

Metadata checksum and end-of-descriptor position are distinct checks.

**Compared paths** · vectors.rs:687–775,841–845 vs Lucene99FlatVectorsReader.java:83–113,127–196,215–217

**Commits** · `0ccd08708`, `eb76a889c`, `a7852e477`, `91f56056b`

- vectors.rs L687 (`crates/lucene-codecs/src/vectors.rs#L687`) · M57274, M57279

<a id="pcodecs89-flat_half_resolve"></a>
## Flat half resolve

Ordinary entries carry similarity. The host half format resolves it by number through a caller or descriptor scan. Shared tables become mutable by copy on demand.

Half storage is an extension. Failed resolution leaves completion clear and can be retried.

**Compared paths** · vectors.rs:778–818 vs Lucene99FlatVectorsReader.java:187–196,409–428 and VectorEncoding.java:21–32

**Commits** · `91f56056b`

- vectors.rs L778 (`crates/lucene-codecs/src/vectors.rs#L778`) · M57275, M57276, M57277

<a id="pcodecs89-flat_rebind"></a>
## Flat rebind

Construct a reader from validated legacy entries or detach file bytes and reattach the original input while sharing descriptor tables. Identity and encoding flags survive.

Requires the same file. Java can reopen an input for sequential access.

**Compared paths** · vectors.rs:825–834,847–876 vs Lucene99FlatVectorsReader.java:115–125,220–261

**Commits** · `7d2a9fec2`, `3b0b1c71a`, `d584d7192`

- vectors.rs L825 (`crates/lucene-codecs/src/vectors.rs#L825`) · M57278, M57280, M57281, M57282

<a id="pcodecs89-flat_descriptor_lookup"></a>
## Flat descriptor lookup

Scan entries for a number. Counting reads the size directly. Typed lookups require matching encoding. Java retrieves entries from an integer map.

Counting does not instantiate a vector reader.

**Compared paths** · vectors.rs:878–908 vs Lucene99FlatVectorsReader.java:187–195,210–212,278–299

**Commits** · `eb76a889c`, `847767c22`

- vectors.rs L878 (`crates/lucene-codecs/src/vectors.rs#L878`) · M57283, M57284, M57285

<a id="pcodecs89-flat_views"></a>
## Flat views

Borrow a checked data region, compute row stride and retain ordinal metadata. Half cosine uses dot scoring on normalized rows. Hamming applies only to byte fields.

The half path requires resolved similarity.

**Compared paths** · vectors.rs:912–982 vs Lucene99FlatVectorsReader.java:302–340, OffHeapFloatVectorValues.java:106–138, OffHeapByteVectorValues.java:111–137

**Commits** · `eb76a889c`, `91f56056b`

- vectors.rs L912 (`crates/lucene-codecs/src/vectors.rs#L912`) · M57286, M57287, M57288

<a id="pcodecs89-flat_validate_layout"></a>
## Flat validate layout

Read encoding, metric if present, shape, data bounds and ordinal mapping. Reject nonpositive dimensions, negative counts and lengths, overflowing products, byte-count mismatches and regions past the file.

Java also cross-checks FieldInfo.

**Compared paths** · vectors.rs:990–1090 vs Lucene99FlatVectorsReader.java:399–469

**Commits** · `eb76a889c`, `7d2a9fec2`, `91f56056b`

- vectors.rs L990 (`crates/lucene-codecs/src/vectors.rs#L990`) · M57289, M57290

<a id="pcodecs89-flat_wire_ordinals"></a>
## Flat wire ordinals

Four-byte ordinals map byte and float32 plus Euclidean, dot, cosine and maximum inner product in pinned order. Decoding rejects unknown ordinals and encoding matches enum variants exhaustively.

Half storage omits similarity.

**Compared paths** · vectors.rs:1094–1137 vs Lucene99HnswVectorsReader.java:235–254, Lucene99FlatVectorsWriter.java:306–311, VectorEncoding.java:21–32

**Commits** · `eb76a889c`

- vectors.rs L1094 (`crates/lucene-codecs/src/vectors.rs#L1094`) · M57291, M57292, M57293, M57294

<a id="pcodecs89-flat_read_ahead"></a>
## Flat read ahead

Delegate span selection and contiguous row hints to shared HNSW helpers using stride, size and slice. Java values expose listed ordinal prefetch.

Storage provider determines actual I/O.

**Compared paths** · vectors.rs:1164–1172 vs OffHeapFloatVectorValues.java:89–104, OffHeapByteVectorValues.java:85–99

**Commits** · `134b6e3d9`

- vectors.rs L1164 (`crates/lucene-codecs/src/vectors.rs#L1164`) · M57295, M57296

<a id="pcodecs89-flat_data_ranges"></a>
## Flat data ranges

Validate ordinals or half-open intervals, multiply by stride and return a borrowed file slice. Byte access and both merge views share this arithmetic.

Float ranges contain encoded bytes. Java typed accessors reuse row buffers.

**Compared paths** · vectors.rs:1190–1238,1503–1505,1557–1565 vs OffHeapByteVectorValues.java:76–82,106–109, OffHeapFloatVectorValues.java:78–86

**Commits** · `eb76a889c`

- vectors.rs L1190 (`crates/lucene-codecs/src/vectors.rs#L1190`) · M57298, M57299, M57307, M57311, M57312

<a id="pcodecs89-flat_ordinal_to_doc"></a>
## Flat ordinal to doc

Use identity, legacy explicit array or sparse monotonic table. Bulk decoding clears output, fills a wide temporary for sparse blocks and narrows the entire result.

The bulk helper returns the whole field by design. Filter acceptance has separate shortcuts.

**Compared paths** · vectors.rs:1241–1301,1393–1402 vs OffHeapFloatVectorValues.java:164–166,248–251, OrdToDocDISIReaderConfiguration.java:207–211

**Commits** · `eb76a889c`, `ce1e62a3a`, `7d2a9fec2`

- vectors.rs L1241 (`crates/lucene-codecs/src/vectors.rs#L1241`) · M57300, M57301

<a id="pcodecs89-flat_inverse_cursor"></a>
## Flat inverse cursor

Resolve presence by range, forward DISI or binary search. OR documents into caller words. Only the forward DISI needs reset.

Dense and explicit paths omit bits beyond the destination.

**Compared paths** · vectors.rs:1323–1368,1406–1439 vs OrdToDocDISIReaderConfiguration.java:191–200, OffHeapFloatVectorValues.java:174–176,272–274

**Commits** · `eb76a889c`, `ea3011c85`, `7d2a9fec2`

- vectors.rs L1323 (`crates/lucene-codecs/src/vectors.rs#L1323`) · M57302, M57303, M57304

<a id="pcodecs89-flat_float_accessor"></a>
## Flat float accessor

Decode into an exact-size buffer, expose an aligned little-endian view or allocate an independent row. Half data invokes the widening kernel. The flag reports storage format.

Borrowed views depend on endianness and alignment.

**Compared paths** · vectors.rs:1461–1493,1508–1517 vs OffHeapFloatVectorValues.java:46–60,78–86

**Commits** · `eb76a889c`, `56efe64f5`, `91f56056b`, `2a0253c20`

- vectors.rs L1461 (`crates/lucene-codecs/src/vectors.rs#L1461`) · M57305, M57306, M57308, M57309

<a id="pcodecs89-flat_top_k"></a>
## Flat top k

Check dimension and return no hits for zero k. Score all rows against an ordinal heap, translate retained ordinals while draining and reverse. Smaller IDs win ties. Java can reject entire batches.

Direct exact helpers have no masks or graph. Heap operations add work beyond component comparisons.

**Compared paths** · vectors.rs:1526–1543,1569–1603 vs Lucene99HnswVectorsReader.java:341–402, TopKnnCollector.java:43–70

**Commits** · `eb76a889c`, `56efe64f5`

- vectors.rs L1526 (`crates/lucene-codecs/src/vectors.rs#L1526`) · M57310, M57313, M57314

<a id="pcodecs89-flat_storage_shape"></a>
## Flat storage shape

Determine component count and encoding by variant. Validate shape, document ordering and bounds, and finite coordinates by a branch-free pass then a diagnostic pass on failure.

Java checks many constraints before codec entry.

**Compared paths** · vectors.rs:1631–1643,2211–2273 vs Lucene99FlatVectorsWriter.java:379–422, KnnFloatVectorField.java:95–136

**Commits** · `eb76a889c`

- vectors.rs L1631 (`crates/lucene-codecs/src/vectors.rs#L1631`) · M57315, M57316, M57335, M57336

<a id="pcodecs89-flat_headers_finish"></a>
## Flat headers finish

Choose codec names, emit headers, pad to alignment using cumulative position, terminate metadata and checksum both in-memory files. Reserve footer bytes exactly.

Use finish_streamed for attached output. Stock and page alignment differ in padding.

**Compared paths** · vectors.rs:1678–1701,2044–2066 vs Lucene99FlatVectorsWriter.java:98–142,163–177,188–194

**Commits** · `eb76a889c`, `91f56056b`, `218e56605`, `d43e2d1d2`

- vectors.rs L1678 (`crates/lucene-codecs/src/vectors.rs#L1678`) · M57317, M57326, M57327

<a id="pcodecs89-flat_stream_out"></a>
## Flat stream out

Install a sink, track spilled length, flush pending bytes before borrowed payloads. Finalize metadata and append remaining data with footer, returning the sink for close.

Closing and error checking remain with the caller.

**Compared paths** · vectors.rs:1708–1749 vs Lucene99FlatVectorsWriter.java:118–135,163–177,358–361

**Commits** · `d43e2d1d2`

- vectors.rs L1708 (`crates/lucene-codecs/src/vectors.rs#L1708`) · M57318, M57319, M57320, M57321

<a id="pcodecs89-flat_flush_rows"></a>
## Flat flush rows

Validate assembled fields, align, append byte vectors directly and encode float data in bounded pieces for streaming or a growing in-memory vector. Measure length by end offsets. The convenience writer returns both files.

Ordering is upstream. The stream_to comment's merge-only description omits the flush branch.

**Compared paths** · vectors.rs:1753–1820,2193–2204 vs Lucene99FlatVectorsWriter.java:145–161,196–227

**Commits** · `eb76a889c`, `d43e2d1d2`, `91f56056b`

- vectors.rs L1753 (`crates/lucene-codecs/src/vectors.rs#L1753`) · M57322, M57323, M57334

<a id="pcodecs89-flat_merge_sources"></a>
## Flat merge sources

Dispatch encoding, count, dimension, original document and byte range to typed readers. Java creates per-source cursors and forwards individual row reads.

Raw copy depends on compatible representation. Document remapping is separate.

**Compared paths** · vectors.rs:2120–2153 vs KnnVectorsWriter.java:300–353,422–431

**Commits** · `eb76a889c`

- vectors.rs L2120 (`crates/lucene-codecs/src/vectors.rs#L2120`) · M57329, M57330, M57331, M57332, M57333

<a id="pcodecs89-flat_merge_plan"></a>
## Flat merge plan

Validate per-source shapes and maps, omit deleted rows, sort surviving slots if needed. Coalesce ordinal runs for raw copies or transcode rows. Check merged length and documents before metadata. In-memory errors truncate data.

Streaming cannot rewind emitted bytes. Plan size follows survivors. Interleaving determines run length.

**Compared paths** · vectors.rs:1855–2040,2100–2110 vs Lucene99FlatVectorsWriter.java:270–297,324–355, KnnVectorsWriter.java:369–405, DocIDMerger.java:101–139

**Commits** · `eb76a889c`, `91f56056b`, `d43e2d1d2`

- vectors.rs L1855 (`crates/lucene-codecs/src/vectors.rs#L1855`) · M57324, M57325

<a id="pcodecs89-flat_descriptor_write"></a>
## Flat descriptor write

Append field number, encoding, optional similarity, range, dimension and count before writing presence and ordinal structures. Incorporate spilled offsets.

The field number comes from a surrounding schema or low-level caller.

**Compared paths** · vectors.rs:2070–2097 vs Lucene99FlatVectorsWriter.java:299–318

**Commits** · `eb76a889c`, `91f56056b`, `d43e2d1d2`

- vectors.rs L2070 (`crates/lucene-codecs/src/vectors.rs#L2070`) · M57328

<a id="pcodecs89-flat_query_norm"></a>
## Flat query norm

Take one self-cosine sum for cached query squared length. Java's default scorer delegates each comparison to similarity.

Alternative kernels and extreme magnitudes may affect numerical parity.

**Compared paths** · vectors.rs:2303–2305,2452–2466 vs DefaultFlatVectorScorer.java:177–187, DefaultVectorUtilSupport.java:68–103

**Commits** · `185748520`

- vectors.rs L2303 (`crates/lucene-codecs/src/vectors.rs#L2303`) · M57337

