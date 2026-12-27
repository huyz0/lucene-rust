# Legacy HNSW and postings

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs4-legacy_hnsw_identifiers"></a>
## Legacy hnsw identifiers

Lookup tests five names and distinguishes case-sensitive header prefixes and format versions. Sorting is required for delta-coded neighbors and optional for fixed slots. Metadata failures carry descriptions.

Dispatch and error conversion only. Does not implement a legacy writer.

**Compared paths** · backward_codecs/hnsw_vectors.rs:70–138,276–278 vs Lucene90HnswVectorsFormat.java:78,109, Lucene91HnswVectorsFormat:95,125, Lucene92HnswVectorsFormat:116,137, Lucene94HnswVectorsFormat:101–109,144 and Lucene95HnswVectorsFormat:109,161

**Commits** · `7d2a9fec2`

- hnsw_vectors.rs L70 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L70`) · M50598, M50599, M50600, M50601, M50602, M50603, M50605

<a id="pcodecs4-legacy_hnsw_headers_and_fields"></a>
## Legacy hnsw headers and fields

Checks three versions and checksums, stores checksum seed, scans for duplicate numbers and splits entries into flat vectors and graph descriptors. Field lookup scans descriptors. Count is delegated to flat metadata and an ordinal-hit flag identifies the 9.0 search convention.

Whole-input verification and lookup costs pertain to one suffix. File acquisition, surrounding field metadata and host index policy are separate.

**Compared paths** · backward_codecs/hnsw_vectors.rs:194–307 vs Lucene95HnswVectorsReader.java:66–167,239–240,356–383 and Lucene90HnswVectorsReader:245–273

**Commits** · `7d2a9fec2`, `847767c22`

- hnsw_vectors.rs L194 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L194`) · M50604, M50606, M50607, M50608, M50609

<a id="pcodecs4-legacy_hnsw_parse_fields"></a>
## Legacy hnsw parse fields

Reads encoding and dimensions by generation, validates vector and graph byte regions with checked addition, then handles explicit, dense or sparse ordinal mappings. Explicit maps must increase strictly. Lucene90 additionally accumulates one graph offset per ordinal.

Explicit metadata storage scales with vector count. Stored sparse metadata delegates decoding to the common vector layer.

**Compared paths** · backward_codecs/hnsw_vectors.rs:453–606 vs Lucene90HnswVectorsReader.java:327–368, Lucene91HnswVectorsReader:342–365, Lucene92HnswVectorsReader:317–349, Lucene94HnswVectorsReader:199–225, Lucene95HnswVectorsReader:413–453

**Commits** · `7d2a9fec2`, `91f56056b`

- hnsw_vectors.rs L453 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L453`) · M50613, M50614, M50615

<a id="pcodecs4-legacy_hnsw_fixed_levels"></a>
## Legacy hnsw fixed levels

Precomputes slot widths and level offsets, doubles bottom fanout from 9.2, validates sorted upper-level node IDs and region sizes. Upper-level seek binary-searches nodes while bottom seek uses the ordinal directly. Neighbor drains are linear in the stored degree.

For fixed-slot generations only. Checks on malformed lengths and fanout are reader-specific.

**Compared paths** · backward_codecs/hnsw_vectors.rs:610–703,786–834 vs Lucene91HnswVectorsReader.java:366–406,521–569 and Lucene92HnswVectorsReader:350–387,428–467

**Commits** · `7d2a9fec2`

- hnsw_vectors.rs L610 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L610`) · M50616, M50619

<a id="pcodecs4-legacy_hnsw_graph_view"></a>
## Legacy hnsw graph view

Builds borrowed region views with shared offset tables, decodes 9.0 deltas from minus one and dispatches level, entry, size, connectivity and neighbor queries. The 9.5 path uses the version-zero shared graph reader. Sorted level requests return owned ordinal sequences.

9.0 has a single synthesized level. Empty 9.5 graphs use a distinct sentinel. Level enumeration differs from the random edge walk.

**Compared paths** · backward_codecs/hnsw_vectors.rs:310–373,746–781,838–898 vs Lucene90HnswVectorsReader.java:460–523, Lucene94HnswVectorsReader:483–548, Lucene95HnswVectorsReader:355–380,519–584 and HnswGraph:148–158

**Commits** · `7d2a9fec2`

- hnsw_vectors.rs L310 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L310`) · M50610, M50617, M50618, M50620, M50621, M50622, M50623, M50624, M50625

<a id="pcodecs4-legacy_hnsw_search"></a>
## Legacy hnsw search

Accepts a top-k or custom collector and validates acceptance length. For 9.0, checksum-seeded random probes feed two queues, a dense visited bitmap and a similarity bound. The visit limit gates new scores and results are collected worst first. Later formats delegate to a shared searcher with optional seeds.

Graph input and scorer must agree on dimensions and ordinals. Caller handles document translation and filtering. No approximate-recall or timing measurements.

**Compared paths** · backward_codecs/hnsw_vectors.rs:388–448,914–999 vs Lucene90HnswVectorsReader.java:245–273, Lucene90OnHeapHnswGraph:73–158, Lucene94HnswVectorsReader:273–309 and Lucene95HnswVectorsReader:299–352

**Commits** · `7d2a9fec2`, `0f0aa1e0c`

- hnsw_vectors.rs L388 (`crates/lucene-codecs/src/backward_codecs/hnsw_vectors.rs#L388`) · M50611, M50612, M50626

<a id="pcodecs4-legacy_postings_whole_term"></a>
## Legacy postings whole term

Rejects pulsed terms, selects delta base zero or minus one, walks 128-document blocks and skips inline headers including each complete 4096-document unit. Emits full document and frequency arrays, defaulting to one when frequencies are omitted.

Whole-term helper. The skip-aware search cursor uses a separate refill path. Collection size is proportional to document frequency.

**Compared paths** · backward_codecs/postings.rs:42–148 and postings.rs:908–932 vs Lucene90PostingsReader.java:444–470, Lucene912PostingsReader:452–550 and Lucene103PostingsReader:594–695

**Commits** · `ee9ad583c`, `dbcd259e9`

- postings.rs L42 (`crates/lucene-codecs/src/backward_codecs/postings.rs#L42`) · M50627, M50628

<a id="pcodecs4-legacy_postings_block_body"></a>
## Legacy postings block body

Selects PFor, width-coded deltas or signed-width packed and unary layouts. Decodes to absolute IDs with a prefix sum or enumerates set bits and verifies 128 outputs. Block cursor may skip a frequency block according to flags.

Current Lucene104 uses another implementation. The fixed 128-document unit bounds scratch storage.

**Compared paths** · backward_codecs/postings.rs:157–188,222–301 vs Lucene90PostingsReader.java:444–466, Lucene99PostingsReader:439–456, Lucene912PostingsReader:452–481, Lucene101PostingsReader:592–641 and Lucene103PostingsReader:594–640

**Commits** · `ee9ad583c`, `dbcd259e9`

- postings.rs L157 (`crates/lucene-codecs/src/backward_codecs/postings.rs#L157`) · M50629, M50631

<a id="pcodecs4-legacy_postings_tails"></a>
## Legacy postings tails

The oldest format interleaves VInt deltas and nonunit frequencies. Later full-term tails read grouped codes first then the frequencies. Accumulation uses wrapping arithmetic with the incoming base.

At most 127 trailing codes. Lazy 9.0 refill receives matched output slice lengths.

**Compared paths** · backward_codecs/postings.rs:197–218,307–349 vs Lucene90PostingsReader.java:144–176, Lucene99PostingsReader:456, Lucene912PostingsReader:481 and Lucene101PostingsReader:651

**Commits** · `ee9ad583c`, `dbcd259e9`

- postings.rs L197 (`crates/lucene-codecs/src/backward_codecs/postings.rs#L197`) · M50630, M50632

<a id="pcodecs4-legacy_postings_position_deltas"></a>
## Legacy postings position deltas

Decodes full PFor position blocks and VInt remainders, retaining per-occurrence deltas while stepping over inline payload lengths, bytes and offsets. Output grows with total term frequency before requested document ranges are selected.

Position-only batch helper. Independent lazy positions iteration and full occurrence retrieval are separate paths.

**Compared paths** · backward_codecs/postings.rs:361–407 and postings.rs:2818–2842 vs Lucene90PostingsReader.java:765–841, Lucene912PostingsReader:984–1068 and Lucene103PostingsReader:1247–1305

**Commits** · `ee9ad583c`, `dbcd259e9`

- postings.rs L361 (`crates/lucene-codecs/src/backward_codecs/postings.rs#L361`) · M50633

<a id="pcodecs4-legacy_postings_examples"></a>
## Legacy postings examples

Helpers construct VInts and empty metadata. Examples specify old interleaving, later grouped-tail frequency order and delta bases, consecutive and sparse bitset blocks, wrong cardinality and rejection of singleton or current decoding.

Source inspection only. The grouped-tail fixture uses two codes, below a whole four-code group. No test execution.

**Compared paths** · backward_codecs/postings.rs:415–540 vs Lucene90PostingsReader.java:144–176, Lucene99PostingsReader:456 and Lucene101PostingsReader:592–651

**Commits** · `ee9ad583c`

- postings.rs L415 (`crates/lucene-codecs/src/backward_codecs/postings.rs#L415`) · M50634, M50635, M50636, M50637, M50638, M50639

<a id="pcodecs4-legacy_quantized_mapping"></a>
## Legacy quantized mapping

Dense mapping uses identity and sparse mapping reads monotonic addresses or constructs an IndexedDISI cursor. Explicit legacy arrays are only accepted for forward lookup. Examples cover invalid ordinals, empty cursors and address bounds.

Test uses synthetic sparse ranges outside the backing data.

**Compared paths** · backward_codecs/quantized_vectors.rs:50–103 and quantized_vectors/tests.rs:202–230 vs OffHeapQuantizedByteVectorValues.java:268–330 and OffHeapBinarizedVectorValues:257–322

**Commits** · `0f0aa1e0c`, `03b6c7c59`

- quantized_vectors.rs L50 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors.rs#L50`) · M50645, M50646
- tests.rs L202 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors/tests.rs#L202`) · M50644

<a id="pcodecs4-legacy_quantized_selection"></a>
## Legacy quantized selection

Four identifiers select the scalar or binary extension pair and graph presence. Flat scalar search collects nothing, flat binary scans and graph formats delegate. Tests check round trips, a missing name and selected dispatch values.

Names and policy tags only. Query-level fallback is outside these methods.

**Compared paths** · backward_codecs/quantized_vectors.rs:141–194,280–282 and quantized_vectors/tests.rs:23–50 vs Lucene99ScalarQuantizedVectorsFormat.java:48–54,154–156, Lucene102BinaryQuantizedVectorsFormat:101–106,127–129, FlatVectorsReader:51–59, Lucene102BinaryQuantizedVectorsReader:307–321 and Lucene99HnswVectorsReader:341–379

**Commits** · `0f0aa1e0c`, `03b6c7c59`

- quantized_vectors.rs L141 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors.rs#L141`) · M50647, M50648, M50649, M50650, M50651, M50652, M50654
- tests.rs L23 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors/tests.rs#L23`) · M50641

<a id="pcodecs4-legacy_quantized_group_reader"></a>
## Legacy quantized group reader

Per-suffix open assembles flat vectors, validates quantized fields and requires graph files for graph formats. Accessors borrow components and route counts to the graph or quantized reader. Integrity dispatch invokes the selected quantized reader.

Outer index verification and individual file checks have distinct scopes.

**Compared paths** · backward_codecs/quantized_vectors.rs:230–278,286–320 and vectors.rs:743–748 vs Lucene99HnswScalarQuantizedVectorsFormat.java:142–145, Lucene102HnswBinaryQuantizedVectorsFormat:124–127, Lucene99HnswVectorsReader:435–436, Lucene99ScalarQuantizedVectorsReader:198–200,373–379 and Lucene102BinaryQuantizedVectorsReader:248–250,353–360

**Commits** · `0f0aa1e0c`, `847767c22`, `a7852e477`

- quantized_vectors.rs L230 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors.rs#L230`) · M50653, M50655, M50656, M50657, M50658, M50659

<a id="pcodecs4-legacy_quantized_float_dispatch"></a>
## Legacy quantized float dispatch

Forwards score and maximum ordinal to scalar or binary query scorers. Absent scalar quantizer selects raw vectors. Test synthesizes an empty scalar entry beside populated raw and graph fixture files and compares a raw score at ordinal three.

Synthetic dispatch check only.

**Compared paths** · backward_codecs/quantized_vectors.rs:326–370 and quantized_vectors/tests.rs:134–199 vs Lucene99ScalarQuantizedVectorsReader.java:325–342 and Lucene102BinaryQuantizedVectorsReader:219–240

**Commits** · `0f0aa1e0c`, `03b6c7c59`, `d43e2d1d2`

- quantized_vectors.rs L326 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors.rs#L326`) · M50660, M50661, M50662
- tests.rs L134 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors/tests.rs#L134`) · M50643

<a id="pcodecs4-legacy_quantized_fixture_files"></a>
## Legacy quantized fixture files

Collects fixture files by extension, reads segment ID and builds field information from raw entries. Checks counts, missing fields and graphs, format, integrity and a finite float score on 10.2.2 data.

Probes suffixes zero through nine and enforces an aggregate minimum.

**Compared paths** · backward_codecs/quantized_vectors.rs:391–430 and quantized_vectors/tests.rs:6–20,53–131 vs Lucene99ScalarQuantizedVectorsReader.java:84–120,149–159 and Lucene102BinaryQuantizedVectorsReader:99–131,173–182

**Commits** · `0f0aa1e0c`, `847767c22`, `03b6c7c59`

- tests.rs L6 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors/tests.rs#L6`) · M50640, M50642
- quantized_vectors.rs L391 (`crates/lucene-codecs/src/backward_codecs/quantized_vectors.rs#L391`) · M50663, M50664

<a id="pcodecs4-legacy_scalar_sample_writer"></a>
## Legacy scalar sample writer

Builds deterministic vectors at sparse odd document IDs, packs half arrays into nibbles, emits both metadata versions and correction bytes, creates field infos, wraps reader and error handling and locates stored samples.

Test-only generator models readable layouts. It permits intentionally malformed records.

**Compared paths** · backward_codecs/scalar_quantized_vectors/tests.rs:14–161 vs Lucene99ScalarQuantizedVectorsReader.java:149–190,446–503 and OffHeapQuantizedByteVectorValues:56–72

**Commits** · `0f0aa1e0c`, `03b6c7c59`, `d43e2d1d2`

- tests.rs L14 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors/tests.rs#L14`) · M50665, M50666, M50667, M50668, M50669, M50670, M50671

<a id="pcodecs4-legacy_scalar_fixture_scores"></a>
## Legacy scalar fixture scores

Three release samples compare optimized and generic scores bitwise across ordinals, mapping, finite reconstruction and ordinal scoring. Synthetic records exercise four similarities, seven-bit and packed and unpacked four-bit codes where supported.

Compares two Rust implementations over Java-written fixtures. Synthetic self-query checks finite nonnegative score and codes.

**Compared paths** · backward_codecs/scalar_quantized_vectors/tests.rs:164–273 vs Lucene99ScalarQuantizedVectorsReader.java:325–342,423–431,446–503 and OffHeapQuantizedFloatVectorValues:108–119

**Commits** · `0f0aa1e0c`, `03b6c7c59`

- tests.rs L164 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors/tests.rs#L164`) · M50672, M50673

<a id="pcodecs4-legacy_scalar_error_cases"></a>
## Legacy scalar error cases

Examples isolate empty quantizers, invalid calls and metadata, version-specific confidence handling, altered bit counts, bounds and integrity phases. Nibble packing checks inversion and odd-size rejection.

Synthetic failures include combinations a stock writer does not generate. Tests read only.

**Compared paths** · backward_codecs/scalar_quantized_vectors/tests.rs:276–430 vs Lucene99ScalarQuantizedVectorsReader.java:91–108,149–200,446–503 and OffHeapQuantizedByteVectorValues:56–72

**Commits** · `0f0aa1e0c`, `03b6c7c59`

- tests.rs L276 (`crates/lucene-codecs/src/backward_codecs/scalar_quantized_vectors/tests.rs#L276`) · M50674, M50675, M50676, M50677

