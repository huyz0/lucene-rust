# Reader contracts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ormod-ormod-docs"></a>
## Ormod docs

An optional index distinguishes the initial minus one sentinel from a current ID and the exhausted sentinel. Next increments once, advance partitions the sorted remaining tail in logarithmic comparisons and both reset the position cursor. Cost is the number of stored IDs.

Assumes ascending input and forward targets. These costs start after postings have been materialized.

**Compared paths** · DocIdSetIterator.java:108–184 and reader/mod.rs:254–281

**Commits** · `2066cf8ba`

- mod.rs L254 (`crates/lucene-search/src/reader/mod.rs#L254`) · M79830, M79831, M79832, M79833

<a id="ormod-ormod-occurrences"></a>
## Ormod occurrences

Read frequency by document index and track the next occurrence separately. Offsets and borrowed nonempty payload come from the previously returned occurrence. Missing positions or offsets yield minus one.

Indexed list access is constant time. Rust returns an error after overreading positions, beyond the Java valid-call contract.

**Compared paths** · PostingsEnum.java:73–100 and reader/mod.rs:245–249,285–323

**Commits** · `2066cf8ba`

- mod.rs L245 (`crates/lucene-search/src/reader/mod.rs#L245`) · M79829, M79834, M79835, M79836, M79837, M79838

<a id="ormod-ormod-impacts-forward"></a>
## Ormod impacts forward

Own one boxed posting cursor. Forward document movements, cost, frequency, positions, payload and offsets to it with no second document or occurrence index.

The delegate determines whether postings are streamed or materialized and what capabilities were requested.

**Compared paths** · SlowImpactsEnum.java:27–80 and reader/mod.rs:335–370

**Commits** · `2066cf8ba`

- mod.rs L335 (`crates/lucene-search/src/reader/mod.rs#L335`) · M79839, M79840, M79841, M79842, M79843, M79844, M79845, M79846, M79847, M79848

<a id="ormod-ormod-impacts-bound"></a>
## Ormod impacts bound

The default creates the posting cursor then wraps it in SlowImpactsEnum. Shallow movement leaves the cursor unchanged. A single level reports the end sentinel and one conservative maximum frequency with norm one.

Rust also returns the sentinel from the shallow call. Java has a void shallow call and can provide codec-specific levels.

**Compared paths** · SlowImpactsEnum.java:82–111, TermsEnum.java:172–177, SegmentTermsEnum.java:1003–1012 and reader/mod.rs:374–385,481–483

**Commits** · `2066cf8ba`

- mod.rs L374 (`crates/lucene-search/src/reader/mod.rs#L374`) · M79849, M79850, M79865

<a id="ormod-ormod-state"></a>
## Ormod state

Construct an empty marker, an i64 ordinal or a block-tree record. Tagged projections return the expected payload or None. The block record is borrowed for inspection.

The variant identifies representation only. The API still assumes state came from a compatible dictionary.

**Compared paths** · BaseTermsEnum.java:47–55, OrdTermState.java:24–37, BlockTermState.java:28–54 and reader/mod.rs:394–440

**Commits** · `d9611e379`

- mod.rs L414 (`crates/lucene-search/src/reader/mod.rs#L414`) · M79852, M79853, M79854, M79855, M79856

<a id="ormod-ormod-byte-seeks"></a>
## Ormod byte seeks

Require forward term movement, a borrowed current term and ceiling seek. Default exact lookup compares ceiling status with Found. Default state is empty and restoration seeks by bytes. The absent-term error formats unpadded hex octets separated by spaces.

Error formatting builds a string per byte before joining. Specialized cursors may avoid dictionary lookup on state restoration.

**Compared paths** · TermsEnum.java:58–119, BaseTermsEnum.java:47–74, BytesRef.java:143–156 and reader/mod.rs:389–392,446–454,498–513

**Commits** · `2066cf8ba`, `d9611e379`

- mod.rs L389 (`crates/lucene-search/src/reader/mod.rs#L389`) · M79851, M79857, M79858, M79859, M79860, M79868, M79869

<a id="ormod-ormod-term-data"></a>
## Ormod term data

The positioned term supplies document frequency, total occurrence count and a boxed postings cursor for requested features. Default ordinal read and seek explicitly return unsupported errors.

Byte addressing is independent of optional ordinal support. Rust does not take a reusable postings object at this boundary.

**Compared paths** · TermsEnum.java:89–95,119–170 and reader/mod.rs:456–460,485–495

**Commits** · `2066cf8ba`

- mod.rs L456 (`crates/lucene-search/src/reader/mod.rs#L456`) · M79861, M79862, M79863, M79866, M79867

<a id="ormod-ormod-offset-row"></a>
## Ormod offset row

Request offsets, advance once to the target, return None on a miss, otherwise reserve one pair per occurrence and read positions before capturing offsets. Rust combines the Java cursor operations in a convenience method.

The output has O(frequency) pairs. Cursor construction depends on the implementation. The binary segment override can request a specific document.

**Compared paths** · PostingsEnum.java:73–100, FieldOffsetStrategy.java:162–179 and reader/mod.rs:466–478, reader/segment.rs:1306–1327

**Commits** · `30e11744e`

- mod.rs L466 (`crates/lucene-search/src/reader/mod.rs#L466`) · M79864

<a id="ormod-ormod-terms-intersect"></a>
## Ormod terms intersect

Create the field iterator then a DFA filter. With a start key, seek to it once and exclude equality. On dead prefixes the filter requests the next live target.

Corresponds to the Java NORMAL automaton contract. Java block-tree fields also have a specialized intersection implementation.

**Compared paths** · Terms.java:48–96, FieldReader.java:164–181 and reader/mod.rs:519–534, reader/filtered_terms_enum.rs:194–242

**Commits** · `2066cf8ba`

- mod.rs L519 (`crates/lucene-search/src/reader/mod.rs#L519`) · M79870, M79871

<a id="ormod-ormod-field-statistics"></a>
## Ormod field statistics

Expose term count, total term and document frequency sums, document coverage and frequency, offset, position and payload capabilities. The binary reader uses stored field statistics and index options.

The interface permits unknown size as minus one. Field-level statistics need not exclude deletions.

**Compared paths** · Terms.java:98–136 and reader/mod.rs:537–551, reader/segment.rs:1168–1198

**Commits** · `2066cf8ba`

- mod.rs L537 (`crates/lucene-search/src/reader/mod.rs#L537`) · M79872, M79873, M79874, M79875, M79876, M79877, M79878, M79879

<a id="ormod-ormod-extrema"></a>
## Ormod extrema

Default minimum copies the first key. Default maximum advances to end, replacing the owned candidate on each step. Java tries an ordinal seek before its digit-by-digit ceiling search.

Both defaults return absence on empty input. Binary segment readers have stored extrema and override the generic methods.

**Compared paths** · Terms.java:138–215, MemoryIndex.java:1771–1779,1877–1883 and reader/mod.rs:553–565, memory/leaf.rs:218–255, reader/segment.rs:1199–1204

**Commits** · `2066cf8ba`, `17879c70d`

- mod.rs L553 (`crates/lucene-search/src/reader/mod.rs#L553`) · M79880, M79881

<a id="ormod-ormod-exact"></a>
## Ormod exact

Separate exact positioning, which reports value presence, from reading a long or borrowing binary bytes from the current row.

A false return still positions the document but does not grant value access. Decode errors can be surfaced during movement.

**Compared paths** · DocValuesIterator.java:25–33, NumericDocValues.java:30–37, BinaryDocValues.java:30–37 and reader/mod.rs:573–579,600

**Commits** · `2066cf8ba`

- mod.rs L573 (`crates/lucene-search/src/reader/mod.rs#L573`) · M79882, M79883, M79885

<a id="ormod-ormod-long-batches"></a>
## Ormod long batches

Pair input document IDs with output slots. Advance exactly for each and substitute the supplied default on misses. This follows the Java scalar default with slice lengths replacing explicit offsets.

Requires ascending nonduplicate documents and a sufficiently large destination. The Java producer can specialize dense encodings.

**Compared paths** · NumericDocValues.java:39–110, Lucene90DocValuesProducer.java:876–902,948–1005 and reader/mod.rs:585–594, reader/segment.rs:582–595

**Commits** · `eb19dcc11`, `2066cf8ba`

- mod.rs L585 (`crates/lucene-search/src/reader/mod.rs#L585`) · M79884

<a id="ormod-ormod-sorted"></a>
## Ormod sorted

A positioned ordinal and dictionary count use 32 bits. Default byte lookup binary searches ordered keys via ordinal reads and returns either the ordinal or negative insertion point minus one.

O(log U) dictionary calls. Keys returned by Rust lookup are owned. A concrete reader can override byte lookup.

**Compared paths** · SortedDocValues.java:38–90 and reader/mod.rs:606–625

**Commits** · `2066cf8ba`

- mod.rs L606 (`crates/lucene-search/src/reader/mod.rs#L606`) · M79886, M79887, M79888, M79889

<a id="ormod-ormod-sorted-numeric"></a>
## Ormod sorted numeric

Expose the positioned row count and ascending values. An optional Rust bulk accessor can consume a remaining decoded slice. Its default returns None and leaves scalar iteration available.

A missing bulk slice indicates lack of that optimization. Presence is determined at document positioning.

**Compared paths** · SortedNumericDocValues.java:25–38 and reader/mod.rs:631–641

**Commits** · `2066cf8ba`, `0c4506da7`

- mod.rs L631 (`crates/lucene-search/src/reader/mod.rs#L631`) · M79890, M79891, M79892

<a id="ormod-ormod-sorted-set"></a>
## Ormod sorted set

Read a per-document count and successive ordinals. A Rust bulk hook defaults to None. Dictionary count and ordinal use 64 bits. Default lookup binary searches using owned keys and returns signed insertion status on a miss.

O(log U) lookups for the default. A bulk slice, when provided, consumes the remaining ordinals without changing the dictionary.

**Compared paths** · SortedSetDocValues.java:36–96 and reader/mod.rs:647–677

**Commits** · `2066cf8ba`, `01ce80dd9`, `8b86fcb6f`

- mod.rs L647 (`crates/lucene-search/src/reader/mod.rs#L647`) · M79893, M79894, M79895, M79896, M79897, M79898

<a id="ormod-ormod-points"></a>
## Ormod points

Require a visitor intersection and a separate point-count estimate. The binary leaf delegates both to its field-specific points reader. Java uses cell relations for subtree visits and estimates crossing leaves at half size rounded up.

The Rust trait specifies the operations and leaves traversal to the reader. Point counts and live document counts are separate.

**Compared paths** · PointValues.java:348–395,415–443 and reader/mod.rs:683–685, reader/segment.rs:1375–1384

**Commits** · `2066cf8ba`

- mod.rs L683 (`crates/lucene-search/src/reader/mod.rs#L683`) · M79899, M79900

<a id="ormod-ormod-point-metadata"></a>
## Ormod point metadata

Borrow packed lower and upper bounds and expose full and indexed dimension counts, bytes per dimension, 64-bit point total and 32-bit document total.

Multiple points can share a document and the indexed dimensions may be a subset. No search or allocation is mandated by these signatures.

**Compared paths** · PointValues.java:476–496 and reader/mod.rs:687–699, reader/segment.rs:1385–1406

**Commits** · `2066cf8ba`

- mod.rs L687 (`crates/lucene-search/src/reader/mod.rs#L687`) · M79901, M79902, M79903, M79904, M79905, M79906, M79907

<a id="ormod-ormod-vector-width"></a>
## Ormod vector width

The float-vector interface reports component count as an i32, corresponding to the inherited Java dimension method.

Independent of ordinal count, document count and storage encoding. No vector payload is requested.

**Compared paths** · KnnVectorValues.java:30–34, FloatVectorValues.java:25–39 and reader/mod.rs:702–706, reader/segment.rs:1410–1414

**Commits** · `2066cf8ba`

- mod.rs L706 (`crates/lucene-search/src/reader/mod.rs#L706`) · M79908

