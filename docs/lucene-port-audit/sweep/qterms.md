# Term, vector and interval construction

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qterms-function_bool_simple_links"></a>
## Function bool simple links

The label wraps a single child description. Exposing a borrowed child enables the default weight walk, equivalent to Java forwarding creation to that source.

One local reference plus the cost of formatting the nested description.

**Compared paths** · function/valuesource/functions.rs:1162–1167, SimpleBoolFunction.java:63–64,80–81

**Commits** · `951494268`

- functions.rs L1162 (`crates/lucene-search/src/function/valuesource/functions.rs#L1162`) · M76782, M76783

<a id="qterms-function_bool_multi"></a>
## Function bool multi

An ordered vector of sources opens one value handle per input. A shared callback implements the per-document Boolean operation. Source and value display visit all inputs in order with comma separators.

Per-leaf work and storage grow with arity. Callback cost and short-circuit behavior are user supplied.

**Compared paths** · function/valuesource/functions.rs:1184–1225, MultiBoolFunction.java:35–109

**Commits** · `951494268`

- functions.rs L1184 (`crates/lucene-search/src/function/valuesource/functions.rs#L1184`) · M76784, M76785, M76786, M76787, M76788, M76789

<a id="qterms-function_bool_comparison"></a>
## Function bool comparison

Both operands open in order, a comparison callback receives their per-leaf values and existence uses short-circuit conjunction. The source name and both operands form the display string.

Presence and comparison are separate operations. No assumption about callback behavior.

**Compared paths** · function/valuesource/functions.rs:1245–1303, ComparisonBoolFunction.java:35–70,92–99

**Commits** · `951494268`

- functions.rs L1245 (`crates/lucene-search/src/function/valuesource/functions.rs#L1245`) · M76790, M76791, M76792, M76793, M76794, M76795, M76796

<a id="qterms-function_conditional_values"></a>
## Function conditional values

All three sources open per leaf, then the condition chooses one branch for byte output. Document display asks all three children and the default mutable value is float. The source list gives the weight walk all three operands.

Conditional evaluation saves getter work on unselected branches. Their initialization cost remains.

**Compared paths** · function/valuesource/functions.rs:1318–1406, IfFunction.java:36–135,156–159

**Commits** · `951494268`

- functions.rs L1318 (`crates/lucene-search/src/function/valuesource/functions.rs#L1318`) · M76797, M76798, M76799, M76800, M76801, M76802, M76803

<a id="qterms-function_query_source_shape"></a>
## Function query source shape

Rust retains the original clause and default, records the original for statistics and constructs a syntactically rewritten copy. Java rewrites against a searcher and creates a COMPLETE weight. Both labels include the original query and default.

The copied clause cost depends on ownership of the query tree. Searcher-dependent rewrites require separate tracing.

**Compared paths** · function/valuesource/query.rs:29–46,88–97, QueryValueSource.java:41–60,82–85

**Commits** · `951494268`

- query.rs L29 (`crates/lucene-search/src/function/valuesource/query.rs#L29`) · M76804, M76805, M76806, M76809, M76810

<a id="qterms-function_query_leaf"></a>
## Function query leaf

One leaf object stores query data, scorer state and last requested document. Both build the scorer lazily, forbid backward access, advance an approximation when needed and cache the two-phase decision for repeated requests. Rust clones both clauses and Java references the weight and original query.

The absence of a scorer is remembered. Per-leaf object setup is distinct from actual score evaluation.

**Compared paths** · function/valuesource/query.rs:72–87,123–148, QueryValueSource.java:64–66,104–173

**Commits** · `951494268`

- query.rs L72 (`crates/lucene-search/src/function/valuesource/query.rs#L72`) · M76808, M76812

<a id="qterms-function_query_values"></a>
## Function query values

Scalar and object return the score on a match and default float otherwise. The typed filler distinguishes absence even if its numeric default equals a valid score. Display includes the query, default and document value.

Repeated getters can call the scorer again even with a cached match decision.

**Compared paths** · function/valuesource/query.rs:115–122,149–179, QueryValueSource.java:132–136,178–216

**Commits** · `951494268`

- query.rs L115 (`crates/lucene-search/src/function/valuesource/query.rs#L115`) · M76811, M76813, M76814, M76815

<a id="qterms-function_tfidf_required"></a>
## Function tfidf required

The leaf similarity must expose a field-specific TF-IDF implementation. Rust delegates projection to as_tfidf and otherwise returns unsupported. Java unwraps per-field similarities and checks type.

Field choice is supplied by the individual source.

**Compared paths** · function/valuesource/terms.rs:26–35, IDFValueSource.java:51–70, TFValueSource.java:54–60, NormValueSource.java:66–71

**Commits** · `951494268`

- terms.rs L26 (`crates/lucene-search/src/function/valuesource/terms.rs#L26`) · M76816, M76817

<a id="qterms-function_const_integer"></a>
## Function const integer

The typed integer wrapper ignores doc ID, derives float, long, double and decimal text from the stored scalar and formats the named value. Java caches converted scalars and text at construction.

Fixed numeric storage in Rust. String requests construct fresh output.

**Compared paths** · function/valuesource/terms.rs:45–70, DocFreqValueSource.java:83–128

**Commits** · `951494268`

- terms.rs L45 (`crates/lucene-search/src/function/valuesource/terms.rs#L45`) · M76818, M76819, M76820, M76821, M76822, M76823, M76824, M76825

<a id="qterms-function_const_double"></a>
## Function const double

A double constant supplies float, integer, long and Java-style string views and a named document label. Rust converts at access while Java initializes projections in the constructor.

No dependence on document count except through repeated getter calls.

**Compared paths** · function/valuesource/terms.rs:79–99, DocFreqValueSource.java:132–177

**Commits** · `951494268`

- terms.rs L79 (`crates/lucene-search/src/function/valuesource/terms.rs#L79`) · M76826, M76827, M76828, M76829, M76830, M76831, M76832

<a id="qterms-function_term_stat_keys"></a>
## Function term stat keys

Human field and term text form the label. Actual document frequency uses the indexed field and bytes. Rust prepares frequency and maxDoc together in a reader-level state object.

Indexed identity and display strings can be supplied separately.

**Compared paths** · function/valuesource/terms.rs:113–131, DocFreqValueSource.java:35–67, IDFValueSource.java:49–59

**Commits** · `951494268`

- terms.rs L113 (`crates/lucene-search/src/function/valuesource/terms.rs#L113`) · M76833, M76834

<a id="qterms-function_docfreq_source"></a>
## Function docfreq source

Constructor retains display and indexed representations. Rust calculates global frequency in create_weight, stores state keyed by source and returns a constant per leaf. Java stores the searcher and asks the reader during getValues.

Reusing a prepared statistic avoids repeated top-reader lookup. Rust expects the source-specific state to be present.

**Compared paths** · function/valuesource/terms.rs:141–181, DocFreqValueSource.java:41–80

**Commits** · `951494268`

- terms.rs L141 (`crates/lucene-search/src/function/valuesource/terms.rs#L141`) · M76835, M76836, M76837, M76838, M76839

<a id="qterms-function_idf_source"></a>
## Function idf source

The named field selects TF-IDF and the indexed term supplies frequency. Both use maxDoc for IDF and expose its float result widened to a double constant. Rust caches the source counts in weight preparation.

The distinction between declared and indexed field is intentional. Requires a compatible model.

**Compared paths** · function/valuesource/terms.rs:192–233, IDFValueSource.java:39–70, DocFreqValueSource.java:66–67

**Commits** · `951494268`

- terms.rs L192 (`crates/lucene-search/src/function/valuesource/terms.rs#L192`) · M76840, M76841, M76842, M76843, M76844

<a id="qterms-function_postings_frequency"></a>
## Function postings frequency

A shared Rust cursor seeks the indexed term, advances only when behind the requested doc and restarts on a backward request. Java duplicates the reset logic and uses empty postings on a miss. Rust uses an optional cursor and defaults a present posting without frequency to one.

Sequential requests reuse progress. Backward access incurs another dictionary lookup. A found term requires opened postings.

**Compared paths** · function/valuesource/terms.rs:248–301, TermFreqValueSource.java:47–145, TFValueSource.java:51–155

**Commits** · `951494268`

- terms.rs L248 (`crates/lucene-search/src/function/valuesource/terms.rs#L248`) · M76845, M76846, M76847

<a id="qterms-function_raw_termfreq"></a>
## Function raw termfreq

Leaf setup opens the indexed field and term cursor, missing documents yield zero and labels use the separately supplied field and text. The native scalar is an integer.

The inherited typed presence contract is separate from frequency being zero.

**Compared paths** · function/valuesource/terms.rs:312–361, TermFreqValueSource.java:36–65,123–145, DocFreqValueSource.java:53–54,76–80

**Commits** · `951494268`

- terms.rs L312 (`crates/lucene-search/src/function/valuesource/terms.rs#L312`) · M76848, M76849, M76850, M76851, M76852, M76853

<a id="qterms-function_tf_source"></a>
## Function tf source

Selects TF-IDF using the indexed field, opens a frequency cursor and feeds either the observed frequency or zero into tf. The source name and display values form the label.

Zero frequency is passed through the similarity, whose tf behavior is configurable.

**Compared paths** · function/valuesource/terms.rs:372–425, TFValueSource.java:40–76,134–156

**Commits** · `951494268`

- terms.rs L372 (`crates/lucene-search/src/function/valuesource/terms.rs#L372`) · M76854, M76855, M76856, M76857, M76858, M76859

<a id="qterms-function_weighted_long"></a>
## Function weighted long

These sources retrieve a reader-wide value from context. Java stores a LongDocValues instance. Rust looks up a typed integer, excludes searcher-only contexts and wraps it in a named leaf constant.

The helper requires prior weight preparation. Constant lookup is independent of doc ID.

**Compared paths** · function/valuesource/terms.rs:437–462, TotalTermFreqValueSource.java:59–80, SumTotalTermFreqValueSource.java:51–74

**Commits** · `951494268`

- terms.rs L437 (`crates/lucene-search/src/function/valuesource/terms.rs#L437`) · M76860, M76861, M76862

<a id="qterms-function_total_termfreq"></a>
## Function total termfreq

For each leaf the indexed term contributes totalTermFreq when present. Rust uses a wrapping signed long sum and publishes it once to the context, then supplies values through the weighted long wrapper.

One indexed term lookup per leaf with the field. No live-doc scan.

**Compared paths** · function/valuesource/terms.rs:472–517, TotalTermFreqValueSource.java:41–81

**Commits** · `951494268`

- terms.rs L472 (`crates/lucene-search/src/function/valuesource/terms.rs#L472`) · M76863, M76864, M76865, M76866, M76867

<a id="qterms-function_field_total_termfreq"></a>
## Function field total termfreq

The field-only source sums leaf dictionary metadata, skipping absent fields, and returns a named reader-wide long. Java uses Terms.getTerms for the same aggregation.

Work follows leaf count rather than number of indexed terms.

**Compared paths** · function/valuesource/terms.rs:528–562, SumTotalTermFreqValueSource.java:37–73

**Commits** · `951494268`

- terms.rs L528 (`crates/lucene-search/src/function/valuesource/terms.rs#L528`) · M76868, M76869, M76870, M76871, M76872

<a id="qterms-function_reader_live_count"></a>
## Function reader live count

The zero-argument source exposes a reader-wide live count. Rust stores top.num_docs during create_weight and returns typed constant values. Java accesses the top reader via the supplied leaf context.

Caller must propagate preparation to this Rust source. Count computation is delegated.

**Compared paths** · function/valuesource/terms.rs:575–602, NumDocsValueSource.java:31–46

**Commits** · `951494268`

- terms.rs L575 (`crates/lucene-search/src/function/valuesource/terms.rs#L575`) · M76873, M76874, M76875, M76876, M76877

<a id="qterms-function_reader_maxdoc"></a>
## Function reader maxdoc

The zero-argument maxDoc source includes deleted documents. Rust stores the reader count keyed by source at weight creation, while Java stores the searcher and requests maxDoc from it.

Value retrieval depends on the appropriate context having been initialized.

**Compared paths** · function/valuesource/terms.rs:610–637, MaxDocValueSource.java:31–50

**Commits** · `951494268`

- terms.rs L610 (`crates/lucene-search/src/function/valuesource/terms.rs#L610`) · M76878, M76879, M76880, M76881, M76882

<a id="qterms-function_norm_source"></a>
## Function norm source

A TF-IDF scorer is created with unit boost, unit collection and term counts. It scores frequency one with the field norm or fallback one. Both enforce nondecreasing reads and use advanceExact when a norm column exists.

Rust reports an illegal state on decreasing IDs where Java throws an assertion error. A leaf reader and compatible similarity are required.

**Compared paths** · function/valuesource/terms.rs:649–715, NormValueSource.java:45–94

**Commits** · `951494268`

- terms.rs L649 (`crates/lucene-search/src/function/valuesource/terms.rs#L649`) · M76883, M76884, M76885, M76886, M76887, M76888

<a id="qterms-function_vector_encoding"></a>
## Function vector encoding

Missing field metadata passes. For an existing field, zero dimension represents missing encoding. Both check the declared byte or float encoding against the requested kind and report both names.

This queries package contract is distinct from other vector APIs.

**Compared paths** · function/valuesource/vectors.rs:18–23,37–54, VectorFieldFunction.java:68–81

**Commits** · `951494268`

- vectors.rs L18 (`crates/lucene-search/src/function/valuesource/vectors.rs#L18`) · M76889, M76891

<a id="qterms-function_vector_cursor"></a>
## Function vector cursor

Tracks ordinal, document, size and last request. Decreasing IDs fail and repeated IDs share progress. Rust maps successive ordinals until the request, Java delegates advance to the vector iterator.

Rust work follows intervening ordinals. Java dense iterators can address the target directly.

**Compared paths** · function/valuesource/vectors.rs:65–86,108–131, VectorFieldFunction.java:45–57, KnnVectorValues.java:113–151

**Commits** · `951494268`

- vectors.rs L65 (`crates/lucene-search/src/function/valuesource/vectors.rs#L65`) · M76892, M76893, M76894, M76895

<a id="qterms-function_vector_getters"></a>
## Function vector getters

Typed reads check kind, return absence for empty or nonmatching documents and fetch the current ordinal on success. Document rendering delegates to the string getter.

Rust returns owned buffers. Work depends on dimension and codec.

**Compared paths** · function/valuesource/vectors.rs:132–161, FloatKnnVectorFieldSource.java:48–79, ByteKnnVectorFieldSource.java:48–80, VectorFieldFunction.java:40–41

**Commits** · `951494268`

- vectors.rs L132 (`crates/lucene-search/src/function/valuesource/vectors.rs#L132`) · M76896, M76897, M76898

<a id="qterms-function_vector_leaf"></a>
## Function vector leaf

Typed constructors retain the field. Each delegates leaf opening to a common wrapper that obtains the requested representation, checks metadata on absence and sets size zero for an empty cursor.

Requires the leaf reader. Vector file access is delegated.

**Compared paths** · function/valuesource/vectors.rs:172–261, FloatKnnVectorFieldSource.java:37–80,98–99, ByteKnnVectorFieldSource.java:37–81,99–100

**Commits** · `951494268`

- vectors.rs L172 (`crates/lucene-search/src/function/valuesource/vectors.rs#L172`) · M76899, M76900, M76901, M76902, M76903, M76904, M76905

<a id="qterms-function_vector_compare"></a>
## Function vector compare

The typed constructors share one pair evaluator. It reads both operands, yields zero for absence, checks dimensions and applies the requested similarity. The explicit length check mirrors production Java behavior without assertions.

Cost includes both operand reads and comparison proportional to dimension.

**Compared paths** · function/valuesource/vectors.rs:283–364, FloatVectorSimilarityFunction.java:28–46, ByteVectorSimilarityFunction.java:28–47

**Commits** · `951494268`, `f472d8705`

- vectors.rs L283 (`crates/lucene-search/src/function/valuesource/vectors.rs#L283`) · M76906, M76907, M76908, M76909

<a id="qterms-function_vector_projections"></a>
## Function vector projections

Two leaf handles supply float, widened double and formatted string projections. Existence requires both. The descriptor combines the Java similarity name with the given operands.

Each projection can evaluate the similarity anew.

**Compared paths** · function/valuesource/vectors.rs:26–33,368–406, VectorSimilarityFunction.java:33–78,93–99

**Commits** · `951494268`

- vectors.rs L26 (`crates/lucene-search/src/function/valuesource/vectors.rs#L26`) · M76890, M76910, M76911, M76912, M76913, M76914, M76915, M76916, M76917

<a id="qterms-function_vector_components"></a>
## Function vector components

An ordered source collection supplies the borrowed component list and constant-time dimension. The display name is vector.

This is a component source abstraction, independent of the vector index cursor.

**Compared paths** · function/valuesource/vectors.rs:416–439,498–500, MultiValueSource.java:28–30, VectorValueSource.java:35–52

**Commits** · `951494268`

- vectors.rs L416 (`crates/lucene-search/src/function/valuesource/vectors.rs#L416`) · M76918, M76919, M76920, M76921, M76926

<a id="qterms-function_vector_component_leaf"></a>
## Function vector component leaf

Collects a value handle per component. Java specializes two dimensions into directly captured handles and otherwise builds an array. Rendering uses component order and source traversal exposes every input.

Setup and rendering grow with component count. No numeric throughput measurement.

**Compared paths** · function/valuesource/vectors.rs:469–494, VectorValueSource.java:56–65,108–119,170–209

**Commits** · `951494268`

- vectors.rs L469 (`crates/lucene-search/src/function/valuesource/vectors.rs#L469`) · M76922, M76923, M76924, M76925

<a id="qterms-interval_analysis_entry"></a>
## Interval analysis entry

Analyzer entry obtains the field token stream and maps analysis failures. The stream entry maps ordered into a mode. Empty analysis has a dedicated no-interval source.

Java uses a caching filter. Rust provides replay explicitly.

**Compared paths** · intervals/builder.rs:18–25,42–77, Intervals.java:618–646, IntervalBuilder.java:66–79

**Commits** · `e6a886daa`, `8caa14ffc`

- builder.rs L18 (`crates/lucene-search/src/intervals/builder.rs#L18`) · M77063, M77064, M77065, M77066, M77067

<a id="qterms-interval_analysis_dispatch"></a>
## Interval analysis dispatch

Classifies cached tokens by zero increments and multistep lengths. Empty and singleton cases take precedence, then graph, synonyms and simple terms. Each classification pass is linear.

Later expansion depends on structure.

**Compared paths** · intervals/builder.rs:84–107, IntervalBuilder.java:69–128

**Commits** · `e6a886daa`, `8caa14ffc`

- builder.rs L84 (`crates/lucene-search/src/intervals/builder.rs#L84`) · M77068

<a id="qterms-interval_product_precheck"></a>
## Interval product precheck

A saturating product of pulled-up alternative counts stops above the clause limit. Each source may itself require a rewrite before its factor is known.

OpenSearch preflight extension. Work inside each factor is separate.

**Compared paths** · intervals/builder.rs:122–131, Disjunctions.java:30–109 as related expansion contract

**Commits** · `d738eacf3`

- builder.rs L122 (`crates/lucene-search/src/intervals/builder.rs#L122`) · M77069

<a id="qterms-interval_modes_combine"></a>
## Interval modes combine

Empty and single inputs simplify. Ordered zero-gap inputs become phrases. Otherwise combine by requested order and omit the final gap filter only at minus one. Extra no-overlap mode folds binary alternatives from the left and caps arity at eleven.

The extra mode and intermediate gap filters are OpenSearch extensions.

**Compared paths** · intervals/builder.rs:139–184, IntervalBuilder.java:131–148, BlockIntervalsSource.java:30–35

**Commits** · `e6a886daa`, `8caa14ffc`

- builder.rs L139 (`crates/lucene-search/src/intervals/builder.rs#L139`) · M77070

<a id="qterms-interval_linear_terms"></a>
## Interval linear terms

Each term copies token bytes and uses increment minus one for left extension with right extension zero. No wrapper for adjacent positions.

Work follows token count and total term bytes.

**Compared paths** · intervals/builder.rs:188–204, IntervalBuilder.java:151–169

**Commits** · `e6a886daa`

- builder.rs L188 (`crates/lucene-search/src/intervals/builder.rs#L188`) · M77071, M77072

<a id="qterms-interval_synonym_groups"></a>
## Interval synonym groups

A positive increment flushes the previous position. Stacked alternatives become a disjunction. The group's preceding space is applied once and the final group flushes after the loop.

Later disjunction simplification depends on group widths.

**Compared paths** · intervals/builder.rs:207–237, IntervalBuilder.java:172–198

**Commits** · `e6a886daa`, `8caa14ffc`

- builder.rs L207 (`crates/lucene-search/src/intervals/builder.rs#L207`) · M77073

<a id="qterms-interval_graph_paths"></a>
## Interval graph paths

Both partition at articulation points, build zero-gap phrases for side paths and apply a per-part clause limit. Rust receives a vector of token streams and Java consumes a path iterator. Linear parts use their first path.

Materialization depends on path count and total path lengths.

**Compared paths** · intervals/builder.rs:242–276, graph_finite_strings.rs:107–128, IntervalBuilder.java:201–236, GraphTokenStreamFiniteStrings.java:132–156

**Commits** · `e6a886daa`, `902ef1c09`

- builder.rs L242 (`crates/lucene-search/src/intervals/builder.rs#L242`) · M77074

<a id="qterms-interval_token_cache"></a>
## Interval token cache

Initial pass resets, clones attributes per increment and ends the stream. Replay provides a borrowed slice, mutable local attributes, resettable index and no conditional root. Each advance copies one captured state.

Storage follows retained attributes.

**Compared paths** · intervals/builder.rs:279–330, IntervalBuilder.java:69–101, GraphTokenStreamFiniteStrings.java:191–250

**Commits** · `e6a886daa`

- builder.rs L279 (`crates/lucene-search/src/intervals/builder.rs#L279`) · M77075, M77076, M77077, M77078, M77079, M77080, M77081

<a id="qterms-interval_analysis_fixtures"></a>
## Interval analysis fixtures

Synthetic increments and lengths drive display checks for empty input, singleton, synonyms, holes and a graph with alternate lengths. A second helper selects mode.

Static test intent only.

**Compared paths** · intervals/builder.rs:337–393, IntervalBuilder.java:69–128,172–236

**Commits** · `e6a886daa`, `8caa14ffc`

- builder.rs L337 (`crates/lucene-search/src/intervals/builder.rs#L337`) · M77082, M77083, M77084, M77085

<a id="qterms-interval_no_overlap_fixtures"></a>
## Interval no overlap fixtures

Fixtures describe left association, optional intermediate and final gap wrappers, propagation to synonyms and graphs, rejection above eleven and ordinary unordered acceptance at twelve.

Static intent for the OpenSearch-specific mode.

**Compared paths** · intervals/builder.rs:402–438,478–504, IntervalBuilder.java:131–148 as baseline

**Commits** · `8caa14ffc`

- builder.rs L402 (`crates/lucene-search/src/intervals/builder.rs#L402`) · M77086, M77087, M77089

<a id="qterms-interval_product_fixture"></a>
## Interval product fixture

Checks simple and compound disjunctions with one, two or four pulled-up options and products at 1024 and above under native preflight.

Static test intent only.

**Compared paths** · intervals/builder.rs:443–473, Disjunctions.java:30–109 as related expansion contract

**Commits** · `d738eacf3`

- builder.rs L443 (`crates/lucene-search/src/intervals/builder.rs#L443`) · M77088

<a id="qterms-interval_script_fixture_docs"></a>
## Interval script fixture docs

Scripted helper owns doc and interval lists. It starts at minus one, resets positions at each next doc, advances by linear steps and reports the input document count as cost.

Test double, no production performance implication.

**Compared paths** · intervals/iterators/tests.rs:12–48, DocIdSetIterator.java:111–184

**Commits** · `e6a886daa`

- tests.rs L12 (`crates/lucene-search/src/intervals/iterators/tests.rs#L12`) · M77090, M77091, M77092, M77093, M77094

<a id="qterms-interval_script_fixture_positions"></a>
## Interval script fixture positions

Fixture accessors expose current endpoints, zero gaps and fixed match cost. Exhaustion produces sentinel endpoints. Helpers convert term positions to unit intervals and collect doc, start, end and gaps.

Static fixture mechanics only.

**Compared paths** · intervals/iterators/tests.rs:49–99, IntervalIterator.java:38–100

**Commits** · `e6a886daa`

- tests.rs L49 (`crates/lucene-search/src/intervals/iterators/tests.rs#L49`) · M77095, M77096, M77097, M77098, M77099, M77100, M77101

<a id="qterms-interval_queue_fixture"></a>
## Interval queue fixture

Checks empty behavior, expansion from an initial size of two, iteration count, ascending pops with repeated keys and reuse after clearing.

Static test intent. Java capacity assumptions differ.

**Compared paths** · intervals/iterators/tests.rs:102–123, PriorityQueue.java:187–197,218–234,270–279

**Commits** · `e6a886daa`

- tests.rs L102 (`crates/lucene-search/src/intervals/iterators/tests.rs#L102`) · M77102

<a id="qterms-interval_disjunction_fixture"></a>
## Interval disjunction fixture

Tests merging across docs, selection of minimal intervals, aggregate costs, current ordinal and repeated exhaustion calls.

Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:126–150, DisjunctionIntervalsSource.java:166–251

**Commits** · `e6a886daa`

- tests.rs L126 (`crates/lucene-search/src/intervals/iterators/tests.rs#L126`) · M77103

<a id="qterms-interval_conjunction_fixture"></a>
## Interval conjunction fixture

Checks adjacent blocks, ordered and unordered minimal windows and their gaps. Callback counts, propagated failures and estimated costs are also asserted.

Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:153–189, BlockIntervalsSource.java:116–140, OrderedIntervalsSource.java:123–184, UnorderedIntervalsSource.java:143–189

**Commits** · `e6a886daa`

- tests.rs L153 (`crates/lucene-search/src/intervals/iterators/tests.rs#L153`) · M77104

<a id="qterms-interval_relation_fixture"></a>
## Interval relation fixture

Two scripted sides supply nested, disjoint and unmatched positions. Expected windows distinguish positive containment and overlap from their relative exclusions. Cost and match cost are checked separately.

Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:192–224, ContainingIntervalsSource.java:48–65, ContainedByIntervalsSource.java:48–65, OverlappingIntervalsSource.java:44–60, NonOverlappingIntervalsSource.java:65–81, NotContainingIntervalsSource.java:70–88, NotContainedByIntervalsSource.java:70–85

**Commits** · `e6a886daa`

- tests.rs L192 (`crates/lucene-search/src/intervals/iterators/tests.rs#L192`) · M77105

<a id="qterms-interval_transform_fixture"></a>
## Interval transform fixture

Fixture covers width and gap filters, clipping extensions and offsets at sentinels, duplicate windows over adjacent occurrences and too few occurrences for a repeat.

Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:227–267, FilteredIntervalsSource.java:48–68, ExtendedIntervalIterator.java:53–90, OffsetIntervalsSource.java:55–106, RepeatingIntervalsSource.java:144–192

**Commits** · `e6a886daa`

- tests.rs L227 (`crates/lucene-search/src/intervals/iterators/tests.rs#L227`) · M77106

<a id="qterms-interval_minimum_fixture"></a>
## Interval minimum fixture

Two of three scripted sources must contribute. Checks minimized output, gaps, summed cost and the count of current participating iterators after advance.

Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:270–284, MinimumShouldMatchIntervalsSource.java:147–250

**Commits** · `e6a886daa`

- tests.rs L270 (`crates/lucene-search/src/intervals/iterators/tests.rs#L270`) · M77107

<a id="qterms-interval_filter_script_fixture"></a>
## Interval filter script fixture

A native script factory supplies an accepter for even starts and raises an error at a large end position. The fixture checks filtering, exception propagation and filter equality.

Native script extension. Static test intent only.

**Compared paths** · intervals/iterators/tests.rs:294–327, FilteredIntervalsSource.java:94–122 as baseline

**Commits** · `8b9f839a0`

- tests.rs L294 (`crates/lucene-search/src/intervals/iterators/tests.rs#L294`) · M77108, M77109, M77110

<a id="qterms-interval_iterator_contract"></a>
## Interval iterator contract

Combines document navigation, cost, interval endpoints, gaps and next-interval cost in one trait. Inclusive width uses wrapping subtraction and addition, and debug output reports current document and bounds.

Most entries are abstract contracts. Implementations determine actual advancement.

**Compared paths** · intervals/iterators.rs:23–45,65–67, IntervalIterator.java:38–100, DocIdSetIterator.java:111–184

**Commits** · `e6a886daa`

- iterators.rs L23 (`crates/lucene-search/src/intervals/iterators.rs#L23`) · M77111, M77112, M77113, M77114, M77115, M77116, M77117, M77118, M77119, M77120, M77122

<a id="qterms-interval_iterator_sum"></a>
## Interval iterator sum

From the first confirmed interval onward, add the inverse of length minus minimum extent plus one, clamped to a denominator of at least one. Each addition widens to double and casts back to float. Rust moves this loop onto the iterator for static dispatch.

One pass over remaining intervals. The scorer controls repeated scoring of the same document.

**Compared paths** · intervals/iterators.rs:50–60, IntervalScorer.java:60–68

**Commits** · `2507b57b2`

- iterators.rs L50 (`crates/lucene-search/src/intervals/iterators.rs#L50`) · M77121

<a id="qterms-interval_box_representation"></a>
## Interval box representation

A direct term variant shares an enum with a boxed trait object for other nodes. The constructor boxes generic iterators and debug formatting uses delegated document and endpoints.

The tradeoff is inline term storage versus dynamic allocation for other node types.

**Compared paths** · intervals/iterators.rs:78–93, IntervalIterator.java:38–100

**Commits** · `2507b57b2`

- iterators.rs L85 (`crates/lucene-search/src/intervals/iterators.rs#L85`) · M77123, M77124

<a id="qterms-interval_box_document"></a>
## Interval box document

Each document accessor and movement operation dispatches directly to the term or boxed variant and forwards the underlying result and cost unchanged.

One tag branch per forwarded method. No independent cursor state.

**Compared paths** · intervals/iterators.rs:97–125, DocIdSetIterator.java:111–184, TermIntervalsSource.java:70–93

**Commits** · `2507b57b2`

- iterators.rs L111 (`crates/lucene-search/src/intervals/iterators.rs#L111`) · M77125, M77126, M77127, M77128

<a id="qterms-interval_box_positions"></a>
## Interval box positions

The enum forwards endpoints, gaps, width, next position, match cost and the full frequency loop to the active implementation, retaining specialized widths and sum behavior.

Performance depends on the active variant. The commit targets fewer virtual calls.

**Compared paths** · intervals/iterators.rs:127–153, IntervalIterator.java:52–96, IntervalScorer.java:60–68

**Commits** · `2507b57b2`

- iterators.rs L127 (`crates/lucene-search/src/intervals/iterators.rs#L127`) · M77129, M77130, M77131, M77132, M77133, M77134, M77135

<a id="qterms-interval_leaf_or_document"></a>
## Interval leaf or document

A narrower enum dispatches doc ID, next, advance and cost to either a term or a disjunction of term iterators, keeping this combination statically typed.

Specialized for term and term-disjunction inputs. The broader boxed API remains available.

**Compared paths** · intervals/iterators.rs:163–197, TermIntervalsSource.java:70–93, DisjunctionIntervalsSource.java:166–251

**Commits** · `f68e9613f`

- iterators.rs L183 (`crates/lucene-search/src/intervals/iterators.rs#L183`) · M77136, M77137, M77138, M77139

<a id="qterms-interval_leaf_or_positions"></a>
## Interval leaf or positions

Endpoints, gaps, width, position iteration, match cost and frequency summation forward to one of the two concrete variants. There is no extra position buffer in the forwarding methods.

The disjunction owns the queue and the leaves own their posting cursors.

**Compared paths** · intervals/iterators.rs:199–225, IntervalIterator.java:52–96, DisjunctionIntervalsSource.java:190–251, IntervalScorer.java:60–68

**Commits** · `f68e9613f`

- iterators.rs L199 (`crates/lucene-search/src/intervals/iterators.rs#L199`) · M77140, M77141, M77142, M77143, M77144, M77145, M77146

<a id="qterms-interval_match_callback"></a>
## Interval match callback

An absent callback succeeds immediately, equivalent to the Java no-op callback. A present callback is called once and can propagate a failure.

Cost and captured data belong to the callback.

**Compared paths** · intervals/iterators.rs:233–238, MinimizingConjunctionIntervalsSource.java:87–100

**Commits** · `e6a886daa`

- iterators.rs L233 (`crates/lucene-search/src/intervals/iterators.rs#L233`) · M77147

<a id="qterms-interval_index_queue_shape"></a>
## Interval index queue shape

A one-based vector holds integer handles with space for a root even at zero capacity. Accessors expose size, optional root and occupied entries in heap order. Reset changes size without dropping object references.

Rust stores indices instead of Java object references, so clear need not null array slots.

**Compared paths** · intervals/iterators.rs:254–276, PriorityQueue.java:79–111,218–220,270–279,346–360

**Commits** · `e6a886daa`

- iterators.rs L254 (`crates/lucene-search/src/intervals/iterators.rs#L254`) · M77148, M77149, M77150, M77151, M77152

<a id="qterms-interval_index_queue_insert"></a>
## Interval index queue insert

Appends the new index to the heap and shifts larger parents down until the supplied comparator accepts the parent. Rust isolates a grow-on-demand path. Java expects caller-provided capacity.

Logarithmic comparisons plus possible buffer growth. Tie behavior comes from the supplied ordering.

**Compared paths** · intervals/iterators.rs:279–295,316–326, PriorityQueue.java:187–197,304–315

**Commits** · `e6a886daa`, `f68e9613f`, `1561bf12a`

- iterators.rs L279 (`crates/lucene-search/src/intervals/iterators.rs#L279`) · M77153, M77154, M77157

<a id="qterms-interval_index_queue_remove"></a>
## Interval index queue remove

Update sinks a changed root. Pop replaces it with the last occupied entry before sinking, selecting the right child only when the comparator prefers it. Empty pop returns absence.

Logarithmic comparisons. No ordering guarantee between equal entries beyond the comparator's own behavior.

**Compared paths** · intervals/iterators.rs:299–314,328–348, PriorityQueue.java:226–234,258–262,317–339

**Commits** · `e6a886daa`, `1561bf12a`

- iterators.rs L299 (`crates/lucene-search/src/intervals/iterators.rs#L299`) · M77155, M77156, M77158

