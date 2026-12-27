# Java document values and numeric conversion

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jafter-jafter_score_doc"></a>
## Jafter score doc

Subtracts the signed low 32 bits of the encoded score-doc key from the maximum int to recover the document ID. Rust wrapping arithmetic preserves Java overflow behavior.

Constant work. Input format depends on the corresponding encoder.

**Compared paths** · DocScoreEncoder.java:39–41 ↔ collector.rs:446–448

**Commits** · `074781688`

- DocScoreEncoder.java L39 (`java/core/src/java/org/apache/lucene/search/DocScoreEncoder.java#L39`) · M19784

<a id="jafter-jafter_numeric_range"></a>
## Jafter numeric range

Checks inclusive limits for a single value or the first sorted value reaching the lower bound. Selects a skipper when available. Rust can use dense zone summaries and otherwise supplies an acceptance closure. Java estimates unskipped match costs 2 and 5 and skipped costs 2.

Rust buffers values before the predicate. Enumeration cost depends on sparsity and metadata.

**Compared paths** · DocValuesRangeIterator.java:49–86 ↔ exec/ranges.rs:34–80,463–607

**Commits** · `f670b99cf`, `3900ee231`, `05b0145df`

- DocValuesRangeIterator.java L49 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L49`) · M19785, M19786

<a id="jafter-jafter_ord_range"></a>
## Jafter ord range

Java singleton checks the current ordinal and sorted sets stop at the first ordinal meeting the lower bound. Both support block skipping. Rust has a single-valued ordinal collector and an inclusive ordinal predicate in the multi-term rewrite.

Primitive collector and rewritten scorer have different traversal contracts.

**Compared paths** · DocValuesRangeIterator.java:96–133 ↔ doc_value_query.rs:216–234, exec/ranges.rs:2435–2486

**Commits** · `4eb28a01b`, `f272cb854`, `f670b99cf`

- DocValuesRangeIterator.java L96 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L96`) · M19787, M19788

<a id="jafter-jafter_ord_build"></a>
## Jafter ord build

Collects ordinals in dictionary order. Java counts distinct adjacent values, recognizes contiguous spans, tests disjoint skipper bounds and uses a long hash set for gaps. Rust obtains distinct dictionary positions, retains contiguous bounds or sets relative bits.

Temporary list scales with accepted terms. Hash storage and ordinal-span storage have different size drivers.

**Compared paths** · DocValuesRangeIterator.java:143–183 ↔ exec/ranges.rs:2400–2454

**Commits** · `f272cb854`, `183b4e54f`

- DocValuesRangeIterator.java L143 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L143`) · M19789, M19790

<a id="jafter-jafter_ord_predicate"></a>
## Jafter ord predicate

Java handles singleton, sorted-set and provided bitset inputs, empty and disjoint ranges, contiguous shortcuts and early termination above the upper ordinal. Rust uses one optional membership bitset for singleton and sorted-numeric-backed ordinals, accepting any buffered match.

No separate prebuilt LongBitSet overload on this Rust route. Confirmation cost includes fetching a document's ordinal sequence.

**Compared paths** · DocValuesRangeIterator.java:192–266 ↔ exec/ranges.rs:2385–2399,2432–2487

**Commits** · `f272cb854`, `f670b99cf`

- DocValuesRangeIterator.java L192 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L192`) · M19791, M19792, M19793, M19794

<a id="jafter-jafter_block_check"></a>
## Jafter block check

Java keeps a block approximation, a separate values iterator, a predicate and cost. It never moves a value iterator backward and requires presence before a predicate. Rust numeric checks access the requested document directly through the reader closure.

Noncontiguous ordinal membership uses a separate Rust all-document two-phase path.

**Compared paths** · DocValuesRangeIterator.java:284–311 ↔ exec/ranges.rs:143–236,545–563,2455–2486

**Commits** · `3900ee231`, `f670b99cf`

- DocValuesRangeIterator.java L284 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L284`) · M19795, M19796, M19797, M19798

<a id="jafter-jafter_block_runs"></a>
## Jafter block runs

Three-way classification accepts a complete block, checks presence only, or checks the actual value. Only fully covered dense blocks prove consecutive hits. Rust can extend the exclusive run end through coarser dense levels or adjacent qualifying zones.

Density and complete containment are both necessary. Partial runs still need confirmation.

**Compared paths** · DocValuesRangeIterator.java:322–347 ↔ exec/ranges.rs:169–255,284–372

**Commits** · `3900ee231`, `183b4e54f`, `05b0145df`

- DocValuesRangeIterator.java L322 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L322`) · M19799, M19800, M19801

<a id="jafter-jafter_block_masks"></a>
## Jafter block masks

Java clips blocks to upTo, sets whole runs or delegates present and maybe blocks. Masking clears gaps, skips empty slices and ANDs a reusable scratch range. Rust offers whole-segment marks, a dense numeric shortcut and a general no-score bulk fallback.

The Rust examples produce segment marks. They do not expose Java's complete in-place partial-block interface.

**Compared paths** · DocValuesRangeIterator.java:349–423 ↔ exec/ranges.rs:390–445, exec/extended.rs:2830–2868, segment_match.rs:215–246

**Commits** · `05b0145df`, `baebcd38f1`

- DocValuesRangeIterator.java L349 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L349`) · M19802, M19803, M19804, M19805

<a id="jafter-jafter_numeric_maybe"></a>
## Jafter numeric maybe

Java numeric and sorted-numeric maybe-block methods start at the later of the block and current cursor and delegate range filling. Rust dense skipper probes begin individually, switching to a decoded window at a quarter of its size. Multi-values use per-doc buffers.

Amortization depends on probes per window. Materialized dense marks use maxDoc bits.

**Compared paths** · DocValuesRangeIterator.java:433–485 ↔ exec/ranges.rs:390–445,500–563

**Commits** · `c3a675c0d`, `05b0145df`, `3900ee231`

- DocValuesRangeIterator.java L433 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L433`) · M19806, M19807, M19808, M19809

<a id="jafter-jafter_ordinal_maybe"></a>
## Jafter ordinal maybe

Java sorted singletons delegate packed ordinal range filling. Sorted sets walk present IDs and test the predicate in a bounded block. Rust standalone sorted collection streams ordinals while the rewrite confirms the ordinal or ordinals of requested docs.

Iterator and collector boundaries differ. No block timing inferred.

**Compared paths** · DocValuesRangeIterator.java:499–548 ↔ doc_value_query.rs:216–234, exec/ranges.rs:2451–2486

**Commits** · `4eb28a01b`, `f670b99cf`

- DocValuesRangeIterator.java L499 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L499`) · M19810, M19811, M19812, M19813

<a id="jafter-jafter_simple_range"></a>
## Jafter simple range

Java accepts the approximation in a base two-phase iterator and exposes predicate and cost. Empty form has no docs, false confirmation and zero match cost. Rust uses scorer optionality for recognized emptiness and stores a predicate and match cost in TwoPhaseDocs.

The generic Rust approximation spans maxDoc. Java's unskipped value iterator follows populated documents.

**Compared paths** · DocValuesRangeIterator.java:556–593 ↔ exec/ranges.rs:82–128,469–480,598–607,2433–2437

**Commits** · `f670b99cf`, `3900ee231`

- DocValuesRangeIterator.java L556 (`java/core/src/java/org/apache/lucene/search/DocValuesRangeIterator.java#L556`) · M19814, M19815, M19816, M19817, M19818, M19819, M19820

<a id="jafter-jafter_dv_wrapper"></a>
## Jafter dv wrapper

Java wraps a multi-term source in a constant score, delegates field, text and query identity and uses class identity with hash 641 for the rewrite method. Rust stores a DocValues enum tag and source, constructing the scored wrapper during execution.

Enum hashing and source formatting are language-specific. Logical identity includes the selected rewrite.

**Compared paths** · DocValuesRewriteMethod.java:37–70,194–202 ↔ extended_query.rs:501–520,596–660, exec/extended.rs:2702–2711, query/partial.rs:119–123

**Commits** · `b1446c567`, `f272cb854`, `3f59e1f06`

- DocValuesRewriteMethod.java L37 (`java/core/src/java/org/apache/lucene/search/DocValuesRewriteMethod.java#L37`) · M19821, M19822, M19823, M19824, M19825, M19826, M19844, M19845

<a id="jafter-jafter_dv_visit"></a>
## Jafter dv visit

Java's rewritten wrapper checks field acceptance, requests a FILTER visitor and uses a terms-enum disjunction for match metadata. Rust visits the multi-term source and the generic extended match path can verify a doc by advancing the no-score scorer.

Original-query callbacks and rewritten-wrapper callbacks have separate contracts. Positional details depend on matching support.

**Compared paths** · DocValuesRewriteMethod.java:72–92 ↔ query_visitor.rs:295–328,528–530, matches.rs:590–630,665–672,1124–1131

**Commits** · `b9f8ad9a0`, `17879c70d`

- DocValuesRewriteMethod.java L72 (`java/core/src/java/org/apache/lucene/search/DocValuesRewriteMethod.java#L72`) · M19827, M19829

<a id="jafter-jafter_dv_terms"></a>
## Jafter dv terms

Java adapts the sorted-set dictionary to Terms with unsupported frequency and doc statistics, unknown size and no postings capabilities. Rust opens the dictionary directly, seeks a lower bound if available and scans until the source's upper boundary, testing accepted terms.

Work depends on dictionary positions between bounds and matcher construction. The adapter metadata is implicit on Rust's direct path.

**Compared paths** · DocValuesRewriteMethod.java:98–147 ↔ exec/ranges.rs:2400–2432,2495–2571

**Commits** · `f272cb854`, `f670b99cf`

- DocValuesRewriteMethod.java L98 (`java/core/src/java/org/apache/lucene/search/DocValuesRewriteMethod.java#L98`) · M19830, M19831, M19832, M19833, M19834, M19835, M19836, M19837, M19838, M19839

<a id="jafter-jafter_dv_supplier"></a>
## Jafter dv supplier

Java binds the constant weight and sorted-set column, takes cost from values, unwraps singleton columns and passes the skipper to ordinal iteration. Rust constructs a constant-scoring two-phase predicate around a sorted or sorted-set reader. Cacheability is decided separately through clause dispatch.

The Java weight checks field generation. Rust estimates through the constructed scorer. Verify generation, type and sparsity assumptions separately.

**Compared paths** · DocValuesRewriteMethod.java:79–83,149–191 ↔ exec/extended.rs:2702–2711, exec/ranges.rs:2370–2399,2451–2487, segment_cacheable.rs:26–32,54–94

**Commits** · `b1446c567`, `f272cb854`, `f670b99cf`, `e54b44e37`

- DocValuesRewriteMethod.java L79 (`java/core/src/java/org/apache/lucene/search/DocValuesRewriteMethod.java#L79`) · M19828, M19840, M19841, M19842, M19843

<a id="jafter-jafter_double_values"></a>
## Jafter double values

Exact advance indicates presence and the current double is valid only after success. Empty always reports absence. An invalid read throws in Java and yields zero in Rust. Rust adds an opt-in batch interface with scalar default.

Correct use requires the presence check. Cursor targets must not go backward.

**Compared paths** · DoubleValues.java:26–33,60–68 ↔ values_source.rs:52–93,103–116

**Commits** · `b50ad70cb`

- DoubleValues.java L26 (`java/core/src/java/org/apache/lucene/search/DoubleValues.java#L26`) · M19846, M19847, M19851, M19852

<a id="jafter-jafter_double_default"></a>
## Jafter double default

WithDefault remembers presence from the delegated exact advance, always reports success and substitutes the configured value for absence. Rust batch support fills missing entries and marks them present.

Constant wrapper state for scalar reads. Batch work is linear in requested IDs.

**Compared paths** · DoubleValues.java:36–52 ↔ function/queries.rs:357–397

**Commits** · `951494268`, `0bd17818a`

- DoubleValues.java L36 (`java/core/src/java/org/apache/lucene/search/DoubleValues.java#L36`) · M19848, M19849, M19850

<a id="jafter-jafter_double_contract"></a>
## Jafter double contract

Creates a leaf cursor with optional scores, declares score requirements and allows searcher-bound rewrite. Default explanation supplies a constant score and reports match or absence. Rust separates description and equality key with a shared default and represents unchanged rewrite as None.

Java has explicit hash and equality contracts. Identity depends on concrete source behavior.

**Compared paths** · DoubleValuesSource.java:55–93,114–121 ↔ values_source.rs:275–323,355–373

**Commits** · `b50ad70cb`, `9622ab516`

- DoubleValuesSource.java L55 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L55`) · M19853, M19854, M19855, M19856, M19859, M19860, M19861

<a id="jafter-jafter_double_to_sortable"></a>
## Jafter double to sortable

Sortable conversion delegates presence and score needs, encodes the double into a sortable long, names its wrapper and disables caching. Java wrapper identity compares the inner source. Its rewrite calls toLongValuesSource. Rust retains a conversion variant when rebuilding after inner rewrite.

Direct conversion and sort rewrite are distinct entry points. The Rust LongValuesSource trait does not require Java-style object equality.

**Compared paths** · DoubleValuesSource.java:129–189 ↔ values_source.rs:930–1009,1019–1027

**Commits** · `b50ad70cb`, `951494268`, `3953a0eba`

- DoubleValuesSource.java L129 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L129`) · M19863, M19864, M19865, M19866, M19867, M19868, M19869, M19870, M19871, M19872, M19873

<a id="jafter-jafter_double_to_long"></a>
## Jafter double to long

The cast wrapper delegates exact positioning, scoring, cacheability and inner rewrite, returning a Java-style truncated long with saturation and NaN to zero. Java compares and hashes the wrapped source. Rust uses the shared conversion adapter and a long description.

One conversion per value. Truncation can conflate distinct fractions by design.

**Compared paths** · DoubleValuesSource.java:124–126,196–247 ↔ values_source.rs:930–1017

**Commits** · `b50ad70cb`, `951494268`

- DoubleValuesSource.java L124 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L124`) · M19862, M19874, M19875, M19876, M19877, M19878, M19879, M19880, M19881, M19882, M19883

<a id="jafter-jafter_double_vectors"></a>
## Jafter double vectors

Java creates byte or float leaf values directly. Rust builds a source and checks field encoding and dimensions on open. Its forward ordinal cursor probes increasing gaps then bisects and scores the selected vector against the target.

Needs vectors in the supplied context. Cost depends on target dimension, gaps and codec representation.

**Compared paths** · DoubleValuesSource.java:260–278 ↔ values_source.rs:1089–1115,1144–1189,1228–1329

**Commits** · `b50ad70cb`, `774c47c43`

- DoubleValuesSource.java L260 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L260`) · M19884, M19885

<a id="jafter-jafter_double_factory"></a>
## Jafter double factory

Factories pair a field with a decoder for raw double bits, low float bits widened to double, integer widening or a custom function. Int shares the long path. Rust stores an enum and an Arc for a custom callback.

Built-ins use constant work per conversion. Custom callback cost is unconstrained.

**Compared paths** · DoubleValuesSource.java:286–308,459–462 ↔ values_source.rs:493–524,583–608

**Commits** · `b50ad70cb`, `df6ad5a8a`

- DoubleValuesSource.java L286 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L286`) · M19886, M19887, M19888, M19889, M19890, M19914

<a id="jafter-jafter_double_scores"></a>
## Jafter double scores

The scores source passes through the supplied cursor and score explanation, requires scoring, rejects caching and needs no rebinding. Java uses singleton identity and hash zero. Rust uses the scores label and errors explicitly on missing input.

A supplied score must correspond to the document being read.

**Compared paths** · DoubleValuesSource.java:319–359 ↔ values_source.rs:306–323,615–651

**Commits** · `b50ad70cb`, `9622ab516`

- DoubleValuesSource.java L319 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L319`) · M19891, M19892, M19893, M19894, M19895, M19896, M19897, M19898

<a id="jafter-jafter_double_constant"></a>
## Jafter double constant

Every document exposes the same double with successful positioning and a matching explanation. No scoring or rebinding is required and values are cacheable. Java shares the values object and compares via Double.compare. Rust boxes constant cursors and uses a formatted description.

Constant per-cursor storage. The local formatter targets ordinary numeric spellings.

**Compared paths** · DoubleValuesSource.java:363–429 ↔ values_source.rs:120–132,306–323,654–697

**Commits** · `b50ad70cb`, `9622ab516`

- DoubleValuesSource.java L363 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L363`) · M19899, M19900, M19901, M19902, M19903, M19904, M19905, M19906, M19907, M19908, M19909, M19910

<a id="jafter-jafter_double_from_scorer"></a>
## Jafter double from scorer

Scorer view always reports presence and returns the current float widened to double. Rust sort leaves update a shared Cell before reading the key.

No independent seeking. Freshness follows caller updates.

**Compared paths** · DoubleValuesSource.java:440–452 ↔ values_source.rs:1658–1668,1912–1919

**Commits** · `1b22f4b95`

- DoubleValuesSource.java L440 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L440`) · M19911, M19912, M19913

<a id="jafter-jafter_double_field_identity"></a>
## Jafter double field identity

Java equality and hashing consult field and decoder while rendering just the field in a double label. Rust stores both and inherits a description-based identity interface.

Decoder semantics and display labels must be considered separately.

**Compared paths** · DoubleValuesSource.java:464–480 ↔ values_source.rs:300–308,516–519,559–561

**Commits** · `b50ad70cb`, `9622ab516`

- DoubleValuesSource.java L464 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L464`) · M19915, M19916, M19917

<a id="jafter-jafter_double_field_read"></a>
## Jafter double field read

Uses per-leaf numeric doc values and exact positioning before decoder application. Does not need scores or rewrite. Cache checks use the field generation. Explanations read one doc and reflect presence.

The Rust type check and an absent column are distinct from an absent document. Reader context is required.

**Compared paths** · DoubleValuesSource.java:482–520 ↔ values_source.rs:425–490,526–580

**Commits** · `b50ad70cb`

- DoubleValuesSource.java L482 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L482`) · M19918, M19919, M19920, M19921, M19922, M19923, M19924

<a id="jafter-jafter_double_sort_key"></a>
## Jafter double sort key

Java allows default zero or a supplied missing value and propagates Number changes into the comparator source. Rust takes an explicit missing double, encodes it as a comparable long and registers a source. Both derive score needs from the producer and decorate reversed labels.

The Rust constructor captures missing policy at creation. Registry ownership differs from Java field ownership.

**Compared paths** · DoubleValuesSource.java:100–112,527–554,577–584 ↔ values_source.rs:1674–1709,1904–1910,1937–1954

**Commits** · `1b22f4b95`, `3953a0eba`

- DoubleValuesSource.java L100 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L100`) · M19857, M19858, M19925, M19926, M19927, M19928, M19930, M19931

<a id="jafter-jafter_double_sort_rewrite"></a>
## Jafter double sort rewrite

Java rewrites the producer against the searcher and preserves direction and missing value. For score-independent producers needing searcher context, Rust builds per-leaf optional key arrays indexed by doc base with a 512-doc batch option. Other sources stay unresolved.

Rewritten arrays track maxDoc across included leaves. Reuse is reader-specific.

**Compared paths** · DoubleValuesSource.java:556–566,682–687,710–746 ↔ top_field.rs:367–384, values_source.rs:1719–1782,1798–1850

**Commits** · `3953a0eba`, `eafb02994`

- DoubleValuesSource.java L556 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L556`) · M19929

<a id="jafter-jafter_double_sort_leaf"></a>
## Jafter double sort leaf

Java constructs a nonpruning double comparator and supplies a leaf holder populated on setScorer. Rust creates a per-leaf context and optional score cell, gets the chosen source's values and compares long keys.

Source construction is per leaf. Searcher-dependent data may already have been prepared.

**Compared paths** · DoubleValuesSource.java:586–612 ↔ values_source.rs:1685–1698,1866–1935

**Commits** · `1b22f4b95`

- DoubleValuesSource.java L586 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L586`) · M19932, M19933, M19934, M19935

<a id="jafter-jafter_double_sort_adapter"></a>
## Jafter double sort adapter

Java adapter delegates exact advance and numeric bit conversion. Doc ID, next, general advance and cost are unsupported. Rust directly seeks exact values and returns a comparable long or the preencoded missing key.

Only the exact-read subset is required. The Rust adapter has no independent document stream.

**Compared paths** · DoubleValuesSource.java:615–648 ↔ values_source.rs:1912–1935

**Commits** · `1b22f4b95`

- DoubleValuesSource.java L615 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L615`) · M19936, M19937, M19938, M19939, M19940, M19941, M19942

<a id="jafter-jafter_double_query_source"></a>
## Jafter double query source

Java creates an unbound query source for later Weight rewrite. Rust stores the original query, rewritten clause and Boolean view. A live execution context can drive a scorer with cached two-phase confirmation. A searcher context can instead supply sorted score arrays.

Cost depends on the values context and the number of second-query hits.

**Compared paths** · DoubleValuesSource.java:651–661,682–687 ↔ values_source.rs:707–755,801–845

**Commits** · `b50ad70cb`, `951494268`

- DoubleValuesSource.java L651 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L651`) · M19943

