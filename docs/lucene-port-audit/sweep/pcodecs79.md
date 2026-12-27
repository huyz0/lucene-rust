# Stored-field wire encoding, writer lifecycle and substring indexing

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs79-pc79_56464"></a>
## Pc79 56464

Preflight length with one temporary encoding buffer for tags and numeric values. Add variable payload lengths without copying bytes.

Linear extra traversal allows streaming selected large documents. Java buffers then slices.

**Compared paths** · stored_fields.rs:3160–3195 vs Lucene90CompressingStoredFieldsWriter.java:256–333

**Commits** · `d21bc9b4c`, `7a36b1c92`, `1493548fd`, `d3957da31`

- stored_fields.rs L3160 (`crates/lucene-codecs/src/stored_fields.rs#L3160`) · M56464

<a id="pcodecs79-pc79_56465"></a>
## Pc79 56465

Tag field number with type and write binary length, text or numeric value. Shared and owned strings serialize identically.

Normal buffering copies all bytes. Streaming selection happens upstream.

**Compared paths** · stored_fields.rs:3199–3230 vs Lucene90CompressingStoredFieldsWriter.java:276–333

**Commits** · `d21bc9b4c`, `7a36b1c92`, `1493548fd`, `d3957da31`

- stored_fields.rs L3199 (`crates/lucene-codecs/src/stored_fields.rs#L3199`) · M56465, M56466

<a id="pcodecs79-pc79_56467"></a>
## Pc79 56467

Zigzag integers, canonicalize NaNs and distinguish signed zero. Reserve FE double marker for float-exact values and FF for full negative values.

Matches mixed byte order and compact integer boundaries at 125 and 124 respectively.

**Compared paths** · stored_fields.rs:3234–3297 vs Lucene90CompressingStoredFieldsWriter.java:361–425

**Commits** · `d21bc9b4c`, `7a36b1c92`, `1493548fd`, `d3957da31`

- stored_fields.rs L3234 (`crates/lucene-codecs/src/stored_fields.rs#L3234`) · M56467, M56468, M56469

<a id="pcodecs79-pc79_56470"></a>
## Pc79 56470

Choose day, hour or second scaling when divisible then split zigzag into header and remaining bits.

Constant arithmetic matches Java including zero using day scale.

**Compared paths** · stored_fields.rs:3309–3330 vs Lucene90CompressingStoredFieldsWriter.java:446–475

**Commits** · `d21bc9b4c`, `7a36b1c92`, `1493548fd`, `d3957da31`

- stored_fields.rs L3309 (`crates/lucene-codecs/src/stored_fields.rs#L3309`) · M56470

<a id="pcodecs79-pc79_56471"></a>
## Pc79 56471

Construct literal-only LZ4 token and continuation length for handcrafted fixtures.

Test-only bypass of production compression. No live storage overhead.

**Compared paths** · stored_fields.rs:3347–3362 vs Lucene90CompressingStoredFieldsWriter.java:256–267

**Commits** · `d21bc9b4c`, `7a36b1c92`, `1493548fd`, `d3957da31`

- stored_fields.rs L3347 (`crates/lucene-codecs/src/stored_fields.rs#L3347`) · M56471

<a id="pcodecs79-pc79_56472"></a>
## Pc79 56472

Dispatch tags to visitor or skip equivalent encoding. Bound lengths against document, allow threshold deferral and validate immediate UTF-8.

Java offers streaming binary input and replacement decoding for strings. Rust can borrow contiguous values.

**Compared paths** · stored_fields.rs:3373–3456 vs Lucene90CompressingStoredFieldsReader.java:289–340

**Commits** · `1493548fd`, `50fc90b8d`, `e9eaa96de`

- stored_fields.rs L3373 (`crates/lucene-codecs/src/stored_fields.rs#L3373`) · M56472, M56473, M56474

<a id="pcodecs79-pc79_56475"></a>
## Pc79 56475

Decode zigzag via unsigned shift, expand compact signed floats and doubles, join long continuation then multiply by scale with wrapping.

Constant per primitive and equivalent Java bit layout.

**Compared paths** · stored_fields.rs:3461–3533 vs Lucene90CompressingStoredFieldsReader.java:345–423

**Commits** · `1493548fd`, `50fc90b8d`, `e9eaa96de`

- stored_fields.rs L3461 (`crates/lucene-codecs/src/stored_fields.rs#L3461`) · M56475, M56476, M56477, M56478

<a id="pcodecs79-pc79_56479"></a>
## Pc79 56479

Allocate fresh or append to retained output, fill constant or dispatch fixed widths. Reject negative constant before resizing.

Java fills directly from VInt. Only noncanonical negative counts differ.

**Compared paths** · stored_fields.rs:3543–3578 vs StoredFieldsInts.java:118–136

**Commits** · `1493548fd`, `50fc90b8d`, `e9eaa96de`

- stored_fields.rs L3543 (`crates/lucene-codecs/src/stored_fields.rs#L3543`) · M56479, M56480

<a id="pcodecs79-pc79_56481"></a>
## Pc79 56481

Read complete 128-value blocks into 64-word local scratch and emit lanes sequentially. Java expands words in destination with strided stores.

512-byte logical scratch. Throughput depends on complete blocks and compiler.

**Compared paths** · stored_fields.rs:3593–3625 vs StoredFieldsInts.java:138–195

**Commits** · `1493548fd`, `50fc90b8d`, `e9eaa96de`

- stored_fields.rs L3593 (`crates/lucene-codecs/src/stored_fields.rs#L3593`) · M56481

<a id="pcodecs79-pc79_56482"></a>
## Pc79 56482

Locate first invalid empty-length/count pair on error. Scalar tails widen all widths unsigned.

Exceptional second pass. Signed Java 32-bit exception discussed in W0281-06.

**Compared paths** · stored_fields.rs:3631–3654 vs Lucene90CompressingStoredFieldsReader.java:511–534

**Commits** · `1493548fd`, `50fc90b8d`, `e9eaa96de`

- stored_fields.rs L3631 (`crates/lucene-codecs/src/stored_fields.rs#L3631`) · M56482, M56483

<a id="pcodecs79-pc79_56484"></a>
## Pc79 56484

Mock factory and event sink check state, ordinary and data-input dispatch, lifecycle and injected errors.

No real file output. Stream content assertion uses three bytes.

**Compared paths** · stored_fields_writer/tests.rs:9–92 vs StoredFieldsWriter.java:56–101

**Commits** · `fe6e4cb6d`

- tests.rs L9 (`crates/lucene-codecs/src/stored_fields_writer/tests.rs#L9`) · M56484, M56485, M56486, M56487, M56488, M56489, M56490, M56491, M56492

<a id="pcodecs79-pc79_56493"></a>
## Pc79 56493

Exercise ordered callbacks, success value, refusal to open and failure during close.

Checks return paths only.

**Compared paths** · stored_fields_writer/tests.rs:95–137 vs StoredFieldsWriter.java:56–101

**Commits** · `fe6e4cb6d`

- tests.rs L95 (`crates/lucene-codecs/src/stored_fields_writer/tests.rs#L95`) · M56493, M56494, M56495

<a id="pcodecs79-pc79_56496"></a>
## Pc79 56496

Convert codec failures into driver error while prioritizing traversal failures over secondary close failures.

No check for retained secondary error diagnostics.

**Compared paths** · stored_fields_writer/tests.rs:145–181 vs StoredFieldsWriter.java:56–101

**Commits** · `fe6e4cb6d`

- tests.rs L145 (`crates/lucene-codecs/src/stored_fields_writer/tests.rs#L145`) · M56496, M56497

<a id="pcodecs79-pc79_56498"></a>
## Pc79 56498

Combine typed overloads into a dynamic sink while keeping explicit input streaming. Shared factory returns operation-local borrowed writer.

Per-call dynamic dispatch. Optional wrapper, not proof of native path overhead.

**Compared paths** · stored_fields_writer.rs:32–50 vs StoredFieldsWriter.java:56–101

**Commits** · `fe6e4cb6d`

- stored_fields_writer.rs L32 (`crates/lucene-codecs/src/stored_fields_writer.rs#L32`) · M56498, M56499, M56500, M56501, M56502, M56503, M56504

<a id="pcodecs79-pc79_56505"></a>
## Pc79 56505

Open writer, run closure and close on either returned result. Original error wins. Caller owns finish.

Unwinding bypasses explicit close as documented. No general panic recovery assumed.

**Compared paths** · stored_fields_writer.rs:59–74 vs StoredFieldsFormat.java:34–37

**Commits** · `fe6e4cb6d`

- stored_fields_writer.rs L59 (`crates/lucene-codecs/src/stored_fields_writer.rs#L59`) · M56505

<a id="pcodecs79-pc79_56506"></a>
## Pc79 56506

Rust-only shared callback supplies boxed permits. Debug conceals callback. Java binary writing has no matching substring policy.

Accounting depends on requested sizes. Permits release via drop.

**Compared paths** · substring/reserve.rs:21–35 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `28f34c2c9`

- reserve.rs L21 (`crates/lucene-codecs/src/substring/reserve.rs#L21`) · M56506, M56507, M56508

<a id="pcodecs79-pc79_56509"></a>
## Pc79 56509

Thread-local override and drop guard restore nested budgets, including unwind fixture with explicit outer limit.

Scoped to same thread. Work on another worker needs propagation.

**Compared paths** · substring/reserve.rs:46–90 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `28f34c2c9`

- reserve.rs L46 (`crates/lucene-codecs/src/substring/reserve.rs#L46`) · M56509, M56510, M56511, M56512

<a id="pcodecs79-pc79_56513"></a>
## Pc79 56513

Build sparse blocks, prune via grams, collect verified hits and compare to scan over same matcher.

Checks pruning against full scan. Shared verifier cannot establish Java semantics.

**Compared paths** · substring/tests.rs:5–110 vs WildcardQuery.java:75–118

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L5 (`crates/lucene-codecs/src/substring/tests.rs#L5`) · M56513, M56514, M56515, M56516

<a id="pcodecs79-pc79_56517"></a>
## Pc79 56517

Compare short generated globs to backtracking, regex prefilter to parsed pattern and assert selected required literals.

Rust references and small corpus limit confidence on large inputs.

**Compared paths** · substring/tests.rs:115–170 vs RegexpQuery.java:176–194

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L115 (`crates/lucene-codecs/src/substring/tests.rs#L115`) · M56517, M56518

<a id="pcodecs79-pc79_56519"></a>
## Pc79 56519

Exercise explicit Kelvin, long s, accented and sharp s expectations, case lowering and boundary grams.

Different regexp and wildcard folding. Direct Kelvin wildcard check bypasses index.

**Compared paths** · substring/tests.rs:176–222 vs RegexpQuery.java:176–194

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L176 (`crates/lucene-codecs/src/substring/tests.rs#L176`) · M56519, M56520, M56521

<a id="pcodecs79-pc79_56522"></a>
## Pc79 56522

Check common bitset and sparse list across 300 blocks, candidate intersections, empty fields and invalid shift.

Rust-specific block format, no Java byte compatibility expected.

**Compared paths** · substring/tests.rs:225–290 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L225 (`crates/lucene-codecs/src/substring/tests.rs#L225`) · M56522, M56523, M56524

<a id="pcodecs79-pc79_56525"></a>
## Pc79 56525

Exercise refused and granted block requests, formula caps, one announcement window and write estimate.

No oversized block supplied, no second window and no measured allocation bound.

**Compared paths** · substring/tests.rs:293–348 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L293 (`crates/lucene-codecs/src/substring/tests.rs#L293`) · M56525, M56526, M56527, M56528

<a id="pcodecs79-pc79_56529"></a>
## Pc79 56529

Join UTF-8 values with FF and compare indexed matches to any individual value across shifts. Check empty parts and syntax-controlled at sign.

Shared matcher checks value isolation. No combined flag exhaustion.

**Compared paths** · substring/tests.rs:350–445 vs RegexpQuery.java:176–194

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`, `03b6c7c59`

- tests.rs L350 (`crates/lucene-codecs/src/substring/tests.rs#L350`) · M56529, M56530, M56531

<a id="pcodecs79-pc79_56532"></a>
## Pc79 56532

Split borrowed byte slices on FF preserving empty values. Java sorted sets use distinct ordinals.

Assumes UTF-8, excludes arbitrary binary payload containing separator.

**Compared paths** · substring.rs:97–99 vs SortedSetDocValues.java:26–55

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L97 (`crates/lucene-codecs/src/substring.rs#L97`) · M56532

<a id="pcodecs79-pc79_56533"></a>
## Pc79 56533

Cap block size by shift and per-doc maximum, estimate gram memory from capped total bytes, attach format context to errors.

Opt-in Rust extension. Estimate omits block-address count.

**Compared paths** · substring.rs:119–155 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L119 (`crates/lucene-codecs/src/substring.rs#L119`) · M56533, M56534, M56535

<a id="pcodecs79-pc79_56536"></a>
## Pc79 56536

Fold ASCII bytes and emit bounded trigrams separately for each value. Add lowered windows when dotted I or Kelvin sign occurs.

Extra keys may exceed one per input byte. Temporary symbol and key buffers grow with element and block respectively.

**Compared paths** · substring.rs:162–195 vs WildcardQuery.java:84–117

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L162 (`crates/lucene-codecs/src/substring.rs#L162`) · M56536, M56537

<a id="pcodecs79-pc79_56538"></a>
## Pc79 56538

Unpack tagged trigram lanes. Restrict optional ASCII prefilter to safe windows including boundaries.

Discarding windows may increase candidate work. Verification still required.

**Compared paths** · substring.rs:200–216 vs WildcardQuery.java:84–117

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L200 (`crates/lucene-codecs/src/substring.rs#L200`) · M56538, M56539

<a id="pcodecs79-pc79_56540"></a>
## Pc79 56540

Record first absolute block then gap minus one into variable-byte postings.

Requires ascending distinct blocks. Storage scales with block occurrences, beyond distinct key count.

**Compared paths** · substring.rs:236–244 vs Lucene90DocValuesConsumer.java:631–674

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L236 (`crates/lucene-codecs/src/substring.rs#L236`) · M56540

<a id="pcodecs79-pc79_56541"></a>
## Pc79 56541

Encode seven-bit groups, decode at most five bytes and compute bit width with leading zeros.

Internal valid deltas fit u32. Decoder does not validate unused high bits of a terminal fifth byte.

**Compared paths** · substring.rs:249–281 vs DataInput.java:127–145

**Commits** · `cd0e5770f`, `28f34c2c9`, `c20b8b64f`, `fcb579fe6`, `61e3308b4`

- substring.rs L249 (`crates/lucene-codecs/src/substring.rs#L249`) · M56541, M56542, M56543

