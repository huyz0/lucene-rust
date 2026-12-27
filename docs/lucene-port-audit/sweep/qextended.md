# Explanation dispatch, extended queries and typed values

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qextended-explain_dismax_double_fixture"></a>
## Explain dismax double fixture

Fixture compares final scores for boosted cat and dog clauses against double accumulation of nonmaximum scores before the final float cast.

Static test intent only. Test relocation commit does not date the scorer logic.

**Compared paths** · explain/tests.rs:2201–2252, DisjunctionMaxScorer.java:60–78

**Commits** · `cf85e49ba`

- tests.rs L2201 (`crates/lucene-search/src/explain/tests.rs#L2201`) · M75849

<a id="qextended-explain_scoped_weight"></a>
## Explain scoped weight

Boost and no-score state travel through thread-local cells. Each wrapper replaces one value and a Drop guard restores it, mirroring weight creation parameters at constant state per nesting level.

Scoped to synchronous calls on this thread.

**Compared paths** · explain.rs:126–146,217–226, IndexSearcher.java:953–979, BoostQuery.java:121–123, TermQuery.java:50–96

**Commits** · `c49f72709`

- explain.rs L126 (`crates/lucene-search/src/explain.rs#L126`) · M75850, M75851, M75852, M75853, M75858, M75859

<a id="qextended-explain_unscored_leaf"></a>
## Explain unscored leaf

Formats the active similarity name with a BM25 default and a dummy scorer tree containing the frequency child, matching the shape of non-scoring weights.

Only the helper, actual frequency selection is caller specific.

**Compared paths** · explain.rs:150–176, TermQuery.java:80–95,230–252, PhraseWeight.java:43–58,73–99

**Commits** · `81a2a4bbb`

- explain.rs L150 (`crates/lucene-search/src/explain.rs#L150`) · M75854, M75855

<a id="qextended-explain_leaf_scope"></a>
## Explain leaf scope

Rust installs the cloned leaf reader, base, document bound and shareable similarity in scoped state, exposes them to nested helpers and restores prior state on drop. Java passes a leaf to the bound weight.

Availability of a shared model depends on its implementation.

**Compared paths** · explain.rs:180–213,230–245, IndexSearcher.java:953–979, TermQuery.java:50–82

**Commits** · `c49f72709`, `951494268`

- explain.rs L180 (`crates/lucene-search/src/explain.rs#L180`) · M75856, M75857, M75860, M75861

<a id="qextended-explain_number_tree"></a>
## Explain number tree

Both distinguish matching value zero from nonmatch. Rust carries a float plus optional exact integer or double for formatting and widening, copies just the numeric representation when reparenting and accepts an owned details vector.

Java uses Number and defensive child storage. The float accessor has float precision.

**Compared paths** · explain.rs:251–332, Explanation.java:36–103

**Commits** · `951494268`, `eb76a889c`

- explain.rs L251 (`crates/lucene-search/src/explain.rs#L251`) · M75862, M75863, M75864, M75865, M75866, M75867, M75868, M75869

<a id="qextended-explain_render_tree"></a>
## Explain render tree

Depth-first recursive display writes two spaces per level, the value, description and a newline before each subtree. Java float spelling is delegated to a formatter.

Work grows with rendered length including indentation, stack with nesting depth.

**Compared paths** · explain.rs:341–367, Explanation.java:105–122

**Commits** · `eb76a889c`

- explain.rs L341 (`crates/lucene-search/src/explain.rs#L341`) · M75870, M75871, M75872

<a id="qextended-explain_query_labels"></a>
## Explain query labels

Rendered labels branch by clause. Terms decode bytes, Boolean children carry occurrence markers, nested parentheses and minimum counts, disjunctions show a tie factor and spans recurse. Temporary strings are created while joining children.

Phrase labels use joined terms. No claim of reversible syntax for gaps or arbitrary bytes.

**Compared paths** · explain.rs:377–534, BooleanQuery.java:680–732, PhraseQuery.java:564–610, TermQuery.java:321–328, BoostQuery.java:110–117

**Commits** · `eb76a889c`, `c49f72709`

- explain.rs L377 (`crates/lucene-search/src/explain.rs#L377`) · M75873, M75874, M75875, M75876

<a id="qextended-explain_dispatch"></a>
## Explain dispatch

Low-level entry supplies no points or reader statistics. Expanded dispatch handles direct membership, target advancement, scored pair lookup and specialized span, interval, function, join, phrase and nested paths. Java weights own the per-query explanation.

Work varies from a target probe to enumerating a leaf. Do not infer scored-path equivalence from the common dispatcher.

**Compared paths** · explain.rs:552–841, IndexSearcher.java:953–979, ConstantScoreWeight.java:44–61, PhraseWeight.java:73–99, SynonymQuery.java:248–282

**Commits** · `af844b272`, `7a12cb212`, `81a2a4bbb`, `eb77dae34`

- explain.rs L552 (`crates/lucene-search/src/explain.rs#L552`) · M75877, M75878

<a id="qextended-explain_interval_context"></a>
## Explain interval context

Reconstructs a LeafContext from postings, optional streams, live docs, norms, points and statistics for specialized interval explanation. The adapter leaves caches absent.

Availability of optional leaf resources is controlled by the entry point.

**Compared paths** · explain.rs:846–870, IndexSearcher.java:971–979, IntervalQuery.java:70–156

**Commits** · `e6a886daa`

- explain.rs L846 (`crates/lucene-search/src/explain.rs#L846`) · M75879

<a id="qextended-explain_flat_membership"></a>
## Explain flat membership

Flat explanation maps a match flag to a unit score or a labeled miss. General membership resolves a document list and tests containment. Java constant weights advance a scorer and check a two-phase match if present.

Resolution cost depends on the clause and list size, independent of rendering.

**Compared paths** · explain.rs:882–913, ConstantScoreWeight.java:44–61

**Commits** · `af844b272`, `eb76a889c`

- explain.rs L882 (`crates/lucene-search/src/explain.rs#L882`) · M75880, M75881

<a id="qextended-explain_term_leaf"></a>
## Explain term leaf

Looks up term state and live frequencies, then resolves target frequency, no-score branch, field and term statistics, norm and similarity. The built-in BM25 fallback computes the saturated score with the weight boost. Java reads frequency after target advance.

Term frequency preparation can depend on document frequency. Reader-wide statistics and model availability depend on dispatch.

**Compared paths** · explain.rs:924–1039, TermQuery.java:50–96,230–257, BM25Similarity.java:221–237,264–304

**Commits** · `af844b272`, `7a12cb212`, `795bdfd5d`

- explain.rs L924 (`crates/lucene-search/src/explain.rs#L924`) · M75882

<a id="qextended-explain_tfidf"></a>
## Explain tfidf

Builds an IDF node with counts, folds the boost into query weight, multiplies by tf and the decoded length norm and shows factors as child nodes. A unit boost is implicit.

Specific to the supplied TF-IDF implementation.

**Compared paths** · explain.rs:1043–1093, TFIDFSimilarity.java:371–400,459–504, ClassicSimilarity.java:42–77

**Commits** · `795bdfd5d`

- explain.rs L1043 (`crates/lucene-search/src/explain.rs#L1043`) · M75883, M75884

<a id="qextended-explain_bm25"></a>
## Explain bm25

Constructs IDF from n and N, then describes saturation with k1, b, decoded length and average length. The norm byte boundary above 39 selects the approximate length label. Unit boost is omitted.

The scorer supplies the final score. Details explain its inputs.

**Compared paths** · explain.rs:1100–1145,1248–1272, BM25Similarity.java:140–169,264–309

**Commits** · `795bdfd5d`, `eb76a889c`

- explain.rs L1100 (`crates/lucene-search/src/explain.rs#L1100`) · M75885, M75888, M75889

<a id="qextended-explain_model_selection"></a>
## Explain model selection

For a shared model Rust obtains term and collection statistics, resolves a norm with fallback one, and chooses TF-IDF, BM25 or custom scorer explanation. Multiple float IDFs sum in double with one final cast, retaining each child.

Single-IDF and missing-model paths are separate.

**Compared paths** · explain.rs:1150–1243, BM25Similarity.java:161–185, TFIDFSimilarity.java:392–400, TermQuery.java:230–252

**Commits** · `795bdfd5d`, `951494268`

- explain.rs L1150 (`crates/lucene-search/src/explain.rs#L1150`) · M75886, M75887

<a id="qextended-explain_phrase_target"></a>
## Explain phrase target

Empty and single-term phrases simplify. Longer phrases assemble per-term positions, select the target and compute exact or sloppy frequency, then use a dummy unscored tree, configured model or BM25. Java advances a phrase matcher and adds sloppy weights at the target.

Leaf position preparation scales with the selected postings. Explicit positions require separate consideration.

**Compared paths** · explain.rs:1282–1480, PhraseQuery.java:304–320, PhraseWeight.java:73–99

**Commits** · `af844b272`, `795bdfd5d`, `81a2a4bbb`

- explain.rs L1282 (`crates/lucene-search/src/explain.rs#L1282`) · M75890, M75891

<a id="qextended-explain_constant"></a>
## Explain constant

Membership of the inner clause decides between the stored constant score and a miss. Java advances the wrapped scorer with optional two-phase confirmation.

Membership work depends on the resolver and live docs.

**Compared paths** · explain.rs:1758–1792, ConstantScoreQuery.java:42–76, ConstantScoreWeight.java:44–61

**Commits** · `af844b272`, `eb76a889c`

- explain.rs L1758 (`crates/lucene-search/src/explain.rs#L1758`) · M75895

<a id="qextended-explain_boost_routing"></a>
## Explain boost routing

Combines nested factors, detects trees accepting weight-level boosts by examining scoring branches, delegates special query families and otherwise wraps a matched child with a product node. Java folds boosts in rewrite and passes the product to createWeight.

Detection traverses nested scoring children. Non-scoring clauses do not drive this choice.

**Compared paths** · explain.rs:1800–1881,1917–1928, BoostQuery.java:75–103,121–123

**Commits** · `c49f72709`, `951494268`

- explain.rs L1800 (`crates/lucene-search/src/explain.rs#L1800`) · M75896, M75898

<a id="qextended-explain_span_context"></a>
## Explain span context

Reconstructs leaf context and forwards score mode, model and boost to the span explanation. Java binds span statistics in its weight.

Span positional enumeration belongs to the specialized implementation.

**Compared paths** · explain.rs:1886–1912, SpanWeight.java:222–259

**Commits** · `4f1a01cc0`

- explain.rs L1886 (`crates/lucene-search/src/explain.rs#L1886`) · M75897

<a id="qextended-extended_builder_fixtures"></a>
## Extended builder fixtures

Term and error helpers feed checks on field overwrite, term counts, boost and fusion validations and the special NaN base-rate case.

Static test intent only.

**Compared paths** · extended_query/tests.rs:5–109, SynonymQuery.java:80–107, CombinedFieldQuery.java:113–126, BlendedTermQuery.java:93–110, LogOddsFusionQuery.java:75–120, BayesianScoreQuery.java:61–80

**Commits** · `cf85e49ba`, `b1446c567`

- tests.rs L5 (`crates/lucene-search/src/extended_query/tests.rs#L5`) · M75899, M75900, M75901

<a id="qextended-extended_identity_fixtures"></a>
## Extended identity fixtures

Fixtures enumerate class names and sets, compare automata by field and structure and check sixteen-byte IPv4 and IPv6 encodings.

Static expectations, no execution.

**Compared paths** · extended_query/tests.rs:114–247, Query.java:45–116, AutomatonQuery.java:122–132, InetAddressPoint.java:170–183

**Commits** · `cf85e49ba`, `b1446c567`

- tests.rs L114 (`crates/lucene-search/src/extended_query/tests.rs#L114`) · M75902, M75903, M75904

<a id="qextended-extended_nested_limit"></a>
## Extended nested limit

Rust compares a supplied leaf count to the saturating sum of the limit and one. Java tests the previous count before each leaf or consume event, including prohibited clauses.

The numerical guard accepts the same last event for a given count. Actual counts require visitor tracing.

**Compared paths** · extended_query.rs:36–41, IndexSearcher.java:908–944

**Commits** · `677b9fbec`

- extended_query.rs L36 (`crates/lucene-search/src/extended_query.rs#L36`) · M75905

<a id="qextended-extended_function_conversion"></a>
## Extended function conversion

The four function wrappers move into boxed variants of the closed query hierarchy, corresponding to Java Query subclasses. Each conversion has constant outer work.

No rewrite or score evaluation at conversion.

**Compared paths** · extended_query.rs:165–185, Query.java:45–93, FunctionScoreQuery.java:44–74

**Commits** · `951494268`

- extended_query.rs L165 (`crates/lucene-search/src/extended_query.rs#L165`) · M75906, M75907, M75908, M75909

<a id="qextended-extended_sandbox_conversion"></a>
## Extended sandbox conversion

Moves covering, term automaton, phrase wildcard and rescore objects into a boxed extended clause. Java subclasses use polymorphic dispatch.

Only representation, no searcher-dependent rewrite.

**Compared paths** · extended_query.rs:189–209, Query.java:45–93, RescoreTopNQuery.java:36–92

**Commits** · `42b0f900b`

- extended_query.rs L189 (`crates/lucene-search/src/extended_query.rs#L189`) · M75910, M75911, M75912, M75913

<a id="qextended-extended_class_labels"></a>
## Extended class labels

Pattern matching yields Java-style class labels with delegated multi-term names and native aliases, without traversing all terms.

Names are diagnostic and do not determine equality.

**Compared paths** · extended_query.rs:214–264, Query.java:45–56,99–116, MultiTermQuery.java:283–293

**Commits** · `b1446c567`, `42b0f900b`

- extended_query.rs L214 (`crates/lucene-search/src/extended_query.rs#L214`) · M75914

<a id="qextended-extended_child_inventory"></a>
## Extended child inventory

A vector of borrowed clause references exposes selected nested queries, including filters and fallback branches. Recorded visitor subtrees recurse to accumulate nodes. Storage follows emitted children and recursion follows depth.

Structural enumeration is separate from Java occurrence-aware visitor dispatch.

**Compared paths** · extended_query.rs:267–299,333–341, Query.java:84–93, QueryVisitor.java:33–103

**Commits** · `2170028a2`, `b1446c567`

- extended_query.rs L267 (`crates/lucene-search/src/extended_query.rs#L267`) · M75915, M75916

<a id="qextended-extended_synonym_builder"></a>
## Extended synonym builder

A single field scopes all terms, boosts must be greater than zero and at most one and insertion enforces the clause limit. Both order the weighted entries by term bytes, with comparison sort cost.

Constructor only. Rewrites of zero or one synonym are separate.

**Compared paths** · extended_query.rs:354–376, SynonymQuery.java:67–107

**Commits** · `b1446c567`

- extended_query.rs L354 (`crates/lucene-search/src/extended_query.rs#L354`) · M75917

<a id="qextended-extended_combined_builder"></a>
## Extended combined builder

Ordered field map applies last-write wins and a less-than-one weight check. Sandbox terms use an ordered set, a pre-insertion count check and a bounded field-term product. Iteration is lazy in field-major order.

Rust builds ordered collections directly. Java sorts after accumulation. Checks compare against the configured implementation limit.

**Compared paths** · extended_query.rs:395–448, core CombinedFieldQuery.java:85–149, sandbox CombinedFieldQuery.java:104–170

**Commits** · `b1446c567`, `42b0f900b`

- extended_query.rs L395 (`crates/lucene-search/src/extended_query.rs#L395`) · M75918, M75919, M75920

<a id="qextended-extended_ngram_rewrite"></a>
## Extended ngram rewrite

Linear check requires zero slop, n at least two, at least three terms and consecutive positions. Both keep indices divisible by n plus the final index, using indices for new positions.

Rust returns a cloned phrase when ineligible. Java delegates further to PhraseQuery.rewrite.

**Compared paths** · extended_query.rs:460–494, NGramPhraseQuery.java:39–75, PhraseQuery.java:304–319

**Commits** · `b1446c567`

- extended_query.rs L460 (`crates/lucene-search/src/extended_query.rs#L460`) · M75921, M75922

<a id="qextended-extended_range_bytes"></a>
## Extended range bytes

Stores optional lower and upper byte strings and independent inclusive flags. Membership compares lexicographically against each present bound. Java builds an interval automaton.

Direct comparison cost depends on common prefixes. Execution and rewrite are separate.

**Compared paths** · extended_query.rs:535–565, TermRangeQuery.java:57–117

**Commits** · `b1446c567`

- extended_query.rs L535 (`crates/lucene-search/src/extended_query.rs#L535`) · M75923, M75924

<a id="qextended-extended_automaton_identity"></a>
## Extended automaton identity

Rust owns the field and binary flag and shares the automaton, comparing its contents for equality. Java checks the compiled form and term after the parent query comparison.

Structural identity need not establish general language equivalence.

**Compared paths** · extended_query.rs:578–592, AutomatonQuery.java:93–132

**Commits** · `b1446c567`

- extended_query.rs L578 (`crates/lucene-search/src/extended_query.rs#L578`) · M75925, M75926

<a id="qextended-extended_multi_term_source"></a>
## Extended multi term source

Source variant dispatch provides borrowed and mutable field access and the query name. The outer object pairs the source with its rewrite method, matching the roles of Java field and rewrite method.

Dispatch is constant in term count and does not enumerate the dictionary.

**Compared paths** · extended_query.rs:609–659, MultiTermQuery.java:283–328,346–351

**Commits** · `b1446c567`

- extended_query.rs L609 (`crates/lucene-search/src/extended_query.rs#L609`) · M75927, M75928, M75929, M75930, M75931

<a id="qextended-extended_blended_builder"></a>
## Extended blended builder

The default is disjunction max with a 0.01 tie factor. Rust collects owned field, term and boost triples, checks count and sorts accepted entries by field and term. Java checks count on each add and orders aligned arrays.

The input iterator controls pre-check work. Java can also carry TermStates.

**Compared paths** · extended_query.rs:677–711, BlendedTermQuery.java:54–110,159–187,207–228

**Commits** · `b1446c567`

- extended_query.rs L677 (`crates/lucene-search/src/extended_query.rs#L677`) · M75932, M75933

<a id="qextended-extended_indri_builder"></a>
## Extended indri builder

Construction stores child clauses for later language-model scoring. Java passes BooleanClause entries to its parent, while the Rust wrapper stores clauses without separate occurrence tags.

Weight creation is downstream.

**Compared paths** · extended_query.rs:727–731, IndriAndQuery.java:25–33

**Commits** · `b1446c567`

- extended_query.rs L727 (`crates/lucene-search/src/extended_query.rs#L727`) · M75934

<a id="qextended-extended_fusion_validation"></a>
## Extended fusion validation

Both validate alpha in the closed unit interval, sizes of optional weights and bounds, finite nonnegative weights and a sum close to one. Validation scales with provided weights.

Applies to the public constructor. Later rewriting is separate.

**Compared paths** · extended_query.rs:749–798, LogOddsFusionQuery.java:75–120

**Commits** · `b1446c567`

- extended_query.rs L749 (`crates/lucene-search/src/extended_query.rs#L749`) · M75935

<a id="qextended-extended_bayesian_validation"></a>
## Extended bayesian validation

Finite positive alpha and finite beta precede comparison-based base-rate checks. Both use a widened logarithm for strictly positive rates and zero otherwise, including when NaN passes the comparisons.

Rust computes the logit on demand. Java stores a precomputed value.

**Compared paths** · extended_query.rs:817–851, BayesianScoreQuery.java:61–80

**Commits** · `b1446c567`

- extended_query.rs L817 (`crates/lucene-search/src/extended_query.rs#L817`) · M75936, M75937

<a id="qextended-extended_doc_scores_context"></a>
## Extended doc scores context

Context hashing and binding distinguish reader-derived hits. Mixed contexts receive a fresh identity. A bound query rejects another context, analogous to Java checking identity before weight creation.

The direct Rust constructor also permits unbound hits.

**Compared paths** · extended_query.rs:877–879,902–927, DocAndScoreQuery.java:68–94,216–231

**Commits** · `d584d7192`

- extended_query.rs L877 (`crates/lucene-search/src/extended_query.rs#L877`) · M75938, M75940, M75941, M75942

<a id="qextended-extended_doc_scores_slices"></a>
## Extended doc scores slices

Sort by global ID, unzip paired scores and locate segment starts by binary partition. Rust locates a requested base by linear position, materializes local IDs and borrows the score slice. Java indexes starts by leaf ordinal.

Assumes ascending bases. Construction and per-leaf lookup have different costs.

**Compared paths** · extended_query.rs:882–898,931–936, DocAndScoreQuery.java:113–129,235–277

**Commits** · `b1446c567`

- extended_query.rs L882 (`crates/lucene-search/src/extended_query.rs#L882`) · M75939, M75943

<a id="qextended-extended_range_wrappers"></a>
## Extended range wrappers

Constructors preserve numeric bounds, optional index-sort fallback or both index and doc-values clauses for planner selection. Rust takes ownership of nested queries in boxes.

Field alignment, fallback equivalence and index structure are execution concerns.

**Compared paths** · extended_query.rs:956–962,1246–1258,1426–1431, SortedNumericDocValuesRangeQuery.java:46–53, IndexSortSortedNumericDocValuesRangeQuery.java:81–90, IndexOrDocValuesQuery.java:68–80

**Commits** · `b1446c567`, `1ed26e29b`

- extended_query.rs L956 (`crates/lucene-search/src/extended_query.rs#L956`) · M75944, M75956, M75965

<a id="qextended-extended_phrase_prefix_configuration"></a>
## Extended phrase prefix configuration

The native phrase-prefix adapter checks a nonempty list of nonempty alternatives aligned to positions, carries slop and defaults the expansion limit to the maximum signed integer.

OpenSearch extension. Lucene core provides the resulting MultiPhraseQuery.

**Compared paths** · extended_query.rs:996–1026, MultiPhraseQuery.java:52–145 as target type

**Commits** · `830b4e421`

- extended_query.rs L996 (`crates/lucene-search/src/extended_query.rs#L996`) · M75945, M75946

<a id="qextended-extended_phrase_prefix_enumeration"></a>
## Extended phrase prefix enumeration

Single-list enumeration starts at a partition point and stops when the prefix changes or the callback stops. Reader enumeration visits the matching leaves in order with per-prefix early exit.

Native adapter requires sorted input on the single-list route. Work follows visited prefixes and leaves.

**Compared paths** · extended_query.rs:1034–1077, PrefixQuery.java:43–93, MultiPhraseQuery.java:52–145

**Commits** · `830b4e421`, `4615afe72`

- extended_query.rs L1034 (`crates/lucene-search/src/extended_query.rs#L1034`) · M75947, M75948

<a id="qextended-extended_phrase_prefix_assembly"></a>
## Extended phrase prefix assembly

The prefix adapter tracks unique byte strings in a hash set and an ordered expansion vector, retaining qualifying suffixes at the last position. Empty expansion yields a miss or a required miss plus the preceding phrase for highlighting.

Inner callback stops at or above the bound and the outer loop tests strictly above it. No core Java phrase-prefix adapter.

**Compared paths** · extended_query.rs:1082–1131, MultiPhraseQuery.java:52–145, BooleanQuery.java:74–124

**Commits** · `4615afe72`, `830b4e421`

- extended_query.rs L1082 (`crates/lucene-search/src/extended_query.rs#L1082`) · M75949

<a id="qextended-extended_substring_adapter"></a>
## Extended substring adapter

Constructs and shares one exact, contains, wildcard or regexp matcher. Regex delegates syntax flags to compilation. Structural equality uses field, kind, pattern, case mode and flags. Optional block reservation is a separate hook.

Opt-in native field. Java core has no corresponding decompressed-block reservation in this query family.

**Compared paths** · extended_query.rs:1157–1231, Query.java:99–116 and RegexpQuery.java:65–143 as related contracts

**Commits** · `cd0e5770f`, `61e3308b4`, `28f34c2c9`

- extended_query.rs L1157 (`crates/lucene-search/src/extended_query.rs#L1157`) · M75950, M75951, M75952, M75953, M75954, M75955

<a id="qextended-extended_point_range"></a>
## Extended point range

Checks positive dimension count and equal, nonempty, evenly partitioned packed lengths. Numeric helpers sign-flip and encode big-endian values. Addresses use the mapped IPv4 prefix or the original IPv6 octets.

Fixed-width helpers are one-dimensional. Validation does not consult indexed dimensions.

**Compared paths** · extended_query.rs:1280–1340,1435–1450, PointRangeQuery.java:72–116, NumericUtils.java:177–207, InetAddressPoint.java:170–183,263–272

**Commits** · `b1446c567`, `f30361fa8`

- extended_query.rs L1280 (`crates/lucene-search/src/extended_query.rs#L1280`) · M75957, M75958, M75959, M75960, M75966, M75967, M75968

<a id="qextended-extended_point_set"></a>
## Extended point set

Checks dimension count, width and packed length and sorts and deduplicates values. Java typed factories sort inputs before a protected stream constructor checks order and compresses adjacent entries.

Rust takes unsorted values at the direct constructor. Sorting cost depends on count and packed width.

**Compared paths** · extended_query.rs:1357–1404, PointInSetQuery.java:76–142, IntPoint.java:233–271, LongPoint.java:252–291, InetAddressPoint.java:278–313

**Commits** · `b1446c567`

- extended_query.rs L1357 (`crates/lucene-search/src/extended_query.rs#L1357`) · M75961, M75962, M75963, M75964

<a id="qextended-extended_document_adapter"></a>
## Extended document adapter

Wraps an opaque document query in shared ownership. Explicit filters and fallback clauses are boxed, fast match rewrites an unscored candidate filter. Debug output and equality rely on the supplied key and child clauses.

Native extension. Semantic uniqueness of the key is supplied by the caller.

**Compared paths** · extended_query.rs:1482–1529, Query.java:84–116, TwoPhaseIterator.java:32–92 as related contracts

**Commits** · `b0b8da1d5`, `2394df213`, `daf328d9e`

- extended_query.rs L1482 (`crates/lucene-search/src/extended_query.rs#L1482`) · M75969, M75970, M75971, M75972, M75973, M75974

<a id="qextended-extended_mlt_heap"></a>
## Extended mlt heap

Both use a one-based bounded min-heap, strict score comparisons, parent ascent and descent toward the smaller child with left tie preference. Better candidates replace the root and pop returns the least score. Updates cost logarithmic time in the limit.

Applies to scored candidates. Upstream score generation is outside the heap.

**Compared paths** · extended_query.rs:1578–1666, PriorityQueue.java:187–197,226–234,304–339, MoreLikeThis.java:663–674,929–939

**Commits** · `ccf815c86`

- extended_query.rs L1578 (`crates/lucene-search/src/extended_query.rs#L1578`) · M75975, M75976, M75977, M75978, M75979, M75980, M75981

<a id="qextended-extended_mlt_highlight"></a>
## Extended mlt highlight

Native highlighting tests precomputed candidates by binary search in the sorted text terms. Per-group bounded selection and pop order feed optional boosts relative to the first popped score. The inner clause count limits emitted terms.

Supplied candidates replace Java term selection from source text. Nested Boolean construction is adapter specific.

**Compared paths** · extended_query.rs:1672–1720, MoreLikeThis.java:590–616,628–676

**Commits** · `ccf815c86`

- extended_query.rs L1672 (`crates/lucene-search/src/extended_query.rs#L1672`) · M75982

<a id="qextended-extended_mlt_fixtures"></a>
## Extended mlt fixtures

Group, term and extraction helpers support checks on heap order and ties, text absence, relative boost values and a group exceeding the clause cap.

Static fixture intent only.

**Compared paths** · extended_query.rs:1728–1813, MoreLikeThis.java:590–616,663–674, PriorityQueue.java:304–339

**Commits** · `ccf815c86`

- extended_query.rs L1728 (`crates/lucene-search/src/extended_query.rs#L1728`) · M75983, M75984, M75985, M75986, M75987, M75988, M75989, M75990

<a id="qextended-function_numeric_narrowing"></a>
## Function numeric narrowing

Uses signed eight and sixteen bit narrowing. Floating inputs first convert to a signed 32-bit value before low bits are retained, matching Java's two-stage casts.

Fixed-cost arithmetic only. Source-specific getter overrides are independent.

**Compared paths** · function/docvalues.rs:24–42, FloatDocValues.java:34–50, DoubleDocValues.java:36–52, IntDocValues.java:35–49

**Commits** · `951494268`

- docvalues.rs L24 (`crates/lucene-search/src/function/docvalues.rs#L24`) · M76050, M76051, M76052, M76053

<a id="qextended-function_optional_text"></a>
## Function optional text

The reusable target is cleared, then populated with UTF-8 bytes only for a present string. Formatting an absent optional string produces the literal null. Work scales with string length.

Empty and missing strings share a zero byte length but return different presence flags.

**Compared paths** · function/docvalues.rs:171–180,261–263, FunctionValues.java:85–92, FloatDocValues.java:70–81

**Commits** · `951494268`

- docvalues.rs L171 (`crates/lucene-search/src/function/docvalues.rs#L171`) · M76054, M76072

<a id="qextended-function_float_accessors"></a>
## Function float accessors

Native float getter is required, presence defaults to true and the description defaults to empty. Conversions derive integer, double and Boolean scalars from one float read each, with nonzero truth semantics.

Java bases hold a ValueSource reference. Rust implementors provide a description or override display.

**Compared paths** · function/docvalues.rs:191–215, FloatDocValues.java:29–66, FunctionValues.java:99–106

**Commits** · `951494268`

- docvalues.rs L191 (`crates/lucene-search/src/function/docvalues.rs#L191`) · M76055, M76056, M76057, M76058, M76059, M76060, M76061, M76062, M76063

<a id="qextended-function_float_objects"></a>
## Function float objects

Float formatting uses a Java-style formatter. Bytes pass through the string path. Object construction checks existence before reading the value. Document description joins description and value.

Conversion and output storage depend on the rendered value. No exhaustive float spelling claim.

**Compared paths** · function/docvalues.rs:216–233, FloatDocValues.java:70–81, FunctionValues.java:85–92

**Commits** · `951494268`

- docvalues.rs L216 (`crates/lucene-search/src/function/docvalues.rs#L216`) · M76064, M76065, M76066, M76067

<a id="qextended-function_float_filler"></a>
## Function float filler

Creates a typed mutable float and fills the scalar before its presence flag. Rust updates caller-owned output, Java updates the reused filler object.

Constant output size. Missing scalar conventions depend on the source.

**Compared paths** · function/docvalues.rs:234–245, FloatDocValues.java:85–97

**Commits** · `951494268`

- docvalues.rs L234 (`crates/lucene-search/src/function/docvalues.rs#L234`) · M76068, M76069

<a id="qextended-function_float_boundaries"></a>
## Function float boundaries

Defaults to cost 100 and delegates to a float matcher. Absent bounds become infinities, and two inclusivity flags govern comparisons after parsing.

Endpoint text syntax depends on the Rust parser. Parsing work is separate from per-document comparisons.

**Compared paths** · function/docvalues.rs:246–257, function/mod.rs:597–613, FunctionValues.java:127–128,228–285

**Commits** · `951494268`

- docvalues.rs L246 (`crates/lucene-search/src/function/docvalues.rs#L246`) · M76070, M76071

<a id="qextended-function_int_accessors"></a>
## Function int accessors

The required integer read supplies narrower signed integers, floating values, a long and a nonzero predicate. Existence defaults to true with an overridable description.

Each default calls the scalar getter once. Floating precision depends on width.

**Compared paths** · function/docvalues.rs:277–302, IntDocValues.java:31–63, FunctionValues.java:69–70,99–106

**Commits** · `951494268`

- docvalues.rs L277 (`crates/lucene-search/src/function/docvalues.rs#L277`) · M76073, M76074, M76075, M76076, M76077, M76078, M76079, M76080, M76081

<a id="qextended-function_int_objects"></a>
## Function int objects

Decimal string, UTF-8 output, existence-aware object and per-document display follow the typed base. Mutable output initializes to zero and present and receives the native value before the presence flag.

Output size follows formatted text. Object and filler have different missing-value representation.

**Compared paths** · function/docvalues.rs:303–335, IntDocValues.java:67–78,120–132, FunctionValues.java:85–92

**Commits** · `951494268`

- docvalues.rs L303 (`crates/lucene-search/src/function/docvalues.rs#L303`) · M76082, M76083, M76084, M76085, M76086, M76087

<a id="qextended-function_int_boundaries"></a>
## Function int boundaries

Optional strings parse once into signed integer bounds. Exclusive endpoints move inward when representable. Missing endpoints use integer extrema. Cost defaults to 100.

The guarded extreme cases retain their endpoint as in Java. Input syntax is a parser concern.

**Compared paths** · function/docvalues.rs:337–353, function/mod.rs:635–655, IntDocValues.java:82–114, FunctionValues.java:127–128

**Commits** · `951494268`

- docvalues.rs L337 (`crates/lucene-search/src/function/docvalues.rs#L337`) · M76088, M76089

<a id="qextended-function_long_accessors"></a>
## Function long accessors

The signed long getter is the source for narrowing integer casts, floating conversions and nonzero truth. Existence defaults to true and the label is supplied by implementors.

Single scalar read per conversion. Low bits can be lost in floating conversion.

**Compared paths** · function/docvalues.rs:368–392, LongDocValues.java:31–68, FunctionValues.java:99–106

**Commits** · `951494268`

- docvalues.rs L368 (`crates/lucene-search/src/function/docvalues.rs#L368`) · M76090, M76091, M76092, M76093, M76094, M76095, M76096, M76097, M76098

<a id="qextended-function_long_objects"></a>
## Function long objects

Decimal formatting, reusable byte output, presence-guarded long object and document label accompany mutable long initialization and fill. Filler reads the value then existence.

Object absence is explicit null. A filler stores the presence bit beside the value.

**Compared paths** · function/docvalues.rs:393–410,415–429, LongDocValues.java:72–83,129–141, FunctionValues.java:85–92

**Commits** · `951494268`

- docvalues.rs L393 (`crates/lucene-search/src/function/docvalues.rs#L393`) · M76099, M76100, M76101, M76102, M76104, M76105

<a id="qextended-function_long_boundaries"></a>
## Function long boundaries

Both route present endpoints through an overridable long conversion and guard exclusive increments and decrements at signed extrema. The resulting inclusive comparison takes constant work. Default cost is 100.

Subclasses may replace textual conversion.

**Compared paths** · function/docvalues.rs:412–414,432–450, function/mod.rs:657–677, LongDocValues.java:86–123, FunctionValues.java:127–128

**Commits** · `951494268`

- docvalues.rs L412 (`crates/lucene-search/src/function/docvalues.rs#L412`) · M76103, M76106, M76107

<a id="qextended-function_double_accessors"></a>
## Function double accessors

The required double getter supplies narrowed scalar values and nonzero truth, including true for NaN. Default presence is true and the base description is overridable.

Derived numeric precision follows target type. Individual value sources can override getters.

**Compared paths** · function/docvalues.rs:465–489, DoubleDocValues.java:31–69, FunctionValues.java:99–106

**Commits** · `951494268`

- docvalues.rs L465 (`crates/lucene-search/src/function/docvalues.rs#L465`) · M76108, M76109, M76110, M76111, M76112, M76113, M76114, M76115, M76116

<a id="qextended-function_double_objects"></a>
## Function double objects

Java-style double text feeds reusable bytes and document formatting. Objects guard null with existence. The mutable double starts at zero and present, then fills value and presence in order.

One mutable scalar plus a flag. Formatting allocates according to text length.

**Compared paths** · function/docvalues.rs:490–522, DoubleDocValues.java:72–83,150–162, FunctionValues.java:85–92

**Commits** · `951494268`

- docvalues.rs L490 (`crates/lucene-search/src/function/docvalues.rs#L490`) · M76117, M76118, M76119, M76120, M76121, M76122

<a id="qextended-function_double_boundaries"></a>
## Function double boundaries

Constructs a double-precision matcher with optional endpoints, default infinities, independent inclusivity flags and default cost 100. Java selects separate comparison implementations for the same four inclusivity combinations.

Parsing and absence checks are delegated. Exact syntax depends on the parser.

**Compared paths** · function/docvalues.rs:524–535, function/mod.rs:615–633, DoubleDocValues.java:87–143, FunctionValues.java:127–128

**Commits** · `951494268`

- docvalues.rs L524 (`crates/lucene-search/src/function/docvalues.rs#L524`) · M76123, M76124

<a id="qextended-function_bool_accessors"></a>
## Function bool accessors

Required Boolean getter projects to one or zero in each signed integer and floating type. Presence defaults to true and a description can be supplied.

Fixed work per getter exclusive of the underlying value source.

**Compared paths** · function/docvalues.rs:550–574, BoolDocValues.java:29–66, FunctionValues.java:99–106

**Commits** · `951494268`

- docvalues.rs L550 (`crates/lucene-search/src/function/docvalues.rs#L550`) · M76125, M76126, M76127, M76128, M76129, M76130, M76131, M76132, M76133

<a id="qextended-function_bool_objects"></a>
## Function bool objects

Boolean text uses lowercase true or false. Reusable byte output consumes that text. Object lookup checks existence before returning Boolean or null.

Only the assigned text and object methods. Remaining BoolDocValues methods belong to later batches.

**Compared paths** · function/docvalues.rs:575–588, BoolDocValues.java:70–76, FunctionValues.java:85–92

**Commits** · `951494268`

- docvalues.rs L575 (`crates/lucene-search/src/function/docvalues.rs#L575`) · M76134, M76135, M76136

