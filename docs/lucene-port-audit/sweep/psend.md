# Count fixtures, Word2Vec and work accounting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="psend-test-pairs"></a>
## Test pairs

Wrap constant scores in boosts or pair equivalent point and column ranges. Compare duplicates, exclusions, optional and wrapped clauses against a rejected nested shortcut under absent, complete, partial and empty masks.

Java postings with Rust reference execution.

**Compared paths** · weight_count/tests.rs:236–452 and BooleanWeight.java:167–255, IndexOrDocValuesQuery.java

**Commits** · `170fa36f9`

- tests.rs L236 (`crates/lucene-search/src/weight_count/tests.rs#L236`) · M82758, M82759, M82760

<a id="psend-test-range"></a>
## Test range

Compare masked generated points over 20000 documents against nested scorer, thresholds through five. Separate 1024-row fixture deduplicates doc 64 and removes doc 900. Decline short masks and unavailable inputs.

Rust extends Java no-delete single-value shortcut.

**Compared paths** · weight_count/tests.rs:459–676 and PointRangeQuery.java:345–368

**Commits** · `170fa36f9`, `6d59695a0`, `94233c545`

- tests.rs L459 (`crates/lucene-search/src/weight_count/tests.rs#L459`) · M82761, M82762

<a id="psend-test-votes"></a>
## Test votes

Check bit-sliced voting through width 129 over 137 docs then both operand orders, exclusions and every seventh deletion against modular arithmetic over 65537 docs.

Correlated votes and single leaf.

**Compared paths** · weight_count/tests.rs:681–785 and BooleanWeight.java:167–200

**Commits** · `6d59695a0`, `bb48f5495`

- tests.rs L681 (`crates/lucene-search/src/weight_count/tests.rs#L681`) · M82763, M82764

<a id="psend-test-capacity"></a>
## Test capacity

Generate 40000 rows with modular permutation, parity and twenty buckets. Check bitmap fit around 64 Mi docs. Compare mixed plans to scalar counts at three maxDoc values.

Only maxDoc changes above 40000. High posting IDs remain untested here.

**Compared paths** · weight_count/tests.rs:790–913 and BooleanWeight.java:167–255

**Commits** · `0ed2584b6`

- tests.rs L790 (`crates/lucene-search/src/weight_count/tests.rs#L790`) · M82765, M82766, M82767, M82768

<a id="psend-test-union"></a>
## Test union

Compare prefix, wildcard, regexp and term-set unions under three occurrence modes, live filtering, ranges and exclusions against modular predicates.

Twenty dictionary entries.

**Compared paths** · weight_count/tests.rs:916–1070 and MultiTermQuery.java:85–107, BooleanWeight.java:167–255

**Commits** · `0ed2584b6`

- tests.rs L916 (`crates/lucene-search/src/weight_count/tests.rs#L916`) · M82769, M82770

<a id="psend-test-encoding"></a>
## Test encoding

Generate UTF16 input, check Base64 padding, alphabet, signed decimals, exponents, special floats and integer overflow.

Implementation grammar only.

**Compared paths** · word2vec/dl4j/tests.rs:4–43 and Dl4jModelReader.java:66–67,112–120

**Commits** · `ba740c028`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/word2vec/dl4j/tests.rs#L4`) · M82789, M82790, M82791

<a id="psend-test-parser"></a>
## Test parser

Feed chunked CR, LF and CRLF input, verify dimensions, normalization and Base64 mode. Check malformed lines and header and row cap boundaries.

Parser invoked directly.

**Compared paths** · word2vec/dl4j/tests.rs:46–122 and Dl4jModelReader.java:64–114

**Commits** · `5582c5f2f`, `cf85e49ba`

- tests.rs L46 (`crates/lucene-search/src/word2vec/dl4j/tests.rs#L46`) · M82792, M82793, M82794, M82795

<a id="psend-test-zip"></a>
## Test zip

Vary entry compression, data, length and name bounds to check absence, unsupported method and truncation.

Negative local-header cases.

**Compared paths** · word2vec/dl4j/tests.rs:125–168 and Dl4jModelReader.java:56–90

**Commits** · `5582c5f2f`, `cf85e49ba`

- tests.rs L125 (`crates/lucene-search/src/word2vec/dl4j/tests.rs#L125`) · M82796

<a id="psend-entry"></a>
## Entry

Read little-endian fields with checked slicing. Choose first syn0 prefix. Decode earlier entries into discard sink. Missing model maps to illegal argument.

Java delegates to ZipInputStream.

**Compared paths** · word2vec/dl4j.rs:35–110 and Dl4jModelReader.java:49–62

**Commits** · `ba740c028`, `5582c5f2f`

- dl4j.rs L35 (`crates/lucene-search/src/word2vec/dl4j.rs#L35`) · M82797, M82798, M82799, M82800, M82801

<a id="psend-stream"></a>
## Stream

Borrow stored entries without descriptors or inflate deflate into 64 KiB buffer. Require progress then advance past descriptor by signature presence.

Bounds inflated scratch only.

**Compared paths** · word2vec/dl4j.rs:114–168 and Dl4jModelReader.java:52–62

**Commits** · `5582c5f2f`

- dl4j.rs L114 (`crates/lucene-search/src/word2vec/dl4j.rs#L114`) · M82802

<a id="psend-lines"></a>
## Lines

Split literal spaces removing trailing empties, carry CR state and cap buffered line at 1 MiB plus 64 bytes per declared dimension for rows.

Java readLine has no analogous explicit cap.

**Compared paths** · word2vec/dl4j.rs:171–236 and Dl4jModelReader.java:64–79

**Commits** · `5582c5f2f`

- dl4j.rs L171 (`crates/lucene-search/src/word2vec/dl4j.rs#L171`) · M82803, M82804, M82805, M82806

<a id="psend-parse"></a>
## Parse

Parse header, derive Base64 mode from three UTF16 units of first term, validate width, normalize entries and process final unterminated line.

Actual count checked at provider creation.

**Compared paths** · word2vec/dl4j.rs:238–298 and Dl4jModelReader.java:64–114

**Commits** · `ba740c028`, `5582c5f2f`

- dl4j.rs L238 (`crates/lucene-search/src/word2vec/dl4j.rs#L238`) · M82807, M82808

<a id="psend-numbers"></a>
## Numbers

Signed ASCII integer and decimal float with suffix, exponent, whitespace and special values.

Java delegates to Integer and Float parsing.

**Compared paths** · word2vec/dl4j.rs:302–350 and Dl4jModelReader.java:66–67,112

**Commits** · `ba740c028`

- dl4j.rs L302 (`crates/lucene-search/src/word2vec/dl4j.rs#L302`) · M82809, M82810

<a id="psend-base64"></a>
## Base64

Drop four UTF16 units then decode standard alphabet quartets. Allow omitted padding but reject invalid remainder and alphabet.

Temporary UTF16 copy scales with encoded length.

**Compared paths** · word2vec/dl4j.rs:353–402 and Dl4jModelReader.java:117–120

**Commits** · `ba740c028`

- dl4j.rs L353 (`crates/lucene-search/src/word2vec/dl4j.rs#L353`) · M82811, M82812

<a id="psend-factory-cache"></a>
## Factory cache

Map argument and IO failures separately and cache graph providers by model filename behind a mutex. Java also keys by name.

Loader identity excluded in both.

**Compared paths** · word2vec/factory.rs:32–54 and Word2VecSynonymProviderFactory.java:37–52

**Commits** · `7fb2a50d4`

- factory.rs L32 (`crates/lucene-search/src/word2vec/factory.rs#L32`) · M82813, M82814

<a id="psend-factory-options"></a>
## Factory options

Parse max five and similarity 0.8 defaults, require model, uppercase format, reject unknown options and out-of-range settings. Register loader-aware factory and pass through until informed.

Direct comparisons allow NaN in both.

**Compared paths** · word2vec/factory.rs:73–146 and Word2VecSynonymFilterFactory.java

**Commits** · `7fb2a50d4`

- factory.rs L73 (`crates/lucene-search/src/word2vec/factory.rs#L73`) · M82815, M82816, M82817, M82818, M82819, M82820, M82821

<a id="psend-test-factory"></a>
## Test factory

Check defaults, casing, unsupported format, missing and unknown arguments, loader failures, creation, exception mapping and SPI lookup.

No concurrent load exercise.

**Compared paths** · word2vec/factory.rs:153–201 and Word2VecSynonymFilterFactory.java

**Commits** · `7fb2a50d4`

- factory.rs L153 (`crates/lucene-search/src/word2vec/factory.rs#L153`) · M82822, M82823, M82824

<a id="psend-provider"></a>
## Provider

Reject short models, build HNSW with default connectivity, beam and seed. Search one extra slot bounded by dictionary size, exclude original and apply inclusive threshold.

Unknown terms exit before allocation.

**Compared paths** · word2vec/mod.rs:51–121 and Word2VecSynonymProvider.java:40–100

**Commits** · `ba740c028`, `5582c5f2f`

- mod.rs L51 (`crates/lucene-search/src/word2vec/mod.rs#L51`) · M82825, M82826, M82827

<a id="psend-tokens"></a>
## Tokens

Share provider and forward attributes. Capture input state when synonyms exist. Restore each at increment zero and length one with synonym type.

Original emitted first. Copied terms scale with accepted results.

**Compared paths** · word2vec/mod.rs:139–196 and Word2VecSynonymFilter.java

**Commits** · `ba740c028`

- mod.rs L139 (`crates/lucene-search/src/word2vec/mod.rs#L139`) · M82828, M82829, M82830, M82831

<a id="psend-lifecycle"></a>
## Lifecycle

Reset input and clear pending queue. Forward end, close, tokenizer and conditional root.

Rust-specific conditional adapter.

**Compared paths** · word2vec/mod.rs:198–219 and Word2VecSynonymFilter.java, TokenFilter.java

**Commits** · `ba740c028`, `aafa2d3d0`

- mod.rs L198 (`crates/lucene-search/src/word2vec/mod.rs#L198`) · M82832, M82833, M82834, M82835, M82836

<a id="psend-test-provider"></a>
## Test provider

Check incomplete, empty, negative, near-maximum and threshold cases on tiny models.

Largest positive case stops one below signed maximum.

**Compared paths** · word2vec/mod.rs:226–259 and Word2VecSynonymProvider.java

**Commits** · `5582c5f2f`

- mod.rs L226 (`crates/lucene-search/src/word2vec/mod.rs#L226`) · M82837, M82838

<a id="psend-storage"></a>
## Storage

Grow entries on demand, bound count, normalize vectors, retain first unique ordinal by term, expose declared and loaded sizes separately. Duplicate terms still append entries as in Java.

Distinct ID count can diverge from entry index after duplicates in both.

**Compared paths** · word2vec/model.rs:41–99 and Word2VecModel.java:40–99

**Commits** · `ba740c028`

- model.rs L41 (`crates/lucene-search/src/word2vec/model.rs#L41`) · M82839, M82840, M82841, M82842, M82843, M82844, M82845, M82846

<a id="psend-scorer"></a>
## Scorer

Update reusable query vector from selected ordinal. Score dot product against requested node and report loaded count.

Requires consistent dimensions.

**Compared paths** · word2vec/model.rs:110–126 and DefaultFlatVectorScorer.java:145–155

**Commits** · `ba740c028`

- model.rs L110 (`crates/lucene-search/src/word2vec/model.rs#L110`) · M82847, M82848, M82849

<a id="psend-test-storage"></a>
## Test storage

Verify normalization, shifted lookup after duplicates, absent terms, ordinal metadata, overflow and zero-vector rejection.

Duplicate behavior is inherited.

**Compared paths** · word2vec/model.rs:134–157 and Word2VecModel.java:58–81

**Commits** · `ba740c028`

- model.rs L134 (`crates/lucene-search/src/word2vec/model.rs#L134`) · M82850

<a id="psend-test-counters"></a>
## Test counters

Rust-only test helper uses checked additions and thread-local deltas against inclusive bounds. Nested scopes count own-thread operations and return closure results. Should-panic cases detect excess and missing probes.

Counters do not aggregate parallel workers. No production path or Java equivalent.

**Compared paths** · work_budget.rs:15–85 and lib.rs:2877–2886

**Commits** · `681dbc9c4`

- work_budget.rs L15 (`crates/lucene-search/src/work_budget.rs#L15`) · M82851, M82852, M82853, M82854, M82855, M82856

