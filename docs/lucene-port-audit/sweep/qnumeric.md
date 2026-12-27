# Numeric and vector value sources and sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qnumeric-source_debug"></a>
## Source debug

Forward object formatting to source descriptions.

Output size dependent.

**Compared paths** · values_source.rs:408–416 and DoubleValuesSource.java:121, LongValuesSource.java:62

**Commits** · `b50ad70cb`

- values_source.rs L408 (`crates/lucene-search/src/values_source.rs#L408`) · M82415, M82416

<a id="qnumeric-numeric_lookup"></a>
## Numeric lookup

Cacheability follows generation, false on missing reader. Reject incompatible declared types then open numeric reader if present.

EX95 covers type None.

**Compared paths** · values_source.rs:425–465 and DocValues.java getNumeric, isCacheable

**Commits** · `b50ad70cb`

- values_source.rs L425 (`crates/lucene-search/src/values_source.rs#L425`) · M82417, M82418, M82419

<a id="qnumeric-numeric_cursor"></a>
## Numeric cursor

Store only successful raw values. Delegate presence then cast long, reinterpret double bits, low float bits or call decoder. Batch enabled.

Previous value invalid after absence.

**Compared paths** · values_source.rs:474–535 and DoubleValuesSource.java:482–496, LongValuesSource.java:263–271

**Commits** · `b50ad70cb`, `fdcbd8d08`

- values_source.rs L474 (`crates/lucene-search/src/values_source.rs#L474`) · M82420, M82421, M82422, M82423, M82424, M82425

<a id="qnumeric-field_double"></a>
## Field double

Bind column and cloned decoder without scores. Explain exact double or missing. Integer aliases long. Label includes only field.

EX30 covers decoder identity.

**Compared paths** · values_source.rs:539–608 and DoubleValuesSource.java:454–520

**Commits** · `b50ad70cb`, `951494268`

- values_source.rs L539 (`crates/lucene-search/src/values_source.rs#L539`) · M82426, M82427, M82428, M82429, M82430, M82431, M82432, M82433, M82434, M82435

<a id="qnumeric-score_passthrough"></a>
## Score passthrough

Require score cursor, pass through and disable caching. Clone explanation where Java returns reference.

Clone cost follows tree.

**Compared paths** · values_source.rs:618–651 and DoubleValuesSource.java:317–350

**Commits** · `b50ad70cb`

- values_source.rs L618 (`crates/lucene-search/src/values_source.rs#L618`) · M82436, M82437, M82438, M82439, M82440, M82441

<a id="qnumeric-double_constant"></a>
## Double constant

Fixed value independent of score. Explain as double. Add decimal to small integral finite values, Rust default elsewhere.

Exponent formatting not assumed identical.

**Compared paths** · values_source.rs:657–697 and DoubleValuesSource.java:367–418

**Commits** · `b50ad70cb`, `951494268`

- values_source.rs L657 (`crates/lucene-search/src/values_source.rs#L657`) · M82442, M82443, M82445, M82446, M82447, M82448

<a id="qnumeric-query_source"></a>
## Query source

Keep original for description, structural rewrite for scorer and Boolean form for searcher. Leaf opens scorer. Standalone unzips leaf scores and walks sorted docs. Expose child, require searcher but no outer scores or caching.

Three owned forms. Java binds weight. EX93 and EX162.

**Compared paths** · values_source.rs:717–767,794–796,829–844 and DoubleValuesSource.java:655–747

**Commits** · `b50ad70cb`, `951494268`, `3953a0eba`, `c49f72709`

- values_source.rs L717 (`crates/lucene-search/src/values_source.rs#L717`) · M82449, M82450, M82451, M82452, M82453, M82454, M82455, M82457, M82460, M82461

<a id="qnumeric-query_explain"></a>
## Query explain

Explain local clause with global statistics or add leaf base and call searcher. Java delegates to weight.

Assumes valid ordinal and doc.

**Compared paths** · values_source.rs:769–793 and DoubleValuesSource.java:747–749

**Commits** · `951494268`

- values_source.rs L769 (`crates/lucene-search/src/values_source.rs#L769`) · M82456

<a id="qnumeric-query_advance"></a>
## Query advance

Advance only when behind. Reset confirmation on movement and verify once per doc. Widen score on demand.

Monotone stream.

**Compared paths** · values_source.rs:807–825 and DoubleValuesSource.java:711–744

**Commits** · `951494268`

- values_source.rs L807 (`crates/lucene-search/src/values_source.rs#L807`) · M82458, M82459

<a id="qnumeric-field_long"></a>
## Field long

Integer aliases long. Bind reader without scores, label field and consult generation for caching.

Same boundary as EX95.

**Compared paths** · values_source.rs:854–884 and LongValuesSource.java:253–281

**Commits** · `b50ad70cb`

- values_source.rs L854 (`crates/lucene-search/src/values_source.rs#L854`) · M82462, M82463, M82464, M82465, M82466, M82467

<a id="qnumeric-long_constant"></a>
## Long constant

Always present fixed long with constant introspection, cacheable and score independent.

Scalar state.

**Compared paths** · values_source.rs:892–926 and LongValuesSource.java:183–228

**Commits** · `b50ad70cb`, `42b0f900b`

- values_source.rs L892 (`crates/lucene-search/src/values_source.rs#L892`) · M82468, M82469, M82470, M82471, M82472, M82473, M82474, M82475

<a id="qnumeric-double_as_long"></a>
## Double as long

Forward presence and dependencies. Cast or encode sortable bits. Only cast delegates cacheability. Retain kind across replacement.

EX96 covers Java rewrite losing sortable semantics.

**Compared paths** · values_source.rs:953–1026 and DoubleValuesSource.java:124–247

**Commits** · `b50ad70cb`, `951494268`, `3953a0eba`

- values_source.rs L953 (`crates/lucene-search/src/values_source.rs#L953`) · M82476, M82477, M82478, M82479, M82480, M82481, M82482, M82483, M82484, M82485

<a id="qnumeric-long_as_double"></a>
## Long as double

Delegate access, caching and dependencies. Widen long and rewrap replacements.

IEEE double precision. See EX172.

**Compared paths** · values_source.rs:1034–1080 and LongValuesSource.java:92–132

**Commits** · `b50ad70cb`, `951494268`, `3953a0eba`

- values_source.rs L1034 (`crates/lucene-search/src/values_source.rs#L1034`) · M82486, M82487, M82488, M82489, M82490, M82491, M82492, M82493, M82494

<a id="qnumeric-vector_binding"></a>
## Vector binding

Missing field returns absence. Validate dimension and encoding then supply reader, field number, similarity and dimension.

EX139 covers non-vector fields.

**Compared paths** · values_source.rs:1089–1115 and FloatVectorSimilarityValuesSource.java:41–46, ByteVectorSimilarityValuesSource.java:40–45

**Commits** · `b50ad70cb`

- values_source.rs L1089 (`crates/lucene-search/src/values_source.rs#L1089`) · M82495

<a id="qnumeric-vector_seek"></a>
## Vector seek

Hold current ordinal and doc. Reuse current or reject earlier target. Probe exponentially then binary search the remaining bracket for first doc at least target. Score only on read. Reject mismatched dimensions.

Logarithmic probes in ordinal gap versus direct Java dense advance. Bounded cursor state, different from EX161.

**Compared paths** · values_source.rs:1128–1193 and VectorSimilarityValuesSource.java:36–51

**Commits** · `774c47c43`, `b50ad70cb`

- values_source.rs L1128 (`crates/lucene-search/src/values_source.rs#L1128`) · M82496, M82497, M82498, M82499

<a id="qnumeric-vector_float"></a>
## Vector float

Capture query copy per binding and score flat float vectors using configured similarity and field reader. Require search context, no scores, cacheable. Java requests codec scorer.

EX101 and EX102 cover owned values and quantization. Dimension check before scoring.

**Compared paths** · values_source.rs:1203–1270 and FloatVectorSimilarityValuesSource.java:34–69

**Commits** · `b50ad70cb`, `3953a0eba`, `774c47c43`

- values_source.rs L1203 (`crates/lucene-search/src/values_source.rs#L1203`) · M82500, M82501, M82502, M82503, M82504, M82505, M82506

<a id="qnumeric-vector_byte"></a>
## Vector byte

Validate byte shape, bind flat cursor, clone target once per binding and score borrowed byte slices. Render as signed bytes. Cacheable and needs search context but no scores.

Avoids allocating a float vector per comparison. EX139 for absent vector capability.

**Compared paths** · values_source.rs:1279–1329 and ByteVectorSimilarityValuesSource.java:33–67

**Commits** · `b50ad70cb`, `3953a0eba`, `774c47c43`

- values_source.rs L1279 (`crates/lucene-search/src/values_source.rs#L1279`) · M82507, M82508, M82509, M82510, M82511, M82512

<a id="qnumeric-vector_raw"></a>
## Vector raw

Optional similarity overrides field default. Both select raw float cursor. Java uses rescorer without override or direct comparison with one. Same cache and score flags.

See EX101 for cost per value.

**Compared paths** · values_source.rs:1343–1391 and FullPrecisionFloatVectorSimilarityValuesSource.java:77–161

**Commits** · `b50ad70cb`, `3953a0eba`

- values_source.rs L1343 (`crates/lucene-search/src/values_source.rs#L1343`) · M82513, M82514, M82515, M82516, M82517, M82518

<a id="qnumeric-late_score"></a>
## Late score

Custom comparison contract or sum per-query-token maxima. Initialize maxima and empty document result to smallest positive subnormal. Check pair dimensions and preserve NaN and signed-zero maximum behavior.

Pairwise work proportional to query tokens times doc tokens times dimension.

**Compared paths** · values_source.rs:1400–1462 and LateInteractionFloatValuesSource.java:150–180

**Commits** · `b50ad70cb`, `aca8c648f`

- values_source.rs L1400 (`crates/lucene-search/src/values_source.rs#L1400`) · M82519, M82520, M82521

<a id="qnumeric-late_binary"></a>
## Late binary

Little-endian dimension then packed floats. Reject empty or ragged input. Decode checks positive width and complete rows before allocating nested arrays.

Both allocate by token count and dimensions for valid inputs. Invalid lengths can produce different errors.

**Compared paths** · values_source.rs:1466–1525 and LateInteractionField.java:74–132

**Commits** · `b50ad70cb`

- values_source.rs L1466 (`crates/lucene-search/src/values_source.rs#L1466`) · M82522, M82523

<a id="qnumeric-late_binding"></a>
## Late binding

Validate rectangular nonempty query. Use supplied callback or default sum-max. Bind binary column or empty. Advance borrows bytes and value access decodes then compares. Cacheable and independent of scores.

EX173 and EX174 cover callback identity and copies.

**Compared paths** · values_source.rs:1542–1650 and LateInteractionFloatValuesSource.java:45–147

**Commits** · `b50ad70cb`

- values_source.rs L1542 (`crates/lucene-search/src/values_source.rs#L1542`) · M82524, M82525, M82526, M82527, M82528, M82529, M82530, M82531

<a id="qnumeric-sort_score"></a>
## Sort score

Expose current float as always-present score cell. Clone source and missing sentinel for comparator. Render reverse flag and decode sortable double for display.

Constant cell per active leaf.

**Compared paths** · values_source.rs:1662–1711 and DoubleValuesSource.java:523–613

**Commits** · `1b22f4b95`, `3953a0eba`, `9622ab516`

- values_source.rs L1662 (`crates/lucene-search/src/values_source.rs#L1662`) · M82532, M82533, M82534, M82535, M82536

<a id="qnumeric-sort_rewrite"></a>
## Sort rewrite

Precompute only searcher-dependent score-independent sources by leaf base. Fill optional keys using 512-doc double batches when capable, else scalar double or long. Java rewrites source without eager column.

EX93. Batching reduces dispatch but retains all slots.

**Compared paths** · values_source.rs:1720–1781 and DoubleValuesSource.java:557–565, LongValuesSource.java:318–328

**Commits** · `3953a0eba`, `eafb02994`

- values_source.rs L1720 (`crates/lucene-search/src/values_source.rs#L1720`) · M82537

<a id="qnumeric-sort_prepared"></a>
## Sort prepared

Share prepared map, resolve leaf by base, fail on unknown base and default missing keys. Compare signed long keys.

Constant expected lookup. Map retained across comparator clones.

**Compared paths** · values_source.rs:1792–1848 and DoubleValuesSource.java:586–611

**Commits** · `3953a0eba`

- values_source.rs L1792 (`crates/lucene-search/src/values_source.rs#L1792`) · M82538, M82539, M82540, M82541

<a id="qnumeric-sort_local"></a>
## Sort local

Bind local reader and pass shared score cell only when needed. Set each score then read exact value or missing. Encode double to sortable signed long and compare keys.

On-demand per requested doc. Requires reader-local source.

**Compared paths** · values_source.rs:1868–1937 and DoubleValuesSource.java:586–611, LongValuesSource.java:347–371

**Commits** · `1b22f4b95`

- values_source.rs L1868 (`crates/lucene-search/src/values_source.rs#L1868`) · M82542, M82543, M82544, M82545

<a id="qnumeric-sort_factory"></a>
## Sort factory

Register custom comparator source using description, direction and encoded missing double or raw missing long.

EX77 covers registration lifetime.

**Compared paths** · values_source.rs:1946–1971 and DoubleValuesSource.java:525–530, LongValuesSource.java:289–300

**Commits** · `1b22f4b95`

- values_source.rs L1946 (`crates/lucene-search/src/values_source.rs#L1946`) · M82546, M82547

<a id="qnumeric-value_tests_vector"></a>
## Value tests vector

Synthetic stride-three cursor asserts at most 42 probes through one million ordinals and monotone exhaustion. Fixtures cover malformed packed vectors, aggregate example, empty document, shape, NaN and signed-zero ties.

Synthetic probes exclude lookup cost within codec.

**Compared paths** · values_source.rs:1978–2065 and VectorSimilarityValuesSource.java, LateInteractionField.java, LateInteractionFloatValuesSource.java

**Commits** · `774c47c43`, `b50ad70cb`

- values_source.rs L1978 (`crates/lucene-search/src/values_source.rs#L1978`) · M82548, M82549, M82550, M82551

<a id="qnumeric-value_tests_scalar"></a>
## Value tests scalar

Fixtures check raw decoders, sortable NaN and negative ordering, descriptions, constant access and Rust zero read on empty.

Java empty read throws outside valid presence contract.

**Compared paths** · values_source.rs:2068–2111 and DoubleValues.java, DoubleValuesSource.java, LongValuesSource.java

**Commits** · `b50ad70cb`

- values_source.rs L2068 (`crates/lucene-search/src/values_source.rs#L2068`) · M82552, M82553

