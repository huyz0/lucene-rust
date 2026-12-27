# Typed document values and byte vector fields

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries5-pq5_double_fill"></a>
## Pq5 double fill

The Java filler returns its held double object and fills the native double then the existence flag. Rust forwards to the typed implementation and replaces the caller's mutable enum with both results.

Successful fills use constant scalar storage. Java can already have assigned the value if the second getter fails. Rust computes both before replacement.

**Compared paths** · DoubleDocValues.java:154–163 ↔ function/docvalues.rs:83–88,508–521

**Commits** · `951494268`

- DoubleDocValues.java L154 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DoubleDocValues.java#L154`) · M32346, M32347

<a id="pqueries5-pq5_float_read"></a>
## Pq5 float read

The Java base holds the source, while Rust wraps a typed implementation providing a native float getter and optional description. Byte and short conversions narrow through signed int. Integer and long getters truncate with saturation, boolean is a nonzero test and double widens the float.

The native getter is abstract in Java and required in Rust. NaN converts to integer zero but passes the nonzero test. Getter costs exclude the concrete value source.

**Compared paths** · FloatDocValues.java:32–67 ↔ function/docvalues.rs:33–42,187–215,265–267

**Commits** · `951494268`

- FloatDocValues.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/FloatDocValues.java#L32`) · M32348, M32349, M32350, M32351, M32352, M32353, M32354, M32355

<a id="pqueries5-pq5_float_text"></a>
## Pq5 float text

Format the float, test existence before boxing a value or returning null, and concatenate the description with an equals sign and the possibly null string. Rust formats the ordinary and scientific forms and applies Java-style exponent and subnormal rules.

Formatting creates strings on demand. No exhaustive bit-pattern comparison of the underlying formatting algorithms.

**Compared paths** · FloatDocValues.java:69–82 ↔ function/docvalues.rs:216–233,260–263 and function/mod.rs:107–148,159–178

**Commits** · `951494268`

- FloatDocValues.java L69 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/FloatDocValues.java#L69`) · M32356, M32357, M32358

<a id="pqueries5-pq5_float_fill"></a>
## Pq5 float fill

Java exposes one mutable float from a new filler. Rust supplies an initial mutable float then replaces its number and presence flag in the caller's slot. Both query float before existence even on an absent document.

This reads a primitive value even when object access could first detect absence. No per-fill buffer is required.

**Compared paths** · FloatDocValues.java:84–100 ↔ function/docvalues.rs:83–88,234–245 and function/mod.rs:323–326,342–352

**Commits** · `951494268`

- FloatDocValues.java L84 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/FloatDocValues.java#L84`) · M32359, M32360, M32361

<a id="pqueries5-pq5_int_read"></a>
## Pq5 int read

Starting from a required signed 32-bit getter, derive byte and short by keeping low bits, round to float and widen to signed long or double. The typed Rust wrapper delegates to the implementation, which can supply its own description.

All 32-bit integers fit exactly in double. Float conversion may lose low bits beyond 24 significant binary digits. No source-specific decoding assumed.

**Compared paths** · IntDocValues.java:34–64 ↔ function/docvalues.rs:23–31,274–298,356–358

**Commits** · `951494268`

- IntDocValues.java L34 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/IntDocValues.java#L34`) · M32362, M32363, M32364, M32365, M32366, M32367, M32368

<a id="pqueries5-pq5_int_display"></a>
## Pq5 int display

Use signed decimal text and a description joined by an equals sign. The object getter checks existence first and returns the integer or null. The base string getter calls the native accessor directly.

Absent values can therefore have text even when object access yields null. Concrete sources may override either method.

**Compared paths** · IntDocValues.java:66–79 ↔ function/docvalues.rs:303–320

**Commits** · `951494268`

- IntDocValues.java L66 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/IntDocValues.java#L66`) · M32369, M32370, M32371

<a id="pqueries5-pq5_int_range"></a>
## Pq5 int range

Parse optional limits once. Supply type extrema when unbounded. Move exclusive finite limits one unit inward where representable. Require existence and inclusive integer membership. Rust also has a batched integer-field path reading the presence mask and testing native integers.

Exclusive lower maximum and upper minimum remain unchanged in both implementations. Parsing is a separate layer from endpoint adjustment.

**Compared paths** · IntDocValues.java:81–117 ↔ function/docvalues.rs:336–350, function/mod.rs:239–245,634–653,700,710–713,735–738 and function/valuesource/fields.rs:474–501

**Commits** · `951494268`, `fdcbd8d08`

- IntDocValues.java L81 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/IntDocValues.java#L81`) · M32372, M32373

<a id="pqueries5-pq5_int_fill"></a>
## Pq5 int fill

Construct a mutable integer slot, expose it to the caller and fill from the integer value and then the existence test. Rust returns an enum at initialization and takes a mutable reference for subsequent writes.

An absent value retains the primitive getter result and an independent false flag. No requirement for a fresh heap object per scalar fill.

**Compared paths** · IntDocValues.java:119–135 ↔ function/docvalues.rs:83–88,321–335

**Commits** · `951494268`

- IntDocValues.java L119 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/IntDocValues.java#L119`) · M32374, M32375, M32376

<a id="pqueries5-pq5_long_read"></a>
## Pq5 long read

Derive the narrow integer results by truncating the low bits of the required signed long, convert to floating types with their native precision and compare the full long to zero for boolean access. Rust wraps a trait implementation in the Long adapter.

Float and double cannot represent every signed long exactly. The boolean test does not use a narrowed integer.

**Compared paths** · LongDocValues.java:34–69 ↔ function/docvalues.rs:365–392,453–455

**Commits** · `951494268`

- LongDocValues.java L34 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/LongDocValues.java#L34`) · M32377, M32378, M32379, M32380, M32381, M32382, M32383, M32384

<a id="pqueries5-pq5_long_display"></a>
## Pq5 long display

The base renders a signed long and concatenates its description. Object access checks existence before boxing. Rust's typed adapter supplies equivalent branches and its concrete LongFieldSource additionally handles a missing column value directly.

The concrete field getter may return null text on absence. This differs from the base default which always renders the returned long.

**Compared paths** · LongDocValues.java:71–84 ↔ function/docvalues.rs:393–410 and function/valuesource/fields.rs:677–708

**Commits** · `951494268`, `8b532aeac`

- LongDocValues.java L71 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/LongDocValues.java#L71`) · M32385, M32386, M32387

<a id="pqueries5-pq5_long_range"></a>
## Pq5 long range

Convert each supplied bound through the external-to-long hook. The default delegates to a signed integer parser. Apply guarded increments and decrements for exclusive bounds, then test present values against the inclusive long interval.

Subclasses can override conversion. Type extrema cannot be moved outward and an exclusive lower maximum or upper minimum remains eligible as in Java.

**Compared paths** · LongDocValues.java:86–126 ↔ function/docvalues.rs:411–414,430–447 and function/mod.rs:247–253,655–674,710–713,739–742

**Commits** · `951494268`

- LongDocValues.java L86 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/LongDocValues.java#L86`) · M32388, M32389, M32390

<a id="pqueries5-pq5_long_fill"></a>
## Pq5 long fill

The Java filler exposes one mutable long. Rust initializes a typed slot, reads the native long and existence in the same order, then replaces the slot in place with the resulting pair.

No conversion through floating point in this path. Concrete implementations control the cost of repeated reads of the same document.

**Compared paths** · LongDocValues.java:128–144 ↔ function/docvalues.rs:83–88,415–429

**Commits** · `951494268`

- LongDocValues.java L128 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/LongDocValues.java#L128`) · M32391, M32392, M32393

<a id="pqueries5-pq5_string_read"></a>
## Pq5 string read

Require a native nullable string getter. Object lookup consults existence first, boolean lookup returns existence itself, and default document rendering encloses the string or null in single quotes after the source description.

The Rust trait returns owned strings. A concrete literal overrides rendering. A present empty string is distinct from a missing value.

**Compared paths** · StrDocValues.java:32–52 ↔ function/docvalues.rs:632–643,662–681,709–711

**Commits** · `951494268`

- StrDocValues.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/StrDocValues.java#L32`) · M32394, M32395, M32396, M32397, M32398

<a id="pqueries5-pq5_string_fill"></a>
## Pq5 string fill

Use the bytes getter's success as the mutable string's existence flag. Java keeps a mutable builder inside its filler. Rust calls bytes_val on a new vector and installs the vector and flag in the caller's slot. A literal source writes its UTF-8 bytes directly.

The destination lifetime differs from a direct bytes_val call where a caller can reuse capacity. The binary and sorted field implementations have their own fillers. EX142 confirmed by conjunction and disjunction. One million advances on a 64-byte literal create fresh vectors totaling 64 MB through grouping/selector.rs:675 and function/docvalues.rs:689–693. Java reuses builder. Separate from EX453.

**Compared paths** · StrDocValues.java:54–69 ↔ function/docvalues.rs:170–180,666–669,682–694 and function/valuesource/constants.rs:227–249

**Commits** · `951494268`

- StrDocValues.java L54 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/StrDocValues.java#L54`) · M32399, M32400, M32401

<a id="pqueries5-pq5_byte_field_open"></a>
## Pq5 byte field open

Store the field name, request its byte vector view and check encoding on a missing view. A wholly absent field supplies an empty iterator and a null vector. Rust uses an empty variant with a zero-sized cursor and returns None for byte reads.

An existing non-vector or incompatible field fails the function package's check in both versions. This check is distinct from the core vector similarity values-source API.

**Compared paths** · ByteKnnVectorFieldSource.java:37–63, VectorFieldFunction.java:68–83 ↔ function/valuesource/vectors.rs:35–54,144–154,172–208,237–258 and reader/segment.rs:1799–1819

**Commits** · `951494268`, `2066cf8ba`

- ByteKnnVectorFieldSource.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ByteKnnVectorFieldSource.java#L37`) · M32402, M32403, M32404, M32405

<a id="pqueries5-pq5_byte_field_read"></a>
## Pq5 byte field read

Advance the vector cursor monotonically. If positioned on the requested document, read its vector by ordinal, otherwise return null. Rust advances through ordinal-to-document mappings and returns an owned byte vector. Java delegates to the vector iterator and backing vector values.

Repeated requests at the same position reuse cursor state. The Java dense iterator has a direct target jump. Vector data ownership and iterator movement are separate costs. EX161 confirmed by conjunction and disjunction. First request at doc 9999999 in dense byte vectors advances ten million ordinals via vectors.rs:74–85 versus Java KnnVectorValues:138–142 direct positioning. No ten million similarity evaluations.

**Compared paths** · ByteKnnVectorFieldSource.java:66–82, VectorFieldFunction.java:45–57, OffHeapByteVectorValues.java:76–82,166–169 ↔ function/valuesource/vectors.rs:64–86,107–131,144–154 and reader/segment.rs:1427–1439

**Commits** · `951494268`, `2066cf8ba`

- ByteKnnVectorFieldSource.java L69 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ByteKnnVectorFieldSource.java#L69`) · M32406, M32407

<a id="pqueries5-pq5_byte_identity"></a>
## Pq5 byte identity

Java compares source class and field name and incorporates both into its hash. Rust formats the same named description. The generic source comparison checks address or description and structural indexing of function clauses hashes source descriptions.

A single description contains its field verbatim. Composed source descriptions use delimiters and supply a distinct comparison context.

**Compared paths** · ByteKnnVectorFieldSource.java:85–101 ↔ function/valuesource/vectors.rs:237–262,396–403, function/mod.rs:1285–1289 and query/partial.rs:211–219

**Commits** · `951494268`, `3f59e1f06`

- ByteKnnVectorFieldSource.java L85 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ByteKnnVectorFieldSource.java#L85`) · M32408, M32409, M32410

<a id="pqueries5-pq5_byte_similarity"></a>
## Pq5 byte similarity

Bind the metric and two input sources, read both byte vectors for each evaluated document and return zero when either is absent. When both exist, check the dimensions and compute the chosen metric. Rust dispatches by kind inside the shared vector function.

Java asserts equal lengths before delegating. Rust explicitly rejects mismatches. The comparison is linear in vector dimension after obtaining both operands and existence requires both sources.

**Compared paths** · ByteVectorSimilarityFunction.java:28–48, VectorSimilarityFunction.java:33–75 ↔ function/valuesource/vectors.rs:297–325,335–365,367–395 and codecs/vectors.rs:453–459

**Commits** · `951494268`, `f472d8705`, `eb76a889c`

- ByteVectorSimilarityFunction.java L28 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ByteVectorSimilarityFunction.java#L28`) · M32411, M32412

<a id="pqueries5-pq5_bytes_dispatch"></a>
## Pq5 bytes dispatch

Store the field name and inspect the leaf field metadata. A binary column gets a dedicated binary accessor. All other types go through the sorted terms adapter, with lookup errors wrapped in the field-specific error.

The field name itself is the description. Missing metadata follows sorted lookup rather than binary initialization. A reader-backed leaf is required by Rust.

**Compared paths** · BytesRefFieldSource.java:36–50,118–136 ↔ function/valuesource/fields.rs:1247–1266,1334–1363 and function/docvalues.rs:728–754

**Commits** · `951494268`

- BytesRefFieldSource.java L36 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/BytesRefFieldSource.java#L36`) · M32413, M32414

<a id="pqueries5-pq5_bytes_presence"></a>
## Pq5 bytes presence

Reject decreasing document IDs. Advance only when the requested ID is greater than the underlying position and check equality. The bytes getter returns false for missing or zero-length data and copies nonempty bytes to the supplied destination.

The false branch leaves the supplied destination unchanged. A physically present empty value still passes exists. Rust first owns an intermediate copy.

**Compared paths** · BytesRefFieldSource.java:52–81 ↔ function/valuesource/fields.rs:1268–1300

**Commits** · `951494268`

- BytesRefFieldSource.java L52 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/BytesRefFieldSource.java#L52`) · M32415, M32416

<a id="pqueries5-pq5_bytes_display"></a>
## Pq5 bytes display

Decode nonempty binary values to strings, expose that string or null for object access and join the description and string with an equals sign. Rust uses lossy UTF-8 decoding and Java converts through a byte builder.

Assumes well-formed text for direct string comparison. The byte getter is the appropriate comparison point for arbitrary binary data.

**Compared paths** · BytesRefFieldSource.java:83–97 ↔ function/valuesource/fields.rs:1301–1316 and function/docvalues.rs:260–263

**Commits** · `951494268`

- BytesRefFieldSource.java L83 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/BytesRefFieldSource.java#L83`) · M32417, M32418, M32419

<a id="pqueries5-pq5_bytes_fill"></a>
## Pq5 bytes fill

Java returns the held mutable string, sets existence from document presence, clears the builder and invokes bytesVal. Rust likewise separates existence from byte getter success and installs a new byte vector. ValueSourceGroupSelector uses this fill path at each hit.

Presence of a zero-length binary value is retained even though strVal returns null. Reuse of allocated storage differs from the Java builder.

**Compared paths** · BytesRefFieldSource.java:99–116 ↔ function/valuesource/fields.rs:1317–1331 and grouping/selector.rs:657–676

**Commits** · `951494268`, `39d12f5ed`

- BytesRefFieldSource.java L99 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/BytesRefFieldSource.java#L99`) · M32420, M32421, M32422

<a id="pqueries5-pq5_sorted_display"></a>
## Pq5 sorted display

The sorted adapter treats readable bounds as the terms themselves. Lower and upper conversions look up the UTF-8 bytes in the dictionary. Object access returns the selected term as text or null. Document rendering uses field name, equals sign and text.

A present empty sorted term is a valid string. This path uses ordinal positioning and the sorted adapter, distinct from the binary empty-value rule. EX144 confirmed by conjunction and disjunction. Numeric f=1 and sorted int(f)=x both describe int(f) via fields.rs:573,1361. Two MUST [1,1] ranges can retain the numeric match instead of rejecting on empty ordinal range as in Java DocTermsIndexDocValues:118–157.

**Compared paths** · BytesRefFieldSource.java:119–134, DocTermsIndexDocValues.java:99–108,118–159 ↔ function/valuesource/fields.rs:1354–1362 and function/docvalues.rs:759–781,804–850

**Commits** · `951494268`

- BytesRefFieldSource.java L121 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/BytesRefFieldSource.java#L121`) · M32423, M32424, M32425

