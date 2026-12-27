# SimpleText doc-values iterators, writers and field fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs70-pc70_55740"></a>
## Pc70 55740

Delegate position and cost to binary. Refresh only after exact hits or ordinary movement, ignoring end.

Same access preconditions. Sparse jumps inherit binary scan costs.

**Compared paths** · simpletext/doc_values_reader.rs:904–944 vs SimpleTextDocValuesReader.java:696–731

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L904 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L904`) · M55740, M55741, M55742, M55743, M55744

<a id="pcodecs70-pc70_55745"></a>
## Pc70 55745

Decode CSV, suppress trailing empty tokens and eagerly parse signed longs. Reset index and retain numeric vector capacity.

Same linear work in text length. Rust allocates temporary slices and reports exhausted reads via Result.

**Compared paths** · simpletext/doc_values_reader.rs:947–990 vs SimpleTextDocValuesReader.java:730–763

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L947 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L947`) · M55745, M55746, M55747, M55748

<a id="pcodecs70-pc70_55749"></a>
## Pc70 55749

Seek fixed ordinal rows, trim through ASCII space and skip blanks. Exact miss positions on target. Keep copied line and offset pairs instead of Java substring array.

Temporary split slices coexist with retained offsets. Sparse scans still pay padded width per visited row.

**Compared paths** · simpletext/doc_values_reader.rs:1005–1071 vs SimpleTextDocValuesReader.java:776–835

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1005 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1005`) · M55749, M55750, M55751, M55752, M55753, M55754

<a id="pcodecs70-pc70_55755"></a>
## Pc70 55755

Count offset pairs and parse one ordinal per call like Java lazy parsing.

Only valid on present documents. Miss may retain stale parts.

**Compared paths** · simpletext/doc_values_reader.rs:1078–1089 vs SimpleTextDocValuesReader.java:835–846

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1078 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1078`) · M55755, M55756

<a id="pcodecs70-pc70_55757"></a>
## Pc70 55757

Borrow dictionary bytes, binary search by term and expose a fresh cursor.

Logarithmic probes with independent scratch. Singleton wrapping considered in EX989.

**Compared paths** · simpletext/doc_values_reader.rs:1096–1118 vs SortedSetDocValues.java:55–106

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1096 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1096`) · M55757, M55758, M55759, M55760

<a id="pcodecs70-pc70_55761"></a>
## Pc70 55761

Start at minus one, copy next or exact hit, use insertion point and second lookup on ceiling miss. Preserve position on failed exact lookup.

End positions have no valid term. Reusable term storage retains longest copied key.

**Compared paths** · simpletext/doc_values_reader.rs:1134–1204 vs SortedSetDocValuesTermsEnum.java:24–80

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1134 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1134`) · M55761, M55762, M55763, M55764

<a id="pcodecs70-pc70_55765"></a>
## Pc70 55765

Ordinal seek validates before updating and keeps i64. Java casts to int before fetching. Accessors expose current state.

Potential narrowing difference requires more than signed-int ordinals. No reachable SimpleText dictionary of this size established.

**Compared paths** · simpletext/doc_values_reader.rs:1210–1226 vs SortedSetDocValuesTermsEnum.java:61–90

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1210 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1210`) · M55765, M55766, M55767

<a id="pcodecs70-pc70_55768"></a>
## Pc70 55768

Single skip level with interval extrema and count falling back to field totals. Ordinal bounds use zero and dictionary size minus one.

Constant metadata reads. Empty ordinal domain has upper bound minus one.

**Compared paths** · simpletext/doc_values_reader.rs:1239–1294 vs SimpleTextDocValuesReader.java:950–1012

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1239 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1239`) · M55768, M55769, M55770, M55771, M55772, M55773, M55774, M55775, M55776

<a id="pcodecs70-pc70_55777"></a>
## Pc70 55777

Distinguish unpositioned, valid and exhausted states. Advance through consecutive maxima below target.

Shared linear cost for one long jump, amortized over monotonic visits.

**Compared paths** · simpletext/doc_values_reader.rs:1300–1343 vs SimpleTextDocValuesReader.java:1013–1048

**Commits** · `e4c7ec1f6`

- doc_values_reader.rs L1300 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1300`) · M55777, M55778, M55779, M55780

<a id="pcodecs70-pc70_55781"></a>
## Pc70 55781

Create typed fixtures and check dispatch for all five variants plus end marker and segment suffixes.

Structural smoke coverage cannot establish value equality.

**Compared paths** · simpletext/doc_values_writer/tests.rs:5–75 vs SimpleTextDocValuesWriter.java:83–105

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L5 (`crates/lucene-codecs/src/simpletext/doc_values_writer/tests.rs#L5`) · M55781, M55782, M55783

<a id="pcodecs70-pc70_55784"></a>
## Pc70 55784

Require IllegalArgument on duplicate fields, document order, shape and range faults. Exercise indexed norms exception and empty finish.

Stronger runtime guards than Java assertions. Does not cover trailing bytes, zero counts or ordering within a document.

**Compared paths** · simpletext/doc_values_writer/tests.rs:78–193 vs SimpleTextDocValuesWriter.java:96–110

**Commits** · `e4c7ec1f6`, `03b6c7c59`

- tests.rs L78 (`crates/lucene-codecs/src/simpletext/doc_values_writer/tests.rs#L78`) · M55784, M55785

<a id="pcodecs70-pc70_55786"></a>
## Pc70 55786

Compose segment file name with optional suffix through shared naming rules.

Cost proportional to file name.

**Compared paths** · simpletext/doc_values_writer.rs:103–105 vs SimpleTextDocValuesWriter.java:83–92

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L103 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L103`) · M55786

<a id="pcodecs70-pc70_55787"></a>
## Pc70 55787

Accumulate first and last populated document, min and max across values, flush at populated count boundary and append nonempty remainder.

Shared interval list grows with populated documents divided by block size, independent of gaps.

**Compared paths** · simpletext/doc_values_writer.rs:150–203 vs SimpleTextDocValuesWriter.java:113–155

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L150 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L150`) · M55787, M55788, M55789, M55790, M55791, M55792

<a id="pcodecs70-pc70_55793"></a>
## Pc70 55793

Repeat zero pattern, own output bytes and seen names, route tagged inputs to typed writers.

Duplicate names rejected at runtime. Java writes directly to directory output.

**Compared paths** · simpletext/doc_values_writer.rs:207–253 vs SimpleTextDocValuesWriter.java:83–105

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L207 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L207`) · M55793, M55794, M55795, M55796

<a id="pcodecs70-pc70_55797"></a>
## Pc70 55797

Permit normed numeric fields, validate increasing in-range documents then use escaped line helper.

Extra linear validation over populated docs substitutes for iterator guarantees.

**Compared paths** · simpletext/doc_values_writer.rs:255–286 vs SimpleTextDocValuesWriter.java:102–113

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L255 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L255`) · M55797, M55798, M55799

<a id="pcodecs70-pc70_55800"></a>
## Pc70 55800

Record actual extrema before including absent zero for origin. Compute width and deltas in i128 where Java uses BigInteger. Emit presence and skip data.

Full signed-long span fits exactly. Avoids arbitrary precision but formats each row and retains bytes.

**Compared paths** · simpletext/doc_values_writer.rs:294–340 vs SimpleTextDocValuesWriter.java:102–232

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L294 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L294`) · M55800

<a id="pcodecs70-pc70_55801"></a>
## Pc70 55801

Precompute hex strings and maximum length. Pad every row through maxDoc, using separate presence flags for empty and absent.

Saves second conversion at cost of live strings plus full padded file.

**Compared paths** · simpletext/doc_values_writer.rs:347–392 vs SimpleTextDocValuesWriter.java:234–319

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L347 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L347`) · M55801, M55802

<a id="pcodecs70-pc70_55803"></a>
## Pc70 55803

Validate ordinals, compute intervals, write length-prefixed raw terms with space padding and ordinal plus one with zero missing.

Avoid escaping arbitrary bytes like Java. Largest term determines every dictionary row width.

**Compared paths** · simpletext/doc_values_writer.rs:399–463 vs SimpleTextDocValuesWriter.java:321–463

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L399 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L399`) · M55803, M55804

<a id="pcodecs70-pc70_55805"></a>
## Pc70 55805

Split by counts, track extrema and interval bounds then format all numeric lists into hex CSV for binary output.

Java rebuilds per-document values on demand. Rust caches whole field while emitting.

**Compared paths** · simpletext/doc_values_writer.rs:471–511 vs SimpleTextDocValuesWriter.java:464–594

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L471 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L471`) · M55805

<a id="pcodecs70-pc70_55806"></a>
## Pc70 55806

Build skip intervals and comma-separated ordinal rows, measure widest, write dictionary then pad each list.

Avoids Java regeneration but retains formatted rows simultaneously. Skew magnifies output.

**Compared paths** · simpletext/doc_values_writer.rs:517–568 vs SimpleTextDocValuesWriter.java:596–767

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L517 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L517`) · M55806

<a id="pcodecs70-pc70_55807"></a>
## Pc70 55807

Emit interval records and field metadata, append END and checksum, transfer owned byte buffer.

Empty writer returns error. Java close also manages output resource.

**Compared paths** · simpletext/doc_values_writer.rs:571–610 vs SimpleTextDocValuesWriter.java:769–820

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L571 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L571`) · M55807, M55808, M55809

<a id="pcodecs70-pc70_55810"></a>
## Pc70 55810

Split binary slices by lengths and render hex. Reject short buffers and inconsistent document cardinality.

Unused suffix is unchecked. Java receives already bounded BytesRefs.

**Compared paths** · simpletext/doc_values_writer.rs:614–633 vs SimpleTextDocValuesWriter.java:246–255

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L614 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L614`) · M55810

<a id="pcodecs70-pc70_55811"></a>
## Pc70 55811

Split nonoverlapping slices and enforce full consumption and ordinal bounds.

Ordering, uniqueness and positive counts remain caller obligations. Linear slice descriptor storage.

**Compared paths** · simpletext/doc_values_writer.rs:636–671 vs SortedSetDocValues.java:22–61

**Commits** · `e4c7ec1f6`

- doc_values_writer.rs L636 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L636`) · M55811, M55812

<a id="pcodecs70-pc70_55813"></a>
## Pc70 55813

Build sparse field numbers, escaped strings, vectors and point metadata, strip and regenerate footer for mutations, assert number order and stable serialization.

Rust self-roundtrip plus selected literal checks. No independent Java decoding here.

**Compared paths** · simpletext/field_infos/tests.rs:4–58 vs SimpleTextFieldInfosFormat.java:242–306

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L4 (`crates/lucene-codecs/src/simpletext/field_infos/tests.rs#L4`) · M55813, M55814, M55815, M55816

<a id="pcodecs70-pc70_55817"></a>
## Pc70 55817

Round-trip enum names and check case-sensitive error against Java valueOf.

Self-consistent renaming could pass paired helpers.

**Compared paths** · simpletext/field_infos/tests.rs:61–102 vs SimpleTextFieldInfosFormat.java:214–235

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L61 (`crates/lucene-codecs/src/simpletext/field_infos/tests.rs#L61`) · M55817

<a id="pcodecs70-pc70_55818"></a>
## Pc70 55818

Duplicate attribute key keeps last value, negative count consumes no entries like Java map loop.

Synthetic resealed bodies isolate parser behavior from checksum failures.

**Compared paths** · simpletext/field_infos/tests.rs:105–126 vs SimpleTextFieldInfosFormat.java:125–164

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L105 (`crates/lucene-codecs/src/simpletext/field_infos/tests.rs#L105`) · M55818

<a id="pcodecs70-pc70_55819"></a>
## Pc70 55819

Reseal mutations to counts, enums, dimensions, labels and identity, plus independent truncation and bit damage.

Generic failure assertions do not distinguish exact parser stage or exception class.

**Compared paths** · simpletext/field_infos/tests.rs:129–172 vs SimpleTextFieldInfosFormat.java:80–210

**Commits** · `722d95992`, `03b6c7c59`

- tests.rs L129 (`crates/lucene-codecs/src/simpletext/field_infos/tests.rs#L129`) · M55819

