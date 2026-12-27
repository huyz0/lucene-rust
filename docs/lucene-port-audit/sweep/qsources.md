# Value adapters, constants and field sources

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qsources-qsources_scorer"></a>
## Qsources scorer

Both cache score by doc, use zero for absence and narrow the supplied double to float. The reverse adapter always accepts advance and reads the current scorer value.

Constant cache. Relies on caller positioning.

**Compared paths** · function/queries.rs:653–680 ↔ ValueSource.java:80–107,289–299, DoubleValuesSource.java:439–452

**Commits** · `951494268`

- queries.rs L653 (`crates/lucene-search/src/function/queries.rs#L653`) · M76379, M76380, M76381

<a id="qsources-qsources_context"></a>
## Qsources context

Rust uses the execution leaf or searcher. Its wrapper calls create_weight and marks the resulting context searcher-only. Java binds a searcher on rewrite and makes an identity map per getValues.

A bare reader lacks Rust wrapper context. Preparation depends on the source.

**Compared paths** · function/queries.rs:685–697,747–751 ↔ ValueSource.java:70–77,127–133,199–205,244–245

**Commits** · `951494268`

- queries.rs L685 (`crates/lucene-search/src/function/queries.rs#L685`) · M76382, M76387

<a id="qsources-qsources_double"></a>
## Qsources double

Both record doc ID, return present unconditionally and call the inner double getter. Rust checks scorer ownership and can fill an all-present batch when values do not retain a score reader.

O(batch length) bookkeeping. Wrapper presence is separate from FunctionValues.exists.

**Compared paths** · function/queries.rs:718–742,754–770 ↔ ValueSource.java:199–220

**Commits** · `951494268`, `fdcbd8d08`

- queries.rs L718 (`crates/lucene-search/src/function/queries.rs#L718`) · M76383, M76384, M76385, M76386, M76388

<a id="qsources-qsources_double_policy"></a>
## Qsources double policy

Double wrappers request scores, decline caching and preserve descriptions. Rust forwards child queries and exposes its inner source for reverse conversion. Both recreate wrappers on rewrite.

Rust prepares source context during rewrite. The two conversion directions have separate dispatch.

**Compared paths** · function/queries.rs:772–789,809–820 ↔ ValueSource.java:184–195,225–231,244–270

**Commits** · `951494268`

- queries.rs L772 (`crates/lucene-search/src/function/queries.rs#L772`) · M76389, M76390, M76391, M76392, M76393, M76395, M76396

<a id="qsources-qsources_explain"></a>
## Qsources explain

Both install a fixed scorer with the requested document and explanation score before opening the source and delegating its explanation.

One supplied score. Further work depends on the inner source.

**Compared paths** · function/queries.rs:792–808 ↔ ValueSource.java:235–240

**Commits** · `951494268`

- queries.rs L792 (`crates/lucene-search/src/function/queries.rs#L792`) · M76394

<a id="qsources-qsources_long"></a>
## Qsources long

Both set the scorer doc, expose FunctionValues.exists on advance, delegate long reads and descriptions, and declare no score or cache requirement. Rust rebuilds context on rewrite.

One cursor per leaf. Long and double wrappers have distinct presence rules.

**Compared paths** · function/queries.rs:835–883 ↔ ValueSource.java:112–179

**Commits** · `951494268`

- queries.rs L835 (`crates/lucene-search/src/function/queries.rs#L835`) · M76397, M76398, M76399, M76400, M76401, M76402, M76403, M76404

<a id="qsources-qsources_from_values"></a>
## Qsources from values

Float and double getters seek exact and substitute zero on absence, whereas exists returns the advance result. Both expose the description independently of doc ID.

One advance per call. Presence distinguishes missing from zero.

**Compared paths** · function/queries.rs:901–918 ↔ ValueSource.java:302–326

**Commits** · `951494268`

- queries.rs L901 (`crates/lucene-search/src/function/queries.rs#L901`) · M76405, M76406, M76407, M76408

<a id="qsources-qsources_from_source"></a>
## Qsources from source

Both unwrap an existing ValueSource-backed double wrapper. For other inputs Rust stores an optional rewritten source in FunctionContext and passes any leaf scorer through, forwarding queries and description. Java rewrites with a supplied searcher during getValues and overrides conversion back to doubles and sorting.

Rust uses the generic forward adapter and sort path. Preparation timing and metadata matter.

**Compared paths** · function/queries.rs:922–955 ↔ ValueSource.java:267–299,332–352

**Commits** · `951494268`

- queries.rs L922 (`crates/lucene-search/src/function/queries.rs#L922`) · M76409, M76410, M76411, M76412, M76413

<a id="qsources-qsources_sort_key"></a>
## Qsources sort key

Rust asks for a native descriptor first. The fallback registers a custom source and produces a comparator refusing leaf access until rewrite. Java returns a rewriteable field backed by its ValueSource.

Registration appends to a shared table. The unprepared comparator returns equal for direct value comparison.

**Compared paths** · function/queries.rs:966–990,1026–1042, top_field.rs:367–406 ↔ ValueSource.java:369–396

**Commits** · `951494268`, `1b22f4b95`

- queries.rs L966 (`crates/lucene-search/src/function/queries.rs#L966`) · M76414, M76415, M76417, M76418

<a id="qsources-qsources_sort_rewrite"></a>
## Qsources sort rewrite

Both prepare reader-wide state. Rust then opens each leaf, encodes every physical document's double as a sortable long and stores shared arrays by document base. Java opens values when the comparator changes leaves and reads candidates when comparing or copying.

Rust precomputation and payload follow summed maxDoc. Java comparator slots follow K. Native descriptors bypass this rewrite.

**Compared paths** · function/queries.rs:995–1019 ↔ ValueSource.java:379–382,405–455

**Commits** · `951494268`

- queries.rs L995 (`crates/lucene-search/src/function/queries.rs#L995`) · M76416

<a id="qsources-qsources_sort_compare"></a>
## Qsources sort compare

Rust clones an Arc to the prepared table, resolves an array by doc base and reads encoded longs for signed comparison. Java compares doubles and keeps bottom, top and copied values in slots.

Expected constant lookup. A missing base errors and an out-of-bounds row falls back to zero. Bind the sort to the correct reader.

**Compared paths** · function/queries.rs:1051–1101 ↔ ValueSource.java:394–455

**Commits** · `951494268`

- queries.rs L1051 (`crates/lucene-search/src/function/queries.rs#L1051`) · M76419, M76420, M76421, M76422

<a id="qsources-qsources_fixture"></a>
## Qsources fixture

Helpers open a saved index, construct body terms and make a sole required clause.

Fixture setup only. No execution.

**Compared paths** · function/tests.rs:22–37 ↔ DirectoryReader.java:60–61, TermQuery.java:54–68, BooleanWeight.java:65–80

**Commits** · `951494268`

- tests.rs L22 (`crates/lucene-search/src/function/tests.rs#L22`) · M76423, M76424, M76425

<a id="qsources-qsources_format"></a>
## Qsources format

Checks decimal and scientific formatting, subnormals, specials, typed suffixes, selected invalid strings, signed byte rendering and object descriptions against Java conventions.

Fixed examples. No exhaustive grammar coverage or test execution.

**Compared paths** · function/tests.rs:40–84 ↔ DoubleDocValues.java:72–73, FloatDocValues.java:70–71, ConstKnnByteVectorValueSource.java:45–46, FunctionValues.java:228–246

**Commits** · `951494268`, `b8f703fd8`

- tests.rs L40 (`crates/lucene-search/src/function/tests.rs#L40`) · M76426

<a id="qsources-qsources_mutable"></a>
## Qsources mutable

Exercises duplication, display, existence, hashing and comparison across seven kinds. Expects signed zeros to be unequal, matching Rust grouping key bit identity. Java direct floating equality uses numeric equality while comparison and hashing distinguish zero signs.

Intent only. Direct equality and grouping behavior require separate consideration.

**Compared paths** · function/tests.rs:87–185 ↔ MutableValue.java:42–65, MutableValueFloat.java:49–68, MutableValueDouble.java:49–69, function/mod.rs:302–308

**Commits** · `951494268`

- tests.rs L87 (`crates/lucene-search/src/function/tests.rs#L87`) · M76427

<a id="qsources-qsources_range_test"></a>
## Qsources range test

Float-backed stub casts to numeric and ordinal values and marks negatives absent. Assertions cover inclusive, exclusive and open bounds, integer limits, parser errors, fallback getters, unsupported operations, cost, filler and explanation.

Intent only. Synthetic float inputs cannot represent every long or double exactly.

**Compared paths** · function/tests.rs:188–270 ↔ FunctionValues.java:40–258, IntDocValues.java:82–114, LongDocValues.java:91–123, DoubleDocValues.java:87–143

**Commits** · `951494268`

- tests.rs L188 (`crates/lucene-search/src/function/tests.rs#L188`) · M76428, M76429, M76430, M76431, M76432, M76433, M76434, M76435

<a id="qsources-qsources_bases_test"></a>
## Qsources bases test

Six typed test implementations supply descriptions and primary getters. Exercises narrowing, missing bool objects, quoted strings, byte rendering, fillers, costs, range selection and unsupported conversions.

Selected values and expected errors. No execution.

**Compared paths** · function/tests.rs:273–409 ↔ DoubleDocValues.java:39–87, BoolDocValues.java:37–97, StrDocValues.java:37–66, LongDocValues.java:39–91, IntDocValues.java:39–82, FloatDocValues.java:37–81

**Commits** · `951494268`

- tests.rs L273 (`crates/lucene-search/src/function/tests.rs#L273`) · M76436, M76437, M76438, M76439, M76440, M76441, M76442, M76443, M76444, M76445, M76446, M76447, M76448, M76449

<a id="qsources-qsources_describe_test"></a>
## Qsources describe test

Tests 80 physical documents with deletions, native sort choices and field names, value descriptions, preparation failures, out-of-order reads, resettable term frequency, ordinal support and vector type restrictions.

Intent only. Expects Rust raw float and double sources to lack a native descriptor, unlike Java.

**Compared paths** · function/tests.rs:413–683 ↔ IntFieldSource.java:35–90, FloatFieldSource.java:35–85, TermFreqValueSource.java:48–110, ValueSource.java:70–77, QueryValueSource.java:141–170

**Commits** · `951494268`, `8b532aeac`

- tests.rs L413 (`crates/lucene-search/src/function/tests.rs#L413`) · M76450

<a id="qsources-qsources_prepare_test"></a>
## Qsources prepare test

Checks nested function discovery, context counts, segment preparation, cache flags, negative infinity clamping, wrapper explanations, reader-only rejection and reverse conversion.

Several checks assert only success or nonempty explanation. Test intent only.

**Compared paths** · function/tests.rs:688–853 ↔ FunctionQuery.java:67–88, FunctionRangeQuery.java:138–178, FunctionMatchQuery.java:86–113, FunctionScoreQuery.java:109–121, ValueSourceScorer.java:85–96

**Commits** · `951494268`, `fc18e364b`

- tests.rs L688 (`crates/lucene-search/src/function/tests.rs#L688`) · M76451

<a id="qsources-qsources_bridges_test"></a>
## Qsources bridges test

Tests score forwarding, reader function rewrite and caching, phrase-backed sources, native versus explicitly rewritten composite sorts, absent and two-phase scorers, repeated advances, nested boosts, NaN and negative explanations and signed zero min/max.

Intent only. Score-source round trips do not exercise missing numeric fields. Sort checks include size and status.

**Compared paths** · function/tests.rs:857–1155 ↔ ValueSource.java:267–335,369–455, IndexReaderFunctions.java:48–131, FunctionScoreQuery.java:84–121,175–206

**Commits** · `951494268`, `fc18e364b`

- tests.rs L857 (`crates/lucene-search/src/function/tests.rs#L857`) · M76452

<a id="qsources-qsources_render_test"></a>
## Qsources render test

Exercises nested Boolean and DisMax parentheses, minimum-should-match display and field-specific similarity dispatch, sqrt tf and BM25 defaults.

Fixed strings and policy checks only. No execution.

**Compared paths** · function/tests.rs:1160–1237 ↔ FunctionQuery.java:174–175, FunctionMatchQuery.java:76–77, FunctionScoreQuery.java:139–140, ClassicSimilarity.java:51–52, BM25Similarity.java:84–98

**Commits** · `951494268`, `c49f72709`, `795bdfd5d`

- tests.rs L1160 (`crates/lucene-search/src/function/tests.rs#L1160`) · M76453

<a id="qsources-qsources_similarity_test"></a>
## Qsources similarity test

Compares explanation and hit score bits under Classic and BM25 for required and optional terms, field existence, fixed scores and TF sources. Expects rejection of TF under BM25.

Compares returned hits only. No execution.

**Compared paths** · function/tests.rs:1245–1304 ↔ BooleanWeight.java:65–129, TermQuery.java:59–82, TFValueSource.java:51–60

**Commits** · `fc18e364b`

- tests.rs L1245 (`crates/lucene-search/src/function/tests.rs#L1245`) · M76454

<a id="qsources-qsources_dimensions_test"></a>
## Qsources dimensions test

Checks float and byte vector length mismatches for four similarity functions, covering float, double and string reads and a valid equal-length float case.

Rust error-message checks differ from Java assertion mechanics. Intent only.

**Compared paths** · function/tests.rs:1311–1354 ↔ FloatVectorSimilarityFunction.java:36–46, ByteVectorSimilarityFunction.java:36–47

**Commits** · `f472d8705`

- tests.rs L1311 (`crates/lucene-search/src/function/tests.rs#L1311`) · M76455

<a id="qsources-qsources_nesting_test"></a>
## Qsources nesting test

Builds twenty query-backed layers under a score function and checks discovery yields twenty-one function entries.

Targets one-pass Rust preparation bookkeeping. No timing or execution.

**Compared paths** · function/tests.rs:1360–1371 ↔ FunctionScoreQuery.java:125–135, QueryValueSource.java:82–85, FunctionQuery.java:67–78

**Commits** · `075b45115`

- tests.rs L1360 (`crates/lucene-search/src/function/tests.rs#L1360`) · M76456

<a id="qsources-qsources_batches_setup"></a>
## Qsources batches setup

Builds two segments of 5000 and 300 docs, deletes every eleventh first-segment doc and prepares body terms, sparse and dense values, arithmetic trees, aligned and offset batches, thirds, singletons and wide jumps. Converts results to float bits or error strings.

Synthetic fixtures for Rust differential tests. No execution.

**Compared paths** · function/tests.rs:1411–1541,1777–1779 ↔ NumericDocValuesField.java:34–87, LinearFloatFunction.java:49–60, ProductFloatFunction.java:35–40, ReciprocalFloatFunction.java:61–72

**Commits** · `fdcbd8d08`

- tests.rs L1411 (`crates/lucene-search/src/function/tests.rs#L1411`) · M76457, M76458, M76459, M76460, M76461, M76467

<a id="qsources-qsources_batches_scale"></a>
## Qsources batches scale

Compares existing-value visits with scalar presence checks and raw float bits across leaves, numeric fields, absent field and composite function.

Covers maxDoc traversal including deletions. Test intent only.

**Compared paths** · function/tests.rs:1544–1577 ↔ ScaleFloatFunction.java:61–99

**Commits** · `daf328d9e`

- tests.rs L1544 (`crates/lucene-search/src/function/tests.rs#L1544`) · M76462

<a id="qsources-qsources_batches_values"></a>
## Qsources batches values

Builds per-document float and double references, then compares each successful batch by bits or checks for an error among corresponding inputs.

Rust scalar reference. Does not require matching error type. No execution.

**Compared paths** · function/tests.rs:1580–1632 ↔ FunctionValues.java:48–62, FloatDocValues.java:47–66, IntFieldSource.java:59–83

**Commits** · `fdcbd8d08`

- tests.rs L1580 (`crates/lucene-search/src/function/tests.rs#L1580`) · M76463

<a id="qsources-qsources_batches_range"></a>
## Qsources batches range

Compares scalar range selection and optional scores against dense, offset and every-third batches for open, numeric, ordinal and source-specific ranges.

Every-third case checks only matching documents on mutual success. Intent only.

**Compared paths** · function/tests.rs:1635–1717 ↔ FunctionValues.java:228–258, IntDocValues.java:82–114, LongDocValues.java:91–123, ValueSourceScorer.java:45–91

**Commits** · `fdcbd8d08`

- tests.rs L1635 (`crates/lucene-search/src/function/tests.rs#L1635`) · M76464

<a id="qsources-qsources_batches_cursor"></a>
## Qsources batches cursor

Checks reverse batch rejection, last-doc reuse and scalar-to-batch transition. Also checks all-present and bitwise outputs for an unscored composite and disables batching for a product retaining a score reader.

Checks inter-call ordering on selected columns. No execution.

**Compared paths** · function/tests.rs:1720–1775 ↔ FloatFieldSource.java:59–78, ValueSource.java:199–225

**Commits** · `fdcbd8d08`

- tests.rs L1720 (`crates/lucene-search/src/function/tests.rs#L1720`) · M76465, M76466

<a id="qsources-qsources_batches_search"></a>
## Qsources batches search

Generates boosted, filtered, optional and standalone queries over terms, predicates, ranges and arithmetic. Compares uncached Rust search with batching on and off at K of 1, 10 and 2000 using total metadata and doc/score bits.

Rust internal comparison rather than a cross-language execution. Test intent only.

**Compared paths** · function/tests.rs:1781–1932 ↔ FunctionScoreQuery.java:84–121, FunctionRangeQuery.java:138–178, FunctionMatchQuery.java:86–113, FunctionQuery.java:130–141

**Commits** · `fdcbd8d08`, `0bd17818a`

- tests.rs L1781 (`crates/lucene-search/src/function/tests.rs#L1781`) · M76468, M76469, M76470

<a id="qsources-qsources_boost_test"></a>
## Qsources boost test

Defines a score-dependent noncacheable source opting into inner boost propagation. Compares this Rust extension to a directly boosted Boolean query for hit and explanation bits. Java normally passes unit boost into the inner weight.

Default score wrapper is compared for count only. Intent only.

**Compared paths** · function/tests.rs:1940–2013 ↔ FunctionScoreQuery.java:109–121, DoubleValuesSource.java:317–338

**Commits** · `5a5347c47`

- tests.rs L1940 (`crates/lucene-search/src/function/tests.rs#L1940`) · M76471, M76472, M76473, M76474, M76475, M76476

<a id="qsources-qsources_retry_test"></a>
## Qsources retry test

Atomic probe fails its first open, counts presence checks, marks doc zero missing and provides nonfinite values before the usable range. Test expects deferred scanning, retry and shared extrema across four threads with one successful maxDoc traversal.

Targets Rust worker coordination and finite filtering. No execution or concurrency proof.

**Compared paths** · function/tests.rs:2016–2099 ↔ ScaleFloatFunction.java:61–128

**Commits** · `daf328d9e`

- tests.rs L2016 (`crates/lucene-search/src/function/tests.rs#L2016`) · M76477, M76478, M76479, M76480, M76481, M76482

<a id="qsources-qsources_query_scale_test"></a>
## Qsources query scale test

Compares prepared and deferred query scaling for presence and score bits using supplied norms. Separately compares ordered scan output with scalar confirmed values for present and absent terms and a phrase.

Checks selected fixture queries via Rust scalar comparison only. No execution.

**Compared paths** · function/tests.rs:2102–2173 ↔ ScaleFloatFunction.java:61–128, QueryValueSource.java:82–85,132–170

**Commits** · `daf328d9e`

- tests.rs L2102 (`crates/lucene-search/src/function/tests.rs#L2102`) · M76483, M76484

<a id="qsources-qsources_const_contract"></a>
## Qsources const contract

Both specify four numeric getter types and boxed-number and boolean projections. Rust uses ObjectVal for the tagged representation.

Abstract signatures only. Conversion details reside in each implementation.

**Compared paths** · function/valuesource/constants.rs:16–22 ↔ ConstNumberSource.java:22–33

**Commits** · `951494268`

- constants.rs L16 (`crates/lucene-search/src/function/valuesource/constants.rs#L16`) · M76485, M76486, M76487, M76488, M76489, M76490

<a id="qsources-qsources_const_float"></a>
## Qsources const float

Stores the float and widened double, constructs a FloatDocValues wrapper, renders const text and casts directly for integer views. Boolean is nonzero and number retains float identity.

Constant numeric work and per-leaf description allocation. Floating rendering depends on the formatting helper.

**Compared paths** · function/valuesource/constants.rs:33–38,75–109 ↔ ConstValueSource.java:30–43,94–120

**Commits** · `951494268`

- constants.rs L33 (`crates/lucene-search/src/function/valuesource/constants.rs#L33`) · M76491, M76500, M76501, M76502, M76503, M76504, M76505, M76506, M76507

<a id="qsources-qsources_const_float_values"></a>
## Qsources const float values

Per-document getters ignore doc ID and mirror direct scalar casts, object type, nonzero boolean and source description.

Constant scalar work. Rust clones the stored description when requested.

**Compared paths** · function/valuesource/constants.rs:48–71 ↔ ConstValueSource.java:45–76

**Commits** · `951494268`

- constants.rs L48 (`crates/lucene-search/src/function/valuesource/constants.rs#L48`) · M76492, M76493, M76494, M76495, M76496, M76497, M76498, M76499

<a id="qsources-qsources_const_double"></a>
## Qsources const double

Caches float and long conversions of the double, derives int by narrowing the cached long and retains double identity for boxed values and descriptions. Boolean checks nonzero.

Constant numeric work. Intermediate long matters outside the int range.

**Compared paths** · function/valuesource/constants.rs:121–127,166–201 ↔ DoubleConstValueSource.java:31–45,97–123

**Commits** · `951494268`

- constants.rs L121 (`crates/lucene-search/src/function/valuesource/constants.rs#L121`) · M76508, M76517, M76518, M76519, M76520, M76521, M76522, M76523, M76524

<a id="qsources-qsources_const_double_values"></a>
## Qsources const double values

Both expose cached and narrowed conversions for any doc. Raw numeric display is distinct from the document's full constant description.

Constant scalar work plus string formatting or cloning.

**Compared paths** · function/valuesource/constants.rs:138–162 ↔ DoubleConstValueSource.java:47–78

**Commits** · `951494268`

- constants.rs L138 (`crates/lucene-search/src/function/valuesource/constants.rs#L138`) · M76509, M76510, M76511, M76512, M76513, M76514, M76515, M76516

<a id="qsources-qsources_literal"></a>
## Qsources literal

Both expose a constant string and copy UTF-8 into a reusable target with success even for an empty literal. Java holds a string and BytesRef. Rust borrows source text and clones strings for per-leaf state and owned getter results.

Copies follow literal byte length. The byte target can reuse capacity.

**Compared paths** · function/valuesource/constants.rs:211–253 ↔ LiteralValueSource.java:36–71

**Commits** · `951494268`

- constants.rs L211 (`crates/lucene-search/src/function/valuesource/constants.rs#L211`) · M76525, M76526, M76527, M76528, M76529, M76530, M76531

<a id="qsources-qsources_const_vector_setup"></a>
## Qsources const vector setup

Float construction checks every component for finiteness. Byte construction takes the array directly. Rust takes ownership and clones data and renders the array description when opening leaf values. Java retains array references.

O(D) float validation and Rust per-leaf preparation for D components. Rendering byte arrays uses signed values.

**Compared paths** · function/valuesource/constants.rs:267–275,297–324,346–361 ↔ ConstKnnFloatValueSource.java:32–39,71–72, ConstKnnByteVectorValueSource.java:31–38,70–71

**Commits** · `951494268`

- constants.rs L267 (`crates/lucene-search/src/function/valuesource/constants.rs#L267`) · M76532, M76536, M76537, M76538, M76542, M76543

<a id="qsources-qsources_const_vector_values"></a>
## Qsources const vector values

Document-independent float and byte getters return owned vector clones in Rust and underlying arrays in Java. Both format raw arrays or combine a source description with the displayed vector.

O(D) copy per Rust vector getter. A caller's lifetime requirements determine whether borrowing is possible.

**Compared paths** · function/valuesource/constants.rs:284–293,333–342 ↔ ConstKnnFloatValueSource.java:41–52, ConstKnnByteVectorValueSource.java:40–51

**Commits** · `951494268`

- constants.rs L284 (`crates/lucene-search/src/function/valuesource/constants.rs#L284`) · M76533, M76534, M76535, M76539, M76540, M76541

<a id="qsources-qsources_column"></a>
## Qsources column

Field-backed values use forward-only access and permit repeated requests. Java keeps a numeric iterator. Rust prefers a direct NumericReader when metadata is available and otherwise wraps an iterator, caching the last document's optional value.

Constant scalar state plus codec storage. Direct reads avoid the boxed iterator path for ordinary numeric columns.

**Compared paths** · function/valuesource/fields.rs:32,73–105,178–197 ↔ FieldCacheSource.java:25–38, IntFieldSource.java:50–90, LongFieldSource.java:62–90

**Commits** · `951494268`, `8b532aeac`

- fields.rs L32 (`crates/lucene-search/src/function/valuesource/fields.rs#L32`) · M76544, M76546, M76547, M76548, M76549, M76551

<a id="qsources-qsources_window"></a>
## Qsources window

Rust chooses a direct window when first is monotone, last minus aligned start is below 4096 and four times batch size exceeds three times this span. Sparse columns round the window to words. Presence bits distinguish missing from zero. Other cases use scalar reads. Both leave last requested row accessible.

Assumes ascending docs and matching output lengths. O(window plus batch) work and bounded window scratch. Java exposes per-doc getters.

**Compared paths** · function/valuesource/fields.rs:51–60,119–174 ↔ IntFieldSource.java:59–83, FloatFieldSource.java:59–78

**Commits** · `fdcbd8d08`, `8b532aeac`

- fields.rs L58 (`crates/lucene-search/src/function/valuesource/fields.rs#L58`) · M76545, M76550

<a id="qsources-qsources_selected_numeric"></a>
## Qsources selected numeric

MIN takes one nextValue and MAX consumes docValueCount values. Both refresh on successful movement and forward doc ID and cost. Floating views undo the sortable-bit transformation after selection.

Wrapper calls scale with the requested ordinal. Actual decoding depends on the backing iterator. Java can unwrap singletons.

**Compared paths** · function/valuesource/fields.rs:213–317 ↔ SortedNumericSelector.java:47–99,104–210

**Commits** · `951494268`

- fields.rs L213 (`crates/lucene-search/src/function/valuesource/fields.rs#L213`) · M76552, M76553, M76554, M76555, M76556, M76557, M76558, M76559, M76560

<a id="qsources-qsources_selected_set"></a>
## Qsources selected set

Both forward movement and cache the chosen ordinal. Rust selects index zero, count minus one, floor of (count minus one)/2 or floor of count/2 then walks through that ordinal.

O(selected index plus one) iterator calls. Excludes underlying row preparation.

**Compared paths** · function/valuesource/fields.rs:330–396 ↔ SortedSetSelector.java:39–85,106–129,158–160,232–238,310–317,389–396

**Commits** · `951494268`

- fields.rs L330 (`crates/lucene-search/src/function/valuesource/fields.rs#L330`) · M76561, M76562, M76563, M76564, M76565, M76566, M76567

<a id="qsources-qsources_selected_dictionary"></a>
## Qsources selected dictionary

Guards total distinct ordinals below signed int maximum, exposes current ordinal and count and delegates dictionary lookup. Rust checks term lookup result conversion and returns owned bytes for an ordinal.

Dictionary encoding controls seek cost. Rust ordinal lookup also pays for result bytes.

**Compared paths** · function/valuesource/fields.rs:400–439 ↔ SortedSetSelector.java:61–85,139–155

**Commits** · `951494268`

- fields.rs L400 (`crates/lucene-search/src/function/valuesource/fields.rs#L400`) · M76568, M76569, M76570, M76571, M76572

<a id="qsources-qsources_int_values"></a>
## Qsources int values

Both return zero for missing integer reads and check presence for range membership. Rust narrows to i32 before float conversion, reads batches into reusable scratch and can append matching docs and optional scores for numeric ranges.

O(batch) scratch plus selected output. Ordinal ranges decline the native integer batch.

**Compared paths** · function/valuesource/fields.rs:454–502 ↔ IntFieldSource.java:50–83, IntDocValues.java:82–114

**Commits** · `951494268`, `fdcbd8d08`

- fields.rs L454 (`crates/lucene-search/src/function/valuesource/fields.rs#L454`) · M76573, M76574, M76575, M76576, M76577

<a id="qsources-qsources_int_field"></a>
## Qsources int field

Both expose field identity, int description, native integer sort and leaf values. Rust visits existing floats for scaling through bounded numeric windows, narrowing before conversion.

O(maxDoc) traversal for a full scale visit, excluding missing values from the callback. No coverage credit for the separate shared helper.

**Compared paths** · function/valuesource/fields.rs:512–585 ↔ IntFieldSource.java:35–90, ScaleFloatFunction.java:68–85

**Commits** · `951494268`, `8b532aeac`, `daf328d9e`

- fields.rs L512 (`crates/lucene-search/src/function/valuesource/fields.rs#L512`) · M76578, M76580, M76581, M76582, M76583, M76584

<a id="qsources-qsources_multi_int"></a>
## Qsources multi int

Both keep field, MIN or MAX and optional missing sort value, construct selected plain numeric values for scoring and generate a selector-aware numeric sort. The shared Rust helper applies direction and a supplied missing value.

Constant descriptor plus field bytes. The configurable sort sentinel does not replace missing values for function evaluation.

**Compared paths** · function/valuesource/fields.rs:598–667 ↔ MultiValuedIntFieldSource.java:42–69, SortedNumericSelector.java:47–99

**Commits** · `951494268`

- fields.rs L598 (`crates/lucene-search/src/function/valuesource/fields.rs#L598`) · M76585, M76586, M76587, M76588, M76589, M76590, M76591

<a id="qsources-qsources_long_values"></a>
## Qsources long values

Both distinguish a missing object or string from a numeric zero fallback. Rust reads batches into reusable buffers for narrowing long values to float.

Linear batch conversion. Floats cannot distinguish all large long values.

**Compared paths** · function/valuesource/fields.rs:678–707 ↔ LongFieldSource.java:62–109, LongDocValues.java:49–50

**Commits** · `951494268`, `fdcbd8d08`

- fields.rs L678 (`crates/lucene-search/src/function/valuesource/fields.rs#L678`) · M76592, M76593, M76594, M76595, M76596, M76597

<a id="qsources-qsources_long_field"></a>
## Qsources long field

Both expose the named numeric column, long descriptor and native long sort. Rust routes full scans for existing floats through the shared numeric window helper and converts i64 directly to f32.

Leaf cursor state plus bounded window space on full scans. Visits include physical rows irrespective of deletion.

**Compared paths** · function/valuesource/fields.rs:717–759 ↔ LongFieldSource.java:35–41,57–90,120–122, ScaleFloatFunction.java:68–85

**Commits** · `951494268`, `8b532aeac`, `daf328d9e`

- fields.rs L717 (`crates/lucene-search/src/function/valuesource/fields.rs#L717`) · M76598, M76599, M76600, M76601, M76602, M76603

<a id="qsources-qsources_multi_long"></a>
## Qsources multi long

Both constructors default to no explicit sort missing value and allow a supplied long. The function reads selected MIN or MAX as plain long, includes the selector in its description and preserves direction and missing key for sorting.

Row width affects selection. Missing scores and missing sort policy remain separate.

**Compared paths** · function/valuesource/fields.rs:771–819 ↔ MultiValuedLongFieldSource.java:42–69

**Commits** · `951494268`

- fields.rs L771 (`crates/lucene-search/src/function/valuesource/fields.rs#L771`) · M76604, M76605, M76606, M76607, M76608, M76609

<a id="qsources-qsources_float_values"></a>
## Qsources float values

Both decode the low 32 bits as IEEE float and supply positive zero for missing documents. Rust batch paths honor presence bits and widen decoded floats to double when requested.

Batch conversion and reusable scratch grow with requested length. Existence is independent of the numeric result.

**Compared paths** · function/valuesource/fields.rs:831–870 ↔ FloatFieldSource.java:50–78, FloatDocValues.java:65–66

**Commits** · `951494268`, `fdcbd8d08`

- fields.rs L831 (`crates/lucene-search/src/function/valuesource/fields.rs#L831`) · M76610, M76611, M76612, M76613, M76614

<a id="qsources-qsources_float_field"></a>
## Qsources float field

The named float source opens a numeric column, decodes raw float bits and supports an existing-value scan for scaling. Java creates a FLOAT key directly. Rust explicitly declines native sort because its numeric keys expect sortable bits and delegates through ValueSource.

Full existing-value traversal follows maxDoc. Custom sort preparation is separate from field decoding.

**Compared paths** · function/valuesource/fields.rs:881–919 ↔ FloatFieldSource.java:35–85, ScaleFloatFunction.java:68–85

**Commits** · `951494268`, `8b532aeac`, `daf328d9e`

- fields.rs L881 (`crates/lucene-search/src/function/valuesource/fields.rs#L881`) · M76615, M76616, M76617, M76618, M76619

