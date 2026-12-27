# Stored-field chunk decoding, writing and merge paths

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs78-pc78_lookup"></a>
## Pc78 lookup

Expose dirty totals, data end and raw bytes, find the floor document base in the monotonic index and read its data pointer. The integrity method hashes the data file.

The Java integrity method checks the index as well. Floor searches cost logarithmic probes in the number of chunks.

**Compared paths** · stored_fields.rs:1238–1295 ↔ Lucene90CompressingStoredFieldsReader.java:780–802,828–831 and FieldsIndexReader.java:119–132,159–161

**Commits** · `1493548fd`, `eb76a889c`

- stored_fields.rs L1238 (`crates/lucene-codecs/src/stored_fields.rs#L1238`) · M56384, M56385, M56386, M56387, M56388

<a id="pcodecs78-pc78_visitor"></a>
## Pc78 visitor

Loop over serialized field tags, report document size, ask the visitor whether to consume, skip or stop, and avoid skipping an unwanted last field. Support deferring large values.

Rust passes numeric field IDs without resolving FieldInfos here. Requested values and skipped values use separate decoders.

**Compared paths** · stored_fields.rs:1306–1351 ↔ Lucene90CompressingStoredFieldsReader.java:695–724

**Commits** · `50fc90b8d`, `3c1e963cc`

- stored_fields.rs L1306 (`crates/lucene-codecs/src/stored_fields.rs#L1306`) · M56389, M56390

<a id="pcodecs78-pc78_slice"></a>
## Pc78 slice

Abstract small header windows, borrowed contiguous values, byte skips and remaining length. On resident input, advance the slice cursor after checking bounds.

This borrows the existing decompressed bytes. It does not prevent copying in a collecting visitor.

**Compared paths** · stored_fields.rs:1358–1388 ↔ Lucene90CompressingStoredFieldsReader.java:566–591,645–649 and ByteArrayDataInput.java:45–89

**Commits** · `50fc90b8d`

- stored_fields.rs L1358 (`crates/lucene-codecs/src/stored_fields.rs#L1358`) · M56391, M56392, M56393, M56394, M56395, M56396, M56397, M56398

<a id="pcodecs78-pc78_advice"></a>
## Pc78 advice

Track the document position and available buffered bytes, advise successive windows when configured, and double requested lengths to a cap. Failures of advisory reads are ignored.

The Java prefetch interface works by indexed blocks. The Rust policy is an extension and actual physical reads depend on the store.

**Compared paths** · stored_fields.rs:1421–1449 ↔ Lucene90CompressingStoredFieldsReader.java:591–608,657–679

**Commits** · `50fc90b8d`

- stored_fields.rs L1421 (`crates/lucene-codecs/src/stored_fields.rs#L1421`) · M56399, M56400, M56401

<a id="pcodecs78-pc78_fill"></a>
## Pc78 fill

Drain consumed bytes, reserve requested space, decompress enough intersecting units and use zero-length requests for units wholly skipped. A small window reader handles field headers across boundaries.

Empty requests only avoid decompression for supporting codecs. Large contiguous values can still require a full value-sized buffer.

**Compared paths** · stored_fields.rs:1461–1557 ↔ Lucene90CompressingStoredFieldsReader.java:600–643

**Commits** · `50fc90b8d`

- stored_fields.rs L1461 (`crates/lucene-codecs/src/stored_fields.rs#L1461`) · M56402, M56403, M56404, M56405, M56406

<a id="pcodecs78-pc78_parse"></a>
## Pc78 parse

Use the same visitor dispatch for full-document collection. Reserve at most one field slot per input byte even if metadata claims more entries.

A valid header costs at least one byte. This prevents count-only allocation for a tiny document but allows proportional reservation on large inputs.

**Compared paths** · stored_fields.rs:1571–1586 ↔ Lucene90CompressingStoredFieldsReader.java:695–724 and DocumentStoredFieldVisitor.java:61–80

**Commits** · `eb76a889c`, `a09566a8c`

- stored_fields.rs L1571 (`crates/lucene-codecs/src/stored_fields.rs#L1571`) · M56407

<a id="pcodecs78-pc78_chunk_view"></a>
## Pc78 chunk view

Read cumulative offsets, test the half-open document range and slice an already decoded payload in constant time. Access outside the chunk returns None.

The Rust view assumes validated header and total length. Java throws for an invalid block-local request.

**Compared paths** · stored_fields.rs:1621–1685 ↔ Lucene90CompressingStoredFieldsReader.java:468–470,566–590

**Commits** · `1493548fd`, `eb76a889c`

- stored_fields.rs L1621 (`crates/lucene-codecs/src/stored_fields.rs#L1621`) · M56408, M56409, M56410, M56411, M56412, M56413, M56414

<a id="pcodecs78-pc78_cursor"></a>
## Pc78 cursor

Cache the last complete decompressed chunk and use document containment for subsequent accesses. Explicit reset releases the chunk.

The equivalent Java merge cache is part of the reader instance. Rust requires callers to isolate cursor state between segments.

**Compared paths** · stored_fields.rs:1701–1727 ↔ Lucene90CompressingStoredFieldsReader.java:445–469,538–559,585–590

**Commits** · `eb76a889c`

- stored_fields.rs L1701 (`crates/lucene-codecs/src/stored_fields.rs#L1701`) · M56415, M56416, M56417

<a id="pcodecs78-pc78_captured"></a>
## Pc78 captured

Reconstruct a single-chunk reader over retained bytes without the external index, limit reads by base and count, decode one document and collect it. Account for retained byte capacity.

A Rust live-search extension. Each lookup reconstructs a reader and assumes no segment dictionary.

**Compared paths** · stored_fields.rs:1743–1799 ↔ Lucene90CompressingStoredFieldsReader.java:566–594,645–649

**Commits** · `ca336c39e`, `37f8609e2`

- stored_fields.rs L1743 (`crates/lucene-codecs/src/stored_fields.rs#L1743`) · M56418, M56419, M56420

<a id="pcodecs78-pc78_whole_file"></a>
## Pc78 whole file

Provide whole-file helpers for the two native compression modes using the same document loop, writer and finish path.

Both collect the complete output files in memory. They do not bind a directory stream.

**Compared paths** · stored_fields.rs:1821–1831,3085–3095 ↔ Lucene90StoredFieldsFormat.java:161–185 and Lucene90CompressingStoredFieldsWriter.java:477–494

**Commits** · `7a36b1c92`, `b60995ded`, `a92caf558`

- stored_fields.rs L1821 (`crates/lucene-codecs/src/stored_fields.rs#L1821`) · M56421, M56462

<a id="pcodecs78-pc78_train"></a>
## Pc78 train

For optional paged Zstd, divide a sample budget by compressed source sizes, sample evenly spaced document IDs, suppress consecutive duplicate chunks and gather bounded document prefixes for training. Return None on trainer error.

Extension absent in native Lucene. The byte target controls chunk selection and does not limit either full decompression or total retained samples.

**Compared paths** · stored_fields.rs:1945–1991 ↔ Lucene90CompressingStoredFieldsWriter.java:606–622 and Lucene90StoredFieldsFormat.java:161–185

**Commits** · `37f8609e2`

- stored_fields.rs L1945 (`crates/lucene-codecs/src/stored_fields.rs#L1945`) · M56422

<a id="pcodecs78-pc78_encode"></a>
## Pc78 encode

Encode document base, count and dirty and sliced flags, then counts and lengths as single values or packed arrays. Split payloads at twice the configured chunk size.

An empty payload bypasses compression entirely in Rust. Geometry and valid integer bounds matter.

**Compared paths** · stored_fields.rs:2007–2045 ↔ Lucene90CompressingStoredFieldsWriter.java:202–229,252–267

**Commits** · `e705169ba`, `37f8609e2`

- stored_fields.rs L2007 (`crates/lucene-codecs/src/stored_fields.rs#L2007`) · M56423

<a id="pcodecs78-pc78_new"></a>
## Pc78 new

Validate geometry, seed the data header and sentinel pointers and initialize per-writer compression buffers. Clamp optional Zstd level and reserve a dictionary length field for paged output.

Java opens files and temporary index outputs here. Rust can attach a stream later. Invalid custom geometry can panic by contract.

**Compared paths** · stored_fields.rs:2058–2130 ↔ Lucene90CompressingStoredFieldsWriter.java:106–166

**Commits** · `7a36b1c92`, `fbe0f2264`, `37f8609e2`

- stored_fields.rs L2058 (`crates/lucene-codecs/src/stored_fields.rs#L2058`) · M56424

<a id="pcodecs78-pc78_capture"></a>
## Pc78 capture

Control retained compressed chunks, report the count including pending documents and install an optional Zstd dictionary before documents, moving the first pointer to a page boundary when nonempty.

Additional Rust modes. Capturing checks the dictionary flag on entry. Setter ordering needs a separate check.

**Compared paths** · stored_fields.rs:2136–2193 ↔ Lucene90CompressingStoredFieldsWriter.java:106–166

**Commits** · `ca336c39e`, `37f8609e2`

- stored_fields.rs L2136 (`crates/lucene-codecs/src/stored_fields.rs#L2136`) · M56425, M56426, M56427, M56428

<a id="pcodecs78-pc78_accounting"></a>
## Pc78 accounting

Sum capacities of data and pending chunk buffers, page scratch and four arrays. Support rewriting the fixed length segment ID before spilling.

The count is partial. Java also reports selected components. ID changes after spilling violate the documented ordering.

**Compared paths** · stored_fields.rs:2199–2231 ↔ Lucene90CompressingStoredFieldsWriter.java:143–145,732–736

**Commits** · `42b8f6911`, `6b9bf469a`, `37f8609e2`

- stored_fields.rs L2199 (`crates/lucene-codecs/src/stored_fields.rs#L2199`) · M56429, M56430

<a id="pcodecs78-pc78_strategy"></a>
## Pc78 strategy

Expose optional LZ4 HC and payload size. Require more than one full block worth of dirty documents and over one percent dirty chunks to reject bulk copying for dirtiness. Also test data codec, geometry and paged mode.

Deletion, field mapping and HC policy are external checks. Java compares compressor identity and exposes a global opt-out. Equality of codec strings assumes valid compressor configuration.

**Compared paths** · stored_fields.rs:2236–2286 ↔ Lucene90CompressingStoredFieldsWriter.java:666–671,684–704

**Commits** · `eb76a889c`, `37f8609e2`

- stored_fields.rs L2236 (`crates/lucene-codecs/src/stored_fields.rs#L2236`) · M56431, M56432, M56433, M56434, M56435

<a id="pcodecs78-pc78_flush"></a>
## Pc78 flush

Record each completed document’s count and length, flush on either byte or document cap, mark forced partial chunks dirty, advance the document base with a checked add and reuse cleared buffers.

Java subtracts successive end offsets at flush time and validates buffered size as an int at document finish. Rust tracks lengths directly.

**Compared paths** · stored_fields.rs:2288–2361 ↔ Lucene90CompressingStoredFieldsWriter.java:187–199,231–273

**Commits** · `eb76a889c`, `37f8609e2`

- stored_fields.rs L2288 (`crates/lucene-codecs/src/stored_fields.rs#L2288`) · M56436, M56437, M56438, M56439, M56440

<a id="pcodecs78-pc78_paged"></a>
## Pc78 paged

Encode pending documents, attempt up to three smaller prefixes to fit remaining page room when worthwhile, otherwise pad to the next page. Advance metadata, drain emitted bytes and repeat while necessary.

Rust extension. Re-encoding and moving pending bytes impose extra work. A single oversize chunk can cross page boundaries when aligned.

**Compared paths** · stored_fields.rs:2373–2450 ↔ Lucene90CompressingStoredFieldsWriter.java:237–273

**Commits** · `37f8609e2`

- stored_fields.rs L2373 (`crates/lucene-codecs/src/stored_fields.rs#L2373`) · M56441, M56442

<a id="pcodecs78-pc78_record"></a>
## Pc78 record

Record cumulative document and data endpoints, optionally copy completed chunk bytes for live reads and spill when the threshold is reached. Compute file position as spilled plus buffered bytes.

Index arrays grow by chunk count even with disk output. Capture adds retained compressed data until drained.

**Compared paths** · stored_fields.rs:2455–2497 ↔ Lucene90CompressingStoredFieldsWriter.java:244,270–272 and FieldsIndexWriter.java:97–104

**Commits** · `eb76a889c`, `90780484f`, `ca336c39e`

- stored_fields.rs L2455 (`crates/lucene-codecs/src/stored_fields.rs#L2455`) · M56443, M56444, M56445

<a id="pcodecs78-pc78_stream"></a>
## Pc78 stream

Attach a filesystem output, write accumulated data and drop excessive capacity on the first spill. Complete pending data and append a checksum footer, returning the output plus index and metadata.

Callers must bind an output, finalize with the matching method and close the result. A later larger spill can retain its capacity.

**Compared paths** · stored_fields.rs:2504–2554 ↔ Lucene90CompressingStoredFieldsWriter.java:139–146,477–493

**Commits** · `90780484f`, `2c7d57d2b`

- stored_fields.rs L2504 (`crates/lucene-codecs/src/stored_fields.rs#L2504`) · M56446, M56447, M56448

<a id="pcodecs78-pc78_oversize"></a>
## Pc78 oversize

Measure documents with a large string or binary value, then stream eligible documents through a reusable slice. Carry earlier buffered documents into the same chunk. Compress full slices, spill during large writes and close the final slice.

Paged mode, capture, size beyond signed int or many small fields can bypass streaming. With no bound output the encoded file stays in memory.

**Compared paths** · stored_fields.rs:2564–2714 ↔ Lucene90CompressingStoredFieldsWriter.java:187–199,252–267,308–338

**Commits** · `d21bc9b4c`, `87eb40f6e`

- stored_fields.rs L2564 (`crates/lucene-codecs/src/stored_fields.rs#L2564`) · M56449, M56450, M56451, M56452, M56453

<a id="pcodecs78-pc78_serialized"></a>
## Pc78 serialized

Append already serialized bytes and field count, then run normal flush checks. This avoids value decoding and requires unchanged numbering.

A serialized document is copied whole before compression even when it would otherwise qualify for streaming.

**Compared paths** · stored_fields.rs:2726–2729 ↔ Lucene90CompressingStoredFieldsWriter.java:514–522

**Commits** · `eb76a889c`

- stored_fields.rs L2726 (`crates/lucene-codecs/src/stored_fields.rs#L2726`) · M56454

<a id="pcodecs78-pc78_copy_edges"></a>
## Pc78 copy edges

Gate by codec and dirtiness, validate the requested range, re-encode partial chunks through a cursor, rewrite complete chunk bases and update dirty totals without decoding complete bodies.

Caller supplies deletion and mapping checks. A fresh convenience cursor loses reuse across calls. Leading partial chunks can probe the monotonic index on every document.

**Compared paths** · stored_fields.rs:2763–2930 ↔ Lucene90CompressingStoredFieldsWriter.java:524–603,624–643

**Commits** · `eb76a889c`, `90780484f`

- stored_fields.rs L2763 (`crates/lucene-codecs/src/stored_fields.rs#L2763`) · M56455, M56456

<a id="pcodecs78-pc78_staged"></a>
## Pc78 staged

Test support exposes flushed bytes, allows forcing the final flush and computes the metadata statistics start by subtracting encoded counters and footer length.

Helpers depend on the same finish path, so the derived split point alone cannot prove independent file parity.

**Compared paths** · stored_fields.rs:2935–2970 ↔ Lucene90CompressingStoredFieldsWriter.java:477–493

**Commits** · `ac04e49f8`

- stored_fields.rs L2935 (`crates/lucene-codecs/src/stored_fields.rs#L2935`) · M56457, M56458, M56459

<a id="pcodecs78-pc78_finish"></a>
## Pc78 finish

Flush remaining documents, append the data footer and encode cumulative document and pointer arrays with sentinel values. Write metadata offsets, chunk counts, dirty totals and separate footers.

The Rust vector path derives maxDoc from its own counter. Java cross-checks an external count and streams two temporary index files.

**Compared paths** · stored_fields.rs:2973–3066 ↔ Lucene90CompressingStoredFieldsWriter.java:477–493 and FieldsIndexWriter.java:106–175

**Commits** · `7a36b1c92`, `e705169ba`, `eb76a889c`

- stored_fields.rs L2973 (`crates/lucene-codecs/src/stored_fields.rs#L2973`) · M56460, M56461

<a id="pcodecs78-pc78_integers"></a>
## Pc78 integers

Use a constant marker and vint for repeated values, otherwise select 8, 16 or 32 bits. Transpose groups of 128 into words and write remaining values at native field width in little-endian order.

Rust’s maximum and Java’s unsigned bitwise OR choose equivalent widths for valid nonnegative counts. No equivalence claim for invalid signed input.

**Compared paths** · stored_fields.rs:3101–3156 ↔ StoredFieldsInts.java:32–115

**Commits** · `7a36b1c92`, `e705169ba`

- stored_fields.rs L3101 (`crates/lucene-codecs/src/stored_fields.rs#L3101`) · M56463

