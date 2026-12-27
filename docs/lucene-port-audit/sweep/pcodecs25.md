# Sparse and multivalue doc values fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs25-pc25_numeric_sample"></a>
## Pc25 numeric sample

Write every third document of 200,000 as a sparse numeric column and sample both stored entries and document IDs at stride 97. A separate fixture combines ten scattered IDs, a full block and alternating IDs, probing ten explicit values and a stride of 4,001.

Single-field default version 2 keeps presence with the data. Java 10.6 can place it separately. Samples do not enumerate every document.

**Compared paths** · doc_values/tests.rs:2095–2137,2350–2392 ↔ Lucene90DocValuesConsumer.java:465–483, IndexedDISI.java:105–132,485–503

**Commits** · `b7f7e5fdc`

- tests.rs L2095 (`crates/lucene-codecs/src/doc_values/tests.rs#L2095`) · M52177, M52182

<a id="pcodecs25-pc25_numeric_cursor"></a>
## Pc25 numeric cursor

Check a persistent numeric reader on 196,608 documents with sparse, full and dense presence blocks against a lookup map of expected values. Walk every ID, then repeat 3,000 selected random accesses twice each.

Rust resets the forward cursor on rewind. Java advanceExact assumes a forward target.

**Compared paths** · doc_values/tests.rs:2153–2200, doc_values.rs:1830–1845 ↔ IndexedDISI.java:485–503, Lucene90DocValuesProducer.java:822–859

**Commits** · `eb76a889c`

- tests.rs L2153 (`crates/lucene-codecs/src/doc_values/tests.rs#L2153`) · M52178

<a id="pcodecs25-pc25_numeric_callback"></a>
## Pc25 numeric callback

Compare callback results in order with scalar reads over six dense patterns and every third document sparse. Include the full 1,000 IDs, a clipped negative start, an empty interval and a short interval at 255.

Rust uses chunks of up to 256 values on eligible paths. Scalar and bulk reads share metadata.

**Compared paths** · doc_values/tests.rs:2208–2250, doc_values.rs:1863–1910 ↔ Lucene90DocValuesProducer.java:875–901,1157–1218

**Commits** · `7867edc49`

- tests.rs L2208 (`crates/lucene-codecs/src/doc_values/tests.rs#L2208`) · M52179

<a id="pcodecs25-pc25_numeric_window"></a>
## Pc25 numeric window

Compare numeric window presence and selected values with separate scalar reads. Four dense shapes use 3,000 IDs. The mixed sparse layout spans 196,608 IDs, with additional windows crossing internal block boundaries. Check one untouched trailing word and invalid argument errors.

The last regular windows end exactly at the respective document counts.

**Compared paths** · doc_values/tests.rs:2252–2320, doc_values.rs:1940–1984 ↔ Lucene90DocValuesProducer.java:822–859,875–901, IndexedDISI.java:485–503

**Commits** · `2430df263`

- tests.rs L2258 (`crates/lucene-codecs/src/doc_values/tests.rs#L2258`) · M52180

<a id="pcodecs25-pc25_sparse_regions"></a>
## Pc25 sparse regions

Check that the reader returns errors for inconsistent sparse region bounds or invalid value and presence byte ranges. Cases exercise address validation when consulting a column.

Synthetic reader inputs. No inference about every metadata or storage error.

**Compared paths** · doc_values/tests.rs:2326–2347,3199–3230 ↔ Lucene90DocValuesProducer.java:388–415,822–850,1157–1218

**Commits** · `eb76a889c`

- tests.rs L2326 (`crates/lucene-codecs/src/doc_values/tests.rs#L2326`) · M52181, M52221, M52222

<a id="pcodecs25-pc25_numeric_validate"></a>
## Pc25 numeric validate

Exercise writer rejection of duplicate IDs and an ID at maxDoc using small sparse numeric inputs.

The Rust helper consumes explicit pairs. Java obtains IDs from a producer iterator.

**Compared paths** · doc_values/tests.rs:2395–2406 ↔ Lucene90DocValuesConsumer.java:461–481, IndexedDISI.java:160–186

**Commits** · `b7f7e5fdc`

- tests.rs L2395 (`crates/lucene-codecs/src/doc_values/tests.rs#L2395`) · M52183, M52184

<a id="pcodecs25-pc25_numeric_dense"></a>
## Pc25 numeric dense

Check stored versions, dense presence and reconstruction of four numeric values after adding sparse support.

Default headers and one dense field only.

**Compared paths** · doc_values/tests.rs:2409–2436 ↔ Lucene90DocValuesConsumer.java:463–518, Lucene90DocValuesProducer.java:875–900

**Commits** · `b7f7e5fdc`

- tests.rs L2409 (`crates/lucene-codecs/src/doc_values/tests.rs#L2409`) · M52185

<a id="pcodecs25-pc25_file_helper"></a>
## Pc25 file helper

Read the named header with the supplied ID and empty suffix, require a version through the default writer version and retrieve the footer checksum. Return the parsed version.

The helper retrieves the footer without recomputing the whole file checksum.

**Compared paths** · doc_values/tests.rs:2441–2457, doc_values.rs:106–115 ↔ Lucene90DocValuesProducer.java:129–187

**Commits** · `59680da46`, `3dca853f7`

- tests.rs L2441 (`crates/lucene-codecs/src/doc_values/tests.rs#L2441`) · M52186

<a id="pcodecs25-pc25_set_flag"></a>
## Pc25 set flag

Supply an invalid multiplicity byte and expect a parse error instead of selecting either the single or multiple ordinal representation.

One invalid flag value, isolated from later decoding.

**Compared paths** · doc_values/tests.rs:2460–2477 ↔ Lucene90DocValuesProducer.java:450–466

**Commits** · `0a3a5b0ba`

- tests.rs L2460 (`crates/lucene-codecs/src/doc_values/tests.rs#L2460`) · M52187

<a id="pcodecs25-pc25_binary_schema"></a>
## Pc25 binary schema

Specialize the fixture field metadata for binary and sorted numeric columns before reading writer outputs.

Single-field schema construction, independent of segment field-number remapping.

**Compared paths** · doc_values/tests.rs:2479–2483,2563–2567 ↔ Lucene90DocValuesProducer.java:337–360

**Commits** · `02bb924da`

- tests.rs L2479 (`crates/lucene-codecs/src/doc_values/tests.rs#L2479`) · M52188, M52192

<a id="pcodecs25-pc25_sorted_numeric_cache"></a>
## Pc25 sorted numeric cache

Build 40,000 document pairs whose value width changes across blocks of 16,384 values. Check metadata and compare values during ascending, nonconsecutive and reverse reads, including IDs 8,191 and 8,192 and invalid bounds.

Read results constrain cache correctness without measuring block reloads.

**Compared paths** · doc_values/tests.rs:2486–2523, doc_values.rs:2903–3069 ↔ Lucene90DocValuesProducer.java:2008–2045,2544–2606

**Commits** · `690b512c4`

- tests.rs L2486 (`crates/lucene-codecs/src/doc_values/tests.rs#L2486`) · M52189

<a id="pcodecs25-pc25_gcd"></a>
## Pc25 gcd

Use Euclidean remainders over unsigned magnitudes as a reference for the local greatest-common-divisor function and the Rust math utility. Include deterministic signed pairs, zero and the minimum integer.

Java uses the binary GCD algorithm. This checks numerical agreement in Rust, independent of whether compression selects GCD.

**Compared paths** · doc_values/tests.rs:2528–2561 ↔ MathUtil.java:63–87, Lucene90DocValuesConsumer.java:421–432

**Commits** · `690b512c4`

- tests.rs L2528 (`crates/lucene-codecs/src/doc_values/tests.rs#L2528`) · M52190, M52191

<a id="pcodecs25-pc25_binary_fixed"></a>
## Pc25 binary fixed

Write three fixed-length byte strings, check metadata and compare individual reads. The later fixture checks that a full column still has dense presence after sparse support.

Fixed widths permit direct multiplication by the ordinal. Headers are inspected in the first fixture.

**Compared paths** · doc_values/tests.rs:2570–2595,2838–2858 ↔ Lucene90DocValuesConsumer.java:631–669, Lucene90DocValuesProducer.java:1320–1348

**Commits** · `02bb924da`, `00033ab9c`

- tests.rs L2570 (`crates/lucene-codecs/src/doc_values/tests.rs#L2570`) · M52193, M52204

<a id="pcodecs25-pc25_binary_addresses"></a>
## Pc25 binary addresses

Compare variable-length address metadata sizes at 100 and 1,000 documents and read the longer fixture back. Separately check variable-length strings including a present empty value.

At shift 16 both address arrays fit a single block. The size comparison applies within this range.

**Compared paths** · doc_values/tests.rs:2604–2654, doc_values.rs:134–152 ↔ Lucene90DocValuesConsumer.java:668–691, Lucene90DocValuesProducer.java:417–439

**Commits** · `eb76a889c`, `02bb924da`

- tests.rs L2604 (`crates/lucene-codecs/src/doc_values/tests.rs#L2604`) · M52194, M52195

<a id="pcodecs25-pc25_binary_sparse"></a>
## Pc25 binary sparse

Verify sparse fixed and varying byte values, including a present empty value, alternating IDs and absence at either end. The one-hit fixture samples at stride 37 and explicitly reads document 500.

Sparse ranks select value offsets. These are small columns and the one-hit checks sample absent documents.

**Compared paths** · doc_values/tests.rs:2671–2817 ↔ Lucene90DocValuesConsumer.java:648–688, Lucene90DocValuesProducer.java:1275–1319,1320–1474

**Commits** · `00033ab9c`

- tests.rs L2671 (`crates/lucene-codecs/src/doc_values/tests.rs#L2671`) · M52197, M52198, M52199, M52200, M52201

<a id="pcodecs25-pc25_binary_validate"></a>
## Pc25 binary validate

Check rejection of inconsistent dense length and of duplicate or out-of-range sparse document IDs.

Validation is specific to the Rust input arrays before serialization.

**Compared paths** · doc_values/tests.rs:2657–2668,2820–2835 ↔ Lucene90DocValuesConsumer.java:631–668

**Commits** · `02bb924da`, `00033ab9c`

- tests.rs L2657 (`crates/lucene-codecs/src/doc_values/tests.rs#L2657`) · M52196, M52202, M52203

<a id="pcodecs25-pc25_numeric_addresses"></a>
## Pc25 numeric addresses

Check document-to-value offsets over dense lists of lengths one, two, three and one. Check omission of addresses when every document is single-valued, and constant width zero while retaining both occurrences of seven per document.

Sorted numeric duplicates are meaningful. The dense regression after adding sparse output inspects the same list shape.

**Compared paths** · doc_values/tests.rs:2861–2926,3155–3183 ↔ Lucene90DocValuesConsumer.java:923–957, Lucene90DocValuesProducer.java:498–509,2008–2027

**Commits** · `02bb924da`, `530457c6b`

- tests.rs L2861 (`crates/lucene-codecs/src/doc_values/tests.rs#L2861`) · M52205, M52206, M52207, M52218

<a id="pcodecs25-pc25_numeric_blocks"></a>
## Pc25 numeric blocks

Create three full value blocks and 200 trailing values, sorted within each pair. Check varying-width metadata, GCD three and every pair. Check a uniform pattern retains a single width and compare bit-cost estimates on three small inputs.

Examples on both sides of the ten percent savings rule without isolating the exact threshold.

**Compared paths** · doc_values/tests.rs:2933–2977, doc_values/numeric_body.rs:102–145 ↔ Lucene90DocValuesConsumer.java:501–540,567–627

**Commits** · `0626c17f3`

- tests.rs L2933 (`crates/lucene-codecs/src/doc_values/tests.rs#L2933`) · M52208

<a id="pcodecs25-pc25_numeric_sparse_lists"></a>
## Pc25 numeric sparse lists

Read sparse sorted numeric singletons at alternating IDs and with the first or last ID missing. A separate six-document column checks actual lists and gaps via per-present-document addresses.

These assertions distinguish empty results for absent IDs from nonempty lists.

**Compared paths** · doc_values/tests.rs:2990–3071,3096–3120 ↔ Lucene90DocValuesConsumer.java:465–481,923–957, Lucene90DocValuesProducer.java:2008–2027,2189–2213

**Commits** · `530457c6b`

- tests.rs L2990 (`crates/lucene-codecs/src/doc_values/tests.rs#L2990`) · M52210, M52211, M52212, M52214

<a id="pcodecs25-pc25_numeric_sparse_single"></a>
## Pc25 numeric sparse single

Write one sorted numeric list containing seven, eight and nine at ID 500 among 1,000 documents. Parse metadata and read documents at stride 37 from zero.

The effective sample includes ID 481 followed by 518. The separate small mixed-list case reads populated rows.

**Compared paths** · doc_values/tests.rs:3074–3093 ↔ Lucene90DocValuesProducer.java:2008–2027,2189–2213

**Commits** · `530457c6b`

- tests.rs L3074 (`crates/lucene-codecs/src/doc_values/tests.rs#L3074`) · M52213

<a id="pcodecs25-pc25_numeric_list_validate"></a>
## Pc25 numeric list validate

Check rejection of empty rows supplied as present in dense or sparse lists and of duplicate or out-of-range sparse IDs.

The explicit Rust row contract corresponds to positive counts for documents visited by the Java producer.

**Compared paths** · doc_values/tests.rs:2980–2985,3123–3152 ↔ Lucene90DocValuesConsumer.java:410–444,923–957

**Commits** · `02bb924da`, `530457c6b`

- tests.rs L2980 (`crates/lucene-codecs/src/doc_values/tests.rs#L2980`) · M52209, M52215, M52216, M52217

<a id="pcodecs25-pc25_numeric_range"></a>
## Pc25 numeric range

Check rejection of inconsistent address endpoints relative to the declared number of sorted numeric values before returning a value list.

Synthetic address metadata. This isolates a reader bound rather than a normal writer shape.

**Compared paths** · doc_values/tests.rs:3233–3282 ↔ Lucene90DocValuesProducer.java:498–509,2008–2029

**Commits** · `eb76a889c`

- tests.rs L3233 (`crates/lucene-codecs/src/doc_values/tests.rs#L3233`) · M52223

<a id="pcodecs25-pc25_metadata_sweep"></a>
## Pc25 metadata sweep

Inspect the existing metadata and data error-handling fixture. It updates footer checksums, parses metadata, retrieves the data footer and invokes typed accessors for field number zero. The assertions track 4,298 cases and a minimum of 2,100 rejections.

The mixed sparse fixture assigns numbers zero through three. Its ordinary field zero is binary. A completed read is not compared to a value oracle here.

**Compared paths** · doc_values/tests.rs:3287–3457 ↔ Lucene90DocValuesProducer.java:338–360,388–509,2522–2535

**Commits** · `eb76a889c`

- tests.rs L3287 (`crates/lucene-codecs/src/doc_values/tests.rs#L3287`) · M52224, M52225

<a id="pcodecs25-pc25_sorted_helper"></a>
## Pc25 sorted helper

Create sorted field metadata, parse its entry and resolve optional per-document ordinals by indexing an eagerly decoded dictionary. Dense and sparse helper results own the selected byte strings.

The helpers materialize the vocabulary for verification. Java lookupOrd repositions a terms enumerator.

**Compared paths** · doc_values/tests.rs:3187–3196,3459–3472,3602–3615 ↔ Lucene90DocValuesProducer.java:441–448,1476–1498,1689–1711

**Commits** · `4f078d7a4`, `b4de74e2c`

- tests.rs L3187 (`crates/lucene-codecs/src/doc_values/tests.rs#L3187`) · M52219, M52220, M52226, M52233

<a id="pcodecs25-pc25_sorted_dense"></a>
## Pc25 sorted dense

Check the sorted unique dictionary and reassignment of repeated values, constant ordinals with zero bits, and present zero-length strings. Revisit dense presence and IDs after adding sparse support.

Small vocabularies. The larger dictionary cases are separate.

**Compared paths** · doc_values/tests.rs:3475–3532,3741–3774 ↔ Lucene90DocValuesConsumer.java:693–712,762–811, Lucene90DocValuesProducer.java:1476–1498

**Commits** · `4f078d7a4`, `b4de74e2c`

- tests.rs L3475 (`crates/lucene-codecs/src/doc_values/tests.rs#L3475`) · M52227, M52228, M52229, M52240

<a id="pcodecs25-pc25_sorted_blocks"></a>
## Pc25 sorted blocks

Reverse the document order of 300 and 2,200 zero-padded keys, spanning multiple LZ4 blocks. Check dictionary length, strict ordering and reconstruction of all assigned ordinals.

The larger writer input crosses sample ordinals 1,024 and 2,048. These assertions read forward dictionary entries. A separate fixture at tests.rs:4854–4909 uses term seeks.

**Compared paths** · doc_values/tests.rs:3535–3584, terms_dict.rs:655–667 ↔ Lucene90DocValuesConsumer.java:762–811,866–913, Lucene90DocValuesProducer.java:1921–1945

**Commits** · `4f078d7a4`

- tests.rs L3535 (`crates/lucene-codecs/src/doc_values/tests.rs#L3535`) · M52230, M52231

<a id="pcodecs25-pc25_sorted_validate"></a>
## Pc25 sorted validate

Check writer errors for inconsistent dense sorted column length or sparse IDs repeated or outside the document range.

The Java producer obtains ordered IDs through an iterator instead of accepting a slice of pairs.

**Compared paths** · doc_values/tests.rs:3587–3598,3723–3738 ↔ Lucene90DocValuesConsumer.java:693–712,402–417

**Commits** · `4f078d7a4`, `b4de74e2c`

- tests.rs L3587 (`crates/lucene-codecs/src/doc_values/tests.rs#L3587`) · M52232, M52238, M52239

<a id="pcodecs25-pc25_sorted_sparse"></a>
## Pc25 sorted sparse

Resolve sparse sorted ordinals for alternating present documents and either missing endpoint. In the 1,000-document sample, check a stride of 37 plus the only populated ID 500 explicitly.

These small presence sets exercise sparse rank conversion. The largest fixture samples gaps.

**Compared paths** · doc_values/tests.rs:3618–3720 ↔ Lucene90DocValuesProducer.java:1481–1529,1689–1711, IndexedDISI.java:485–503

**Commits** · `b4de74e2c`

- tests.rs L3618 (`crates/lucene-codecs/src/doc_values/tests.rs#L3618`) · M52234, M52235, M52236, M52237

<a id="pcodecs25-pc25_set_helper"></a>
## Pc25 set helper

Create sorted set metadata, parse the variant, decode the vocabulary and resolve either one optional ordinal or a list of ordinals to owned values per document.

The helper uses the resulting bytes to compare both layouts without measuring cursor cost.

**Compared paths** · doc_values/tests.rs:3778–3826 ↔ Lucene90DocValuesProducer.java:450–466,1731–1743,2296–2320

**Commits** · `61ac41945`

- tests.rs L3778 (`crates/lucene-codecs/src/doc_values/tests.rs#L3778`) · M52241, M52242, M52243

<a id="pcodecs25-pc25_set_multiple"></a>
## Pc25 set multiple

Check reuse of one sorted dictionary across documents, elimination of duplicates within a document and differing numbers of ordinals per row. The fixtures include genuine multi-valued rows.

Java consumes previously sorted unique ordinals. The Rust helper accepts raw input values.

**Compared paths** · doc_values/tests.rs:3829–3863,3886–3938 ↔ Lucene90DocValuesConsumer.java:959–1015, Lucene90DocValuesProducer.java:2296–2335

**Commits** · `61ac41945`

- tests.rs L3829 (`crates/lucene-codecs/src/doc_values/tests.rs#L3829`) · M52244, M52246, M52247

<a id="pcodecs25-pc25_set_single"></a>
## Pc25 set single

Verify that five documents each containing a single identical value select the Single representation and resolve consistently.

This covers constant ordinals in the collapsed layout.

**Compared paths** · doc_values/tests.rs:3866–3883 ↔ Lucene90DocValuesConsumer.java:959–996, Lucene90DocValuesProducer.java:2296–2301

**Commits** · `61ac41945`

- tests.rs L3866 (`crates/lucene-codecs/src/doc_values/tests.rs#L3866`) · M52245

<a id="pcodecs25-pc25_set_blocks"></a>
## Pc25 set blocks

Group 2,200 reverse-ordered terms into pairs and require a Multi entry. Check full dictionary order and compare all resolved rows to independently sorted and deduplicated raw values.

The writer emits multiple reverse samples. Resolution uses sequential vocabulary decoding here.

**Compared paths** · doc_values/tests.rs:3941–3982, terms_dict.rs:655–667 ↔ Lucene90DocValuesConsumer.java:762–811,866–913, Lucene90DocValuesProducer.java:1921–1945

**Commits** · `61ac41945`

- tests.rs L3941 (`crates/lucene-codecs/src/doc_values/tests.rs#L3941`) · M52248

<a id="pcodecs25-pc25_set_validate"></a>
## Pc25 set validate

Check errors for an empty dense value set, inconsistent dense length and duplicate document IDs supplied to the sparse writer.

Java checks positive counts on present documents while testing singleton eligibility.

**Compared paths** · doc_values/tests.rs:3985–4005,4146–4157 ↔ Lucene90DocValuesConsumer.java:959–981

**Commits** · `61ac41945`, `7fa19391b`

- tests.rs L3985 (`crates/lucene-codecs/src/doc_values/tests.rs#L3985`) · M52249, M52250, M52256

<a id="pcodecs25-pc25_set_sparse"></a>
## Pc25 set sparse

Check alternating sparse singleton sets with header and layout assertions, missing endpoints and a column populated only at ID 42 of 100. Compare resolved values and absent rows.

Sparsity in document IDs is independent of whether any present row contains several values.

**Compared paths** · doc_values/tests.rs:4010–4110 ↔ Lucene90DocValuesConsumer.java:976–996, Lucene90DocValuesProducer.java:2296–2301, IndexedDISI.java:485–503

**Commits** · `7fa19391b`

- tests.rs L4010 (`crates/lucene-codecs/src/doc_values/tests.rs#L4010`) · M52251, M52252, M52253, M52254

<a id="pcodecs25-pc25_set_sparse_lists"></a>
## Pc25 set sparse lists

Write unsorted repeated raw values in a populated document and a singleton separated by a gap. Check resolved results with duplicates removed and bytes ordered within each list.

Small mixed-cardinality case. Missing IDs resolve to empty lists.

**Compared paths** · doc_values/tests.rs:4113–4143 ↔ Lucene90DocValuesConsumer.java:959–1015, Lucene90DocValuesProducer.java:2296–2326

**Commits** · `7fa19391b`

- tests.rs L4113 (`crates/lucene-codecs/src/doc_values/tests.rs#L4113`) · M52255

