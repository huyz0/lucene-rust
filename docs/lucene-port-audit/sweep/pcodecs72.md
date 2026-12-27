# SimpleText postings output, vector search and live documents

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs72-pc72_postings_state"></a>
## Pc72 postings state

Initialize empty output and impact state, size skip writer from maxDoc and record the file pointer as the byte length. Escape both parts of a line before terminating it.

Java obtains a directory output and cursor position directly.

**Compared paths** · simpletext/fields_writer.rs:87–106 ↔ SimpleTextFieldsWriter.java:60–68,228–238 and SimpleTextUtil.java:35–51

**Commits** · `a907c09a4`

- fields_writer.rs L87 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L87`) · M55900, M55901, M55902

<a id="pcodecs72-pc72_postings_rows"></a>
## Pc72 postings rows

Resolve options, payload flag and norms per field. Delay both headers until the first live posting in the supplied lists, emit counts and positional details, accumulate impact pairs and buffer each block boundary before emitting skips. Payload lengths advance an occurrence cursor and a separate byte cursor.

Rust checks required position and offset lengths and payload ranges while Java pulls each occurrence through PostingsEnum. Supplying valid sorted streams is the caller's job.

**Compared paths** · simpletext/fields_writer.rs:115–263 ↔ SimpleTextFieldsWriter.java:75–226,254–263

**Commits** · `a907c09a4`

- fields_writer.rs L115 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L115`) · M55903

<a id="pcodecs72-pc72_postings_close"></a>
## Pc72 postings close

Append the END line and a decimal checksum and transfer the complete file to the caller.

The consuming close cannot be called twice.

**Compared paths** · simpletext/fields_writer.rs:266–271 ↔ SimpleTextFieldsWriter.java:240–251

**Commits** · `a907c09a4`

- fields_writer.rs L266 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L266`) · M55904

<a id="pcodecs72-pc72_vector_fixtures"></a>
## Pc72 vector fixtures

Create metadata for float, byte, nonvector and missing fields. Serialize sparse document IDs with duplicate float vectors and a signed byte, then support replacing a line and rebuilding the fixed length footer.

Locally generated inputs isolate structural checks from checksum failures.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:8–58 ↔ SimpleTextKnnVectorsWriter.java:77–139 and SimpleTextUtil.java:72–102

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L8`) · M55905, M55906, M55907, M55908

<a id="pcodecs72-pc72_vector_read_fixture"></a>
## Pc72 vector read fixture

Check row bounds, ordinal mapping, cursor states, advance, first score and byte decoding. Check absent versus nonvector fields, off-heap reporting and empty scorer behavior.

This test decodes the byte field through both accessors. Only a float scorer is advanced here.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:61–111 ↔ SimpleTextKnnVectorsReader.java:118–181,281–298,325–387,423–490

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L61 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L61`) · M55909

<a id="pcodecs72-pc72_vector_scan_fixture"></a>
## Pc72 vector scan fixture

Check exhaustive visits, tied hits, masked subset scores, first accepted hit at visit limit one and a one-row byte result. Exercise missing metadata, target dimension and out-of-bounds mask handling.

Assertions include exact float scores but only the result length for the byte search.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:114–150 ↔ SimpleTextKnnVectorsReader.java:184–242

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L114 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L114`) · M55910

<a id="pcodecs72-pc72_vector_crc_fixture"></a>
## Pc72 vector crc fixture

Exercise a checksum-only data file, a changed line and a damaged empty footer with the same nonempty metadata.

Checks the data checksum independently of whether its contents satisfy the declared slices.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:153–167 ↔ SimpleTextKnnVectorsReader.java:245–278

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L153 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L153`) · M55911

<a id="pcodecs72-pc72_vector_damage_fixture"></a>
## Pc72 vector damage fixture

Modify header fields, document lines, dimensions, byte ranges and numeric syntax. Probe trailing comma treatment and the signed byte conversion through float parsing.

Some edits are rejected by Rust where Java relies on assertions. The accepted replacement prefix exercises the unchecked bracket convention.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:170–243 ↔ SimpleTextKnnVectorsReader.java:83–106,136–147,169–180,395–405,498–508

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L170 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L170`) · M55912, M55913

<a id="pcodecs72-pc72_vector_limits_fixture"></a>
## Pc72 vector limits fixture

Build cosine fields of both encodings. Check nonfinite float input, overflow in a finite dot product, zero cosine rows and targets, and a positive collinear comparison.

These checks operate on the reader search entry, separate from direct scorer calls.

**Compared paths** · simpletext/knn_vectors_reader/tests.rs:246–319 ↔ SimpleTextKnnVectorsReader.java:184–242 and VectorUtil.java:63–98

**Commits** · `b8122d02d`, `03b6c7c59`

- tests.rs L246 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L246`) · M55914, M55915, M55916

<a id="pcodecs72-pc72_vector_entry"></a>
## Pc72 vector entry

Use the number of ordinal mappings for size, convert offset and length to platform indices, check their sum and decode the selected slice.

Decoded rows own their storage while the document map is borrowed.

**Compared paths** · simpletext/knn_vectors_reader.rs:60–74,394–406 ↔ SimpleTextKnnVectorsReader.java:145–147,178–180,305–314

**Commits** · `b8122d02d`, `ac04e49f8`

- knn_vectors_reader.rs L60 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L60`) · M55917, M55918, M55940

<a id="pcodecs72-pc72_vector_traits"></a>
## Pc72 vector traits

Parameterize parsing, similarity dispatch and all-zero detection. Float comparison uses the native float kernel. Byte conversion parses a decimal float then takes the saturated signed integer's low byte for the signed-byte kernel.

The previously cited float parser is contextual only. Standalone zero checks are used by exhaustive search.

**Compared paths** · simpletext/knn_vectors_reader.rs:77–126 ↔ SimpleTextKnnVectorsReader.java:206–209,237–240,395–405,498–508 and VectorSimilarityFunction.java:35–97

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L85 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L85`) · M55919, M55920, M55921, M55923, M55924, M55925, M55926, M55927

<a id="pcodecs72-pc72_vector_open"></a>
## Pc72 vector open

Read typed lines until field number minus one, append document IDs per entry, retrieve similarity by field name, key entries by number and verify the metadata footer.

No data vectors are loaded during opening. Rust grows the document list as lines arrive.

**Compared paths** · simpletext/knn_vectors_reader.rs:144–203,377–379 ↔ SimpleTextKnnVectorsReader.java:69–115,516–549

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L144 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L144`) · M55928, M55938

<a id="pcodecs72-pc72_vector_lookup"></a>
## Pc72 vector lookup

Borrow one entry or move the map into a segment core. Return the stored count without decoding rows. A present field reports an empty off-heap map.

Missing entries are absent for the map and an error for count. Moving the collection is Rust-specific.

**Compared paths** · simpletext/knn_vectors_reader.rs:205–215,351–372 ↔ SimpleTextKnnVectorsReader.java:280–298,305–314

**Commits** · `b8122d02d`, `ac04e49f8`, `847767c22`

- knn_vectors_reader.rs L206 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L206`) · M55929, M55930, M55936, M55937

<a id="pcodecs72-pc72_vector_decode"></a>
## Pc72 vector decode

Both direct accessors resolve field name, distinguish absent fields and zero dimensions, look up the supplied field number, compare dimensions and parse the whole slice into the requested type.

The low-level accessors permit cross-encoding reads as in Java. The higher-level segment API filters by encoding.

**Compared paths** · simpletext/knn_vectors_reader.rs:217–272 ↔ SimpleTextKnnVectorsReader.java:118–181

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L221 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L221`) · M55931, M55932, M55933

<a id="pcodecs72-pc72_vector_integrity"></a>
## Pc72 vector integrity

Treat a footer-sized file as an empty data stream. Otherwise walk complete lines up to the expected checksum position and verify the file.

This verifies the data file's bytes, independently of the metadata.

**Compared paths** · simpletext/knn_vectors_reader.rs:337–349 ↔ SimpleTextKnnVectorsReader.java:245–278

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L342 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L342`) · M55935

<a id="pcodecs72-pc72_vector_accept"></a>
## Pc72 vector accept

Convert the document ID to a valid bit index and return its membership.

The checked adapter reports invalid positions before indexing the supplied mask.

**Compared paths** · simpletext/knn_vectors_reader.rs:381–391 ↔ SimpleTextKnnVectorsReader.java:196–204,227–235

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L383 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L383`) · M55939

<a id="pcodecs72-pc72_vector_rows"></a>
## Pc72 vector rows

Parse one line per ordinal into one flat array. Expose dimension and size from the entry and return a bounded borrowed row by checked multiplication and addition.

Java stores rows in an array of arrays. Neither lookup needs another decode of a populated view.

**Compared paths** · simpletext/knn_vectors_reader.rs:418–459 ↔ SimpleTextKnnVectorsReader.java:325–358,423–461

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L419 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L419`) · M55941, M55942, M55943, M55944, M55945

<a id="pcodecs72-pc72_vector_iterator"></a>
## Pc72 vector iterator

Start at ordinal minus one. Increment until exhausted and map each ordinal to a document, treating exhaustion as sticky. Advance scans until reaching the target and cost is the number of mapped documents.

Both use the sparse iterator algorithm even for dense document sequences.

**Compared paths** · simpletext/knn_vectors_reader.rs:462–467,490–542 ↔ SimpleTextKnnVectorsReader.java:360–363,463–466 and KnnVectorValues.java:196–235

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L462 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L462`) · M55946, M55948, M55949, M55950, M55951, M55952

<a id="pcodecs72-pc72_vector_scorer"></a>
## Pc72 vector scorer

Return no scorer if the field is empty. Otherwise borrow target and rows and compare at the scorer's own cursor position. Each comparison examines the row components.

Rust returns None before positioning and after exhaustion. Java constructs a shallow copy of the view and its own iterator.

**Compared paths** · simpletext/knn_vectors_reader.rs:469–479,553–569 ↔ SimpleTextKnnVectorsReader.java:365–387,468–490

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L470 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L470`) · M55947, M55953, M55954

<a id="pcodecs72-pc72_vector_parser"></a>
## Pc72 vector parser

Remove the outside bytes, decode the inner text, suppress trailing empty fields and count split components before parsing them through the element trait.

The count pass and conversion pass both traverse the line. Java creates a split string array.

**Compared paths** · simpletext/knn_vectors_reader.rs:572–601 ↔ SimpleTextKnnVectorsReader.java:395–405,498–508

**Commits** · `b8122d02d`

- knn_vectors_reader.rs L574 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L574`) · M55955

<a id="pcodecs72-pc72_vector_writer_files"></a>
## Pc72 vector writer files

Form separate vector and metadata names from segment and suffix, then initialize empty outputs.

Rust builds byte arrays for subsequent publication.

**Compared paths** · simpletext/knn_vectors_writer.rs:56–76 ↔ SimpleTextKnnVectorsWriter.java:51–74 and IndexFileNames.java:90–106

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L56 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L56`) · M55956, M55957, M55958

<a id="pcodecs72-pc72_vector_writer_rows"></a>
## Pc72 vector writer rows

Capture the output start, format each component as a Java float or signed decimal byte, join components into one bracketed row and record its document ID. Emit a field descriptor after the final row.

Both accumulate document IDs for this field. Caller provides rows in ordinal order.

**Compared paths** · simpletext/knn_vectors_writer.rs:84–135 ↔ SimpleTextKnnVectorsWriter.java:77–118

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L84 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L84`) · M55959, M55960, M55961

<a id="pcodecs72-pc72_vector_writer_meta"></a>
## Pc72 vector writer meta

Measure field byte length, serialize numbered field descriptors followed by the document map, then terminate metadata with minus one and add both checksums.

The consuming finish transfers both buffers at once.

**Compared paths** · simpletext/knn_vectors_writer.rs:137–170 ↔ SimpleTextKnnVectorsWriter.java:120–183

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L138 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L138`) · M55962, M55963, M55964

<a id="pcodecs72-pc72_vector_writer_checks"></a>
## Pc72 vector writer checks

Compare encoding before processing any row and compare the row length with the field dimension via checked signed conversion.

Java chooses the concrete writer by encoding and asserts dimension during emission.

**Compared paths** · simpletext/knn_vectors_writer.rs:172–194 ↔ SimpleTextKnnVectorsWriter.java:90–95,112–117 and BufferingKnnVectorsWriter.java:51–75

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L175 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L175`) · M55965, M55966

<a id="pcodecs72-pc72_vector_writer_fixture"></a>
## Pc72 vector writer fixture

Construct cosine fields and inspect exact decimal and signed byte rendering, escaping of a newline, offsets, lengths, file names and the empty writer's footer shape.

The test checks expected prefixes and file length rather than opening the emitted pair.

**Compared paths** · simpletext/knn_vectors_writer.rs:201–240 ↔ SimpleTextKnnVectorsWriter.java:77–139

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L201 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L201`) · M55967, M55968, M55969

<a id="pcodecs72-pc72_vector_writer_errors"></a>
## Pc72 vector writer errors

Exercise wrong first-row dimension for both element types and both accessor swaps. Finish the writer after encoding mismatches and check that no rows were emitted.

The two failures have different timing. The test does not fail partway through a populated field.

**Compared paths** · simpletext/knn_vectors_writer.rs:242–271 ↔ SimpleTextKnnVectorsWriter.java:90–95,112–117 and BufferingKnnVectorsWriter.java:51–75

**Commits** · `b8122d02d`

- knn_vectors_writer.rs L243 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L243`) · M55970, M55971

<a id="pcodecs72-pc72_live_names"></a>
## Pc72 live names

Delegate deletion-generation naming to the shared base-36 helper using the liv extension.

Generation minus one denotes absence.

**Compared paths** · simpletext/live_docs.rs:34–36 ↔ SimpleTextLiveDocsFormat.java:59–60,105–107 and IndexFileNames.java:55–75

**Commits** · `a907c09a4`, `722d95992`

- live_docs.rs L34 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L34`) · M55972

<a id="pcodecs72-pc72_live_read"></a>
## Pc72 live read

Read the declared size, bound it by caller maxDoc, initialize a fixed bitmap, set validated live IDs until END and check the footer. Duplicate IDs are idempotent.

Java uses a growable bit set. Rust segment opening separately checks the exact size and cardinality.

**Compared paths** · simpletext/live_docs.rs:45–75 ↔ SimpleTextLiveDocsFormat.java:53–96

**Commits** · `a907c09a4`, `722d95992`

- live_docs.rs L45 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L45`) · M55973

<a id="pcodecs72-pc72_live_write"></a>
## Pc72 live write

Visit the full bit range in ascending order, emit decimal lines for set IDs and append the terminator and checksum.

Rust returns a complete byte vector. Java writes through the supplied Directory.

**Compared paths** · simpletext/live_docs.rs:79–92 ↔ SimpleTextLiveDocsFormat.java:99–135

**Commits** · `a907c09a4`, `722d95992`

- live_docs.rs L79 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L79`) · M55974

<a id="pcodecs72-pc72_live_fixture"></a>
## Pc72 live fixture

Round-trip a mixed five-document mask, require deterministic text and generation names, and exercise bounds, signed syntax, missing lines, changed bytes and truncation.

Recomputed footer cases isolate parsers from checksum failure. The separate changed-byte case changes a tag.

**Compared paths** · simpletext/live_docs.rs:98–147 ↔ SimpleTextLiveDocsFormat.java:53–135 and IndexFileNames.java:55–75

**Commits** · `a907c09a4`, `722d95992`

- live_docs.rs L98 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L98`) · M55975, M55976, M55977, M55978

<a id="pcodecs72-pc72_shared_helpers"></a>
## Pc72 shared helpers

Wrap an invalid text message as storage corruption, classify frequency support including custom frequencies and positions, and require every requested feature bit to be present.

Custom frequencies share the frequency representation without implying positional support.

**Compared paths** · simpletext/mod.rs:185–200 ↔ SimpleTextUtil.java:82–101, IndexOptions.java:62–71 and PostingsEnum.java:64–68

**Commits** · `a907c09a4`, `722d95992`

- mod.rs L185 (`crates/lucene-codecs/src/simpletext/mod.rs#L185`) · M55979, M55980, M55981

