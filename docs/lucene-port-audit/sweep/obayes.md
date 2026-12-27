# Bayesian estimation, collectors and derived sources

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="obayes-bayes_rng"></a>
## Bayes rng

The private random generator uses the 48-bit state, signed high and low words for nextLong, a nonnegative draw and a retry on modulo overflow.

The bounded helper assumes a positive limit.

**Compared paths** · bayesian_estimator.rs:50–85, BayesianScoreEstimator.java:87–89,212–219

**Commits** · `e795e7001`

- bayesian_estimator.rs L50 (`crates/lucene-search/src/bayesian_estimator.rs#L50`) · M72311, M72312, M72313, M72314

<a id="obayes-bayes_sample"></a>
## Bayes sample

The sample draws from lexically ordered distinct terms across leaves and replaces reservoir entries as new terms arrive. Rust accumulates the dictionary in an ordered set, Java uses the merged terms cursor.

Resident dictionary storage and the returned sample have different bounds. See EX86 for the dictionary.

**Compared paths** · bayesian_estimator.rs:89–123, BayesianScoreEstimator.java:187–209

**Commits** · `e795e7001`, `3ba33e9a8`

- bayesian_estimator.rs L89 (`crates/lucene-search/src/bayesian_estimator.rs#L89`) · M72315

<a id="obayes-bayes_estimate"></a>
## Bayes estimate

Validates counts and their product, batches sampled terms into optional queries, searches up to min(10000,maxDoc), takes sorted middle scores and derives scale and offset using double precision. The sampled tail fraction uses maxDoc and clipping.

The port uses BM25 directly. Empty or inadequate inputs can return fallback parameters.

**Compared paths** · bayesian_estimator.rs:130–215, BayesianScoreEstimator.java:71–172,222–231

**Commits** · `e795e7001`

- bayesian_estimator.rs L130 (`crates/lucene-search/src/bayesian_estimator.rs#L130`) · M72316

<a id="obayes-bayes_tests"></a>
## Bayes tests

Fixtures target reference draws for two seeds, bounds from one through a large power of two, empty readers and invalid parameters.

Static test intent only, no distribution or execution claim.

**Compared paths** · bayesian_estimator.rs:222–247, BayesianScoreEstimator.java:71–89,212–219

**Commits** · `e795e7001`

- bayesian_estimator.rs L222 (`crates/lucene-search/src/bayesian_estimator.rs#L222`) · M72317, M72318, M72319

<a id="obayes-collector_test_record"></a>
## Collector test record

A recorder appends document and score pairs with configurable mode and minimum. Tests request empty rejection, absent entry removal and complete delivery to two recorders.

Synthetic collectors only. No leaf termination model.

**Compared paths** · collectors/tests.rs:15–56, MultiCollector.java:55–120,174–254

**Commits** · `cf85e49ba`

- tests.rs L15 (`crates/lucene-search/src/collectors/tests.rs#L15`) · M72691, M72692, M72693, M72694, M72695, M72696

<a id="obayes-collector_test_mode"></a>
## Collector test mode

Tests compare equal and mixed modes, single delegation and the lower competitive score after both top score collectors publish thresholds.

These assertions describe score negotiation only.

**Compared paths** · collectors/tests.rs:59–132, MultiCollector.java:92–120,274–301

**Commits** · `cf85e49ba`

- tests.rs L59 (`crates/lucene-search/src/collectors/tests.rs#L59`) · M72697, M72698

<a id="obayes-collector_test_positive"></a>
## Collector test positive

The fixture requires a strict positive test excluding both signed zeros, negatives and NaN, and a scoring mode for the filter.

Synthetic floating point inputs only.

**Compared paths** · collectors/tests.rs:135–150, PositiveScoresOnlyCollector.java:26–51

**Commits** · `cf85e49ba`

- tests.rs L135 (`crates/lucene-search/src/collectors/tests.rs#L135`) · M72699

<a id="obayes-collector_test_cache"></a>
## Collector test cache

Fixtures expect replay of a thousand ordered scores or zeroed document-only scores, invalidation at 51 hits for capacity 50, continuing inner collection and distinct byte capacities with and without scores.

Budget examples concern payload bytes only.

**Compared paths** · collectors/tests.rs:153–210, CachingCollector.java:58–157,282–342

**Commits** · `cf85e49ba`

- tests.rs L153 (`crates/lucene-search/src/collectors/tests.rs#L153`) · M72700, M72701, M72702

<a id="obayes-collector_test_manage"></a>
## Collector test manage

Two synthetic managers reduce by score and ID ordering with truncation or by counts. Tests cover two slices, child types, mismatched downcasts and wrapper cardinality.

No assertion on scheduling.

**Compared paths** · collectors/tests.rs:217–271, CollectorManager.java:44–55, MultiCollectorManager.java:34–75

**Commits** · `cf85e49ba`

- tests.rs L217 (`crates/lucene-search/src/collectors/tests.rs#L217`) · M72703, M72704, M72705, M72706, M72707

<a id="obayes-collector_test_fanout"></a>
## Collector test fanout

Tests require a singleton to keep bulk and losing-score shortcuts, multiple children to see whole ranges exactly once and two managed queues to have thresholds before pruning.

The shortcuts use Rust collector methods.

**Compared paths** · collectors/tests.rs:274–334, MultiCollector.java:124–158,174–254,274–301

**Commits** · `94233c545`

- tests.rs L274 (`crates/lucene-search/src/collectors/tests.rs#L274`) · M72708, M72709, M72710

<a id="obayes-collector_borrow"></a>
## Collector borrow

The borrowed collector forwards scalar, batch, range, counts, score modes, minimum and pruning hints without storing hits or allocating a second queue.

Rust combines callbacks and hints that Java distributes between collector, leaf and scorer.

**Compared paths** · collectors.rs:40–74, Collector.java:34–70, LeafCollector.java:46–148

**Commits** · `c0ac74bf5`, `ed0f96664`

- collectors.rs L40 (`crates/lucene-search/src/collectors.rs#L40`) · M72711, M72712, M72713, M72714, M72715, M72716, M72717, M72718, M72719

<a id="obayes-collector_wrap"></a>
## Collector wrap

Wrap removes absent children, rejects an empty list and records the combined mode. Equal modes survive, mixed modes require exhaustive scoring if any child needs it. Accessors borrow or consume the children.

Java can unwrap the singleton directly.

**Compared paths** · collectors.rs:95–136,147–149, MultiCollector.java:55–120

**Commits** · `c0ac74bf5`

- collectors.rs L95 (`crates/lucene-search/src/collectors.rs#L95`) · M72720, M72721, M72722, M72723, M72725

<a id="obayes-collector_fanout"></a>
## Collector fanout

Scalar and range collection visit all children with the computed score. Batch acceptance, losing-hit accounting and constant-score needs can use one child's answer with a singleton only.

Cost is linear in active children per forwarded event. Java also handles early leaf termination.

**Compared paths** · collectors.rs:140–144,152–178,198–204, MultiCollector.java:124–158,174–254

**Commits** · `c0ac74bf5`, `ed0f96664`

- collectors.rs L140 (`crates/lucene-search/src/collectors.rs#L140`) · M72724, M72726, M72727, M72728, M72729, M72731

<a id="obayes-collector_minimum"></a>
## Collector minimum

One child delegates directly. Multiple top score collectors use their lowest published minimum only after all are present, with a scan across children.

Java maintains per-scorer thresholds starting at zero.

**Compared paths** · collectors.rs:184–196, MultiCollector.java:274–301

**Commits** · `c0ac74bf5`

- collectors.rs L184 (`crates/lucene-search/src/collectors.rs#L184`) · M72730

<a id="obayes-collector_positive"></a>
## Collector positive

The wrapper borrows or consumes its inner collector, forwards strict positive scores, promotes scoreless modes to scored variants and delegates the minimum.

Java wraps its scorer and inherits collector mode delegation.

**Compared paths** · collectors.rs:213–250, PositiveScoresOnlyCollector.java:26–51, FilterCollector.java:32–54

**Commits** · `c0ac74bf5`

- collectors.rs L213 (`crates/lucene-search/src/collectors.rs#L213`) · M72732, M72733, M72734, M72735, M72736, M72737

<a id="obayes-collector_budget"></a>
## Collector budget

A no-op or user collector receives hits behind a bounded cache. RAM determines a document count from four or eight bytes per hit with integer clamping. The initial buffers reserve at most 128 entries.

This accounts for payload, excluding vector capacity overhead and inner storage.

**Compared paths** · collectors.rs:260–331, CachingCollector.java:58–117,282–342

**Commits** · `c0ac74bf5`

- collectors.rs L260 (`crates/lucene-search/src/collectors.rs#L260`) · M72738, M72739, M72740, M72741, M72742, M72743, M72744

<a id="obayes-collector_replay"></a>
## Collector replay

Overflow drops retained hits and disables replay while inner collection continues. Cached replay walks global IDs and scores or zeros in insertion order. Caching scores requests exhaustive scoring.

Java caches per-leaf arrays and updates the remaining budget at leaf completion.

**Compared paths** · collectors.rs:340–392, CachingCollector.java:121–275

**Commits** · `c0ac74bf5`

- collectors.rs L340 (`crates/lucene-search/src/collectors.rs#L340`) · M72745, M72746, M72747, M72748, M72749

<a id="obayes-collector_cache_manager"></a>
## Collector cache manager

A manager budgets each slice, publishes snapshots on reduction, checks nonempty complete cache coverage and replays to fresh target collectors before reducing. A nonempty scored target requires scores.

The Java manager retains collectors at creation. The Rust snapshot uses shared ownership and a mutex.

**Compared paths** · collectors.rs:406–492, CachingCollectorManager.java:68–129

**Commits** · `b105b771a`

- collectors.rs L406 (`crates/lucene-search/src/collectors.rs#L406`) · M72750, M72751, M72752, M72753, M72754, M72755

<a id="obayes-collector_erasure"></a>
## Collector erasure

Typed creation and reduction are exposed through boxed dynamically dispatched collectors and managers. A reduction downcasts each slice and returns an error on a foreign type.

Type erasure and ownership transfers implement the Java generic interface boundary.

**Compared paths** · collectors.rs:501–549, CollectorManager.java:44–55

**Commits** · `c0ac74bf5`

- collectors.rs L501 (`crates/lucene-search/src/collectors.rs#L501`) · M72756, M72757, M72758, M72759, M72760, M72761, M72762, M72763

<a id="obayes-collector_manage_multi"></a>
## Collector manage multi

A nonempty manager list builds one child per slice and manager, combines modes and minimums, fans out scalar hits and regroups child collectors by manager for reduction.

Regrouping depends on both manager count and slice count.

**Compared paths** · collectors.rs:563–635, MultiCollectorManager.java:34–75, MultiCollector.java:92–120,274–301

**Commits** · `c0ac74bf5`

- collectors.rs L563 (`crates/lucene-search/src/collectors.rs#L563`) · M72764, M72765, M72766, M72767, M72768, M72769

<a id="obayes-common_build"></a>
## Common build

The constructor rejects prohibited occurrences, sets both boosts to one and scalar minima to zero and leaves per-count overrides unset. Adds preserve order and multiplicity.

Grouping by reader frequencies occurs later.

**Compared paths** · common_terms.rs:48–80, CommonTermsQuery.java:61–101

**Commits** · `59f2e9b84`, `8edfa28a9`

- common_terms.rs L48 (`crates/lucene-search/src/common_terms.rs#L48`) · M72770, M72771

<a id="obayes-common_minimum"></a>
## Common minimum

Counts use an integer conversion for absolute values and a scaled float for fractions. Rust takes the floor after adding half, Java calls Math.round. An explicit table entry by optional count precedes scalar calculation.

The table is an extension. Fractional boundaries need separate analysis.

**Compared paths** · common_terms.rs:84–100, CommonTermsQuery.java:130–142,255–285

**Commits** · `59f2e9b84`, `8edfa28a9`

- common_terms.rs L84 (`crates/lucene-search/src/common_terms.rs#L84`) · M72772, M72773

<a id="obayes-common_display"></a>
## Common display

Display emits ordered field-qualified terms, low-minimum grouping and requested minimum values. The Clause conversion packages the query for later rewrite.

Rust uses lossy UTF-8 rendering for bytes. This is a display path.

**Compared paths** · common_terms.rs:214–245, CommonTermsQuery.java:321–343, Term.java:108–122

**Commits** · `59f2e9b84`, `c49f72709`

- common_terms.rs L214 (`crates/lucene-search/src/common_terms.rs#L214`) · M72776, M72777

<a id="obayes-common_test_basics"></a>
## Common test basics

Helpers inspect rewritten Boolean and boosted groups. Tests request prohibited-occurrence rejection, ordinary count and fraction calculations and textual labels.

Selected values only, no exhaustive rounding check.

**Compared paths** · common_terms.rs:253–288, CommonTermsQuery.java:61–101,130–142,321–343

**Commits** · `59f2e9b84`, `8d85cb797`

- common_terms.rs L253 (`crates/lucene-search/src/common_terms.rs#L253`) · M72778, M72779, M72780

<a id="obayes-common_test_groups"></a>
## Common test groups

Tests request per-count overrides and fallback, grouping at frequency cutoffs, conversion of high-only optional terms to required terms at zero minimum, missing terms and required filter semantics.

Table behavior is Rust-specific.

**Compared paths** · common_terms.rs:291–391, CommonTermsQuery.java:145–203

**Commits** · `8edfa28a9`, `59f2e9b84`, `c49f72709`

- common_terms.rs L291 (`crates/lucene-search/src/common_terms.rs#L291`) · M72781, M72782, M72783

<a id="obayes-deletes_search_adapter"></a>
## Deletes search adapter

Wraps a segment callback as a search delete predicate, opens the segment reader and translates search failures to the delete error domain.

The caller owns cutoff and live-document application.

**Compared paths** · delete_query.rs:13–23, FrozenBufferedUpdates.java:362–430

**Commits** · `7abe6439c`

- delete_query.rs L13 (`crates/lucene-search/src/delete_query.rs#L13`) · M72784

<a id="obayes-deletes_boolean"></a>
## Deletes boolean

Boolean resolution distinguishes empty, all and concrete matching documents and returns an owned vector of live local IDs. Java iterates the scorer within delete application.

The adapter is input to the buffered writer, separate from literal match-all deletion.

**Compared paths** · delete_query.rs:26–48, FrozenBufferedUpdates.java:362–430

**Commits** · `7abe6439c`

- delete_query.rs L26 (`crates/lucene-search/src/delete_query.rs#L26`) · M72785

<a id="obayes-deletes_document"></a>
## Deletes document

Document predicates rewrite on the leaf and push local document IDs through an exhaustive scoreless collector into an owned vector for the segment callback.

Scoring is unnecessary for delete membership.

**Compared paths** · delete_query.rs:51–71, FrozenBufferedUpdates.java:362–430

**Commits** · `7abe6439c`

- delete_query.rs L51 (`crates/lucene-search/src/delete_query.rs#L51`) · M72786, M72787, M72788

<a id="obayes-derived_meta"></a>
## Derived meta

Segment attributes and field flags select ordinary and nested vector paths when a source field exists. Exact field names take priority over an ASCII case-insensitive vector lookup, and ambiguous alternatives are skipped.

OpenSearch derived source extension. Java core supplies the visitor boundary only.

**Compared paths** · derived_source.rs:44–125, StoredFieldVisitor.java:50–84

**Commits** · `4edb20870`, `91f56056b`, `5aae42ad5`

- derived_source.rs L44 (`crates/lucene-search/src/derived_source.rs#L44`) · M72789, M72790, M72791

<a id="obayes-derived_values"></a>
## Derived values

The provider exposes optional root vectors and ordered child vectors in float or byte form. Formatting emits numeric arrays using Java-style float text and signed bytes. Rejection uses the derived source error.

Vector retrieval and JSON representation are plugin semantics.

**Compared paths** · derived_source.rs:130–168, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `91f56056b`, `ad7c629b8`

- derived_source.rs L130 (`crates/lucene-search/src/derived_source.rs#L130`) · M72792, M72793, M72794, M72795, M72796, M72797, M72798

<a id="obayes-derived_splice"></a>
## Derived splice

Detects JSON after leading whitespace, gathers replacement spans, retrieves vectors per selected field and splices candidate values while retaining all untouched bytes. Nested placeholders consume ordered child values. Recognized unsupported formats are refused.

Plugin extension. Non-content bytes can pass through unchanged.

**Compared paths** · derived_source.rs:178–264, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `91f56056b`, `ad7c629b8`

- derived_source.rs L178 (`crates/lucene-search/src/derived_source.rs#L178`) · M72799, M72800, M72801

<a id="obayes-derived_scan_paths"></a>
## Derived scan paths

Byte lookahead, whitespace and delimiters support recursive path scans with a depth bound. Arrays preserve path context, dotted names can match, and only exact numeric placeholders become ordered spans.

Path and prefix checks depend on configured fields. Java core does not parse source JSON.

**Compared paths** · derived_source.rs:268–411, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `91f56056b`

- derived_source.rs L268 (`crates/lucene-search/src/derived_source.rs#L268`) · M72802, M72803, M72804, M72805, M72806, M72807, M72808

<a id="obayes-derived_scan_keys"></a>
## Derived scan keys

Key decoding consumes UTF-8 and JSON escapes, four-digit hex escapes and surrogate pairs, substituting a replacement character for isolated surrogates.

Decoded keys are used for matching while original spelling survives in output.

**Compared paths** · derived_source.rs:413–480, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`

- derived_source.rs L413 (`crates/lucene-search/src/derived_source.rs#L413`) · M72809, M72810

<a id="obayes-derived_scan_other"></a>
## Derived scan other

Scalar scanning and recursive skipping of arrays and objects advance past unselected values while enforcing delimiter and depth constraints.

Designed for selective traversal of stored input, not comprehensive JSON validation.

**Compared paths** · derived_source.rs:482–542, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`

- derived_source.rs L482 (`crates/lucene-search/src/derived_source.rs#L482`) · M72811

<a id="obayes-derived_visit"></a>
## Derived visit

The visitor forwards field selection, strings, primitive numbers, size and ordinary binary bytes. Only the selected source binary is routed through injection.

Java core has generic stored field callbacks. Size and source rewriting are local behavior.

**Compared paths** · derived_source.rs:554–588, StoredFieldVisitor.java:50–84

**Commits** · `4edb20870`

- derived_source.rs L554 (`crates/lucene-search/src/derived_source.rs#L554`) · M72812, M72813, M72814, M72815, M72816, M72817, M72818, M72819

<a id="obayes-derived_test_fixture"></a>
## Derived test fixture

A fixture supplies cloned root and child vector values, constructs derived field descriptors and invokes injection over byte input.

Plugin fixture only, no file I/O.

**Compared paths** · derived_source.rs:597–631, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `91f56056b`

- derived_source.rs L597 (`crates/lucene-search/src/derived_source.rs#L597`) · M72820, M72821, M72822, M72823, M72824, M72825

<a id="obayes-derived_test_paths"></a>
## Derived test paths

Tests require float and signed byte replacements, dotted and object paths, ordered child consumption and preservation of absent, null and intact values.

Static OpenSearch extension expectations only.

**Compared paths** · derived_source.rs:634–686,770–777, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `91f56056b`, `5aae42ad5`

- derived_source.rs L634 (`crates/lucene-search/src/derived_source.rs#L634`) · M72826, M72827, M72828, M72829, M72830, M72836

<a id="obayes-derived_test_content"></a>
## Derived test content

Cases target refusal of unsupported content and malformed delimiters, escaped spelling, tolerance of a lone surrogate and passthrough of non-content input.

Does not enumerate all JSON or content formats.

**Compared paths** · derived_source.rs:689–717,739–767, StoredFieldVisitor.java:50–62

**Commits** · `4edb20870`, `5aae42ad5`

- derived_source.rs L689 (`crates/lucene-search/src/derived_source.rs#L689`) · M72831, M72832, M72833, M72835

<a id="obayes-derived_test_fields"></a>
## Derived test fields

Tests request case-insensitive matching of attributed vectors, priority for exact names and omission of ambiguous case variants.

Plugin metadata behavior only.

**Compared paths** · derived_source.rs:720–736,780–808, StoredFieldVisitor.java:50–84

**Commits** · `4edb20870`, `5aae42ad5`

- derived_source.rs L720 (`crates/lucene-search/src/derived_source.rs#L720`) · M72834, M72837

<a id="obayes-derived_test_visitor"></a>
## Derived test visitor

A visitor fixture checks the source binary selection boundary and ordinary forwarding of other values.

No assertion on plugin storage performance.

**Compared paths** · derived_source.rs:811–849, StoredFieldVisitor.java:50–84

**Commits** · `5aae42ad5`

- derived_source.rs L811 (`crates/lucene-search/src/derived_source.rs#L811`) · M72838

<a id="obayes-direct_sparse"></a>
## Direct sparse

For minimum greater than one the port selects and sums the cheapest n minus minimum plus one costs and tests a strict one-third threshold. It can use a lower bound on maxDoc from observed field counts.

The local helper is in captured uncommitted source. History is for the cost helper. Java uses maxDoc and a priority queue.

**Compared paths** · direct_terms.rs:15–17, bulk_scorer.rs:1683–1696, BooleanScorerSupplier.java:202–219, ScorerUtil.java:38–65

**Commits** · `774c47c43`

- direct_terms.rs L15 (`crates/lucene-search/src/direct_terms.rs#L15`) · M72839

<a id="obayes-direct_singletons"></a>
## Direct singletons

For raw scored disjunction-max queries with singleton term postings, skips absent and deleted hits, scores using field counts and provided norms or fallback lengths, sorts pairs by doc and groups to combine max plus weighted other scores. Unsupported clauses defer before collection.

Captured source with history for dismax arithmetic. Buffer size follows surviving singleton occurrences. Scope is the direct leaf API.

**Compared paths** · direct_terms.rs:261–307, lib.rs:2084–2098,2853–2869, DisjunctionMaxScorer.java:59–77

**Commits** · `a870b5fbe`

- direct_terms.rs L261 (`crates/lucene-search/src/direct_terms.rs#L261`) · M72842

<a id="obayes-direct_tests"></a>
## Direct tests

A test wrapper checks posting work. Fixtures target strict sparse boundaries and dispersed two-posting terms at six widths, optional minimums one and two, duplicate voting and bounded cursor inspections.

Captured source. Commit refers to the cost helper. These are static checks of test intent.

**Compared paths** · direct_terms.rs:310–385, BooleanScorerSupplier.java:202–219, BooleanScorer.java:104–117,206–247

**Commits** · `774c47c43`

- direct_terms.rs L310 (`crates/lucene-search/src/direct_terms.rs#L310`) · M72843, M72844, M72845

<a id="obayes-disk_inputs"></a>
## Disk inputs

A disk vector input exposes eager bytes when already held, otherwise loads on demand. Loose files prefer a directory-provided deferred loader and compound files use the ordinary segment path.

Disk staging is an extension to the codec opening boundary.

**Compared paths** · directory_reader/disk_hnsw_files.rs:14–45, SegmentCoreReaders.java:82–94,136–139

**Commits** · `70ee0fe7d`

- disk_hnsw_files.rs L14 (`crates/lucene-search/src/directory_reader/disk_hnsw_files.rs#L14`) · M72846, M72847, M72848

<a id="obayes-disk_reader"></a>
## Disk reader

Construction initializes metadata, payload handles and an empty once cell. A mutex and second lookup serialize first open, pairing deferred loads and retaining successful reader and input references together.

Local opening requires both payloads to be deferred. Failed construction can retry.

**Compared paths** · directory_reader/disk_hnsw_files.rs:66–122, PerFieldKnnVectorsFormat.java:206–239,270–275

**Commits** · `70ee0fe7d`

- disk_hnsw_files.rs L66 (`crates/lucene-search/src/directory_reader/disk_hnsw_files.rs#L66`) · M72849, M72850, M72851

<a id="obayes-disk_check"></a>
## Disk check

Integrity checking shares the opening lock, reuses opened payloads or loads the pair and verifies metadata, codes and nodes with whole-file footer checks.

Time follows bytes verified, including deferred files.

**Compared paths** · directory_reader/disk_hnsw_files.rs:124–140, PerFieldKnnVectorsFormat.java:279–282, CodecUtil.java:606–620

**Commits** · `70ee0fe7d`

- disk_hnsw_files.rs L124 (`crates/lucene-search/src/directory_reader/disk_hnsw_files.rs#L124`) · M72852

<a id="obayes-disk_faiss_names"></a>
## Disk faiss names

Iterates available sandbox and stock inputs. Stock names require the segment prefix, decimal version, nonempty field path and accepted extension. Tests include underscore-bearing names, unrelated files and segment prefix collisions.

Faiss naming is plugin-specific. Java core supplies generic field routing.

**Compared paths** · directory_reader/disk_hnsw_files.rs:156–175,282–295, PerFieldKnnVectorsFormat.java:206–232

**Commits** · `61b469070`

- disk_hnsw_files.rs L156 (`crates/lucene-search/src/directory_reader/disk_hnsw_files.rs#L156`) · M72853, M72854, M72857

<a id="obayes-disk_route"></a>
## Disk route

Field lookups respect index visibility and optional suffix constraints before checking reader membership. Faiss resolves similarities and maps stock names to numbers or opens sandbox bytes. Returned readers are shared.

Unspecified suffixes may require scanning groups. Faiss creates its candidate reader before publishing to the once cell.

**Compared paths** · directory_reader/disk_hnsw_files.rs:185–274, PerFieldKnnVectorsFormat.java:206–232,270–337

**Commits** · `cf0790c99`, `61b469070`, `70ee0fe7d`

- disk_hnsw_files.rs L185 (`crates/lucene-search/src/directory_reader/disk_hnsw_files.rs#L185`) · M72855, M72856

<a id="obayes-dv_base"></a>
## Dv base

Base accessors expose already built text representations or physical metadata and bytes. A lazy buffered field can supply a keyword run by number unless masked.

The run shortcut is specific to buffered readers. These are not field update resolution methods.

**Compared paths** · directory_reader/doc_values_access.rs:14–44, SegmentReader.java:181–196,280–282, PerFieldDocValuesFormat.java:319–351

**Commits** · `34ccc1c63`

- doc_values_access.rs L14 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L14`) · M72858, M72859, M72860

<a id="obayes-dv_select"></a>
## Dv select

Field-aware access suppresses hidden fields, substitutes cached masked metadata, selects built text columns, lazy fields, numbered generations or the base pair and restricts physical access to actual file-backed paths.

Generation selection scans the vector. Java routes through producer maps.

**Compared paths** · directory_reader/doc_values_access.rs:60–122, SegmentDocValuesProducer.java:73–93,176–200, PerFieldDocValuesFormat.java:281–351

**Commits** · `34ccc1c63`

- doc_values_access.rs L60 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L60`) · M72861, M72862, M72863, M72864

<a id="obayes-dv_encode_setup"></a>
## Dv encode setup

Attaching buffered values creates one once cell per field. First use memoizes the optional generated column. Explicit eager encoding consumes the lazy source, propagates failures and stores each generation. Encoded byte totals saturate.

The byte count covers generated data buffers only. Java's ordinary generation selection is the nearest boundary.

**Compared paths** · directory_reader/doc_values_access.rs:127–170, SegmentReader.java:181–196, SegmentDocValuesProducer.java:61–93

**Commits** · `34ccc1c63`, `79bfc3867`

- doc_values_access.rs L127 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L127`) · M72865, M72866, M72867, M72868

<a id="obayes-dv_encode"></a>
## Dv encode

The buffered field encoder constructs a single-field descriptor, parses generated metadata, attaches separate document-address bytes when present, parses optional skip data and returns owned inputs.

The lazy interface uses Option and debug assertions. There is no identical in-memory encoder in the Java producer.

**Compared paths** · directory_reader/doc_values_access.rs:198–242, SegmentDocValuesProducer.java:83–93,110–118

**Commits** · `34ccc1c63`, `79bfc3867`

- doc_values_access.rs L198 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L198`) · M72870

<a id="obayes-dv_skip"></a>
## Dv skip

Looks for encoded skip data, checks lazy skip-index eligibility before triggering generation and reads doc count from the selected metadata, falling back to base metadata. Masked fields suppress this count.

Only the count path is covered here.

**Compared paths** · directory_reader/doc_values_access.rs:173–191,246–257, CodecReader.java:201–209, PerFieldDocValuesFormat.java:349–351

**Commits** · `1c133c968`, `34ccc1c63`

- doc_values_access.rs L173 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L173`) · M72869, M72871

<a id="obayes-postings_per_field"></a>
## Postings per field

Opens suffix-specific dictionaries and posting streams with required-file checks, passes shared term bytes to the combined dictionary builder and retains original integrity inputs and combined streams. Java maps fields to per-suffix producers.

Only entered for multiple suffixes or foreign dictionaries.

**Compared paths** · directory_reader/open_postings.rs:8–104, per_field_postings.rs:1144–1218, PerFieldPostingsFormat.java:296–342, Lucene104PostingsReader.java:134–157

**Commits** · `3e0114963`, `4ba88df68`

- open_postings.rs L8 (`crates/lucene-search/src/directory_reader/open_postings.rs#L8`) · M72873

<a id="obayes-postings_identity"></a>
## Postings identity

A checked relaxed atomic increment yields a nonzero context ID. A renewed leaf gets fresh context and reader cache identity. Binding assigns one context to every segment in a view.

Leaf and core cache keys serve distinct lifetimes. Exhaustion of the ID counter is guarded.

**Compared paths** · directory_reader/open_postings.rs:110–135, IndexReaderContext.java:43–60, SegmentReader.java:330–372

**Commits** · `d584d7192`

- open_postings.rs L110 (`crates/lucene-search/src/directory_reader/open_postings.rs#L110`) · M72874, M72875, M72876

<a id="obayes-postings_optout"></a>
## Postings optout

Reader-wide opt-out walks all segments and disables query result caching on each. Java searcher-level query cache selection is the closest control.

This changes caching eligibility, separate from query evaluation.

**Compared paths** · directory_reader/open_postings.rs:155–159, IndexSearcher.java:270–304

**Commits** · `7ddbee6ea`

- open_postings.rs L155 (`crates/lucene-search/src/directory_reader/open_postings.rs#L155`) · M72878

<a id="obayes-postings_views"></a>
## Postings views

After prefetch, builds aligned optional document, position and payload cursors per reader. Text readers request doc values and postings forms and use validated cursors. Binary readers supply their own inputs. Points remain deferred.

Reader order determines alignment. Text conversion and validation are separate implementation steps.

**Compared paths** · directory_reader/open_postings.rs:165–199, SegmentCoreReaders.java:91–118, SegmentReader.java:181–196,291–293

**Commits** · `daf328d9e`, `f5c11e90d`

- open_postings.rs L165 (`crates/lucene-search/src/directory_reader/open_postings.rs#L165`) · M72879, M72880

<a id="obayes-postings_prefetch"></a>
## Postings prefetch

For eligible unvalidated binary inputs, collects head ranges of at most 128 bytes and footer ranges, then issues a best-effort batched hint.

Applicability depends on storage and validation state. No latency effect inferred.

**Compared paths** · directory_reader/open_postings.rs:207–239, Lucene104PostingsReader.java:134–157, SegmentCoreReaders.java:95–101

**Commits** · `f5c11e90d`

- open_postings.rs L207 (`crates/lucene-search/src/directory_reader/open_postings.rs#L207`) · M72881

<a id="obayes-live_masks"></a>
## Live masks

Both constructors check the number of segment entries. The replacement form checks each provided bit length and retains existing live docs on absence. The host form clones supplied masks and treats absence as fully live.

Host masks are caller-provided. Java's replacement constructor also checks maxDoc and mask length.

**Compared paths** · directory_reader/open_segment/live_masks.rs:17–68, SegmentReader.java:131–156

**Commits** · `0a49af2b9`, `263e1a560`

- live_masks.rs L17 (`crates/lucene-search/src/directory_reader/open_segment/live_masks.rs#L17`) · M72882, M72883

<a id="obayes-live_view"></a>
## Live view

Replaces segment views and rebinds reader identity, resetting local ordinal and norm caches while retaining the NRT hold. An all-live clone drops the mask, uses maxDoc and renews its reader key.

Underlying core resources remain shared.

**Compared paths** · directory_reader/open_segment/live_masks.rs:70–94, SegmentReader.java:139–161,330–372

**Commits** · `263e1a560`, `d584d7192`

- live_masks.rs L70 (`crates/lucene-search/src/directory_reader/open_segment/live_masks.rs#L70`) · M72884, M72885

<a id="obayes-segment_open"></a>
## Segment open

Dispatches text separately. Binary open parses segment metadata, hints file access, selects compound storage, verifies overlay field references and coordinates postings, live docs, stored fields, points files, columns, norms, vectors, completion and metadata checks. Builds separate reader and core cache state.

Some codec payloads are initialized on later access. Prefetch excludes eligible deferred disk graph payloads.

**Compared paths** · directory_reader/open_segment.rs:38–186, SegmentReader.java:81–123, SegmentCoreReaders.java:74–150

**Commits** · `0bacc4608`, `70ee0fe7d`, `d584d7192`

- open_segment.rs L38 (`crates/lucene-search/src/directory_reader/open_segment.rs#L38`) · M72886

<a id="obayes-segment_field_infos"></a>
## Segment field infos

Updated field metadata uses an external generation file and base-36 suffix. Otherwise it parses core metadata through the selected segment source and requires a field information file.

Core and current metadata may have different generations.

**Compared paths** · directory_reader/open_segment.rs:194–215, SegmentReader.java:202–209, SegmentCoreReaders.java:82–94

**Commits** · `0bacc4608`

- open_segment.rs L194 (`crates/lucene-search/src/directory_reader/open_segment.rs#L194`) · M72887

<a id="obayes-segment_postings"></a>
## Segment postings

Validates routing against available file names and distinguishes multi-format groups, a complete native block-tree trio, no dictionary and a partial trio. A single native group shares dictionary inputs and opens optional posting streams.

Suffix derivation depends on actual loose or compound member names.

**Compared paths** · directory_reader/open_segment.rs:219–349, PerFieldPostingsFormat.java:296–342, SegmentCoreReaders.java:95–101

**Commits** · `0bacc4608`, `3e0114963`

- open_segment.rs L219 (`crates/lucene-search/src/directory_reader/open_segment.rs#L219`) · M72888

<a id="obayes-segment_live"></a>
## Segment live

A deletion generation selects the live-docs file outside the compound archive. Parsing receives segment ID, generation, document count and delete count. No generation yields an absent mask.

On-disk deletes only. Host overrides are separate.

**Compared paths** · directory_reader/open_segment.rs:352–372, SegmentReader.java:101–109

**Commits** · `0bacc4608`

- open_segment.rs L352 (`crates/lucene-search/src/directory_reader/open_segment.rs#L352`) · M72889

<a id="obayes-segment_stored"></a>
## Segment stored

Opens stored data with alignment advice and associated index and metadata. The complete set retains suffix, access hint and deferred metadata. Partial sets report an error with a file count.

The Rust opener can represent an absent trio. Java delegates opening to the codec.

**Compared paths** · directory_reader/open_segment.rs:374–412, SegmentCoreReaders.java:114–118, SegmentReader.java:262–265

**Commits** · `0bacc4608`

- open_segment.rs L374 (`crates/lucene-search/src/directory_reader/open_segment.rs#L374`) · M72890

<a id="obayes-segment_dv"></a>
## Segment dv

Selects base and extra doc-values suffixes, attaches required separate document ID files by format version, retains available skip files and routes additional groups by field. Updated fields use a resolved overlay or a generation-specific single-field parse.

The generation vector and base input have separate ownership. Java represents overlay generations as ordered producer layers.

**Compared paths** · directory_reader/open_segment.rs:424–578, SegmentReader.java:181–196, SegmentDocValuesProducer.java:73–93,126–144, PerFieldDocValuesFormat.java:281–316

**Commits** · `0bacc4608`, `4ba88df68`, `f8a0f3299`

- open_segment.rs L424 (`crates/lucene-search/src/directory_reader/open_segment.rs#L424`) · M72891, M72892

<a id="obayes-segment_norms"></a>
## Segment norms

Opens the metadata and data pair together, derives the suffix, validates norm field references and checks the data header and footer. An absent pair is optional and a partial pair rejected.

Payload decoding occurs after setup.

**Compared paths** · directory_reader/open_segment.rs:584–618, SegmentCoreReaders.java:107–112, CodecReader.java:211–221

**Commits** · `0bacc4608`

- open_segment.rs L584 (`crates/lucene-search/src/directory_reader/open_segment.rs#L584`) · M72893

<a id="obayes-segment_term_vectors"></a>
## Segment term vectors

Bundles the complete data, index and metadata trio with a suffix, accepts all absent and reports a partial set by count.

Java opens a codec reader when the core metadata advertises term vectors.

**Compared paths** · directory_reader/open_segment.rs:621–659, SegmentCoreReaders.java:120–128, SegmentReader.java:252–258

**Commits** · `0bacc4608`

- open_segment.rs L621 (`crates/lucene-search/src/directory_reader/open_segment.rs#L621`) · M72894

<a id="obayes-segment_vectors"></a>
## Segment vectors

Enumerates flat-vector groups by metadata suffix, associates graph files and optional IVF, scalar, quantized graph, disk graph and Faiss payloads, and initializes deferred reader slots. Several multi-file formats enforce complete sets.

Java core dispatches by field and codec. Additional disk and plugin formats are implementation-specific.

**Compared paths** · directory_reader/open_segment.rs:672–788, SegmentCoreReaders.java:136–139, PerFieldKnnVectorsFormat.java:206–239

**Commits** · `0bacc4608`, `70ee0fe7d`, `61b469070`

- open_segment.rs L672 (`crates/lucene-search/src/directory_reader/open_segment.rs#L672`) · M72895

<a id="obayes-segment_completion"></a>
## Segment completion

For each known completion suffix the segment opens the required index and lookup files and transfers owned lookup bytes into completion state. Java retains a dictionary input and reads field offsets before FST use.

Only completion postings groups use this path.

**Compared paths** · directory_reader/open_segment.rs:793–834, CompletionFieldsProducer.java:70–126

**Commits** · `0bacc4608`, `d410b0552`

- open_segment.rs L793 (`crates/lucene-search/src/directory_reader/open_segment.rs#L793`) · M72896

<a id="obayes-segment_integrity"></a>
## Segment integrity

Enumerates posting metadata suffixes and verifies complete-file checksums for the selected stored-field, term-vector, posting, vector, graph and points metadata buffers.

Scope is metadata integrity at open. Full data verification is separate.

**Compared paths** · directory_reader/open_segment.rs:843–877, CodecUtil.java:432–448,606–620

**Commits** · `0bacc4608`

- open_segment.rs L843 (`crates/lucene-search/src/directory_reader/open_segment.rs#L843`) · M72897

<a id="obayes-segment_extras"></a>
## Segment extras

The codec registry declares extra fixed extensions or suffix patterns. Pattern entries scan loose segment files with the segment prefix, while fixed names use the general segment opener.

Local extension mechanism. Java delegates secondary file handling to the format.

**Compared paths** · directory_reader/open_segment.rs:879–906, SegmentCoreReaders.java:74–142

**Commits** · `0bacc4608`, `5a0d9607a`

- open_segment.rs L879 (`crates/lucene-search/src/directory_reader/open_segment.rs#L879`) · M72898

<a id="obayes-text_test_exists"></a>
## Text test exists

Cases require empty, complete and sparse representations, correct sparse membership and rejection of impossible IDs, negative limits and decoder errors.

Rust representation tests only. Java constructs an iterator from the chosen field source.

**Compared paths** · directory_reader/simpletext/tests.rs:8–33, FieldExistsQuery.java:169–217

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L8 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L8`) · M72899

<a id="obayes-text_test_fixture"></a>
## Text test fixture

The fixture locates the codec index, replaces named byte files via a directory output and copies the original files to an in-memory directory for isolated scenarios.

Fixture setup only. No test was run.

**Compared paths** · directory_reader/simpletext/tests.rs:35–58, SimpleTextCodec.java:39–79

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L35 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L35`) · M72900, M72901, M72902

<a id="obayes-text_test_components"></a>
## Text test components

A single empty document fixture checks missing optional producers, zero stats, field absence and integrity. A second scenario removes metadata references to files for required components and expects opening errors with names.

These are specific text codec layouts.

**Compared paths** · directory_reader/simpletext/tests.rs:61–149, SegmentCoreReaders.java:91–142, SegmentReader.java:181–196

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L61 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L61`) · M72903, M72904

<a id="obayes-text_test_dv"></a>
## Text test dv

One test changes an updated column checksum and requires integrity failure. Another recomputes the checksum after damaging a number and expects the existence fallback to propagate the parse error.

Distinguishes integrity, lazy decoding and unavailable fast counts.

**Compared paths** · directory_reader/simpletext/tests.rs:152–213, SimpleTextDocValuesReader.java:239–311,923–940, FieldExistsQuery.java:220–271

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L152 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L152`) · M72905, M72906

<a id="obayes-text_test_vectors"></a>
## Text test vectors

Tests require vector existence to ignore unrelated damaged postings, match a known sparse mask and count and rewrite reference, and reject vector dimensions inconsistent with field metadata on data and existence paths.

Fixture-specific checks, no execution claim.

**Compared paths** · directory_reader/simpletext/tests.rs:216–255,297–321, SimpleTextKnnVectorsReader.java:69–147, FieldExistsQuery.java:129–150,178–186,237–251

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L216 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L216`) · M72907, M72909

<a id="obayes-text_test_stats"></a>
## Text test stats

Replaces a frequency with a negative value and recomputes its checksum. Expectations cover error propagation through leaf statistics and norms, existence metadata, reader averages and field-specific norm gathering.

The exact error text is a Rust fixture expectation.

**Compared paths** · directory_reader/simpletext/tests.rs:258–294, SimpleTextFieldsReader.java:94–116,647–711, FieldExistsQuery.java:129–133,229–235

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L258 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L258`) · M72908

<a id="obayes-text_test_reopen"></a>
## Text test reopen

A deletion-only fixture updates the live generation and expects a new reader identity, shared core, an unchanged original mask, one fewer live document and rejection of inconsistent deletion metadata.

Static assertions on the text reader reopen path.

**Compared paths** · directory_reader/simpletext/tests.rs:324–357, SimpleTextLiveDocsFormat.java:53–91, SegmentReader.java:131–162,330–372

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L324 (`crates/lucene-search/src/directory_reader/simpletext/tests.rs#L324`) · M72910

