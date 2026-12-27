# SimpleText field metadata and postings dictionaries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs71-st_info_naming"></a>
## St info naming

Construct the segment filename with the optional underscore and suffix followed by the .inf or .pst extension. Both forms allocate a name proportional to the input length.

These helpers assume the caller provides a segment identifier and suffix appropriate for the directory.

**Compared paths** · simpletext/field_infos.rs:94–96, simpletext/fields_writer.rs:36–42 vs SimpleTextFieldInfosFormat.java:83–84,249–250, SimpleTextPostingsFormat.java:54–56

**Commits** · `a907c09a4`, `722d95992`

- field_infos.rs L94 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L94`) · M55820
- fields_writer.rs L36 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L36`) · M55896

<a id="pcodecs71-st_info_enum_names"></a>
## St info enum names

Exhaustive matches map the six indexing choices, six doc values kinds, two skip policies, two vector encodings and four similarities to Java enum spellings. Static slices require no formatting per call.

DOCS_AND_CUSTOM_FREQS retains its own spelling despite sharing frequency storage with DOCS_AND_FREQS.

**Compared paths** · simpletext/field_infos.rs:99–148 vs SimpleTextFieldInfosFormat.java:266–348,360–366 and IndexOptions.java:24–57

**Commits** · `a907c09a4`, `722d95992`

- field_infos.rs L99 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L99`) · M55821, M55822, M55823, M55824, M55825

<a id="pcodecs71-st_info_enum_parse"></a>
## St info enum parse

Each inverse conversion searches its fixed list of legal cases by exact name and returns an illegal argument error with the enum and bad name on a miss. The longest list has six entries.

These are case-sensitive Java valueOf equivalents. Boolean lines use separate case-insensitive rules.

**Compared paths** · simpletext/field_infos.rs:151–240 vs SimpleTextFieldInfosFormat.java:106–108,121–131,168–178,221–235

**Commits** · `a907c09a4`, `722d95992`

- field_infos.rs L151 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L151`) · M55826, M55827, M55828, M55829, M55830, M55831

<a id="pcodecs71-st_info_file_read"></a>
## St info file read

Read the count then typed lines for each field. Norm presence is inverted to omit_norms. The attribute map preserves the first key slot with last value wins. Verify the footer, check cross-field constraints and sort by field number.

The field vector grows after parsing each record. Java preallocates from the count and checks many line labels only via assertions. The shared Rust metadata consistency loop is covered by EX649.

**Compared paths** · simpletext/field_infos.rs:249–326, simpletext/util.rs:18–42 vs SimpleTextFieldInfosFormat.java:80–219, FieldInfos.java:88–185

**Commits** · `a907c09a4`, `722d95992`

- field_infos.rs L249 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L249`) · M55832

<a id="pcodecs71-st_info_file_write"></a>
## St info file write

Sort a vector of field references by number, emit each property in the same order with escaped names and string values, and append the checksum. Each record includes optional role flags and point and vector settings.

Attribute output follows the supplied entry order. Java iterates its map and sends bytes to the directory output. The Rust API returns a complete byte vector.

**Compared paths** · simpletext/field_infos.rs:330–406 vs SimpleTextFieldInfosFormat.java:241–358

**Commits** · `a907c09a4`, `722d95992`

- field_infos.rs L330 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L330`) · M55833

<a id="pcodecs71-st_postings_diagnostics"></a>
## St postings diagnostics

Display uses field counts or cached term, postings, occurrence and document totals. Debug exposes the field directory or cursor state without advancing the postings input.

The extra Rust debug representations have no contractual Java string equivalent. Directory formatting grows with the number and names of fields.

**Compared paths** · simpletext/fields_reader.rs:47–58,154–167,385–390 vs SimpleTextFieldsReader.java:740–752,838–841

**Commits** · `a907c09a4`

- fields_reader.rs L47 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L47`) · M55834, M55835, M55841, M55842, M55857

<a id="pcodecs71-st_postings_open"></a>
## St postings open

Scan the file through END using escaped lines, record starts following field labels, verify the checksum, and prepare the field cache and UTF-16 iteration order. The standalone integrity call is empty in both implementations.

The initial scan touches every line. Iteration borrows sorted names. The segment core can separately check component integrity.

**Compared paths** · simpletext/fields_reader.rs:67–89,121–140 vs SimpleTextFieldsReader.java:70–114,806–809,843–844

**Commits** · `a907c09a4`

- fields_reader.rs L67 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L67`) · M55836, M55837, M55839, M55840

<a id="pcodecs71-st_postings_lazy_field"></a>
## St postings lazy field

Look up a field start and its OnceLock, return cached terms if present, or resolve metadata, build the dictionary and return the first published value. Absent field names return None.

Publication follows construction. Java serializes access to the terms cache. The Rust error path for a field missing from metadata leaves the slot uninitialized.

**Compared paths** · simpletext/fields_reader.rs:97–114 vs SimpleTextFieldsReader.java:659–664,811–826

**Commits** · `a907c09a4`

- fields_reader.rs L97 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L97`) · M55838

<a id="pcodecs71-st_postings_dictionary"></a>
## St postings dictionary

Accumulate a byte-keyed FST whose nested pairs hold docs start and skip offsets, document frequency and total frequency. DOC contributes one occurrence, FREQ adds its excess over one, and a visited bitmap counts unique documents. Flush the last term at FIELD or END.

One scan per construction plus FST compilation and a maxDoc bitmap. Rust checks document range and statistics arithmetic before recording outputs.

**Compared paths** · simpletext/fields_reader.rs:170–300 vs SimpleTextFieldsReader.java:659–730

**Commits** · `a907c09a4`

- fields_reader.rs L170 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L170`) · M55843, M55844, M55845

<a id="pcodecs71-st_postings_term_views"></a>
## St postings term views

Return the field metadata, a new optional FST cursor, stored term and document aggregates, and option-derived capability flags. Frequency, position and offset tests use the indexing subsumption rules. Payload support reads the field flag.

No second posting scan for these values. An empty dictionary produces an iterator without an FST, corresponding to Java TermsEnum.EMPTY.

**Compared paths** · simpletext/fields_reader.rs:303–358 vs SimpleTextFieldsReader.java:754–803

**Commits** · `a907c09a4`

- fields_reader.rs L303 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L303`) · M55846, M55847, M55848, M55849, M55850, M55851, M55852, M55853, M55854, M55855

<a id="pcodecs71-st_postings_fst_cursor"></a>
## St postings fst cursor

Decode nested integer pairs and install the four values on successful exact seek, ceiling seek or next. Ceiling distinguishes equal keys, later keys and exhaustion. Current term borrows FST input bytes.

An unpositioned cursor can expose an empty slice. Callers must use the seek status to distinguish this from a legitimate empty key.

**Compared paths** · simpletext/fields_reader.rs:363–370,394–464 vs SimpleTextFieldsReader.java:116–210

**Commits** · `a907c09a4`

- fields_reader.rs L363 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L363`) · M55856, M55858, M55859, M55860, M55861, M55862

<a id="pcodecs71-st_postings_cursor_frequency"></a>
## St postings cursor frequency

Ordinal lookup and ordinal seek are unsupported. Return cached document frequency directly, and for DOCS return that frequency widened as total term frequency. Other fields expose their recorded total.

Valid after positioning the term cursor. No document iteration is needed.

**Compared paths** · simpletext/fields_reader.rs:470–494 vs SimpleTextFieldsReader.java:212–230

**Commits** · `a907c09a4`

- fields_reader.rs L470 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L470`) · M55863, M55864, M55865, M55866

<a id="pcodecs71-st_postings_factory"></a>
## St postings factory

Choose a positions cursor only when the field stores positions and the flags request them. Otherwise open a document cursor whose omit flag follows the field type. Frequencies up to one skip block select slow impacts.

Constructing postings on an empty dictionary is an error. Java optionally accepts a compatible cursor for reset.

**Compared paths** · simpletext/fields_reader.rs:503–538 vs SimpleTextFieldsReader.java:232–268

**Commits** · `a907c09a4`

- fields_reader.rs L503 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L503`) · M55867, M55868

<a id="pcodecs71-st_postings_docs_scan"></a>
## St postings docs scan

Initialize the file pointer, skip state, unit frequency, cost and unpositioned document ID. Read a complete record, parse DOC and FREQ and pass over position, offset and payload lines. Preserve the next record boundary by restoring the line start.

Work includes bytes of occurrence lines even when only document IDs are requested. Both implementations distinguish no first document from the end following a document.

**Compared paths** · simpletext/fields_reader.rs:559–620,688–693 vs SimpleTextFieldsReader.java:270–306,343–391,523–530

**Commits** · `a907c09a4`

- fields_reader.rs L559 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L559`) · M55869, M55870, M55874

<a id="pcodecs71-st_postings_docs_advance"></a>
## St postings docs advance

Advance shallow only beyond the cached skip endpoint. A valid skip pointer becomes a deferred seek consumed by advance_target, which then scans to the first document at or above target.

Assumes forward targets. Short lists still use the line scan. Pointer conversion can return an error in Rust.

**Compared paths** · simpletext/fields_reader.rs:623–658 vs SimpleTextFieldsReader.java:393–427

**Commits** · `a907c09a4`

- fields_reader.rs L623 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L623`) · M55871, M55872, M55873

<a id="pcodecs71-st_postings_pos_scan"></a>
## St postings pos scan

Store capability flags and next-document start independently of the position cursor. Read through the current record to discover the next boundary and save the post-frequency offset as the start for position decoding.

The document scan reads occurrence lines first even when a caller will decode them again. Unread positions do not affect the next document start.

**Compared paths** · simpletext/fields_reader.rs:698–762 vs SimpleTextFieldsReader.java:436–484,501–545

**Commits** · `a907c09a4`

- fields_reader.rs L698 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L698`) · M55875, M55876

<a id="pcodecs71-st_postings_pos_advance"></a>
## St postings pos advance

Shallow advance updates skip bounds and records a possible file seek. Full advance applies the deferred pointer to the next-document start before reading until target.

Position selection remains a separate operation. The scan after a skip is proportional to the bytes traversed.

**Compared paths** · simpletext/fields_reader.rs:765–800 vs SimpleTextFieldsReader.java:546–565,629–638

**Commits** · `a907c09a4`

- fields_reader.rs L765 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L765`) · M55877, M55878, M55879

<a id="pcodecs71-st_postings_occurrence"></a>
## St postings occurrence

Read the position and enabled offset values, peek at the next line for payload data and copy a present payload into reusable cursor storage. On a miss restore the pre-peek offset and mark the payload absent.

Rust returns an error when an expected numeric label is missing. Java checks these labels by assertions. Payload storage can grow to the largest value read.

**Compared paths** · simpletext/fields_reader.rs:803–841 vs SimpleTextFieldsReader.java:566–606

**Commits** · `a907c09a4`

- fields_reader.rs L803 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L803`) · M55880, M55881

<a id="pcodecs71-st_postings_dispatch"></a>
## St postings dispatch

Match on the active enum variant to read cost, frequency and document ID or advance the cursor. Next uses wrapping addition by one. Positions and offsets dispatch to occurrence state with minus one and no payload for a document-only cursor.

Dispatch is constant work apart from delegated reads. The payload slice is tied to the cursor lifetime.

**Compared paths** · simpletext/fields_reader.rs:859–937 vs SimpleTextFieldsReader.java:308–341,406–415,486–499,608–626

**Commits** · `a907c09a4`

- fields_reader.rs L859 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L859`) · M55882, M55883, M55884, M55885, M55886, M55887, M55888, M55889, M55890

<a id="pcodecs71-st_postings_impacts"></a>
## St postings impacts

A skip-backed impacts read first shallow-advances to the current document and borrows the skip reader's levels. The slow wrapper exposes the underlying postings but ignores shallow requests and supplies the dummy bound.

The wrapper itself does not compute a tighter bound for short postings.

**Compared paths** · simpletext/fields_reader.rs:943–1001 vs SimpleTextFieldsReader.java:417–433,628–644, SlowImpactsEnum.java:32–108

**Commits** · `a907c09a4`

- fields_reader.rs L943 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L943`) · M55891, M55892, M55893, M55894, M55895

<a id="pcodecs71-st_postings_writer_entry"></a>
## St postings writer entry

Construct a writer, feed the field list, and close to return the full postings bytes. Norm lookup indexes a supplied dense slice and defaults to one when absent or out of bounds. The argument helper wraps validation messages.

Java writes to IndexOutput and asks a numeric iterator for a norm at the requested document. The Rust helper expects caller-prepared inputs.

**Compared paths** · simpletext/fields_writer.rs:49–83 vs SimpleTextFieldsWriter.java:60–98,210–213,240–263

**Commits** · `a907c09a4`

- fields_writer.rs L49 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L49`) · M55897, M55898, M55899

