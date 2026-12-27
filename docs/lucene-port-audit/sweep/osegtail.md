# Segment, text and skip adapters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="osegtail-osegtail-leaf-context"></a>
## Osegtail leaf context

Map segments to borrowed subreaders in order. The common composite walk assigns ordinals and cumulative bases while constructing a leaf list. Java caches an initialized context.

Rust returns owned lists. Work scales with the number of leaves.

**Compared paths** · IndexReader.java:417–419, CompositeReader.java:90–101, CompositeReaderContext.java:62–79 and reader/segment.rs:1911–1913,1920–1925, reader/mod.rs:1284–1306

**Commits** · `2066cf8ba`

- segment.rs L1911 (`crates/lucene-search/src/reader/segment.rs#L1911`) · M80230, M80232

<a id="osegtail-osegtail-cache-handles"></a>
## Osegtail cache handles

Borrow the directory cache helper. The separate handle factory clones segment descriptors and puts each clone behind a new trait-object Arc. Most file data and segment caches are shared.

One wrapper allocation per segment. Descriptor identity and underlying reader cache identity are distinct.

**Compared paths** · StandardDirectoryReader.java:654–681, ParallelCompositeReader.java:116–136 and reader/segment.rs:1914–1916,1926–1931, directory_reader.rs:160–250

**Commits** · `2066cf8ba`

- segment.rs L1914 (`crates/lucene-search/src/reader/segment.rs#L1914`) · M80231, M80233

<a id="osegtail-osegtail-text-dictionary"></a>
## Osegtail text dictionary

Translate codec errors through the directory reader. Initialize an unpositioned FST cursor with the positions capability and forward term count, frequency sums and document coverage.

Opening the dictionary is separate from these metadata accesses. Stored sums describe the indexed field.

**Compared paths** · SimpleTextFieldsReader.java:647–706,754–781 and reader/simpletext.rs:21–46, codecs/simpletext/fields_reader.rs:308–340

**Commits** · `ac04e49f8`, `a907c09a4`

- simpletext.rs L21 (`crates/lucene-search/src/reader/simpletext.rs#L21`) · M80234, M80235, M80236, M80237, M80238, M80239

<a id="osegtail-osegtail-text-features"></a>
## Osegtail text features

Report whether the field stores frequencies, positions, offsets and payloads by forwarding each feature flag to the codec.

The presence of a feature on the field does not mean every occurrence supplies it.

**Compared paths** · SimpleTextFieldsReader.java:784–804 and reader/simpletext.rs:47–58, codecs/simpletext/fields_reader.rs:341–358

**Commits** · `ac04e49f8`, `a907c09a4`

- simpletext.rs L47 (`crates/lucene-search/src/reader/simpletext.rs#L47`) · M80240, M80241, M80242, M80243

<a id="osegtail-osegtail-text-seeks"></a>
## Osegtail text seeks

Successful next and exact seek position the cursor. A ceiling seek also positions it on the first larger term when available. The wrapper borrows current bytes and guards unpositioned access.

Exact absence and end clear the wrapper position.

**Compared paths** · SimpleTextFieldsReader.java:126–211 and reader/simpletext.rs:68–95, codecs/simpletext/fields_reader.rs:390–463

**Commits** · `ac04e49f8`, `a907c09a4`

- simpletext.rs L68 (`crates/lucene-search/src/reader/simpletext.rs#L68`) · M80244, M80245, M80246, M80247, M80248

<a id="osegtail-osegtail-text-stats"></a>
## Osegtail text stats

Check position before reading cached document and total frequencies. The codec returns document frequency for DOCS fields. Both ordinal APIs delegate to unsupported operations.

Dictionary access remains byte-addressed. Ordinals in sorted doc values are separate.

**Compared paths** · SimpleTextFieldsReader.java:213–231 and reader/simpletext.rs:96–103,146–151, codecs/simpletext/fields_reader.rs:470–494

**Commits** · `ac04e49f8`, `a907c09a4`

- simpletext.rs L96 (`crates/lucene-search/src/reader/simpletext.rs#L96`) · M80249, M80250, M80252, M80253

<a id="osegtail-osegtail-text-postings"></a>
## Osegtail text postings

Map six feature requests to codec flags. Drain IDs and frequencies, substituting one when frequencies were not requested. For positional requests, group occurrences by document and copy offsets and payloads into owned postings.

Storage scales with documents plus requested occurrences and payload bytes. This public adapter is separate from the search scorer cursor.

**Compared paths** · SimpleTextFieldsReader.java:233–266,339–402 and reader/simpletext.rs:104–145, reader/mod.rs:21–26, codecs/simpletext/fields_reader.rs:503–539

**Commits** · `ac04e49f8`, `a907c09a4`

- simpletext.rs L104 (`crates/lucene-search/src/reader/simpletext.rs#L104`) · M80251

<a id="osegtail-osegtail-text-number"></a>
## Osegtail text number

Start with a zero cache. On successful movement parse the numeric delta plus origin and store the result. Clear on misses and exhaustion. The getter itself cannot fail.

Java can defer reading until the getter. Rust surfaces decoding failure during cursor movement.

**Compared paths** · SimpleTextDocValuesReader.java:239–320,327–374 and reader/simpletext.rs:156–218, codecs/simpletext/doc_values_reader.rs:614–678

**Commits** · `ac04e49f8`, `e4c7ec1f6`

- simpletext.rs L203 (`crates/lucene-search/src/reader/simpletext.rs#L203`) · M80254, M80255, M80256, M80257

<a id="osegtail-osegtail-text-bytes"></a>
## Osegtail text bytes

A successful positioning decodes a binary record from hexadecimal text into an owned vector. Clear it on a miss. The infallible getter borrows cached bytes.

Java reads the length and presence during positioning and decodes the value on request.

**Compared paths** · SimpleTextDocValuesReader.java:375–462,491–551 and reader/simpletext.rs:156–196,226–244, codecs/simpletext/doc_values_reader.rs:716–744

**Commits** · `ac04e49f8`, `e4c7ec1f6`, `a907c09a4`

- simpletext.rs L226 (`crates/lucene-search/src/reader/simpletext.rs#L226`) · M80258, M80259, M80260, M80261

<a id="osegtail-osegtail-text-sorted"></a>
## Osegtail text sorted

Movement needs no extra load or clearing. Delegate ordinal and dictionary size. Copy the key for ordinal lookup and return a negative insertion-point encoding for absent terms after dictionary search.

Costs depend on dictionary lookup and key length.

**Compared paths** · SimpleTextDocValuesReader.java:557–668, SortedDocValues.java:69–90 and reader/simpletext.rs:251–279, codecs/simpletext/doc_values_reader.rs:748–788,841–883

**Commits** · `ac04e49f8`, `e4c7ec1f6`

- simpletext.rs L251 (`crates/lucene-search/src/reader/simpletext.rs#L251`) · M80262, M80263, M80264, M80265, M80266, M80267, M80268

<a id="osegtail-osegtail-text-sorted-numeric"></a>
## Osegtail text sorted numeric

Cache zero initially and on misses. Successful movement loads a comma-separated record, checks the value count fits i32 and exposes successive numbers through the codec cursor.

The checked count helper is shared with sorted sets. Singleton metadata is separate.

**Compared paths** · SimpleTextDocValuesReader.java:675–764 and reader/simpletext.rs:287–305,350–354, codecs/simpletext/doc_values_reader.rs:938–978

**Commits** · `ac04e49f8`, `e4c7ec1f6`

- simpletext.rs L287 (`crates/lucene-search/src/reader/simpletext.rs#L287`) · M80269, M80270, M80271, M80272, M80273, M80282

<a id="osegtail-osegtail-text-set"></a>
## Osegtail text set

Cache ordinal count after movement and reset it on misses. Parse successive ordinals from the parts. Forward dictionary count, copy key bytes and translate insertion points for absent terms.

Document cardinality is separate from total dictionary size.

**Compared paths** · SimpleTextDocValuesReader.java:768–891, SortedSetDocValues.java:76–96 and reader/simpletext.rs:313–347, codecs/simpletext/doc_values_reader.rs:1051–1113

**Commits** · `ac04e49f8`, `e4c7ec1f6`

- simpletext.rs L313 (`crates/lucene-search/src/reader/simpletext.rs#L313`) · M80274, M80275, M80276, M80277, M80278, M80279, M80280, M80281

<a id="osegtail-osegtail-text-vectors"></a>
## Osegtail text vectors

Float and byte adapters delegate dimension and size. Convert ordinals to array indices, check for missing rows and return a document ID or an owned row. Invalid ordinals produce argument errors.

Rows are copied from an already loaded flat array. Work per returned vector scales with dimension.

**Compared paths** · SimpleTextKnnVectorsReader.java:325–358,423–461 and reader/simpletext.rs:365–410, codecs/simpletext/knn_vectors_reader.rs:411–458

**Commits** · `ac04e49f8`, `b8122d02d`

- simpletext.rs L365 (`crates/lucene-search/src/reader/simpletext.rs#L365`) · M80283, M80284, M80285, M80286, M80287, M80288, M80289, M80290, M80291

<a id="osegtail-osegtail-text-intersection"></a>
## Osegtail text intersection

Bridge the dynamic visitor into tree intersection and estimation. Skip outside cells, accept document IDs for inside cells and descend through crossings.

The crossing leaf estimate uses half the points rounded up. It is not an exact count.

**Compared paths** · PointValues.java:348–395,415–443 and reader/simpletext.rs:414–423, codecs/simpletext/bkd_reader.rs:197–266

**Commits** · `ac04e49f8`, `dec2598cf`

- simpletext.rs L414 (`crates/lucene-search/src/reader/simpletext.rs#L414`) · M80292, M80293

<a id="osegtail-osegtail-text-point-metadata"></a>
## Osegtail text point metadata

Borrow packed minima and maxima, report total and indexed dimensions, bytes per dimension, point count and document count from codec metadata.

Java copies bound arrays. Multiple points can belong to one document.

**Compared paths** · SimpleTextBKDReader.java:438–467 and reader/simpletext.rs:424–444, codecs/simpletext/bkd_reader.rs:148–183

**Commits** · `ac04e49f8`, `dec2598cf`

- simpletext.rs L424 (`crates/lucene-search/src/reader/simpletext.rs#L424`) · M80294, M80295, M80296, M80297, M80298, M80299, M80300

<a id="osegtail-osegtail-text-fixtures"></a>
## Osegtail text fixtures

Construct two documents with one numeric value 7. Check cache clearing after misses and exhaustion, error propagation for three positioning calls after corrupting a record and count conversion at zero, maximum and overflow.

Source review of fixture intent only. Error timing follows the Rust movement API.

**Compared paths** · SimpleTextDocValuesReader.java:239–320,327–374, NumericDocValues.java:31–37 and reader/simpletext.rs:454–495

**Commits** · `ac04e49f8`

- simpletext.rs L454 (`crates/lucene-search/src/reader/simpletext.rs#L454`) · M80301, M80302, M80303, M80304

<a id="osegtail-osegtail-skipper-fixtures"></a>
## Osegtail skipper fixtures

Exercise binary synthetic intervals and a written SimpleText field. Inspect initial sentinels, global bounds, intervals 0–7 and 8–15, an inclusive value range 9–10 including first use, and terminal exhaustion.

Assertions concern externally visible intervals on the chosen fixtures.

**Compared paths** · DocValuesSkipper.java:29–132, SimpleTextDocValuesReader.java:950–1047 and reader/skipper/tests.rs:8–42,79–119

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L8 (`crates/lucene-search/src/reader/skipper/tests.rs#L8`) · M80305, M80307

<a id="osegtail-osegtail-skipper-upper"></a>
## Osegtail skipper upper

Construct a two-level entry with bounds 0–7 and 0–15. Check the level count and exhaustion when seeking a value outside both intervals.

The fixture observes the final cursor and does not record intervening seek targets.

**Compared paths** · DocValuesSkipper.java:108–132 and reader/skipper/tests.rs:45–76, reader/skipper.rs:184–199

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L45 (`crates/lucene-search/src/reader/skipper/tests.rs#L45`) · M80306

<a id="osegtail-osegtail-skipper-mock"></a>
## Osegtail skipper mock

Mock one level and map a target at most 9 to the first document of the interval. Larger targets exhaust the cursor.

This is fixed test data, independent of binary and text layouts.

**Compared paths** · DocValuesSkipper.java:29–50 and reader/skipper/tests.rs:126–131

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L126 (`crates/lucene-search/src/reader/skipper/tests.rs#L126`) · M80308, M80309

