# Term-vector chunk reads, cursor reuse, writing and merging

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs82-pc82_56701"></a>
## Pc82 56701

Input order 7,2,5 yields sorted distinct table while preserving field mapping and missing-field behavior.

Small nonzero identifiers only.

**Compared paths** · term_vectors/tests.rs:2082–2127 vs Lucene90CompressingTermVectorsWriter.java:457–501

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2082 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2082`) · M56701

<a id="pcodecs82-pc82_56702"></a>
## Pc82 56702

Compare cursor reads forward and backward against direct reads, clear cache and check interval boundaries 128 through 255.

No decode counter or reader switch. Output equality alone cannot prove reuse.

**Compared paths** · term_vectors/tests.rs:2130–2192 vs Lucene90CompressingTermVectorsReader.java:367–415

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2130 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2130`) · M56702, M56703

<a id="pcodecs82-pc82_56704"></a>
## Pc82 56704

Concatenate two segments, compare all documents and combined tail dirtiness.

Counts cannot prove identical compressed bodies.

**Compared paths** · term_vectors/tests.rs:2198–2223 vs Lucene90CompressingTermVectorsWriter.java:811–899

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2198 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2198`) · M56704, M56705

<a id="pcodecs82-pc82_56706"></a>
## Pc82 56706

Exercise checked chunk document arithmetic near signed limit.

Rejected writer discarded.

**Compared paths** · term_vectors/tests.rs:2226–2252 vs Lucene90CompressingTermVectorsWriter.java:846–879

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2226 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2226`) · M56706

<a id="pcodecs82-pc82_56707"></a>
## Pc82 56707

Compare ranges with partial chunks, within one chunk and after forced pending flush.

Only forced flush case inspects resulting header.

**Compared paths** · term_vectors/tests.rs:2255–2295 vs Lucene90CompressingTermVectorsWriter.java:826–898

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2255 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2255`) · M56707, M56708, M56709

<a id="pcodecs82-pc82_56710"></a>
## Pc82 56710

Empty range emits no chunks. Reject upper overflow and inversion.

No negative lower endpoint diagnostic assertion.

**Compared paths** · term_vectors/tests.rs:2298–2327 vs Lucene90CompressingTermVectorsWriter.java:811–837

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2298 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2298`) · M56710, M56711

<a id="pcodecs82-pc82_56712"></a>
## Pc82 56712

Copy one-document dirty sources 130 times, check cumulative counts and fallback eligibility.

All chunks dirty. Does not isolate one percent cutoff.

**Compared paths** · term_vectors/tests.rs:2330–2361 vs Lucene90CompressingTermVectorsWriter.java:951–972

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2330 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2330`) · M56712

<a id="pcodecs82-pc82_56713"></a>
## Pc82 56713

Change data byte without altering length and require integrity failure after open.

No corresponding index mutation here.

**Compared paths** · term_vectors/tests.rs:2364–2377 vs Lucene90CompressingTermVectorsReader.java:1358–1362

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2364 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2364`) · M56713

<a id="pcodecs82-pc82_56714"></a>
## Pc82 56714

Rewrite same-length headers for wrong base, zero count and overshoot.

Direct negative cases bypass normal merge verification. Writer state after failure unexamined.

**Compared paths** · term_vectors/tests.rs:2382–2447 vs Lucene90CompressingTermVectorsWriter.java:846–879

**Commits** · `eb76a889c`, `03b6c7c59`, `463052801`

- tests.rs L2382 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2382`) · M56714, M56715, M56716, M56717

<a id="pcodecs82-pc82_56718"></a>
## Pc82 56718

Round positive width to first supported DirectWriter size and give zero one bit.

Bounded table scan. Negative input outside writer contract.

**Compared paths** · term_vectors.rs:86–100 vs Lucene90CompressingTermVectorsReader.java:444–446

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L86 (`crates/lucene-codecs/src/term_vectors.rs#L86`) · M56718

<a id="pcodecs82-pc82_56719"></a>
## Pc82 56719

Peek codec name, validate headers, load monotonic metadata, cross-check sentinel, counts, dirty ratios and data extent. Verify metadata footer, retrieve other footer checksums.

Java retains packing version. Rust discards it and derives maxDoc from metadata.

**Compared paths** · term_vectors.rs:192–361 vs Lucene90CompressingTermVectorsReader.java:131–236

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L192 (`crates/lucene-codecs/src/term_vectors.rs#L192`) · M56719

<a id="pcodecs82-pc82_56720"></a>
## Pc82 56720

Rebind slices, clone shared metadata and return cached count, format and compression.

Avoid index reload. Assumes identical backing content.

**Compared paths** · term_vectors.rs:371–405 vs Lucene90CompressingTermVectorsReader.java:109–130

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L371 (`crates/lucene-codecs/src/term_vectors.rs#L371`) · M56720, M56721, M56722, M56723

<a id="pcodecs82-pc82_56724"></a>
## Pc82 56724

Borrow monotonic regions with checked bounds.

Out-of-range offsets fail on use. No byte copy.

**Compared paths** · term_vectors.rs:407–420 vs FieldsIndexReader.java:50–89

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L407 (`crates/lucene-codecs/src/term_vectors.rs#L407`) · M56724, M56725

<a id="pcodecs82-pc82_56726"></a>
## Pc82 56726

Expose chunk statistics and backing data directly for merge.

Constant-time accessors. Data borrowed for reader lifetime.

**Compared paths** · term_vectors.rs:425–454 vs Lucene90CompressingTermVectorsReader.java:245–310

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L425 (`crates/lucene-codecs/src/term_vectors.rs#L425`) · M56726, M56727, M56728, M56729, M56730, M56731

<a id="pcodecs82-pc82_56732"></a>
## Pc82 56732

Verify data bytes through max pointer.

Java also checks index. Segment-level Rust verification separately covers index.

**Compared paths** · term_vectors.rs:468–471 vs Lucene90CompressingTermVectorsReader.java:1358–1362

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L468 (`crates/lucene-codecs/src/term_vectors.rs#L468`) · M56732

<a id="pcodecs82-pc82_56733"></a>
## Pc82 56733

Binary floor lookup resolves base and pointer. Document accessor requests a full decoded chunk then extracts one ID.

No same-chunk cache in direct accessor.

**Compared paths** · term_vectors.rs:476–507 vs Lucene90CompressingTermVectorsReader.java:367–414

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L476 (`crates/lucene-codecs/src/term_vectors.rs#L476`) · M56733, M56734

<a id="pcodecs82-pc82_56735"></a>
## Pc82 56735

Check extent and cumulative field counts, unpack distinct numbers, field slots and flag selector, prefix and suffix runs, frequency-minus-one and occurrence arrays. Compute per-field starts and decompress all interleaved suffix and payload bytes. Java skips unrelated occurrence ranges and requests document slice.

Cursor can amortize work over dense visits. Mixed empty documents and isolated reads pay for neighbors. Direct-array slices copied, term-count vector redundant.

**Compared paths** · term_vectors.rs:511–995 vs Lucene90CompressingTermVectorsReader.java:367–830

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L511 (`crates/lucene-codecs/src/term_vectors.rs#L511`) · M56735

<a id="pcodecs82-pc82_56736"></a>
## Pc82 56736

Use checked i64 accumulation for frequencies, lengths and per-flag totals.

Allows zero frequency from minus-one encoded value. Valid writers expect positive counts.

**Compared paths** · term_vectors.rs:1004–1043 vs Lucene90CompressingTermVectorsReader.java:541–572

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L1004 (`crates/lucene-codecs/src/term_vectors.rs#L1004`) · M56736, M56737, M56738

<a id="pcodecs82-pc82_56739"></a>
## Pc82 56739

Half-open membership and cumulative offsets select field interval. Empty docs return None. Build each requested field.

Bounds rely on prior checked chunk end. Owned output costs scale with all fields.

**Compared paths** · term_vectors.rs:1091–1147 vs Lucene90CompressingTermVectorsReader.java:367–415

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L1091 (`crates/lucene-codecs/src/term_vectors.rs#L1091`) · M56739, M56740, M56741, M56742

<a id="pcodecs82-pc82_56743"></a>
## Pc82 56743

Scan document field numbers and pass only selected ranges and predictor to reconstruction.

Avoids unrelated term construction after shared full decode. Linear field search.

**Compared paths** · term_vectors.rs:1156–1214 vs Lucene90CompressingTermVectorsReader.java:907–949

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L1156 (`crates/lucene-codecs/src/term_vectors.rs#L1156`) · M56743, M56744

<a id="pcodecs82-pc82_56745"></a>
## Pc82 56745

Keep one decoded chunk for document or field lookup. Replace on interval miss and drop on reset.

Hits keyed by document range only. Java block state belongs to one reader.

**Compared paths** · term_vectors.rs:1227–1264 vs Lucene90CompressingTermVectorsReader.java:367–390

**Commits** · `7a99dbaf7`, `eb76a889c`, `fbe0f2264`, `17879c70d`, `463052801`

- term_vectors.rs L1227 (`crates/lucene-codecs/src/term_vectors.rs#L1227`) · M56745, M56746, M56747, M56748

<a id="pcodecs82-pc82_56749"></a>
## Pc82 56749

Compare zipped bytes through first difference.

Linear in common prefix. Borrow previous term instead of copying it.

**Compared paths** · term_vectors.rs:1315–1317 vs Lucene90CompressingTermVectorsWriter.java:351–370

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1315 (`crates/lucene-codecs/src/term_vectors.rs#L1315`) · M56749

<a id="pcodecs82-pc82_56750"></a>
## Pc82 56750

Default, geometry and named compression constructors validate settings, write header and seed monotonic index vectors.

In-memory buffers scale with segment data and chunk count.

**Compared paths** · term_vectors.rs:1377–1462 vs Lucene90CompressingTermVectorsWriter.java:230–308

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1377 (`crates/lucene-codecs/src/term_vectors.rs#L1377`) · M56750, M56751, M56752, M56753

<a id="pcodecs82-pc82_56754"></a>
## Pc82 56754

Expose size, count, name and shift. Match data name and size and require dirty docs above one full chunk AND dirty chunks above one percent to disallow copy.

Field mapping and deletions checked by caller. No packed-version predicate.

**Compared paths** · term_vectors.rs:1466–1511 vs Lucene90CompressingTermVectorsWriter.java:951–972

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1466 (`crates/lucene-codecs/src/term_vectors.rs#L1466`) · M56754, M56755, M56756, M56757, M56758, M56759

<a id="pcodecs82-pc82_56760"></a>
## Pc82 56760

Validate field shapes, prefix-code terms against borrowed predecessor, copy occurrence arrays, append payloads after all suffixes, flush on accumulated bytes or doc count.

Avoid last-term copy but retain arrays per field. Occurrence counts do not trigger independent flush.

**Compared paths** · term_vectors.rs:1513–1622 vs Lucene90CompressingTermVectorsWriter.java:321–385

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1513 (`crates/lucene-codecs/src/term_vectors.rs#L1513`) · M56760, M56761

<a id="pcodecs82-pc82_56762"></a>
## Pc82 56762

Rebase chunk, mark forced tail dirty, serialize streams and compress payload when fields exist. Clear pending state and record cumulative endpoints.

Same framing. Retains output Vec rather than streaming to directory.

**Compared paths** · term_vectors.rs:1627–1682 vs Lucene90CompressingTermVectorsWriter.java:386–437

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1627 (`crates/lucene-codecs/src/term_vectors.rs#L1627`) · M56762, M56763

<a id="pcodecs82-pc82_56764"></a>
## Pc82 56764

Validate eligibility and range. Decode partial endpoints via cursor, flush buffered docs before rebasing complete chunks and copying compressed bodies. Carry dirty counts.

Leading partial range repeats index lookup. Bounds failures can follow writer mutations. Caller must discard failed output.

**Compared paths** · term_vectors.rs:1716–1863 vs Lucene90CompressingTermVectorsWriter.java:811–898

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1716 (`crates/lucene-codecs/src/term_vectors.rs#L1716`) · M56764, M56765

<a id="pcodecs82-pc82_56766"></a>
## Pc82 56766

Flush tail, finalize data and packed index streams with sentinel, metadata version two, counts and checksums.

All three result buffers coexist with monotonic encoding intermediates.

**Compared paths** · term_vectors.rs:1867–1924 vs Lucene90CompressingTermVectorsWriter.java:720–735

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1867 (`crates/lucene-codecs/src/term_vectors.rs#L1867`) · M56766

<a id="pcodecs82-pc82_56767"></a>
## Pc82 56767

Assert optional occurrence lists agree with flags and frequency.

No explicit positive frequency check on terms lacking occurrences. Java startTerm asserts it.

**Compared paths** · term_vectors.rs:1927–1962 vs Lucene90CompressingTermVectorsWriter.java:338–380

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1927 (`crates/lucene-codecs/src/term_vectors.rs#L1927`) · M56767

<a id="pcodecs82-pc82_56768"></a>
## Pc82 56768

Single field count as VInt else packed counts. Sort and deduplicate all field numbers, pack with minimum one bit and extended count above seven.

Java hashes before sorting. Rust temporary storage scales with field instances.

**Compared paths** · term_vectors.rs:1965–2019 vs Lucene90CompressingTermVectorsWriter.java:439–484

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L1965 (`crates/lucene-codecs/src/term_vectors.rs#L1965`) · M56768, M56769

<a id="pcodecs82-pc82_56770"></a>
## Pc82 56770

Binary search sorted table per field then write length-prefixed packed offsets with reader padding.

Scratch includes intermediate i64 ordinals as well as packed bytes.

**Compared paths** · term_vectors.rs:2023–2053 vs Lucene90CompressingTermVectorsWriter.java:486–501

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L2023 (`crates/lucene-codecs/src/term_vectors.rs#L2023`) · M56770, M56771, M56772

<a id="pcodecs82-pc82_56773"></a>
## Pc82 56773

Choose per-number flags when consistent else per-instance. Size direct term counts by maximum.

Repeated binary searches and temporary vectors. Selector preserves heterogeneous flags.

**Compared paths** · term_vectors.rs:2059–2101 vs Lucene90CompressingTermVectorsWriter.java:503–570

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L2059 (`crates/lucene-codecs/src/term_vectors.rs#L2059`) · M56773, M56774

<a id="pcodecs82-pc82_56775"></a>
## Pc82 56775

Emit prefix and suffix lengths, frequencies minus one and position differences reset by term.

Full i64 staging per stream versus incremental block encoding. High term frequencies can dominate chunk memory.

**Compared paths** · term_vectors.rs:2104–2169 vs Lucene90CompressingTermVectorsWriter.java:572–624

**Commits** · `1dd4f1117`, `8ce2a61de`, `eb76a889c`, `fbe0f2264`, `56efe64f5`, `463052801`

- term_vectors.rs L2104 (`crates/lucene-codecs/src/term_vectors.rs#L2104`) · M56775, M56776, M56777

