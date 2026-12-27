# Legacy scalar vectors and skips

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs5-pc5_scalar_max"></a>
## Pc5 scalar max

Handle NaN propagation and signed zero before ordinary comparison. The test covers both NaN orders, mixed signed zeros and finite operands against zero.

Inspection of helper assertions only.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:559–571, tests.rs:433–440 ↔ Lucene99ScalarQuantizedVectorScorer.java:99–113

**Commits** · `0f0aa1e0c`, `03b6c7c59`

- tests.rs L433 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors/tests.rs#L433`) · M50678
- scalar_quantized_vectors.rs L559 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L559`) · M50709

<a id="pcodecs5-pc5_scalar_error"></a>
## Pc5 scalar error

Convert a supplied diagnostic into a CorruptMeta result for malformed input. Java reports corrupt index metadata at the individual checks.

Other errors propagate directly from header and data reads.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:79–81 ↔ Lucene99ScalarQuantizedVectorsReader.java:149–159,162–195

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L79 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L79`) · M50679

<a id="pcodecs5-pc5_scalar_layout"></a>
## Pc5 scalar layout

Store one code per byte unless compression and width at most four select rounded-up half length. Unpack high nibbles to the first half and low nibbles to the second in one pass.

The unpack helper expects exactly twice as many output slots as packed bytes. Uncompressed reads bypass it.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:102–114,413–427 ↔ OffHeapQuantizedByteVectorValues.java:56–75,97–110 and Lucene99ScalarQuantizedVectorsReader.java:174–182

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L102 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L102`) · M50680, M50681, M50694

<a id="pcodecs5-pc5_scalar_files"></a>
## Pc5 scalar files

Check metadata header and checksum, read numbered entries to the terminator, then validate data header, matching version and stored checksum shape. The integrity call runs the full data checksum.

The two extensions here are .vemq and .veq. Footer offsets and sequential parsing use distinct cursors.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:128–185,246–252 ↔ Lucene99ScalarQuantizedVectorsReader.java:77–121,149–160,198–200,279–316

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L128 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L128`) · M50682, M50688

<a id="pcodecs5-pc5_scalar_fields"></a>
## Pc5 scalar fields

Expose version, borrowed entries and number lookup. Validate each entry against FieldInfos for existence, similarity and dimension. Vector count prefers the scalar entry then delegates to raw.

Entries preserve file order. Lookup uses a vector scan. Combined reader calls the separate field validation step. Counts ignore live masks.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:188–243 and backward_codecs/quantized_vectors.rs:238–255 ↔ Lucene99ScalarQuantizedVectorsReader.java:80,149–172,372–398

**Commits** · `0f0aa1e0c`, `847767c22`

- scalar_quantized_vectors.rs L188 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L188`) · M50683, M50684, M50685, M50686, M50687

<a id="pcodecs5-pc5_scalar_record_parse"></a>
## Pc5 scalar record parse

Parse encoding, similarity, offset, length, dimensions and count. Nonempty v0 uses seven bits without compression after validating confidence. V1 reads width and compression. Parse quantiles and ordinal configuration and check size times code bytes plus four bytes per row against length.

Zero rows omit the quantizer. Checked offset and length arithmetic bounds the data region.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:328–407 ↔ Lucene99ScalarQuantizedVectorsReader.java:162–195,383–398,446–503

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L328 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L328`) · M50693

<a id="pcodecs5-pc5_scalar_open_values"></a>
## Pc5 scalar open values

Require a float field. Return the optional quantizer or create a view over a bounded slice and cloned ordinal configuration. Empty mapping gives size zero. Missing quantizer permits raw fallback in the wrapper.

Byte fields are outside this entry. Value views borrow file storage.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:255–324 and backward_codecs/quantized_vectors.rs:323–343 ↔ Lucene99ScalarQuantizedVectorsReader.java:203–218,325–342,401–420 and OffHeapQuantizedByteVectorValues.java:162–199

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L255 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L255`) · M50689, M50690, M50691, M50692

<a id="pcodecs5-pc5_scalar_value_properties"></a>
## Pc5 scalar value properties

Report dimension, size, quantizer, similarity and code length from the view. Distinguish packing by stored bytes versus decoded dimension in constant time.

Code length excludes the trailing float correction.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:448–475 ↔ OffHeapQuantizedByteVectorValues.java:89–127,157–160

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L448 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L448`) · M50695, M50696, M50697, M50698, M50699, M50700

<a id="pcodecs5-pc5_scalar_ord_record"></a>
## Pc5 scalar ord record

Check ordinal and fixed-width range. Borrow the code prefix, copy or unpack it into caller scratch on demand, and read the little-endian correction at the tail.

Java caches the last vector and correction. Rust can read the correction and packed bytes independently. Full decode takes time proportional to dimension. Confirmed by cache. Compressed int4 dot scoring borrows rows at 491–493 and 597–602 versus Lucene99ScalarQuantizedVectorScorer.java:230–244 copying into reusable storage. 1M candidates of width 768 avoid 384MB cumulative copies, independent of peak.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:477–515 ↔ OffHeapQuantizedByteVectorValues.java:129–159

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L477 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L477`) · M50701, M50702, M50703, M50704

<a id="pcodecs5-pc5_scalar_ord_map"></a>
## Pc5 scalar ord map

Delegate ordinal lookup and document traversal to common quantized mapping code with configuration, file and count. Dense identity and sparse stored mappings take separate paths.

The doc cursor exposes mapping independently of scoring and live masks.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:518–525 and backward_codecs/quantized_vectors.rs:48–103 ↔ OffHeapQuantizedByteVectorValues.java:162–199,211–385

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L518 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L518`) · M50705, M50706

<a id="pcodecs5-pc5_scalar_decode_float"></a>
## Pc5 scalar decode float

Require a quantizer, decode into byte scratch then apply the affine conversion into supplied floats. Both passes are linear in dimension for a full destination.

Direct helper. Reader selection is separate and the caller supplies output capacity.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:530–538 and lucene-util/quantization.rs:783–789 ↔ OffHeapQuantizedFloatVectorValues.java:89–119 and Lucene99ScalarQuantizedVectorsReader.java:251–270

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L530 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L530`) · M50707

<a id="pcodecs5-pc5_scalar_query_codes"></a>
## Pc5 scalar query codes

Copy float components, normalize for cosine, quantize into provided bytes and return the correction. Java chooses a copy for cosine and the original input otherwise.

One transformation per query scorer construction. Normalization errors propagate before quantization.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:544–556 ↔ codecs/hnsw/ScalarQuantizedVectorScorer.java:39–53

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L544 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L544`) · M50708

<a id="pcodecs5-pc5_scalar_kernel"></a>
## Pc5 scalar kernel

Euclidean uses decoded unsigned squared distance and reciprocal scaling. For other functions choose direct packed int4 or unpacked int4 or unsigned products, scale and add both corrections, then apply MIP or nonnegative shifted dot scaling. Ordinal updates replace codes and correction.

Work scales with dimension. Packed products use a file slice. Retargeting has fallible reads distinct from score calls.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:587–628 ↔ Lucene99ScalarQuantizedVectorScorer.java:93–136,153–163,190–205,235–256,283–297

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L587 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L587`) · M50710, M50711

<a id="pcodecs5-pc5_scalar_fixed"></a>
## Pc5 scalar fixed

Check quantizer and query dimension. Precompute codes, multiplier and correction once and retain reusable scratch. The query accessor borrows codes, ordinal translation delegates to values and max ordinal is stored size.

The specialized float-query kernel avoids per-candidate dequantization.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:641–685 ↔ Lucene99ScalarQuantizedVectorScorer.java:62–76,93–136 and RandomVectorScorer.java:45–110

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L641 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L641`) · M50712, M50713, M50714, M50715, M50716

<a id="pcodecs5-pc5_scalar_updateable"></a>
## Pc5 scalar updateable

Initialize a dimension-sized zero target and zero correction with the field multiplier. Delegate ordinal changes and candidate scoring to the kernel and expose value count.

Intended for setting a stored target before comparing ordinals.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:698–728 ↔ Lucene99ScalarQuantizedVectorScorer.java:153–163,201–205,307–325

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L698 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L698`) · M50717, M50718, M50719, M50720

<a id="pcodecs5-pc5_scalar_generic"></a>
## Pc5 scalar generic

Construct similarity from function, multiplier and bit count. Quantize a caller target or allocate zero codes for later ordinal updates. Decode candidates into scratch, read correction and score through generic similarity. Ordinal replacement reloads query and correction. Max ordinal is the value count.

Generic scorer uses decoded bytes even for compressed rows. Query and row dimensions must agree at score time.

**Compared paths** · backward_codecs/scalar_quantized_vectors.rs:746–806 and lucene-util/quantization.rs:650–691 ↔ codecs/hnsw/ScalarQuantizedVectorScorer.java:77–101,128–138,151–175

**Commits** · `0f0aa1e0c`

- scalar_quantized_vectors.rs L746 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors.rs#L746`) · M50721, M50722, M50723, M50724, M50725

<a id="pcodecs5-pc5_skip_fixture_wire"></a>
## Pc5 skip fixture wire

Generate synthetic doc IDs stepping by three, base-128 fields, deterministic pointer deltas, one-byte impacts, upper levels at powers of eight and relative child pointers. Serialize upper levels first and trim final entries.

Test producer and reader share constants. Impact bytes serve as markers.

**Compared paths** · backward_codecs/skip_list/tests.rs:4–116 ↔ MultiLevelSkipListReader.java:184–229,246–259 and Lucene90SkipReader.java:97–118,182–205

**Commits** · `dbcd259e9`, `03b6c7c59`

- tests.rs L4 (`crates/lucene-codecs/src/backward_codecs/skip_list/tests.rs#L4`) · M50726, M50727, M50728, M50729, M50730, M50731, M50732

<a id="pcodecs5-pc5_skip_fixture_targets"></a>
## Pc5 skip fixture targets

Compare landing blocks with partition_point for monotone and cold seeks, boundary lengths and jumps across four levels. Check preceding pointers, next limits and raw level zero and one impacts.

Test intent only. Targets clamp to one and stop outside the document range. Upper levels are exercised via landing state.

**Compared paths** · backward_codecs/skip_list/tests.rs:118–203 ↔ MultiLevelSkipListReader.java:112–136 and Lucene99SkipReader.java:122–169, Lucene99ScoreSkipReader.java:55–95

**Commits** · `dbcd259e9`, `03b6c7c59`

- tests.rs L118 (`crates/lucene-codecs/src/backward_codecs/skip_list/tests.rs#L118`) · M50733, M50734, M50735

<a id="pcodecs5-pc5_skip_fixture_errors"></a>
## Pc5 skip fixture errors

Exercise invalid bases, oversized and negative lengths and an invalid child pointer. Sweep truncations and flipped bytes with selected targets.

Some tests require errors. Mutation loops allow answers and exercise absence of panics. No execution result asserted.

**Compared paths** · backward_codecs/skip_list/tests.rs:206–257 ↔ MultiLevelSkipListReader.java:138–171,200–229

**Commits** · `dbcd259e9`, `03b6c7c59`

- tests.rs L206 (`crates/lucene-codecs/src/backward_codecs/skip_list/tests.rs#L206`) · M50736, M50737

<a id="pcodecs5-pc5_skip_init"></a>
## Pc5 skip init

Initialize ten fixed slots, trim exact multiples of 128, count levels by dividing by eight and parse descending length-prefixed extents using checked offsets and corrupt-data errors.

Offsets share a byte slice where Java clones streams. Applies to Lucene90 and 99 trailing skip data.

**Compared paths** · backward_codecs/skip_list.rs:31–33,83–170 ↔ MultiLevelSkipListReader.java:77–93,184–229 and Lucene99SkipReader.java:65–119

**Commits** · `dbcd259e9`

- skip_list.rs L31 (`crates/lucene-codecs/src/backward_codecs/skip_list.rs#L31`) · M50738, M50739

<a id="pcodecs5-pc5_skip_descent"></a>
## Pc5 skip descent

Climb to the highest relevant level, snapshot state, add interval counts and read until target or exhaustion. Descend by child pointer when it advances the lower stream. Restore doc and position origins and return count preceding the block minus one.

Rust widens counts to i64. Java compares unsigned integers. Monotone targets reuse pointers and caller raises initial target to one.

**Compared paths** · backward_codecs/skip_list.rs:175–288 ↔ MultiLevelSkipListReader.java:112–172,261–265 and Lucene99SkipReader.java:155–186

**Commits** · `dbcd259e9`

- skip_list.rs L175 (`crates/lucene-codecs/src/backward_codecs/skip_list.rs#L175`) · M50740, M50741, M50742, M50743

<a id="pcodecs5-pc5_skip_wire"></a>
## Pc5 skip wire

Decode document and pointer deltas and optional position fields. Keep byte ranges over impacts where Java copies bytes to reusable per-level buffers.

Rust consumes the payload byte offset without retaining it. Payload landing relies on position reader.

**Compared paths** · backward_codecs/skip_list.rs:292–315 ↔ Lucene90SkipReader.java:182–205, Lucene99SkipReader.java:188–211 and Lucene99ScoreSkipReader.java:98–106

**Commits** · `dbcd259e9`

- skip_list.rs L292 (`crates/lucene-codecs/src/backward_codecs/skip_list.rs#L292`) · M50744

<a id="pcodecs5-pc5_skip_coordinates"></a>
## Pc5 skip coordinates

Return last skipped document, start and next pointers, next bound and position origin. The next bound starts at minus one, then becomes a real end or exhaustion sentinel.

Constant time. The following pointer is meaningful only at a real bound.

**Compared paths** · backward_codecs/skip_list.rs:318–344,369–375 ↔ MultiLevelSkipListReader.java:103–106 and Lucene99SkipReader.java:122–153

**Commits** · `dbcd259e9`

- skip_list.rs L318 (`crates/lucene-codecs/src/backward_codecs/skip_list.rs#L318`) · M50745, M50746, M50747, M50748, M50751

<a id="pcodecs5-pc5_skip_impact_views"></a>
## Pc5 skip impact views

Return level-zero bytes or empty at exhaustion. Expose second level as an optional endpoint and borrowed impact slice. Java provides indexed levels via Impacts.

Skip traversal itself can use higher levels. The binary cursor receives two levels.

**Compared paths** · backward_codecs/skip_list.rs:348–365, postings.rs:5794–5823,5862 ↔ Lucene99ScoreSkipReader.java:52–105 and Lucene99PostingsReader.java:1187–1192

**Commits** · `dbcd259e9`

- skip_list.rs L348 (`crates/lucene-codecs/src/backward_codecs/skip_list.rs#L348`) · M50749, M50750

<a id="pcodecs5-pc5_bits_factory"></a>
## Pc5 bits factory

Format the scorer name, reject float targets and allocate a zeroed query of byte dimension for later ordinal selection.

Byte values are enforced by Rust types. Initialization scales with dimension.

**Compared paths** · bitvectors/mod.rs:69–71,101–111 ↔ FlatBitVectorsScorer.java:35–49,113–128

**Commits** · `caee20625`

- mod.rs L69 (`crates/lucene-codecs/src/bitvectors/mod.rs#L69`) · M50752, M50754, M50755

<a id="pcodecs5-pc5_bits_target"></a>
## Pc5 bits target

Delegate mapping and size to byte values. Resolve the stored target then copy into existing query storage in linear dimension time.

The upper ordinal bound is exclusive. These methods support packed Hamming scoring.

**Compared paths** · bitvectors/mod.rs:138–140,154–164 ↔ FlatBitVectorsScorer.java:78–91

**Commits** · `caee20625`

- mod.rs L138 (`crates/lucene-codecs/src/bitvectors/mod.rs#L138`) · M50757, M50759, M50760

