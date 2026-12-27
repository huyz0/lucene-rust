# Stored-field visitors, open and retrieval paths

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs77-pc77_fdt_mutations"></a>
## Pc77 fdt mutations

Build forty BestSpeed documents, flip selected data bits, regenerate footers, open, verify, walk the cursor and sample direct reads. The fixture asserts a floor of forty percent rejected cases.

Synthetic malformed files and a rejection threshold. Valid decompression after a changed payload is possible.

**Compared paths** · stored_fields/tests.rs:2773–2821,2852–2874 ↔ Lucene90CompressingStoredFieldsReader.java:490–559,695–725,828–831

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2852 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2852`) · M56302

<a id="pcodecs77-pc77_callback_recorder"></a>
## Pc77 callback recorder

Record requests and return stop or the requested mask decision. Text and binary callbacks log a summary, numbers log the typed result, and the optional threshold produces a deferred event with field type and length.

The deferred notification is native. Log equality checks event order and sampled contents.

**Compared paths** · stored_fields/tests.rs:2888–2935 ↔ StoredFieldVisitor.java:42–95 and Lucene90CompressingStoredFieldsReader.java:289–338,695–725

**Commits** · `50fc90b8d`, `03b6c7c59`

- tests.rs L2888 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2888`) · M56303, M56304, M56305, M56306, M56307, M56308, M56309, M56310, M56311

<a id="pcodecs77-pc77_lazy_oracle"></a>
## Pc77 lazy oracle

Compare lazy and whole-document event logs for four modes, five fixed and sixty-four generated plans. Assert complete values against the original document independently. The short length case checks a valid skipped binary and an error on synthetic serialized bytes.

Generated masks cycle over six bits for eight fields. Two Zstd modes and the threshold API are Rust additions.

**Compared paths** · stored_fields/tests.rs:2939–3103 ↔ Lucene90CompressingStoredFieldsReader.java:591–652,695–725

**Commits** · `50fc90b8d`, `03b6c7c59`

- tests.rs L2939 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2939`) · M56312, M56313

<a id="pcodecs77-pc77_oversized_equivalence"></a>
## Pc77 oversized equivalence

Generate deterministic ASCII strings alongside numeric and binary fields. Compare fdt, fdx and fdm from add_document against fully serialized insertion across three modes, mixed pending documents, large inputs and a document-count boundary. Selected cases also inspect buffer capacity.

This is a comparison of two local write paths. Compression and metadata helpers are shared.

**Compared paths** · stored_fields/tests.rs:3107–3229 ↔ Lucene90CompressingStoredFieldsWriter.java:187–198,210–274,308–334,479–488

**Commits** · `d21bc9b4c`, `03b6c7c59`

- tests.rs L3107 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3107`) · M56314, M56315, M56316

<a id="pcodecs77-pc77_shared_text_oracle"></a>
## Pc77 shared text oracle

Replace owned text with shared text, preserve the other fields, compare serialized file bytes and read back the corresponding ordinary text value.

The input ownership variant is specific to Rust. The wire tag is the ordinary string tag.

**Compared paths** · stored_fields/tests.rs:3232–3294 ↔ Lucene90CompressingStoredFieldsWriter.java:308–334 and Lucene90CompressingStoredFieldsReader.java:297–299

**Commits** · `d3957da31`, `87eb40f6e`, `03b6c7c59`

- tests.rs L3232 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3232`) · M56317, M56318, M56319

<a id="pcodecs77-pc77_streamed_read_and_spill"></a>
## Pc77 streamed read and spill

Check a large document readback and inspect output progress before finish with file-backed storage. Slice streaming and final document reconstruction are separate properties.

Progress before finish covers this sink. It does not measure process heap usage.

**Compared paths** · stored_fields/tests.rs:3297–3335 ↔ Lucene90CompressingStoredFieldsWriter.java:210–274 and Lucene90CompressingStoredFieldsReader.java:591–652

**Commits** · `d21bc9b4c`, `03b6c7c59`

- tests.rs L3297 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3297`) · M56320, M56321

<a id="pcodecs77-pc77_visitor_contract"></a>
## Pc77 visitor contract

Require a number-based decision. Provide default successful no-op callbacks for borrowed text, binary values and four numeric types. A size notice and opt-in deferred value callback allow inspection before materialization.

Java uses FieldInfo and supports reading binary values through StoredFieldDataInput. Deferral reports metadata only.

**Compared paths** · stored_fields/visitor.rs:42–94 ↔ StoredFieldVisitor.java:42–95

**Commits** · `a09566a8c`, `50fc90b8d`, `3c1e963cc`

- visitor.rs L42 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L42`) · M56322, M56323, M56324, M56325, M56326, M56327, M56328, M56329, M56330, M56331

<a id="pcodecs77-pc77_document_selection"></a>
## Pc77 document selection

Collect all fields or copy a list of selected numbers. Test membership for each occurrence, append in stored order, and expose the document by reference or by move. A miss returns No so repeated fields remain eligible.

Java's visitor selects names through a Set. Selection should not stop after the first occurrence.

**Compared paths** · stored_fields/visitor.rs:112–157 ↔ DocumentStoredFieldVisitor.java:47–59,98–112

**Commits** · `a09566a8c`, `3c1e963cc`

- visitor.rs L112 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L112`) · M56332, M56333, M56334, M56335, M56336, M56337

<a id="pcodecs77-pc77_document_values"></a>
## Pc77 document values

Copy borrowed text and bytes into owned field values, append the four primitive numeric types directly, preserving both number and kind.

Java's document also carries the field name and restores indexing attributes on stored strings.

**Compared paths** · stored_fields/visitor.rs:159–187 ↔ DocumentStoredFieldVisitor.java:62–95

**Commits** · `a09566a8c`, `3c1e963cc`

- visitor.rs L159 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L159`) · M56338, M56339, M56340, M56341, M56342, M56343

<a id="pcodecs77-pc77_page_alignment"></a>
## Pc77 page alignment

Select a page alignment hint from the segment attributes for paged Zstd storage.

Custom mode outside the two Java presets.

**Compared paths** · stored_fields.rs:76–81 ↔ Lucene90StoredFieldsFormat.java:157–185

**Commits** · `8708ab6d1`

- stored_fields.rs L76 (`crates/lucene-codecs/src/stored_fields.rs#L76`) · M56344

<a id="pcodecs77-pc77_borrow_text"></a>
## Pc77 borrow text

Expose either owned or shared text through a borrowed string and return no text for other variants. No payload copy is needed for extraction.

Ownership is independent of encoded text length.

**Compared paths** · stored_fields.rs:182–188 ↔ Lucene90CompressingStoredFieldsWriter.java:308–334

**Commits** · `d3957da31`, `87eb40f6e`

- stored_fields.rs L182 (`crates/lucene-codecs/src/stored_fields.rs#L182`) · M56345

<a id="pcodecs77-pc77_zstd_parameters"></a>
## Pc77 zstd parameters

Preserve the selected level and dictionary policy, and select the metadata name from that policy.

Zstd format extension. The Java reference supplies the general mode dispatch contract.

**Compared paths** · stored_fields.rs:237–260 ↔ Lucene90StoredFieldsFormat.java:128–155

**Commits** · `b834cd0f7`

- stored_fields.rs L237 (`crates/lucene-codecs/src/stored_fields.rs#L237`) · M56346, M56347, M56348

<a id="pcodecs77-pc77_storage_modes"></a>
## Pc77 storage modes

Resolve codec name, suffix, compression, chunk byte target, document trigger and index block shift. The native presets use LZ4 with an 81920-byte target and 1024 documents or DEFLATE with 491520 bytes and 4096 documents, both with shift ten.

Compressing formats carry explicit settings. Zstd and paged Zstd route to their own compression modes.

**Compared paths** · stored_fields.rs:265–318 ↔ Lucene90StoredFieldsFormat.java:157–185

**Commits** · `1493548fd`, `96cad4210`, `fbe0f2264`, `b834cd0f7`, `37f8609e2`

- stored_fields.rs L265 (`crates/lucene-codecs/src/stored_fields.rs#L265`) · M56349, M56350, M56351, M56352, M56353, M56354

<a id="pcodecs77-pc77_reader_open"></a>
## Pc77 reader open

Peek at the data codec, rewind and validate the header. Parse the metadata and both monotonic tables with a sentinel, check chunk count, dirty statistics, metadata footer, data and index footer shape and terminal data pointer. Keep borrowed input and share parsed metadata.

The standalone API takes segment ID and suffix. Java also receives SegmentInfo and FieldInfos. Rust guards chunk size and the file-derived document bound.

**Compared paths** · stored_fields.rs:370–590 ↔ Lucene90StoredFieldsFormat.java:128–136, Lucene90CompressingStoredFieldsReader.java:141–255 and FieldsIndexReader.java:49–90

**Commits** · `1493548fd`, `96cad4210`, `eb76a889c`, `fbe0f2264`, `b834cd0f7`, `37f8609e2`

- stored_fields.rs L370 (`crates/lucene-codecs/src/stored_fields.rs#L370`) · M56355

<a id="pcodecs77-pc77_page_dict"></a>
## Pc77 page dict

Read a variable-length dictionary size, cap it at one MiB, represent zero as absent, borrow the declared bytes and advance the input by their size.

Additional paged Zstd header only.

**Compared paths** · stored_fields.rs:594–609 ↔ Lucene90CompressingStoredFieldsReader.java:162–185

**Commits** · `37f8609e2`

- stored_fields.rs L594 (`crates/lucene-codecs/src/stored_fields.rs#L594`) · M56356

<a id="pcodecs77-pc77_reader_reuse"></a>
## Pc77 reader reuse

Rebind the validated input to the same file contents with a new lifetime, copy scalar metadata and share the tables and optional dictionary. Read-ahead is reset and an input can be attached independently.

Rebinding trusts file identity. Java clones an IndexInput over the original data.

**Compared paths** · stored_fields.rs:619–652 ↔ Lucene90CompressingStoredFieldsReader.java:115–137 and FieldsIndexReader.java:93–108

**Commits** · `50fc90b8d`, `37f8609e2`, `9d58af5b8`

- stored_fields.rs L619 (`crates/lucene-codecs/src/stored_fields.rs#L619`) · M56357, M56358

<a id="pcodecs77-pc77_index_access"></a>
## Pc77 index access

Read the document and expansion bounds, form checked byte slices for both index columns, and resolve block addresses through the direct monotonic reader.

Table metadata is shared. The checks on byte ranges occur when the regions are requested.

**Compared paths** · stored_fields.rs:654–694 ↔ FieldsIndexReader.java:84–90,120–154 and Lucene90CompressingStoredFieldsReader.java:490–505

**Commits** · `1493548fd`, `eb76a889c`, `28478bbbc`

- stored_fields.rs L654 (`crates/lucene-codecs/src/stored_fields.rs#L654`) · M56359, M56360, M56361, M56362, M56363, M56364

<a id="pcodecs77-pc77_prefetch"></a>
## Pc77 prefetch

Skip advice for unsupported inputs. Find each valid document's floor block, bound it by the next pointer or the data end and clamp the range. Merge adjacent identical ranges and advise at most the first MiB of each chunk.

Batch output preserves request order. Java checks a recent block ring per call. Store-level physical reads depend on the backend.

**Compared paths** · stored_fields.rs:704–770 ↔ Lucene90CompressingStoredFieldsReader.java:657–671 and FieldsIndexReader.java:120–143

**Commits** · `08765a319`, `9d58af5b8`, `50fc90b8d`

- stored_fields.rs L704 (`crates/lucene-codecs/src/stored_fields.rs#L704`) · M56365, M56366, M56367, M56368

<a id="pcodecs77-pc77_document_materialize"></a>
## Pc77 document materialize

Read the requested serialized bytes and field count before parsing into an owned document in stored order.

The separate visitor route can stop before later compression units are read.

**Compared paths** · stored_fields.rs:777–780,1129–1157 ↔ Lucene90CompressingStoredFieldsReader.java:673–679,695–725 and DocumentStoredFieldVisitor.java:57–99

**Commits** · `1493548fd`, `a09566a8c`

- stored_fields.rs L777 (`crates/lucene-codecs/src/stored_fields.rs#L777`) · M56369

<a id="pcodecs77-pc77_chunk_headers"></a>
## Pc77 chunk headers

Check document bounds, find the block, decode base and unsigned token and enforce a format-specific document cap. Read singleton variable integers or two pooled bulk arrays, check count and length consistency in the multi-document case, prefix sum the lengths and check expansion bounds.

Bulk processing is linear in the number of documents in the chunk. Pooling reuses array storage. Java keeps current block state across lookups.

**Compared paths** · stored_fields.rs:844–1012 ↔ Lucene90CompressingStoredFieldsReader.java:468–536,673–679

**Commits** · `1493548fd`, `eb76a889c`, `ae3533570`

- stored_fields.rs L844 (`crates/lucene-codecs/src/stored_fields.rs#L844`) · M56371, M56372

<a id="pcodecs77-pc77_decompress_slice"></a>
## Pc77 decompress slice

Allocate the requested range and decode one ordinary unit or intersect the request with successive sliced units. Verify the exact output length. Dispatch paged decompression with the optional segment dictionary and report dictionary availability.

The ordinary and paged compression backends have different skip costs. This routine returns owned plaintext.

**Compared paths** · stored_fields.rs:1020–1118 ↔ Lucene90CompressingStoredFieldsReader.java:538–559,591–652

**Commits** · `1493548fd`, `37f8609e2`, `50fc90b8d`, `ea64b3bf2`

- stored_fields.rs L1020 (`crates/lucene-codecs/src/stored_fields.rs#L1020`) · M56373, M56374, M56375

<a id="pcodecs77-pc77_serialized_and_chunk"></a>
## Pc77 serialized and chunk

Locate a document with the prefix offsets, bypass inflation for empty bytes, and return count plus serialized data. Whole-chunk access materializes all bytes alongside header metadata for reuse.

Callers choose between random access and a reusable chunk. Java distinguishes merge mode from ordinary access.

**Compared paths** · stored_fields.rs:1129–1178 ↔ Lucene90CompressingStoredFieldsReader.java:538–559,566–591,673–679

**Commits** · `1493548fd`, `411701a26`

- stored_fields.rs L1129 (`crates/lucene-codecs/src/stored_fields.rs#L1129`) · M56376, M56377

<a id="pcodecs77-pc77_chunk_statistics"></a>
## Pc77 chunk statistics

Return the resolved data codec and compression, target size and counts of total and dirty chunks without reading the payload again.

The metadata feeds merge decisions. The getters do not independently validate contents.

**Compared paths** · stored_fields.rs:1209–1235 ↔ Lucene90CompressingStoredFieldsReader.java:776–825 and Lucene90CompressingStoredFieldsWriter.java:669–698

**Commits** · `1493548fd`, `eb76a889c`, `90780484f`

- stored_fields.rs L1209 (`crates/lucene-codecs/src/stored_fields.rs#L1209`) · M56379, M56380, M56381, M56382, M56383

