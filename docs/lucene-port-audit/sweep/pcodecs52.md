# Packed streams and per-field format routing

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs52-pc52_54341"></a>
## Pc52 54341

Expose width and format, guard counts and append into the bulk buffer. Full buffers flush before incrementing the ordinal.

Fit and finish rely on debug assertions.

**Compared paths** · packed_ints.rs:209–241 vs PackedWriter.java:51–68

**Commits** · `aa3e879ae`

- packed_ints.rs L209 (`crates/lucene-codecs/src/packed_ints.rs#L209`) · M54341, M54342, M54343

<a id="pcodecs52-pc52_54344"></a>
## Pc52 54344

Pad known counts, encode allocated iterations and emit occupied bytes. Zero scratch and report written minus one.

Exact multiples trigger another empty flush.

**Compared paths** · packed_ints.rs:244–274 vs PackedWriter.java:70–93

**Commits** · `aa3e879ae`

- packed_ints.rs L244 (`crates/lucene-codecs/src/packed_ints.rs#L244`) · M54344, M54345, M54346

<a id="pcodecs52-pc52_54347"></a>
## Pc52 54347

Check version, support and available bytes then allocate buffers and expose size, width and ordinal.

Truncated data is refused earlier.

**Compared paths** · packed_ints.rs:300–362 vs PackedReaderIterator.java:35–53

**Commits** · `aa3e879ae`

- packed_ints.rs L300 (`crates/lucene-codecs/src/packed_ints.rs#L300`) · M54347, M54348, M54349, M54350

<a id="pcodecs52-pc52_54351"></a>
## Pc52 54351

Advance past the previous slice, zero-pad tail and expose remaining values. Scalar consumption advances offset and reduces outstanding length.

Borrowed results.

**Compared paths** · packed_ints.rs:366–415 vs PackedReaderIterator.java:56–85

**Commits** · `aa3e879ae`

- packed_ints.rs L366 (`crates/lucene-codecs/src/packed_ints.rs#L366`) · M54351, M54352

<a id="pcodecs52-pc52_54353"></a>
## Pc52 54353

Check widths and physical bounds then mask a low-first slot in a little-endian word.

Logical index validity is a caller condition as in PackedInts.Reader.

**Compared paths** · packed_ints.rs:433–480 vs DirectPacked64SingleBlockReader.java:30–50

**Commits** · `aa3e879ae`

- packed_ints.rs L433 (`crates/lucene-codecs/src/packed_ints.rs#L433`) · M54353, M54354, M54355

<a id="pcodecs52-pc52_54356"></a>
## Pc52 54356

Render default or supplied format name with decimal suffix.

Fresh group without update prefix.

**Compared paths** · per_field_doc_values.rs:37–55 vs PerFieldDocValuesFormat.java:191–226

**Commits** · `714905005`, `fbe0f2264`

- per_field_doc_values.rs L37 (`crates/lucene-codecs/src/per_field_doc_values.rs#L37`) · M54356, M54357

<a id="pcodecs52-pc52_54358"></a>
## Pc52 54358

Append fields by first-seen configuration and count previous groups with same name. Search field lists for reverse lookup.

Equal settings share an instance unless explicitly numbered.

**Compared paths** · per_field_doc_values.rs:62–94 vs PerFieldDocValuesFormat.java:191–234

**Commits** · `714905005`, `fbe0f2264`

- per_field_doc_values.rs L62 (`crates/lucene-codecs/src/per_field_doc_values.rs#L62`) · M54358, M54359

<a id="pcodecs52-pc52_54360"></a>
## Pc52 54360

Verify first-use order, reuse, missing numbers, empty input and interval boundary at two.

Different configurations do not exercise equal but separately numbered instances.

**Compared paths** · per_field_doc_values.rs:101–147 vs PerFieldDocValuesFormat.java:191–234 and Lucene90DocValuesFormat.java:147–160

**Commits** · `714905005`, `fbe0f2264`

- per_field_doc_values.rs L101 (`crates/lucene-codecs/src/per_field_doc_values.rs#L101`) · M54360, M54361

<a id="pcodecs52-pc52_54363"></a>
## Pc52 54363

Use graph defaults and validate connection and beam limits. The version pin reversed an earlier lower bound change.

Pinned Java accepts one connection.

**Compared paths** · per_field_knn_vectors.rs:229–253 vs Lucene99HnswVectorsFormat.java:102–115,271–285

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L229 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L229`) · M54363, M54364

<a id="pcodecs52-pc52_54382"></a>
## Pc52 54382

Reuse graph validation for raw, Hamming, half and scalar HNSW. Flat scalar records only encoding.

Specialized storage variants extend the stock family.

**Compared paths** · per_field_knn_vectors.rs:569–613 vs Lucene99HnswVectorsFormat.java:271–285 and Lucene104HnswScalarQuantizedVectorsFormat.java

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L569 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L569`) · M54382, M54383, M54384, M54385, M54386

<a id="pcodecs52-pc52_54387"></a>
## Pc52 54387

Keep outer wrapper name while recursively resolving file layout and graph or scalar parameters.

Faiss parameters use separate accessors.

**Compared paths** · per_field_knn_vectors.rs:617–703 vs PerFieldKnnVectorsFormat.java:144–175

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L617 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L617`) · M54387, M54388, M54389, M54390, M54391

<a id="pcodecs52-pc52_54392"></a>
## Pc52 54392

Register named wrappers under a write lock and search built-ins, plugin names then custom entries.

Lookup returns a representative format, not original per-field tuning.

**Compared paths** · per_field_knn_vectors.rs:732–809 vs KnnVectorsFormat.java:65–90 and NamedSPILoader.java:65–101

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L732 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L732`) · M54392, M54393

<a id="pcodecs52-pc52_54394"></a>
## Pc52 54394

Direct mode emits one unsuffixed group unless empty. Routed mode assigns first-use suffixes by format name.

Equality is structural.

**Compared paths** · per_field_knn_vectors.rs:828–880 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L828 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L828`) · M54394, M54395, M54396

<a id="pcodecs52-pc52_54397"></a>
## Pc52 54397

Verify two names, distinct graph configurations, reuse and unsuffixed direct grouping.

Small group count.

**Compared paths** · per_field_knn_vectors.rs:887–918 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L887 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L887`) · M54397

<a id="pcodecs52-pc52_54399"></a>
## Pc52 54399

Check graph boundaries, defaults and scalar variants.

Matches pinned minimum of one.

**Compared paths** · per_field_knn_vectors.rs:959–981 vs Lucene99HnswVectorsFormat.java:271–285

**Commits** · `9743511bc`, `15e7c6fc0`, `f52e66566`

- per_field_knn_vectors.rs L959 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L959`) · M54399

<a id="pcodecs52-pc52_54362"></a>
## Pc52 54362

Recognize shared-model PQ and flat wire codes.

Rust extension to Java routing.

**Compared paths** · per_field_knn_vectors.rs:107–109 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `448730646`, `9e3783af4`, `3d3810ea2`, `9c81024f5`, `8bb64e2be`

- per_field_knn_vectors.rs L107 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L107`) · M54362

<a id="pcodecs52-pc52_54365"></a>
## Pc52 54365

Constrain cluster size and rerank encoding, separate model quantizers and require explicit product parameters. Accessors recover the matching variant.

No stock IVF constructor counterpart.

**Compared paths** · per_field_knn_vectors.rs:258–344 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `448730646`, `9e3783af4`, `3d3810ea2`, `9c81024f5`, `8bb64e2be`

- per_field_knn_vectors.rs L258 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L258`) · M54365, M54366, M54367, M54368, M54369

<a id="pcodecs52-pc52_54401"></a>
## Pc52 54401

Verify both shared models, no cluster size and invalid encodings.

Parameter checks only.

**Compared paths** · per_field_knn_vectors.rs:1003–1023 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `448730646`, `9e3783af4`, `3d3810ea2`, `9c81024f5`, `8bb64e2be`

- per_field_knn_vectors.rs L1003 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L1003`) · M54401

<a id="pcodecs52-pc52_54370"></a>
## Pc52 54370

Validate graph and quantizer compatibility for compressed and disk HNSW, excluding automatic, product-only and model choices.

Extended layouts outside stock Java.

**Compared paths** · per_field_knn_vectors.rs:348–410 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `debf2c167`, `38a938f4b`, `939677034`, `ac09092dc`, `61b469070`

- per_field_knn_vectors.rs L348 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L348`) · M54370, M54371, M54372, M54373

<a id="pcodecs52-pc52_54374"></a>
## Pc52 54374

Replace the quantizer on IVF or either coded graph with bounded product parameters and recover them from the file layout.

Dimension compatibility is outside this helper.

**Compared paths** · per_field_knn_vectors.rs:416–470 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `debf2c167`, `38a938f4b`, `939677034`, `ac09092dc`, `61b469070`

- per_field_knn_vectors.rs L416 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L416`) · M54374, M54375

<a id="pcodecs52-pc52_54376"></a>
## Pc52 54376

Separate IVF list limits from graph degree limits. Select stock layout or PQ, enforcing eight-bit HNSW codes, and report settings.

Faiss extensions have no stock Lucene equivalent.

**Compared paths** · per_field_knn_vectors.rs:474–566 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `debf2c167`, `38a938f4b`, `939677034`, `ac09092dc`, `61b469070`

- per_field_knn_vectors.rs L474 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L474`) · M54376, M54377, M54378, M54379, M54380, M54381

<a id="pcodecs52-pc52_54398"></a>
## Pc52 54398

Check product replacement across three layouts, invalid bounds and bare wire codes.

No serialized data asserted.

**Compared paths** · per_field_knn_vectors.rs:921–956 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `debf2c167`, `38a938f4b`, `939677034`, `ac09092dc`, `61b469070`

- per_field_knn_vectors.rs L921 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L921`) · M54398

<a id="pcodecs52-pc52_54400"></a>
## Pc52 54400

Check disk graph identity, invalid automatic choices and lookup by name.

Registry-level checks.

**Compared paths** · per_field_knn_vectors.rs:984–1000 vs PerFieldKnnVectorsFormat.java:144–180

**Commits** · `debf2c167`, `38a938f4b`, `939677034`, `ac09092dc`, `61b469070`

- per_field_knn_vectors.rs L984 (`crates/lucene-codecs/src/per_field_knn_vectors.rs#L984`) · M54400

<a id="pcodecs52-pc52_54402"></a>
## Pc52 54402

Verify missing routed markers for termless, SimpleText and binary fields, loose and compound names and incomplete attributes.

Marker existence only.

**Compared paths** · per_field_postings/tests.rs:11–83 vs PerFieldPostingsFormat.java:296–323

**Commits** · `03b6c7c59`, `f87be8332`, `3352b1e28`, `4ba88df68`

- tests.rs L11 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L11`) · M54402, M54403

<a id="pcodecs52-pc52_54404"></a>
## Pc52 54404

Use supplementary and private-use characters to check UTF-16 ordering and map results to input order. Generate two-document term lists.

Synthetic field fixture.

**Compared paths** · per_field_postings/tests.rs:86–131 vs PerFieldPostingsFormat.java:204–251

**Commits** · `03b6c7c59`, `f87be8332`, `3352b1e28`, `4ba88df68`

- tests.rs L86 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L86`) · M54404, M54405

<a id="pcodecs52-pc52_54407"></a>
## Pc52 54407

Check segment-wide positions and payment streams and the two additional metadata longs despite docs-only input.

Inspects framing sizes.

**Compared paths** · per_field_postings/tests.rs:187–224 vs Lucene104PostingsWriter.java:165–190,720–724

**Commits** · `03b6c7c59`, `f87be8332`, `3352b1e28`, `4ba88df68`

- tests.rs L187 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L187`) · M54407

<a id="pcodecs52-pc52_54408"></a>
## Pc52 54408

Check group order, segment flags, invalid settings, both combined readers, shared ownership, duplicate groups and marker filtering.

Retrieval samples one term per field.

**Compared paths** · per_field_postings/tests.rs:230–377 vs PerFieldPostingsFormat.java:204–251,296–323

**Commits** · `03b6c7c59`, `f87be8332`, `3352b1e28`, `4ba88df68`

- tests.rs L230 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L230`) · M54408

<a id="pcodecs52-pc52_54406"></a>
## Pc52 54406

Check supported historical completion names, delegates and older exclusions.

Tests lookup only.

**Compared paths** · per_field_postings/tests.rs:136–179 vs CompletionFieldsConsumer.java:61–90

**Commits** · `03b6c7c59`, `eba8f88d4`, `d410b0552`

- tests.rs L136 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L136`) · M54406

<a id="pcodecs52-pc52_54409"></a>
## Pc52 54409

Build suggestion payloads and route two completion fields alongside text. Reopen completion files and inspect delegate and suggester presence.

Delegate field statistics not checked.

**Compared paths** · per_field_postings/tests.rs:381–478 vs CompletionFieldsConsumer.java:89–114,209–222

**Commits** · `03b6c7c59`, `eba8f88d4`, `d410b0552`

- tests.rs L381 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L381`) · M54409, M54410, M54411

<a id="pcodecs52-pc52_54412"></a>
## Pc52 54412

Reject missing payloads, mixed types and length or trailing-byte discrepancies.

Rust validates flattened runs explicitly.

**Compared paths** · per_field_postings/tests.rs:484–534 vs CompletionFieldsConsumer.java:209–226

**Commits** · `03b6c7c59`, `eba8f88d4`, `d410b0552`

- tests.rs L484 (`crates/lucene-codecs/src/per_field_postings/tests.rs#L484`) · M54412, M54413

<a id="pcodecs52-pc52_54414"></a>
## Pc52 54414

Require paired attributes for routed indexed fields and find a matching dictionary marker by extension.

Scans candidate names per routed field.

**Compared paths** · per_field_postings.rs:60–103 vs PerFieldPostingsFormat.java:296–323

**Commits** · `f87be8332`, `359f5273c`, `eba8f88d4`, `4ba88df68`

- per_field_postings.rs L60 (`crates/lucene-codecs/src/per_field_postings.rs#L60`) · M54414

<a id="pcodecs52-pc52_54415"></a>
## Pc52 54415

Recognize five completion names and split the final suffix component.

Helper identifies format without parsing numeric suffix.

**Compared paths** · per_field_postings.rs:129–138 vs PerFieldPostingsFormat.java:304–315

**Commits** · `f87be8332`, `359f5273c`, `eba8f88d4`, `4ba88df68`

- per_field_postings.rs L129 (`crates/lucene-codecs/src/per_field_postings.rs#L129`) · M54415, M54416

<a id="pcodecs52-pc52_54417"></a>
## Pc52 54417

Compare built-in variants or dictionary addresses and compose decimal suffixes.

Address equality alone is the dictionary discriminator.

**Compared paths** · per_field_postings.rs:157–172 vs PerFieldPostingsFormat.java:204–251

**Commits** · `f87be8332`, `359f5273c`, `eba8f88d4`, `4ba88df68`

- per_field_postings.rs L157 (`crates/lucene-codecs/src/per_field_postings.rs#L157`) · M54417, M54418

<a id="pcodecs52-pc52_54419"></a>
## Pc52 54419

Initialize default block sizes or validate supplied sizes before returning a routed non-wrapper.

No alternate format selected.

**Compared paths** · per_field_postings.rs:203–235 vs Lucene104PostingsFormat.java:380–404

**Commits** · `f87be8332`, `359f5273c`, `eba8f88d4`, `4ba88df68`

- per_field_postings.rs L203 (`crates/lucene-codecs/src/per_field_postings.rs#L203`) · M54419, M54420

