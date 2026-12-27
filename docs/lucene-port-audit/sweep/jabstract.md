# Java search foundations, nearest neighbors and estimation

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jabstract-knn_collector_contract"></a>
## Knn collector contract

Java stores K, optional strategy and visit budget, asserts nonnegative increments and flags termination once visits reach the limit. Rust uses unsigned increments and a graph collector trait with per-leaf strategy parameters. Bookkeeping is constant space.

Strategy ownership differs. This checks the collector contract only.

**Compared paths** · AbstractKnnCollector.java:33–67,80–83, hnsw.rs:312–395,417–458, vector_query.rs:2438–2453

**Commits** · `eb76a889c`, `e795e7001`

- AbstractKnnCollector.java L33 (`java/core/src/java/org/apache/lucene/search/AbstractKnnCollector.java#L33`) · M19047, M19048, M19049, M19050, M19051, M19052, M19053, M19058

<a id="jabstract-knn_collector_hooks"></a>
## Knn collector hooks

Java leaves collection, count, competitive similarity and result extraction to subclasses. Rust graph traversal calls collect and minimum through KnnCollect while concrete collectors own queue length and result draining.

Abstract signatures do not constrain every collector to bounded K storage.

**Compared paths** · AbstractKnnCollector.java:69–78, hnsw.rs:349–460

**Commits** · `eb76a889c`, `e795e7001`

- AbstractKnnCollector.java L69 (`java/core/src/java/org/apache/lucene/search/AbstractKnnCollector.java#L69`) · M19054, M19055, M19056, M19057

<a id="jabstract-knn_query_identity"></a>
## Knn query identity

Java requires a field and positive K, exposes filter and strategy, compares by class plus field, K, filter and strategy and hashes without strategy. Field acceptance gates leaf visits. Rust typed target holders check K and include tuning options, taking filters as separate search inputs.

Typed Rust request equality and visitor behavior of an eventual fixed-hit clause are separate from Java query identity.

**Compared paths** · AbstractKnnVectorQuery.java:64–72,474–521, vector_query.rs:451–555,608–641, knn_search.rs:523–543

**Commits** · `eb76a889c`, `0f6838bae`

- AbstractKnnVectorQuery.java L64 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L64`) · M19059, M19077, M19078, M19079, M19080, M19081, M19082, M19083

<a id="jabstract-knn_rewrite"></a>
## Knn rewrite

Java folds empty and all filters, combines a selective filter with vector existence, runs optimistic tasks, re-enters eligible leaves and produces either match-none or fixed hits. Rust prepares filter masks before vector lookup and separates search, merge and reader-bound clause conversion.

Re-entry requires multiple leaves, a nonempty merge and no early termination. Alternative graph backends are outside this comparison.

**Compared paths** · AbstractKnnVectorQuery.java:74–154, vector_query.rs:2546–2613,2698–2709,2850–2862, knn_search.rs:960–994

**Commits** · `eb76a889c`, `e795e7001`, `0f6838bae`

- AbstractKnnVectorQuery.java L74 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L74`) · M19060

<a id="jabstract-knn_nonmatch_explanation"></a>
## Knn nonmatch explanation

Java captures the top-K threshold, checks vector availability and exact filter membership including two-phase confirmation, and distinguishes low scores from ties or approximate misses. Rust fixed results carry hits and leaf boundaries and resolve against the bound reader.

The original target and filter are not fields of DocAndScoreQuery. No claim about separate application diagnostics.

**Compared paths** · AbstractKnnVectorQuery.java:157–209, vector_query.rs:2698–2709, extended_query.rs:862–897, exec/extended.rs:2732–2762,2784–2822

**Commits** · `e795e7001`, `b1446c567`, `3f59e1f06`

- AbstractKnnVectorQuery.java L157 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L157`) · M19061, M19062, M19063

<a id="jabstract-knn_tasks_merge"></a>
## Knn tasks merge

Java executes and clears leaf tasks, stores results by ordinal and offsets local IDs before merging. Rust keeps local results in segment order and applies bases in the global top-K merge. Both retain the per-leaf hit lists through initial reduction.

Rust can choose sequential or concurrent execution. No scheduling or timing inference.

**Compared paths** · AbstractKnnVectorQuery.java:211–238,424–426, vector_query.rs:2474–2486,2557–2575,2657–2689

**Commits** · `eb76a889c`, `e795e7001`

- AbstractKnnVectorQuery.java L211 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L211`) · M19064, M19065, M19074

<a id="jabstract-knn_optimistic_manager"></a>
## Knn optimistic manager

Java conditionally wraps the collector manager to size each leaf from its fraction p of documents. Rust uses float kp and variance then double square root for truncated kp + 16 sqrt(kp(1−p)), lower bounded by one for finite p. Collector capacity may be raised by ef_search.

A zero denominator can produce NaN. The Rust helper chooses one for that case. An empty index supplies no hits.

**Compared paths** · AbstractKnnVectorQuery.java:301–343, vector_query.rs:112–133,2435–2456

**Commits** · `eb76a889c`

- AbstractKnnVectorQuery.java L301 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L301`) · M19067, M19068, M19069, M19070

<a id="jabstract-knn_leaf_scoring"></a>
## Knn leaf scoring

Java leaves approximate search and scorer creation abstract. Exact search bulk scores and keeps min(K,cost) results in a sentinel heap with strict batch maximum and timeout checks. Rust fills batches of accepted ordinals and uses an initially empty bounded collector. Monotonic ordinal mapping preserves tie order.

Sentinel equivalence assumes nonnegative similarities. Rust can also select the exact branch using a cost model.

**Compared paths** · AbstractKnnVectorQuery.java:345–410, vector_query.rs:1041–1097,1475–1562,1604–1624,1690–1717

**Commits** · `eb76a889c`, `5e1834e91`, `134b6e3d9`

- AbstractKnnVectorQuery.java L345 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L345`) · M19071, M19072, M19073

<a id="jabstract-knn_seeded_reentry"></a>
## Knn seeded reentry

Java translates previous hits back through the doc-index iterator to seed re-entry. Rust retains first-pass ordinals alongside leaf hits and reuses them for leaves whose worst score reaches the global cutoff, replacing those leaves before merging again.

Auxiliary seed storage follows first-pass hit count. A missing or empty seed slice falls back to normal search.

**Compared paths** · AbstractKnnVectorQuery.java:433–471, vector_query.rs:2493–2505,2580–2604,2631–2643

**Commits** · `eb76a889c`, `e795e7001`

- AbstractKnnVectorQuery.java L433 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L433`) · M19075, M19076

<a id="jabstract-mtq_wrapper_metadata"></a>
## Mtq wrapper metadata

Java wraps one query, forwards field and rendering, compares by class and query and adds object overhead to accountable or fallback child size. Visits use a field-gated filter subvisitor. Rust records source plus rewrite method and dispatches visitors on the source.

Rust has no directly comparable Java object header. Structural keys and traversal are separate.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:47–95, extended_query.rs:608–660, query_visitor.rs:296–333,528–532, query/partial.rs:83–92,119–122

**Commits** · `b1446c567`, `01ac19e45`

- AbstractMultiTermQueryConstantScoreWrapper.java L47 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L47`) · M19084, M19085, M19086, M19087, M19088, M19089, M19090, M19091

<a id="jabstract-mtq_rewrite_state"></a>
## Mtq rewrite state

Java captures term bytes, state and frequencies, passing either a weight or an iterator from an implementation-specific rewrite. Rust retains SeekedTerm metadata and chooses a term union or document set inside the scorer builder.

The abstract Java method leaves posting consumption to subclasses. Rust needs document input and maxDoc for the streaming union.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:103–155, exec/multi_term.rs:143–223,262–303

**Commits** · `956084f52`

- AbstractMultiTermQueryConstantScoreWrapper.java L103 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L103`) · M19092, M19093, M19094, M19095, M19096

<a id="jabstract-mtq_short_expansion"></a>
## Mtq short expansion

Java copies up to min(16, clause limit) states plus an exhaustion probe and registers SHOULD terms for a constant-score rewrite. Rust keeps a short head, switches after 16 and can form a Boolean key for cache use. Field-covering df reduces a disjunction to that term.

The field document count can be below maxDoc. An absent size prevents the streaming union in the Rust helper.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:157–193, exec/multi_term.rs:224–258,335–397

**Commits** · `956084f52`, `ccb9ae7c5`

- AbstractMultiTermQueryConstantScoreWrapper.java L157 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L157`) · M19097, M19098

<a id="jabstract-mtq_iterator_matches"></a>
## Mtq iterator matches

Java converts a present iterator to constant scoring and exposes per-field term disjunction matches. Rust wraps its built union and separately resolves basic multi-term occurrences for a requested document, retaining terms and occurrence lists for that operation.

The matches path is separate from constant scorer construction. This comparison covers prefix, wildcard, regexp and term set dispatch.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:195–213, exec/multi_term.rs:278–303, matches.rs:963–1012,1097–1101

**Commits** · `956084f52`

- AbstractMultiTermQueryConstantScoreWrapper.java L195 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L195`) · M19099, M19100

<a id="jabstract-mtq_supplier"></a>
## Mtq supplier

Java probes known-size expansions when planning and defers unknown-size enumeration to a supplier, using lead cost for get and maximal lead cost for bulk. Empty deferred results have empty scorer adapters. Rust streams source iterators when building the scorer and can stop on a covering term.

Term sets are already lists. Short-circuit behavior also depends on the parent Boolean builder.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:215–347, exec/multi_term.rs:60–139,224–303,306–328

**Commits** · `956084f52`

- AbstractMultiTermQueryConstantScoreWrapper.java L215 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L215`) · M19101, M19102, M19103, M19104, M19105

<a id="jabstract-mtq_estimate"></a>
## Mtq estimate

Java estimates unknown expansions by sumDocFreq and otherwise adds query count, subtracting known dictionary size. It marks the weight cacheable. Rust uses retained leg frequencies and union cost at construction and supports cached small disjunctions.

Planning estimates are distinct from exact match cardinality. Cacheability does not guarantee admission.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:350–380, exec/multi_term.rs:275–302,352–397, segment_cacheable.rs:96–111

**Commits** · `956084f52`, `ccb9ae7c5`

- AbstractMultiTermQueryConstantScoreWrapper.java L350 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L350`) · M19106, M19107

<a id="jabstract-vector_similarity_request"></a>
## Vector similarity request

Java rejects NaN thresholds and invalid decay, defaults strategy and delegates scorer and graph hooks. Its field-gated visitor and identity include query-specific metadata through the query API. Rust checks thresholds and decay, selects byte or float scorers and configures HNSW threshold zero with explicit or adaptive collectors.

Filters are separate leaf inputs in Rust. The request struct and eventual fixed-hit clause have different equality scopes.

**Compared paths** · AbstractVectorSimilarityQuery.java:71–143,259–280, vector_query.rs:2933–2999,3145–3178,3223–3245

**Commits** · `e795e7001`, `0f0aa1e0c`

- AbstractVectorSimilarityQuery.java L71 (`java/core/src/java/org/apache/lucene/search/AbstractVectorSimilarityQuery.java#L71`) · M19108, M19109, M19110, M19111, M19112, M19113, M19118, M19119, M19120

<a id="jabstract-vector_similarity_weight"></a>
## Vector similarity weight

Java builds a no-score filter, explains raw similarity versus threshold and boosts matches. Both use exact search at decay one, skip empty filtered leaves, otherwise limit filtered traversal by cardinality and can fall back to exact on early exit. Rust checks cancellation and binds fixed results to the reader.

Java declares this weight cacheable. A fixed-hit clause does not carry the input needed for the original explanation.

**Compared paths** · AbstractVectorSimilarityQuery.java:145–257, vector_query.rs:3092–3145,3195–3254, segment_cacheable.rs:79–81

**Commits** · `e795e7001`, `774c47c43`

- AbstractVectorSimilarityQuery.java L145 (`java/core/src/java/org/apache/lucene/search/AbstractVectorSimilarityQuery.java#L145`) · M19114, M19115, M19116, M19117

<a id="jabstract-vector_similarity_approx_iterator"></a>
## Vector similarity approx iterator

Java orders approximate hits by document, caches a boosted score when reading docID and uses binary search to advance, with cost equal to hit count. Rust translates ordinals to documents and sorts global pairs for the clause, splitting IDs and scores.

Storage follows returned hits in these paths. The standalone Rust hits API does not require the clause ordering step.

**Compared paths** · AbstractVectorSimilarityQuery.java:286–342, vector_query.rs:3058–3089,3255–3268, extended_query.rs:882–897

**Commits** · `e795e7001`, `b1446c567`

- AbstractVectorSimilarityQuery.java L286 (`java/core/src/java/org/apache/lucene/search/AbstractVectorSimilarityQuery.java#L286`) · M19121, M19122, M19123, M19124, M19125, M19126

<a id="jabstract-vector_similarity_exact_iterator"></a>
## Vector similarity exact iterator

Java intersects accepted documents and vector iteration and computes raw threshold and boosted cached score on demand. Rust checks acceptance over ascending ordinals and appends raw scores reaching the inclusive threshold to a vector.

Applies to exact search including the filtered fallback. Cancellation can limit traversed ordinals.

**Compared paths** · AbstractVectorSimilarityQuery.java:344–368, vector_query.rs:3213–3215,3270–3292

**Commits** · `e795e7001`, `774c47c43`

- AbstractVectorSimilarityQuery.java L344 (`java/core/src/java/org/apache/lucene/search/AbstractVectorSimilarityQuery.java#L344`) · M19127, M19128

<a id="jabstract-vector_similarity_score_adapter"></a>
## Vector similarity score adapter

Java returns an iterator-backed scorer with cached score, infinite upper bound and forwarded cost. Rust converts matches into a reader-bound clause, slices leaf hits by base and applies boost when scores are required.

This checks score propagation only. The fixed-list adapter need not share Java's infinite upper bound.

**Compared paths** · AbstractVectorSimilarityQuery.java:370–398, vector_query.rs:3081–3089,2698–2709, exec/extended.rs:2732–2762

**Commits** · `e795e7001`, `b1446c567`

- AbstractVectorSimilarityQuery.java L370 (`java/core/src/java/org/apache/lucene/search/AbstractVectorSimilarityQuery.java#L370`) · M19129, M19130, M19131, M19132, M19133, M19134

<a id="jabstract-accept_contract"></a>
## Accept contract

Java offers bits, iterator and cost over live masks or iterator suppliers. Rust supplies optional fixed live and filter masks to leaf search and treats absence of both as all accepted. A helper drops out-of-range IDs when constructing a filter.

These are acceptance interfaces, separate from similarity or nearest-neighbor scoring.

**Compared paths** · AcceptDocs.java:43–91, vector_query.rs:436–451,791–840,2461–2471

**Commits** · `eb76a889c`, `db6423472`

- AcceptDocs.java L43 (`java/core/src/java/org/apache/lucene/search/AcceptDocs.java#L43`) · M19135, M19136, M19137, M19138, M19139

<a id="jabstract-accept_build"></a>
## Accept build

Java reuses unmasked BitSetIterator storage, otherwise chooses fixed at cost at least maxDoc shifted right seven and sparse below it. Rust may borrow identity live docs or create an ordinal mask by word intersection, sparse lookups, rank or bulk ordinal translation.

Java builds in document space. Rust's mask for the vector walk is indexed by vector ordinal.

**Compared paths** · AcceptDocs.java:93–114, vector_query.rs:807–896,928–975,988–1027

**Commits** · `db6423472`, `f272cb854`

- AcceptDocs.java L93 (`java/core/src/java/org/apache/lucene/search/AcceptDocs.java#L93`) · M19140

<a id="jabstract-accept_live_bits"></a>
## Accept live bits

Java validates live mask length, walks all docs under the mask and uses cardinality for BitSet inputs or maxDoc otherwise. Rust counts passing documents by intersection, cardinality or maxDoc. The similarity helper clips mismatched supplied masks to a segment by probing IDs.

The unfiltered similarity helper can use maxDoc for planning even when a live mask is applied to ordinals.

**Compared paths** · AcceptDocs.java:124–155, vector_query.rs:817–840,2461–2471,3117–3129

**Commits** · `eb76a889c`, `db6423472`

- AcceptDocs.java L124 (`java/core/src/java/org/apache/lucene/search/AcceptDocs.java#L124`) · M19141, M19142, M19143, M19144

<a id="jabstract-accept_iterator_supplier"></a>
## Accept iterator supplier

Java obtains fresh live-filtered iterators until bits or cost require materialization, then caches the set and its cardinality. The Rust native query API prepares per-leaf document masks from scorer output and applies live documents when translating them for search.

The native path stores masks by segment. A caller passing precomputed VectorsInput filters controls that preparation separately.

**Compared paths** · AcceptDocs.java:170–221, vector_query.rs:2850–2862, knn_search.rs:960–990, exec/extended.rs:2830–2867

**Commits** · `e795e7001`, `0f6838bae`, `6ff29676c`

- AcceptDocs.java L170 (`java/core/src/java/org/apache/lucene/search/AcceptDocs.java#L170`) · M19145, M19146, M19147, M19148, M19149, M19150, M19151

<a id="jabstract-automaton_compile"></a>
## Automaton compile

Java defaults to text and blended rewrite, compiles once, caches RAM accounting with a shared-object check and requests the compiled terms enum. Rust keeps an automaton and binary flag and builds a compiled byte automaton when enumerating a present field.

Compilation cost depends on the representation and invocation count. Object RAM estimates do not translate directly across runtimes.

**Compared paths** · AutomatonQuery.java:66–110,170–173, extended_query.rs:565–585,643–660, exec/extended.rs:2551–2562

**Commits** · `b1446c567`

- AutomatonQuery.java L66 (`java/core/src/java/org/apache/lucene/search/AutomatonQuery.java#L66`) · M19152, M19153, M19154, M19155, M19163

<a id="jabstract-automaton_metadata"></a>
## Automaton metadata

Java equality and hash use superclass state, compiled automaton and term. Rendering includes the automaton and optional field. A field-accepted visit delegates by compiled type. Rust represents field, binary flag and automaton and compiles for visitor dispatch.

Structural automaton equality is not a general language-equivalence proof.

**Compared paths** · AutomatonQuery.java:112–168, extended_query.rs:565–593, query/partial.rs:83–90, query_visitor.rs:322–353

**Commits** · `b1446c567`, `01ac19e45`

- AutomatonQuery.java L112 (`java/core/src/java/org/apache/lucene/search/AutomatonQuery.java#L112`) · M19156, M19157, M19158, M19159, M19160, M19161, M19162

<a id="jabstract-bayesian_estimation"></a>
## Bayesian estimation

Both validate positive dimensions and checked product, run sampled SHOULD groups up to min(maxDoc,10000) hits and collect scores. The upper median is beta, inverse population deviation is alpha with unit fallback, and mean inclusive 95th-percentile share is clamped. Empty estimates use (1,0,0.01).

The Rust helper calls its multi-segment max-score search. Score distributions depend on the searcher's similarity and ties.

**Compared paths** · BayesianScoreEstimator.java:58–185,222–231, bayesian_estimator.rs:23–36,130–215

**Commits** · `e795e7001`

- BayesianScoreEstimator.java L58 (`java/core/src/java/org/apache/lucene/search/BayesianScoreEstimator.java#L58`) · M19167, M19168, M19169, M19172

<a id="jabstract-bayesian_reservoir"></a>
## Bayesian reservoir

Java draws unbiased bounded longs over the merged sorted vocabulary and copies selected terms into its reservoir. Rust reproduces the random generator and rejection rule, first collecting owned distinct term bytes in a BTreeSet for sorted iteration.

Reservoir length is bounded by the sample size. The set is scoped to vocabulary sampling.

**Compared paths** · BayesianScoreEstimator.java:187–220, MultiTerms.java:70–94,189–195, MultiTermsEnum.java:245–284, bayesian_estimator.rs:38–123

**Commits** · `e795e7001`

- BayesianScoreEstimator.java L187 (`java/core/src/java/org/apache/lucene/search/BayesianScoreEstimator.java#L187`) · M19170, M19171

<a id="jabstract-bayesian_parameters"></a>
## Bayesian parameters

Both require positive finite alpha and finite beta, reject negative or at least unit base rates, apply a logit for positive priors and evaluate sigmoid in sign-dependent branches to avoid exponent overflow.

The comparison checks on base rate let NaN pass. Java offers a separate zero-prior constructor.

**Compared paths** · BayesianScoreQuery.java:61–120, extended_query.rs:801–852, exec/extended/fusion.rs:124–131

**Commits** · `b1446c567`, `671e4f439`

- BayesianScoreQuery.java L61 (`java/core/src/java/org/apache/lucene/search/BayesianScoreQuery.java#L61`) · M19173, M19174, M19175, M19176, M19177, M19178, M19179

<a id="jabstract-bayesian_weight_build"></a>
## Bayesian weight build

Java rewrites the child and propagates match-none, builds the boosted inner weight and forwards supplier cost, lead cost and top-level status. Rust builds the inner scorer under the same mode, boost and top-level flag, returns absence on missing scorer and bypasses transformation without scores.

A null scorer and an earlier structural rewrite can be observed at different stages.

**Compared paths** · BayesianScoreQuery.java:122–142,183–186,220–243, exec/extended/fusion.rs:419–438, exec/extended.rs:207

**Commits** · `b1446c567`, `671e4f439`

- BayesianScoreQuery.java L122 (`java/core/src/java/org/apache/lucene/search/BayesianScoreQuery.java#L122`) · M19180, M19181, M19187, M19190, M19191, M19192, M19193

<a id="jabstract-bayesian_identity"></a>
## Bayesian identity

Java visits the child through MUST, renders an optional positive prior and keys by class, query and canonical float bits. Rust exposes children for internal recursion and hashes parameters with the structural query. Generic visitor dispatch has its own fallback.

Equality of the Rust request struct is derived. Internal child traversal and visitor dispatch are distinct APIs.

**Compared paths** · BayesianScoreQuery.java:144–178, extended_query.rs:267–272,803–809, query/partial.rs:142–145, query_visitor.rs:509–585

**Commits** · `b1446c567`, `01ac19e45`

- BayesianScoreQuery.java L144 (`java/core/src/java/org/apache/lucene/search/BayesianScoreQuery.java#L144`) · M19182, M19183, M19184, M19185, M19186

<a id="jabstract-bayesian_weight_aux"></a>
## Bayesian weight aux

Java delegates matches, count and cacheability and explains the transformed log odds, preserving misses. Rust delegates two-phase confirmation and no-score execution and recursively checks child cacheability. Positional matches use a separate clause dispatcher.

The transformation is a score-only operation. This does not establish a matching explanation tree or direct count optimization.

**Compared paths** · BayesianScoreQuery.java:188–218,245–253, exec/extended/fusion.rs:382–395,426–437, matches.rs:1088–1110, segment_cacheable.rs:79–93

**Commits** · `b1446c567`, `671e4f439`

- BayesianScoreQuery.java L188 (`java/core/src/java/org/apache/lucene/search/BayesianScoreQuery.java#L188`) · M19188, M19189, M19194, M19195

<a id="jabstract-bayesian_score"></a>
## Bayesian score

Both transform current score and maximum through the same increasing sigmoid and forward shallow advance. A finite competitive threshold strictly between zero and one is clamped away from the endpoints and mapped back through the inverse transform with a nonnegative floor.

This verifies the formula and gating. It does not establish rounding behavior at every threshold.

**Compared paths** · BayesianScoreQuery.java:258–292, exec/extended/fusion.rs:357–417

**Commits** · `b1446c567`, `671e4f439`

- BayesianScoreQuery.java L258 (`java/core/src/java/org/apache/lucene/search/BayesianScoreQuery.java#L258`) · M19196, M19197, M19198, M19199, M19200

<a id="jabstract-binary_sort_read"></a>
## Binary sort read

Java constructors permit null, STRING_FIRST or STRING_LAST and identify a provider. Both readers consume a field string and integer flags, recognize reverse only at one and map missing one to first, two to last and other values to default. Rust search construction uses string-value sort with a last flag.

Only construction and provider reading are covered. Index-sort metadata distinguishes explicit first from default.

**Compared paths** · BinarySortField.java:62–127, top_field.rs:796–802, segment_info.rs:855–857,1014–1020,1035–1045

**Commits** · `1b22f4b95`, `074781688`, `eb76a889c`

- BinarySortField.java L62 (`java/core/src/java/org/apache/lucene/search/BinarySortField.java#L62`) · M19201, M19202, M19203, M19204, M19205

