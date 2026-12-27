# SimpleText stored fields, term vectors and postings fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs74-pc74_56062"></a>
## Pc74 56062

Trim ASCII controls, handle signed specials and decimal suffixes then parse at target precision. Borrow ordinary tokens.

Linear validation then conversion. Explicitly excludes Java hexadecimal floating input.

**Compared paths** · simpletext/stored_fields_reader.rs:173–223 vs SimpleTextStoredFieldsReader.java:183–190

**Commits** · `722d95992`, `ac04e49f8`

- stored_fields_reader.rs L173 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L173`) · M56062, M56063, M56064

<a id="pcodecs74-pc74_56065"></a>
## Pc74 56065

Build mixed and empty documents, strip or restore footer and verify Arc sharing across metadata rebinding like a shared clone index.

Empty data errors on lookup. Does not establish all mismatched files are detected.

**Compared paths** · simpletext/stored_fields_reader.rs:232–276 vs SimpleTextStoredFieldsReader.java:103–118

**Commits** · `722d95992`, `ac04e49f8`

- stored_fields_reader.rs L232 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L232`) · M56065, M56066, M56067, M56068

<a id="pcodecs74-pc74_56069"></a>
## Pc74 56069

Check six decoded types, negative and past-end IDs, selective visitor and immediate Stop.

Stop smoke check lacks callback counter but the visitor exercises early exit.

**Compared paths** · simpletext/stored_fields_reader.rs:279–309 vs SimpleTextStoredFieldsReader.java:119–191

**Commits** · `722d95992`, `ac04e49f8`

- stored_fields_reader.rs L279 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L279`) · M56069, M56070

<a id="pcodecs74-pc74_56071"></a>
## Pc74 56071

Exercise count mismatch, truncated file, resealed label and numeric faults, skipped value prefix and decimal grammar.

Hexadecimal rejection deliberately pins a narrower language than Java.

**Compared paths** · simpletext/stored_fields_reader.rs:312–372 vs SimpleTextStoredFieldsReader.java:103–191

**Commits** · `722d95992`, `ac04e49f8`

- stored_fields_reader.rs L312 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L312`) · M56071, M56072, M56073

<a id="pcodecs74-pc74_56074"></a>
## Pc74 56074

Derive .fld name, initialize byte buffer and write numbered markers. Saturating increment differs only outside segment limits.

Java directory output can stream bytes.

**Compared paths** · simpletext/stored_fields_writer.rs:54–81 vs SimpleTextStoredFieldsWriter.java:59–82

**Commits** · `722d95992`, `d3957da31`

- stored_fields_writer.rs L54 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L54`) · M56074, M56075, M56076

<a id="pcodecs74-pc74_56077"></a>
## Pc74 56077

Combine six overloads into one enum dispatch. Shared and owned text borrow UTF-8, binary borrows raw bytes and numbers allocate formatted strings.

Escaping still copies payload into output. Shared input avoids an intermediate string copy.

**Compared paths** · simpletext/stored_fields_writer.rs:85–100 vs SimpleTextStoredFieldsWriter.java:84–170

**Commits** · `722d95992`, `d3957da31`

- stored_fields_writer.rs L85 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L85`) · M56077

<a id="pcodecs74-pc74_56078"></a>
## Pc74 56078

Resolve field names per document, reject unknown numbers or inconsistent counts, seal with END and checksum and move Vec to caller.

Output and input documents coexist through write. Per-file count conversion occurs after traversal.

**Compared paths** · simpletext/stored_fields_writer.rs:108–147 vs SimpleTextStoredFieldsWriter.java:172–188

**Commits** · `722d95992`, `d3957da31`

- stored_fields_writer.rs L108 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L108`) · M56078, M56079

<a id="pcodecs74-pc74_56080"></a>
## Pc74 56080

Assert literal escaped field and value lines, subnormal double, empty document and count failure.

Lossy conversion of invalid binary bytes to replacement characters weakens the byte-level assertion.

**Compared paths** · simpletext/stored_fields_writer.rs:154–221 vs SimpleTextStoredFieldsWriter.java:84–188

**Commits** · `722d95992`, `d3957da31`

- stored_fields_writer.rs L154 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L154`) · M56080, M56081, M56082

<a id="pcodecs74-pc74_56083"></a>
## Pc74 56083

Construct reversed field names, position and offset variants and an empty doc. Check shared offset rebinding, bounds and sorted output.

ASCII names cannot discriminate UTF-16 and scalar ordering.

**Compared paths** · simpletext/term_vectors_reader/tests.rs:9–82 vs SimpleTextTermVectorsReader.java:94–146

**Commits** · `e4c7ec1f6`, `ac04e49f8`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/simpletext/term_vectors_reader/tests.rs#L9`) · M56083, M56084, M56085, M56086, M56087

<a id="pcodecs74-pc74_56088"></a>
## Pc74 56088

Exercise frequency flags, ceiling boundaries, offsets without positions, empty payloads and overread.

Small fixtures test cursor semantics only.

**Compared paths** · simpletext/term_vectors_reader/tests.rs:85–135 vs SimpleTextTermVectorsReader.java:352–418

**Commits** · `e4c7ec1f6`, `ac04e49f8`, `03b6c7c59`

- tests.rs L85 (`crates/lucene-codecs/src/simpletext/term_vectors_reader/tests.rs#L85`) · M56088

<a id="pcodecs74-pc74_56089"></a>
## Pc74 56089

Separate open failures from deferred count and frequency errors. Verify duplicate last-write semantics, unknown field refusal and short positions.

Short payload lists and absent required vectors are outside these checks.

**Compared paths** · simpletext/term_vectors_reader/tests.rs:138–233 vs SimpleTextTermVectorsReader.java:94–209

**Commits** · `e4c7ec1f6`, `ac04e49f8`, `03b6c7c59`

- tests.rs L138 (`crates/lucene-codecs/src/simpletext/term_vectors_reader/tests.rs#L138`) · M56089, M56090, M56091

<a id="pcodecs74-pc74_56092"></a>
## Pc74 56092

Compare field names by UTF-16 units matching TreeMap string order.

No temporary encoded arrays. Repeated comparisons re-encode prefixes.

**Compared paths** · simpletext/term_vectors_reader.rs:44–46 vs SimpleTextTermVectorsReader.java:110–140

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L44 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L44`) · M56092

<a id="pcodecs74-pc74_56093"></a>
## Pc74 56093

Scan to END, verify count and footer, share offset array across new byte bindings.

Grows Vec with observed markers before Arc conversion. Java allocates from maxDoc.

**Compared paths** · simpletext/term_vectors_reader.rs:55–98 vs SimpleTextTermVectorsReader.java:64–108

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L55 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L55`) · M56093, M56094, M56095

<a id="pcodecs74-pc74_56096"></a>
## Pc74 56096

Parse each document eagerly then stable sort fields and terms, reverse and deduplicate to keep last map assignment.

Contiguous iteration and adaptive ordering may help sorted input. Duplicates remain allocated until sort.

**Compared paths** · simpletext/term_vectors_reader.rs:106–171 vs SimpleTextTermVectorsReader.java:110–209

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L106 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L106`) · M56096, M56097

<a id="pcodecs74-pc74_56098"></a>
## Pc74 56098

Append only requested occurrence arrays and payload bytes while parsing. Reject negative frequency when arrays needed.

Java allocates exact arrays upfront. Rust growth trades capacity and reallocations for bounded initial allocation.

**Compared paths** · simpletext/term_vectors_reader.rs:175–226 vs SimpleTextTermVectorsReader.java:156–206

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L175 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L175`) · M56098

<a id="pcodecs74-pc74_56099"></a>
## Pc74 56099

Borrow sorted terms, lower-bound ceiling via partition point and consume first candidate. Doc frequency one, total from current term.

Logarithmic random positioning, constant forward steps. No valid current term contract at end.

**Compared paths** · simpletext/term_vectors_reader.rs:239–285 vs SimpleTextTermVectorsReader.java:352–395

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L239 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L239`) · M56099, M56100, M56101, M56102, M56103, M56104

<a id="pcodecs74-pc74_56105"></a>
## Pc74 56105

Use borrowed positional enum when positions requested and positions or offsets exist. Otherwise return docs with requested frequency or one.

Avoids Java per-call object construction at source level. JIT allocation elimination unknown.

**Compared paths** · simpletext/term_vectors_reader.rs:291–309 vs SimpleTextTermVectorsReader.java:397–418

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L291 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L291`) · M56105

<a id="pcodecs74-pc74_56106"></a>
## Pc74 56106

Shared doc cursor emits zero then exhausted. Slow advance needs at most two transitions. Derive frequency from available arrays.

Constant work under forward iterator contract.

**Compared paths** · simpletext/term_vectors_reader.rs:335–379 vs SimpleTextTermVectorsReader.java:432–533

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L335 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L335`) · M56106, M56107, M56108, M56109, M56110

<a id="pcodecs74-pc74_56111"></a>
## Pc74 56111

Track last occurrence even for offsets-only. Return minus one for absent positions or offsets, None for empty payload and cost one.

Overread produces runtime error where Java asserts. Valid occurrence access constant time.

**Compared paths** · simpletext/term_vectors_reader.rs:382–447 vs SimpleTextTermVectorsReader.java:539–576

**Commits** · `e4c7ec1f6`, `ac04e49f8`

- term_vectors_reader.rs L382 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L382`) · M56111, M56112, M56113, M56114, M56115, M56116

<a id="pcodecs74-pc74_56117"></a>
## Pc74 56117

Create .tvc byte buffer, escape lines and number documents with field counts.

Output stays resident until finish.

**Compared paths** · simpletext/term_vectors_writer.rs:67–98 vs SimpleTextTermVectorsWriter.java:64–91

**Commits** · `e4c7ec1f6`

- term_vectors_writer.rs L67 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L67`) · M56117, M56118, M56119, M56120

<a id="pcodecs74-pc74_56121"></a>
## Pc74 56121

Save field flags, write term bytes and frequency, gate payloads on positions and offsets independently.

None and empty payloads share an empty line. Java asserts nonempty for nonnull input.

**Compared paths** · simpletext/term_vectors_writer.rs:101–148 vs SimpleTextTermVectorsWriter.java:92–166

**Commits** · `e4c7ec1f6`

- term_vectors_writer.rs L101 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L101`) · M56121, M56122, M56123

<a id="pcodecs74-pc74_56124"></a>
## Pc74 56124

Walk supplied fields and occurrences in input order, resolve field numbers and check final document count before checksum.

Short provided numeric arrays fail. Omitted arrays and short payloads default to sentinels.

**Compared paths** · simpletext/term_vectors_writer.rs:155–227 vs TermVectorsWriter.java:235–330

**Commits** · `e4c7ec1f6`

- term_vectors_writer.rs L155 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L155`) · M56124, M56125

<a id="pcodecs74-pc74_56126"></a>
## Pc74 56126

Construct compatible read and write states with different field capabilities and shared segment identity.

Local setup only, no file discovery.

**Compared paths** · simpletext/tests.rs:21–50 vs SimpleTextFieldsWriter.java:71–98

**Commits** · `a907c09a4`, `03b6c7c59`

- tests.rs L21 (`crates/lucene-codecs/src/simpletext/tests.rs#L21`) · M56126, M56127, M56128

<a id="pcodecs74-pc74_56129"></a>
## Pc74 56129

Generate sparse positional terms with escaped odd-document payloads, docs-only rows and cyclic norms. Reopen mixed skip-depth fixture.

Forty-document longest posting cannot establish scaling.

**Compared paths** · simpletext/tests.rs:54–127 vs SimpleTextFieldsWriter.java:75–180

**Commits** · `a907c09a4`, `03b6c7c59`

- tests.rs L54 (`crates/lucene-codecs/src/simpletext/tests.rs#L54`) · M56129, M56130, M56131, M56132, M56133

<a id="pcodecs74-pc74_56134"></a>
## Pc74 56134

Build and reseal fixtures, replace first or all byte patterns and expose failures.

Assumes fixed checksum width and nonempty search tokens. Test-only allocations.

**Compared paths** · simpletext/tests.rs:130–171 vs SimpleTextUtil.java:72–104

**Commits** · `a907c09a4`, `03b6c7c59`

- tests.rs L130 (`crates/lucene-codecs/src/simpletext/tests.rs#L130`) · M56134, M56135, M56136, M56137, M56138

<a id="pcodecs74-pc74_56139"></a>
## Pc74 56139

Check escape symmetry, incomplete lines, footer boundaries and Java hex low-byte conversion with trailing empty suppression.

Literal shape checks include malformed spaces and missing delimiters.

**Compared paths** · simpletext/tests.rs:176–228 vs SimpleTextUtil.java:35–117

**Commits** · `a907c09a4`, `03b6c7c59`

- tests.rs L176 (`crates/lucene-codecs/src/simpletext/tests.rs#L176`) · M56139, M56140, M56141

