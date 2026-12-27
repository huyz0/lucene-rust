# Flush graphs, codec registration and completion fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs20-pc20_graph_setup"></a>
## Pc20 graph setup

Initialize typed zero query scratch proportional to dimension, the list scorer, seeded builder and a mutex guarding builder ownership and doc IDs. Lock poisoning removes the builder. Debug shows count and graph parameters.

Java obtains a scorer from flat field values and may defer builder creation. Rust mutex recovery is local.

**Compared paths** · buffer_vectors.rs:758–811, hnsw.rs:1867 ↔ Lucene99HnswVectorsWriter.java:775–809, HnswGraphBuilder.java:114–133

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L758 (`crates/lucene-codecs/src/buffer_vectors.rs#L758`) · M51777, M51778, M51779

<a id="pcodecs20-pc20_graph_shape"></a>
## Pc20 graph shape

Return connectivity, beam width and immutable shape. Count via a guarded document vector length narrowed to i32 with saturation and use zero for emptiness.

Counts successful additions across builder lifetime. These are Rust accessors over state corresponding to the Java field writer.

**Compared paths** · buffer_vectors.rs:814–831 ↔ Lucene99HnswVectorsWriter.java:731–740,783–794,834

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L814 (`crates/lucene-codecs/src/buffer_vectors.rs#L814`) · M51780, M51781, M51782, M51783

<a id="pcodecs20-pc20_graph_docs"></a>
## Pc20 graph docs

Copy the ordinal-to-document sequence under the state lock. The flush compares it to final document order or maps the IDs through the segment sort.

Clone costs four logical bytes per ID plus allocation overhead. The caller owns the copy.

**Compared paths** · buffer_vectors.rs:834–836, index_writer/vector_flush.rs:262–305 ↔ Lucene99HnswVectorsWriter.java:265–300,838–840

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L834 (`crates/lucene-codecs/src/buffer_vectors.rs#L834`) · M51784

<a id="pcodecs20-pc20_graph_charge"></a>
## Pc20 graph charge

Multiply count by estimated descriptor, document and level-zero neighbor storage using two M plus one slots. Accounting reads count under the graph lock.

Vector bodies are shared with buffered documents. Upper levels, capacities and scratch are outside this estimate.

**Compared paths** · buffer_vectors.rs:843–851, concurrent_writer/live.rs:389–394 ↔ Lucene99HnswVectorsWriter.java:256–260,857–868

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L843 (`crates/lucene-codecs/src/buffer_vectors.rs#L843`) · M51785

<a id="pcodecs20-pc20_graph_add"></a>
## Pc20 graph add

Check encoding, dimension and ordinal range. Append a shared vector to the scorer and insert its node before recording the document ID. Builder failure invalidates further graph reuse.

For the non-realtime explicit writer the enclosing path validates document vectors first. Graph work depends on prior nodes, beam width and dimension.

**Compared paths** · buffer_vectors.rs:859–883, concurrent_writer/live.rs:346–355 ↔ Lucene99HnswVectorsWriter.java:811–836

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L859 (`crates/lucene-codecs/src/buffer_vectors.rs#L859`) · M51786

<a id="pcodecs20-pc20_graph_take"></a>
## Pc20 graph take

Require exactly the requested count and transfer the builder once into an on-heap graph. Retirement drops any remaining builder and scorer while retaining the document list.

Rust ownership transfer is single-use. Java exposes a completed graph if one was built.

**Compared paths** · buffer_vectors.rs:891–909, hnsw.rs:2795 ↔ Lucene99HnswVectorsWriter.java:847–855, HnswGraphBuilder.java:256–265

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L891 (`crates/lucene-codecs/src/buffer_vectors.rs#L891`) · M51787, M51788

<a id="pcodecs20-pc20_codec_writers"></a>
## Pc20 codec writers

Default name is Lucene104. The six optional factory or writer hooks for stored fields, live docs, norms, points, postings and term vectors return None, selecting native paths.

These are override points. Java exposes concrete formats whose writers are constructed separately.

**Compared paths** · codec.rs:28–70 ↔ Codec.java:78–115, Lucene104Codec.java:72–77,117–170

**Commits** · `f01c9f50c`, `fe6e4cb6d`, `779459ea3`, `236f6a75c`, `276351589`, `f87be8332`, `5b3583383`

- codec.rs L28 (`crates/lucene-codecs/src/codec.rs#L28`) · M51789, M51790, M51791, M51792, M51793, M51794, M51795

<a id="pcodecs20-pc20_codec_mode"></a>
## Pc20 codec mode

Use the configured compressing format when present or best speed by default. The best-compression variant overrides stored mode and preserves codec identity.

Constant-time format selection only. Compression mechanics are in the stored-fields implementation.

**Compared paths** · codec.rs:78–88,227–229 ↔ Lucene104Codec.java:58–68,108–128

**Commits** · `fbe0f2264`, `b834cd0f7`

- codec.rs L78 (`crates/lucene-codecs/src/codec.rs#L78`) · M51796, M51797, M51808

<a id="pcodecs20-pc20_codec_routes"></a>
## Pc20 codec routes

Default per-field callbacks return standard postings, doc values and graph formats regardless of field name. Direct vector output is off by default.

The direct flag distinguishes how the Rust writer groups files. Java supplies per-field wrappers.

**Compared paths** · codec.rs:91–113 ↔ Lucene104Codec.java:78–103,121–123,167–205

**Commits** · `f01c9f50c`, `e9d673cb5`

- codec.rs L91 (`crates/lucene-codecs/src/codec.rs#L91`) · M51798, M51799, M51800, M51801

<a id="pcodecs20-pc20_codec_hooks"></a>
## Pc20 codec hooks

Default write and doc-values checks return success. Extra segment writer defaults to absent. Its interface declares static extensions and a write operation returning additional files. Debug prints segment and document count only.

Rust extension and validation hooks have no standalone Java method equivalent. An interface declaration supplies no implementation cost.

**Compared paths** · codec.rs:123–179 ↔ Codec.java:84–115, Lucene104Codec.java:72–123

**Commits** · `fbe0f2264`, `2394df213`

- codec.rs L123 (`crates/lucene-codecs/src/codec.rs#L123`) · M51802, M51803, M51804, M51805, M51806, M51807

<a id="pcodecs20-pc20_codec_zstd"></a>
## Pc20 codec zstd

Validate compression levels before construction. Preserve the dictionary setting through mode and name, or select the paged variant with its own name and level.

OpenSearch-compatible and paged variants are alternate Rust formats beyond the two stock Java modes.

**Compared paths** · codec.rs:247–297 ↔ Lucene104Codec.java:58–68,108–128

**Commits** · `b834cd0f7`, `37f8609e2`

- codec.rs L247 (`crates/lucene-codecs/src/codec.rs#L247`) · M51809, M51810, M51811, M51812, M51813, M51814, M51815

<a id="pcodecs20-pc20_codec_name"></a>
## Pc20 codec name

Hold a static alias alongside an Arc delegate. Return the alias as the segment codec name and expose the original delegate by reference.

This constructor and the read-side registry are distinct. Java FilterCodec chains through Codec construction.

**Compared paths** · codec.rs:317–330 ↔ FilterCodec.java:46–58, Codec.java:64–81

**Commits** · `4edb20870`

- codec.rs L317 (`crates/lucene-codecs/src/codec.rs#L317`) · M51816, M51817, M51818

<a id="pcodecs20-pc20_codec_delegate"></a>
## Pc20 codec delegate

Forward all six writer hooks, both compression getters, three field selectors, direct-vector flag, write and validation callbacks and extra file writer unchanged to the wrapped codec. Each call preserves argument references.

One dispatch per override. Some callbacks are Rust extensions to Java delegation.

**Compared paths** · codec.rs:331–375 ↔ FilterCodec.java:60–114, Lucene104Codec.java:167–205

**Commits** · `4edb20870`

- codec.rs L331 (`crates/lucene-codecs/src/codec.rs#L331`) · M51819, M51820, M51821, M51822, M51823, M51824, M51825, M51826, M51827, M51828, M51829, M51830, M51831, M51832, M51833

<a id="pcodecs20-pc20_codec_test"></a>
## Pc20 codec test

Define special HNSW parameters for v and check named routing for v and w. Assert dictionary and plain zstd names and modes, invalid level rejection, best compression, native defaults and selected hook results.

Tests check return values, not files or every delegated hook. No tests were run.

**Compared paths** · codec.rs:386–464 ↔ Lucene104Codec.java:108–123,172–205, FilterCodec.java:55–114

**Commits** · `4edb20870`, `b834cd0f7`, `8d85cb797`

- codec.rs L386 (`crates/lucene-codecs/src/codec.rs#L386`) · M51834, M51835, M51836, M51837

<a id="pcodecs20-pc20_registry_add"></a>
## Pc20 registry add

Protect builtin names and aliases, acquire the write lock, ignore an identical descriptor or replace same-name entries and retain a static reference. Renaming is a by-value descriptor copy with a new static name.

Registry operations scan entries. Java discovers providers through its service loader. Old Rust references remain usable.

**Compared paths** · codecs.rs:241–261 ↔ NamedSPILoader.java:55–95, FilterCodec.java:46–58

**Commits** · `e9d673cb5`, `b834cd0f7`

- codecs.rs L241 (`crates/lucene-codecs/src/codecs.rs#L241`) · M51838, M51839

<a id="pcodecs20-pc20_registry_lookup"></a>
## Pc20 registry lookup

Search standard and alias tables before the read-locked extension list. Return an optional static descriptor with exact case matching. The current-codec accessor requires the Lucene104 entry.

Rust search depends on the number of registered names. Java lookup uses a keyed service map.

**Compared paths** · codecs.rs:265–279 ↔ Codec.java:44–60,118–120, NamedSPILoader.java:102–114

**Commits** · `ee9ad583c`, `e9d673cb5`, `b834cd0f7`

- codecs.rs L265 (`crates/lucene-codecs/src/codecs.rs#L265`) · M51840, M51841

<a id="pcodecs20-pc20_registry_test"></a>
## Pc20 registry test

Check builtin lookups, absent and wrong-case names, registration and replacement under a test name, protection of builtin and extension aliases, alias descriptor equality and selected segment and field-info generation boundaries.

Tests compare routing metadata. They do not reopen an older segment under a reassigned name.

**Compared paths** · codecs.rs:286–339 ↔ NamedSPILoader.java:55–114, Lucene92Codec.java:70–74, Lucene94Codec.java:72–73, Lucene95Codec.java:72–73, Lucene104Codec.java:72–73

**Commits** · `ee9ad583c`, `e9d673cb5`, `b834cd0f7`, `f655c7a5b`, `37f8609e2`

- codecs.rs L286 (`crates/lucene-codecs/src/codecs.rs#L286`) · M51842, M51843, M51844, M51845

<a id="pcodecs20-pc20_completion_input"></a>
## Pc20 completion input

Construct a suggestion payload from UTF-8 byte length, bytes, wrapping weight plus one and type. Build a single-payload TermDoc of type zero.

Fixture builder bypasses analysis and field validation.

**Compared paths** · completion/tests.rs:5–19 ↔ SuggestField.java:127–138, CompletionFieldsConsumer.java:206–228

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L5 (`crates/lucene-codecs/src/completion/tests.rs#L5`) · M51846, M51847

<a id="pcodecs20-pc20_completion_output"></a>
## Pc20 completion output

Check weight complements, round trip and both range errors. Check a non-ASCII surface, payload separator, document 300 varint and absent separator. Probe dedup-byte arc limits at formula boundaries and saturation.

Checks selected local values and bytes. Java payload parsing assumes the separator exists.

**Compared paths** · completion/tests.rs:22–48 ↔ NRTSuggester.java:329–366, NRTSuggesterBuilder.java:119–136

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L22 (`crates/lucene-codecs/src/completion/tests.rs#L22`) · M51848, M51849, M51850

<a id="pcodecs20-pc20_completion_order"></a>
## Pc20 completion order

Check bucket ordering, empty input and a collision whose relative placement changes when the thirteenth field triggers a table resize.

Field serialization order follows the Java map iteration used as reference. This fixture does not cover alternate resizing patterns.

**Compared paths** · completion/tests.rs:51–63 ↔ CompletionFieldsConsumer.java:55,141–155

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L51 (`crates/lucene-codecs/src/completion/tests.rs#L51`) · M51851

<a id="pcodecs20-pc20_completion_files"></a>
## Pc20 completion files

Write cat and dog with an empty sibling field. Reopen both files, check delegate, bounds, field omission and path count, then inspect a dog FST output. Probe wrong ID, suffix, codec, damaged table and truncated lookup file.

Local round trip and rejection intent. No Java-produced fixture or complete ranking comparison in these tests.

**Compared paths** · completion/tests.rs:66–120 ↔ CompletionFieldsConsumer.java:127–155, CompletionFieldsProducer.java:76–126, NRTSuggester.java:311–327

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L66 (`crates/lucene-codecs/src/completion/tests.rs#L66`) · M51852, M51853

<a id="pcodecs20-pc20_completion_refusals"></a>
## Pc20 completion refusals

Exercise mixed type bytes and a zero stored weight that decodes to minus one. Alter the single-byte maximum paths trailer to zero and expect loader rejection.

The positive path count check is explicit on Rust read. Java asserts positive count at write.

**Compared paths** · completion/tests.rs:123–159 ↔ CompletionFieldsConsumer.java:206–228, NRTSuggester.java:318–334, NRTSuggesterBuilder.java:108–115

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L123 (`crates/lucene-codecs/src/completion/tests.rs#L123`) · M51854, M51855

<a id="pcodecs20-pc20_completion_many"></a>
## Pc20 completion many

Write forty documents with the same analyzed key and surface x, different IDs and weights, store and load the suggester, then check the reported maximum path count.

This tests the trailer for a large entry group. Retrieval of individual multi-byte dedup paths is outside the assertions.

**Compared paths** · completion/tests.rs:162–170 ↔ NRTSuggesterBuilder.java:79–115, completion.rs:179–219,470–485

**Commits** · `8d74c6d14`, `03b6c7c59`

- tests.rs L162 (`crates/lucene-codecs/src/completion/tests.rs#L162`) · M51856

