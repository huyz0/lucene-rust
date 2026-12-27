# Scalar scoring, codec routing and SimpleText point readers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs67-sq104_values_view"></a>
## Sq104 values view

A field lookup returns the optional centroid or creates a float-only view of the validated code extent with shared centroid and a local ordinal mapping. Empty fields avoid slicing and expose size zero.

Unknown fields yield an error on the values path and no centroid on the optional path. Java can return null values.

**Compared paths** · scalar_quantized_vectors.rs:647–695 vs Lucene104ScalarQuantizedVectorsReader.java:405–412,469–495 and OffHeapScalarQuantizedVectorValues.java:195–241

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L647 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L647`) · M55500, M55501

<a id="pcodecs67-sq104_read_entry"></a>
## Sq104 read entry

The parser consumes encoding, similarity, dimensions, offset, length and count, optional scalar coding and centroid information, then the ordinal map. Checked multiplication ties record stride to declared length and a separate checked sum limits the region to the file.

The region check uses the supplied file length. Java also supplies FieldInfo and checks dimension and similarity against it.

**Compared paths** · scalar_quantized_vectors.rs:699–776 vs Lucene104ScalarQuantizedVectorsReader.java:176–206,453–465,650–700

**Commits** · `aa3e879ae`, `64bbc39f5`

- scalar_quantized_vectors.rs L699 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L699`) · M55502, M55503

<a id="pcodecs67-sq104_value_properties"></a>
## Sq104 value properties

Dimension, population, encoding, similarity and centroid dot product are stored properties. The borrowed centroid permits constant-time access independent of dimension.

Properties describe scalar codes. Their agreement with other files needs a separate cross-check.

**Compared paths** · scalar_quantized_vectors.rs:795–824 vs OffHeapScalarQuantizedVectorValues.java:82–123,142–145,166–179

**Commits** · `aa3e879ae`

- scalar_quantized_vectors.rs L797 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L797`) · M55504, M55505, M55506, M55507, M55508, M55509

<a id="pcodecs67-sq104_record"></a>
## Sq104 record

Record lookup checks ordinal range then selects a byte span at fixed stride. The split path borrows packed codes and interprets four little-endian correction words. Prefetch visits valid requested spans without changing lookup state.

Prefetch ignores unavailable records. Reuse and copy costs depend on which ordinals are revisited.

**Compared paths** · scalar_quantized_vectors.rs:826–881 vs OffHeapScalarQuantizedVectorValues.java:124–159

**Commits** · `aa3e879ae`, `72d1c77fb`, `3b0b1c71a`

- scalar_quantized_vectors.rs L826 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L826`) · M55510, M55511, M55512, M55513, M55514

<a id="pcodecs67-sq104_ordinal_mappings"></a>
## Sq104 ordinal mappings

Dense mappings use identity. Sparse ordinal lookup consults direct monotonic addresses while forward document iteration uses a bounded IndexedDISI region with rank and jump metadata. Empty iterators terminate immediately.

Explicit arrays belong to retired formats and are accepted only in the ordinal-to-document direction.

**Compared paths** · scalar_quantized_vectors.rs:884–940 vs OffHeapScalarQuantizedVectorValues.java:345–412 and OrdToDocDISIReaderConfiguration.java:125–149,185–212

**Commits** · `aa3e879ae`

- scalar_quantized_vectors.rs L884 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L884`) · M55515, M55516

<a id="pcodecs67-sq104_decode"></a>
## Sq104 decode

Seven-bit and unsigned rows feed the dequantizer directly. Packed nibbles, bits and dibits are expanded before scale, offset and centroid are applied. The output loop is bounded by the smallest of destination, source and field lengths.

This public row helper uses the caller's output buffer. The Java float reader serves indexes with omitted raw vectors.

**Compared paths** · scalar_quantized_vectors.rs:944–977 vs OffHeapScalarQuantizedFloatVectorValues.java:90–152

**Commits** · `aa3e879ae`

- scalar_quantized_vectors.rs L944 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L944`) · M55517

<a id="pcodecs67-sq104_score"></a>
## Sq104 score

Encoding selects one of five dot products. Query and document widths choose separate scale factors. Component sums and corrections reconstruct the score before Euclidean inversion, maximum-inner-product scaling or cosine and dot clamping. The maximum helper explicitly handles NaN and signed zero.

The kernel expects a query at the correct width. Reading the formulas does not prove floating-point agreement on every SIMD implementation.

**Compared paths** · scalar_quantized_vectors.rs:993–1070 vs Lucene104ScalarQuantizedVectorScorer.java:225–292

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L993 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L993`) · M55518, M55519, M55520

<a id="pcodecs67-sq104_query_build"></a>
## Sq104 query build

Both constructors dimension-check then quantize one mutable query copy against the field centroid. Cosine normalizes first and asymmetric encodings transpose the nibbles. The borrowed variant also exposes codes and corrections for inspection.

The owned variant derives similarity from its values. The borrowed variant takes it explicitly.

**Compared paths** · scalar_quantized_vectors.rs:1083–1166 vs Lucene104ScalarQuantizedVectorScorer.java:60–99 and Lucene104ScalarQuantizedVectorsReader.java:214–235

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L1085 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1085`) · M55521, M55522, M55523, M55524

<a id="pcodecs67-sq104_scorer_dispatch"></a>
## Sq104 scorer dispatch

Owned and borrowed scorers share the row scoring function. Both advertise the stored population and use record stride to size read-ahead windows. Explicit ordinal prefetch delegates to the same values view.

Read-ahead and prefetch are Rust storage hints. Their value depends on the access pattern and storage implementation.

**Compared paths** · scalar_quantized_vectors.rs:1168–1195,1208–1235 and hnsw.rs:122–145 vs Lucene104ScalarQuantizedVectorScorer.java:90–96,237–292

**Commits** · `3b0b1c71a`, `72d1c77fb`, `66fde3b4d`

- scalar_quantized_vectors.rs L1169 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1169`) · M55525, M55526, M55527, M55528, M55529, M55531, M55532, M55533, M55534, M55535

<a id="pcodecs67-sq104_meta_probe"></a>
## Sq104 meta probe

A short length and codec name probe after the magic distinguishes the current scalar metadata extension from its older namesake without parsing the fields.

This is format dispatch. Header, identity and integrity checks occur on open.

**Compared paths** · scalar_quantized_vectors.rs:1197–1206 vs Lucene104ScalarQuantizedVectorsReader.java:96–116

**Commits** · `3b0b1c71a`

- scalar_quantized_vectors.rs L1199 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1199`) · M55530

<a id="pcodecs67-sq104_prepare_queries"></a>
## Sq104 prepare queries

Asymmetric query preparation traverses complete raw rows, copies a row to scratch, normalizes cosine rows, and transposes query codes into one owned vector per ordinal alongside correction terms.

Java has both a temporary-output builder and a combined writer. The Rust helper requires raw input in the original ordinal order.

**Compared paths** · scalar_quantized_vectors.rs:1251–1294 vs Lucene104ScalarQuantizedVectorsReader.java:526–548,621–646 and Lucene104ScalarQuantizedVectorsWriter.java:418–464

**Commits** · `aa3e879ae`, `aca8c648f`

- scalar_quantized_vectors.rs L1257 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1257`) · M55536

<a id="pcodecs67-sq104_merge_scorer"></a>
## Sq104 merge scorer

The supplier selects symmetric stored rows or a separate asymmetric query table. Changing the scoring ordinal reuses target storage, expanding packed nibbles only on the symmetric path. Scoring requires initialized corrections and delegates to the same dot product and scaling kernel.

The symmetric constructor rejects asymmetric encodings. The asymmetric caller supplies its own query rows.

**Compared paths** · scalar_quantized_vectors.rs:1296–1398 vs Lucene104ScalarQuantizedVectorScorer.java:125–222 and Lucene104ScalarQuantizedVectorsReader.java:513–525,573–604

**Commits** · `aa3e879ae`, `72d1c77fb`

- scalar_quantized_vectors.rs L1298 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1298`) · M55537, M55538, M55539, M55540, M55541, M55542, M55543

<a id="pcodecs67-sq104_exhaustive"></a>
## Sq104 exhaustive

The helper builds one scorer, supplies no graph and scans accepted ordinals in batches of 64. Both implementations compare the batch maximum to the competitive threshold before collecting.

The helper returns ordinals with scores. Java converts to document IDs when collecting. This does not characterize graph traversal or raw reranking.

**Compared paths** · scalar_quantized_vectors.rs:1400–1425 and hnsw_vectors.rs:1490–1512,1545–1592 vs Lucene104ScalarQuantizedVectorsReader.java:329–367

**Commits** · `aa3e879ae`

- scalar_quantized_vectors.rs L1405 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L1405`) · M55544

<a id="pcodecs67-postings_segment_state"></a>
## Postings segment state

Field resolution uses number equality. File-presence flags inspect the entire segment for positions, payloads and offsets, then override only those fields in write options. The Java state references metadata with precomputed flags.

Custom groups and native writers use different state carriers. The cost depends on how often a caller asks for the flags.

**Compared paths** · segment_state.rs:33–56 and field_infos.rs:515–525,552–554 vs SegmentWriteState.java:98–138, FieldInfos.java:115–121,262–273,341 and Lucene104PostingsWriter.java:165–190

**Commits** · `ec3e83ae8`, `3352b1e28`

- segment_state.rs L33 (`crates/lucene-codecs/src/segment_state.rs#L33`) · M55545, M55546, M55547, M55548

<a id="pcodecs67-postings_segment_fixture"></a>
## Postings segment fixture

Field construction supports three examples. A documents-only field yields false flags, a separate payload-bearing field activates both, and an offsets field activates the pay flag. The test also probes one absent number and the read-state field count.

The fixture inspects flags and state rather than writing or reopening segment files.

**Compared paths** · segment_state.rs:77–128 vs FieldInfos.java:115–121,262–273 and SegmentWriteState.java:98–138

**Commits** · `ec3e83ae8`, `3352b1e28`

- segment_state.rs L77 (`crates/lucene-codecs/src/segment_state.rs#L77`) · M55549, M55550

<a id="pcodecs67-simpletext_bkd_init"></a>
## Simpletext bkd init

An indexed dimension needs its value bytes and, for multiple indexed dimensions, a split-dimension byte. The constructor checks bounds, positive leaf count and the inner-node table before storing immutable shared slices. Rebinding attaches another lifetime without copying those arrays.

The caller must supply the same data bytes. Leaf contents are validated at traversal.

**Compared paths** · simpletext/bkd_reader.rs:53–134,229–238 vs SimpleTextBKDReader.java:50–76

**Commits** · `dec2598cf`, `ac04e49f8`

- bkd_reader.rs L53 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L53`) · M55551, M55552, M55565

<a id="pcodecs67-simpletext_bkd_properties"></a>
## Simpletext bkd properties

The reader lends its two root bounds and leaf file pointers and returns stored dimensions, dimension width, leaf capacity and document and point totals. These queries do not decode leaf data.

The reader total and the derived size of a point-tree cursor have different cost.

**Compared paths** · simpletext/bkd_reader.rs:147–190 vs SimpleTextBKDReader.java:38–47,436–469

**Commits** · `dec2598cf`

- bkd_reader.rs L148 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L148`) · M55554, M55555, M55556, M55557, M55558, M55559, M55560, M55561, M55562

<a id="pcodecs67-simpletext_bkd_visit"></a>
## Simpletext bkd visit

An iterative walk compares each visited cell, prunes outside cells, collects IDs under contained cells and reads values only at crossing leaves. The ID visitor delegates to a subtree walk with one capacity hint when the count fits.

There is no live-document filter at this layer. The size hint and file line parsing add work beyond the visitor calls.

**Compared paths** · simpletext/bkd_reader.rs:192–217,525–560 vs PointValues.java:348–379 and SimpleTextBKDReader.java:336–367

**Commits** · `dec2598cf`

- bkd_reader.rs L197 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L197`) · M55563, M55579

<a id="pcodecs67-simpletext_bkd_estimate"></a>
## Simpletext bkd estimate

The estimator shares the relation checks, returns zero outside and subtree size inside, and charges crossing leaves half their size rounded up. Recursive accumulation passes the remaining upper bound into the children.

The public wrapper starts with the maximum signed 64-bit bound. Estimates count points and may include several per document.

**Compared paths** · simpletext/bkd_reader.rs:219–225,240–267 vs PointValues.java:385–435

**Commits** · `dec2598cf`

- bkd_reader.rs L223 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L223`) · M55564, M55566

<a id="pcodecs67-simpletext_bkd_cursor"></a>
## Simpletext bkd cursor

A cursor owns mutable bounds and two stacks sized by tree depth. A subtree clone sets its current node as a new root and copies active split state only for an internal node. Heap indices identify leaves. Coordinate access lends the current bounds.

The port starts with empty document and text scratch buffers. clone_tree is the explicit rooted copy operation.

**Compared paths** · simpletext/bkd_reader.rs:137–145,289–352 vs SimpleTextBKDReader.java:78–134,260–268,413–415

**Commits** · `dec2598cf`

- bkd_reader.rs L137 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L137`) · M55553, M55567, M55568, M55569, M55570, M55571

<a id="pcodecs67-simpletext_bkd_navigation"></a>
## Simpletext bkd navigation

Descent saves the affected coordinate and replaces one bound. A sibling move restores the left state then pushes the right state. Parent movement stops at the cursor root. Checked table and depth access returns an error on invalid state.

Traversal changes one dimension per edge. The saved width is the configured bytes per dimension.

**Compared paths** · simpletext/bkd_reader.rs:354–470 vs SimpleTextBKDReader.java:136–258

**Commits** · `dec2598cf`

- bkd_reader.rs L358 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L358`) · M55572, M55573, M55574, M55575, M55576

<a id="pcodecs67-simpletext_bkd_count"></a>
## Simpletext bkd count

The cursor finds the extreme descendant leaves. Both implementations derive the short-leaf count from total capacity and point count and compute each leaf's balanced allocation using its position in the split order.

This arithmetic assumes a balanced tree matching the writer. It occurs before any leaf IDs are read.

**Compared paths** · simpletext/bkd_reader.rs:472–523,642–662 vs SimpleTextBKDReader.java:270–321

**Commits** · `dec2598cf`

- bkd_reader.rs L477 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L477`) · M55577, M55578

