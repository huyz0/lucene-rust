# Execution test contracts I

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="execfirst-exec_test_adapter"></a>
## Exec test adapter

The recording collector and enclosing test check AsDyn forwards score mode, two thresholds, constant-hit demand, scalar, losing-count, add-hits, vector and range callbacks with original score bits, doc base, order and returned acceptance or consumption counts.

Source assertions only. Java separates collector, leaf and scorer. Rust optional counters and partial batch consumption are adapter-specific.

**Compared paths** · Collector.java:56, LeafCollector.java:67–105, FilterLeafCollector.java:25–48, Scorable.java:52, exec/tests.rs:37–121

**Commits** · `ac04e49f8`

- tests.rs L37 (`crates/lucene-search/src/exec/tests.rs#L37`) · M75569, M75570, M75571, M75572, M75573, M75574, M75575, M75576, M75577, M75578

<a id="execfirst-exec_test_simpletext"></a>
## Exec test simpletext

The harness decodes hex fields and terms, reads per-segment score manifests and compares ordered IDs and BM25 or Classic score bits from scalar and batched legs in three modes. It checks constant boost composition, absent terms and fields and a minimum number of comparisons for flush and merged variants.

Source only. Flush provides reader statistics and merged uses local lookup. The fixture paths and expected scores were not executed or regenerated.

**Compared paths** · SimpleTextFieldsReader.java:233–267,314–339, TermScorer.java:96–104,133–166, exec/tests.rs:127–309

**Commits** · `ac04e49f8`

- tests.rs L127 (`crates/lucene-search/src/exec/tests.rs#L127`) · M75579, M75580

<a id="execfirst-exec_test_random_leaves"></a>
## Exec test random leaves

Deterministic wrapping arithmetic, remainder and percentage draws produce synthetic exact and approximate postings. The helper computes eight-ID block maxima and retrieves exact scores by binary search. Two-phase leaves can add false candidates.

The bounded generator uses 600 document IDs and frequencies represented by scores in eighths. It models Java score bounds and approximation semantics with synthetic arrays.

**Compared paths** · TwoPhaseIterator.java:89–110, Scorer.java:65–79, exec/tests.rs:315–382

**Commits** · `a3e670e82`

- tests.rs L315 (`crates/lucene-search/src/exec/tests.rs#L315`) · M75581, M75582, M75583, M75584, M75585, M75586

<a id="execfirst-exec_test_fake_walk"></a>
## Exec test fake walk

The fake scorer starts at minus one and requires strictly increasing targets. Forward walking skips lower candidate IDs, uses approximation length as cost and returns the terminal sentinel at exhaustion. Matching and scoring consult exact hits and scoring a nonhit is rejected. Match cost is fixed by two-phase status.

Test double only. It does not model codecs, adaptive costs or I/O.

**Compared paths** · DocIdSetIterator.java:108–184, TwoPhaseIterator.java:72–110, exec/tests.rs:393–444

**Commits** · `a3e670e82`

- tests.rs L393 (`crates/lucene-search/src/exec/tests.rs#L393`) · M75587, M75588, M75589, M75590, M75591, M75592, M75593, M75594, M75595

<a id="execfirst-exec_test_fake_bounds"></a>
## Exec test fake bounds

Shallow movement records the target and returns the block end or terminal sentinel. The fake maximum folds precomputed block bounds across the requested interval and uses zero for an empty slice.

The block size and score domain are synthetic. This checks consumers of the bound without decoding posting impacts.

**Compared paths** · Scorer.java:65–79, exec/tests.rs:445–469

**Commits** · `a3e670e82`

- tests.rs L445 (`crates/lucene-search/src/exec/tests.rs#L445`) · M75596, M75597

<a id="execfirst-exec_test_random_tree"></a>
## Exec test random tree

The generator builds leaves, all-docs, constant, dismax and Boolean nodes with bounded children and optional minimum. The test builder selects modes, drops absent optional or prohibited children, rejects missing required children and adds top-score dismax propagation. A helper marks Boolean roots.

Finite trees use the Rust compose routine and fake leaves. The builder bypasses dictionary access and full query rewriting.

**Compared paths** · BooleanWeight.java:289–342, DisjunctionMaxScorer.java:60–80, ConstantScoreScorer.java:144–172, exec/tests.rs:488–599,1840–1842

**Commits** · `a3e670e82`, `8071ba676`

- tests.rs L488 (`crates/lucene-search/src/exec/tests.rs#L488`) · M75598, M75599, M75632

<a id="execfirst-exec_test_oracle"></a>
## Exec test oracle

The reference evaluator handles constant and match-all nodes, recursive dismax and additive Boolean scoring with filters, exclusions and minimum optional counts. It enumerates every ID and either preserves scores or assigns zero. Helpers record hits, sort by descending score then ascending ID, truncate and convert result pairs.

Rust brute-force oracle over synthetic queries. Scores accumulate in double precision before conversion. It does not establish all floating-point tie behavior.

**Compared paths** · BooleanWeight.java:289–342, DisjunctionMaxScorer.java:60–74, TopScoreDocCollector.java:94–131, exec/tests.rs:602–673

**Commits** · `a3e670e82`

- tests.rs L602 (`crates/lucene-search/src/exec/tests.rs#L602`) · M75600, M75601, M75602, M75603, M75604

<a id="execfirst-exec_test_random_modes"></a>
## Exec test random modes

The first harness compares 1500 depth-three cases across complete, unscored and top modes to exhaustive evaluation and requires over 100 smaller collected totals. The second constructs 600 scorer disjunction cases with optional filters, compares top hits and requires more than 50 two-phase legs.

Test intent only. Missing filters and empty leg lists skip cases. Small synthetic top-k and hit counts are not large index evidence.

**Compared paths** · Weight.java:252–314, MaxScoreBulkScorer.java:100–205, TopScoreDocCollector.java:94–167, exec/tests.rs:676–772

**Commits** · `a3e670e82`, `eadc7c786`

- tests.rs L676 (`crates/lucene-search/src/exec/tests.rs#L676`) · M75605, M75606

<a id="execfirst-exec_test_cache_replay"></a>
## Exec test cache replay

Repeated runs on the mixed Boolean fixture compare score bits and totals before and after caching prohibited or required phrases and term sets with live masks. A lone set varies six queue and threshold pairs, checks total relations and compares exact totals across queue sizes. Both inspect per-segment cache entry counts.

These tests compare repeated Rust runs. Query-cache policy, memory budget and entry counts are local expectations.

**Compared paths** · LRUQueryCache.java:527–583,798–845, TopScoreDocCollector.java:94–167, exec/tests.rs:781–851,986–1063

**Commits** · `2f9c6853d`, `27765482a`

- tests.rs L781 (`crates/lucene-search/src/exec/tests.rs#L781`) · M75607, M75609

<a id="execfirst-exec_test_cache_totals"></a>
## Exec test cache totals

The manifest-driven source builds required term sets, an optional term and possible exclusion, maps the exact-count threshold, then compares top IDs, score bits, total value and relation on each run. It asks for at least 20 queries and four runs plus evidence of cache admission and the required-bitset path.

Reader is reopened per case. The assertions use recorded Lucene outcomes, with no runs performed for this review.

**Compared paths** · LRUQueryCache.java:798–845, ReqOptSumScorer.java:72–154, TopScoreDocCollector.java:94–167, exec/tests.rs:865–977

**Commits** · `ccb9ae7c5`, `27765482a`

- tests.rs L865 (`crates/lucene-search/src/exec/tests.rs#L865`) · M75608

<a id="execfirst-exec_test_stream"></a>
## Exec test stream

The test builds the sorted distinct union of four prefix expansions and compares streamed constant scorers in both term orders and both blending modes with ordinary, absent, sparse and upgrade-sized bounds. Additional checks cover empty input, absent fields, missing postings, tiny bounds and advances by three.

Membership is compared against Rust postings on one fixture leaf without live filtering. Artificial maxDoc values exercise representation choices.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:170–206, MultiTermQueryConstantScoreBlendedWrapper.java:71–120, exec/tests.rs:1070–1239

**Commits** · `956084f52`

- tests.rs L1070 (`crates/lucene-search/src/exec/tests.rs#L1070`) · M75610

<a id="execfirst-exec_test_reuse"></a>
## Exec test reuse

A docs-only cursor is reused across multi-document terms in both dictionary directions and drained against a fresh cursor per term. The source requires multiple comparisons and expects the reuse API to reject a pulsed singleton if present.

Source assertions only. Position and frequency streams are outside this comparison.

**Compared paths** · TermsEnum.java:148–170, MultiTermQueryConstantScoreBlendedWrapper.java:71–86, exec/tests.rs:1246–1306

**Commits** · `07077ad8f`

- tests.rs L1246 (`crates/lucene-search/src/exec/tests.rs#L1246`) · M75611

<a id="execfirst-exec_test_tail"></a>
## Exec test tail

The helper compares tail-only first IDs to cursor next for document frequencies strictly between one and the block width. It expects no shortcut for singleton or full blocks. Callers select 256 for current data and 128 for available older versions, tallying tiny, docs-only and full-block cases.

The historical fixture loop skips missing paths and checks aggregate counts. This tests the Rust shortcut against a cursor, separately from Java codec conformance.

**Compared paths** · Lucene104PostingsReader.java:639–666,900–931, DocIdSetIterator.java:108–163, exec/tests.rs:1317–1409

**Commits** · `643c740e3`, `d3714a815`

- tests.rs L1317 (`crates/lucene-search/src/exec/tests.rs#L1317`) · M75612, M75613, M75614

<a id="execfirst-exec_test_visitor"></a>
## Exec test visitor

The fixture counts a full empty-prefix and unbounded range traversal and requests a stop on the third callback. Both sources must have more than three matches and exactly three callbacks after the stop request.

Source intent concerns early exit on one leaf only. No claim about dictionary blocks read.

**Compared paths** · TermCollectingRewrite.java:47–71, exec/tests.rs:1414–1449

**Commits** · `d3714a815`

- tests.rs L1414 (`crates/lucene-search/src/exec/tests.rs#L1414`) · M75615

<a id="execfirst-exec_test_union"></a>
## Exec test union

A local multi-term helper distinguishes unsupported input or missing doc stream from an absent field or empty expansion. The test compares prefix next and advance by 100 with a separately assembled docs-only term union, checks constant versus filter scoring and positive cost.

Single fixture leaf. Assertions sample two positions and score bounds rather than every hit.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:71–120, ConstantScoreScorer.java:144–172, exec/tests.rs:1453–1524

**Commits** · `2a4b81b4a`

- tests.rs L1453 (`crates/lucene-search/src/exec/tests.rs#L1453`) · M75616, M75617

<a id="execfirst-exec_test_contains"></a>
## Exec test contains

A custom filter delegates ID movement to DocList, assigns fixed cost and zero score and advertises membership once before returning no answer. The conjunction is expected to recover the intersection 2 and 6. A required term with another term as filter then receives a maximum finite competitive threshold.

Rust optional membership fallback is test-specific. The threshold assertion only requires a subsequent ID greater than the first.

**Compared paths** · ConjunctionDISI.java:107–132,174–206,242–264, exec/tests.rs:1529–1612

**Commits** · `6c3eb8f69`

- tests.rs L1529 (`crates/lucene-search/src/exec/tests.rs#L1529`) · M75618, M75619, M75620, M75621, M75622, M75623, M75624, M75625

<a id="execfirst-exec_test_term_threshold"></a>
## Exec test term threshold

A matrix covers plain and constant terms, three modes, top-level and nested use, before or after initial positioning, and next versus advance. The test checks equality to the constant does not prune, publishing infinity preserves current ID, and subsequent exhaustion follows mode and placement.

Source assertions measure iterator state and boundary behavior for one term. No general bound on work skipped.

**Compared paths** · ConstantScoreScorer.java:144–172, TermScorer.java:117–131, exec/tests.rs:1617–1682

**Commits** · `e4538b228`

- tests.rs L1617 (`crates/lucene-search/src/exec/tests.rs#L1617`) · M75626

<a id="execfirst-exec_test_phrase_norm"></a>
## Exec test phrase norm

An exact two-term phrase is built in complete mode with no supplied norms or reader. The test expects nonempty hits with finite positive scores. Java also has a fallback norm when a reader is missing norms.

The assertions do not compare exact BM25 values or prove that the underlying fixture omits norms.

**Compared paths** · PhraseScorer.java:84–95, exec/tests.rs:1687–1722

**Commits** · `94663b11d`

- tests.rs L1687 (`crates/lucene-search/src/exec/tests.rs#L1687`) · M75627

<a id="execfirst-exec_test_ranges"></a>
## Exec test ranges

A missing segment bound plus unknown query bound must error and a known three-document bound must work. A recording collector expands half-open ranges. The source expects one 5000-ID run for complete and no-score modes, scalar handling for short or deletion-masked runs, and earliest-ID ties for top three.

Range callback shape and explicit query maxDoc are Rust-specific. The fixture compares expansion and membership only at selected lengths.

**Compared paths** · MatchAllDocsQuery.java:47–48, DocIdSetIterator.java:36–98, LeafCollector.java:85–105, exec/tests.rs:1727–1838

**Commits** · `eadc7c786`, `482574045`

- tests.rs L1727 (`crates/lucene-search/src/exec/tests.rs#L1727`) · M75628, M75629, M75630, M75631

<a id="execfirst-exec_test_live"></a>
## Exec test live

The complete scorer is compared to exhaustive results with every third ID removed across 200 seeded depth-two trees. Java checks acceptDocs before collecting from scalar or two-phase iterators.

A deterministic deletion pattern exercises collection rather than reopening or cache invalidation.

**Compared paths** · Weight.java:294–314, exec/tests.rs:1845–1873

**Commits** · `a3e670e82`

- tests.rs L1845 (`crates/lucene-search/src/exec/tests.rs#L1845`) · M75633

<a id="execfirst-exec_test_prior_threshold"></a>
## Exec test prior threshold

A top-two collector is seeded with three score-five hits, then a constant score-one segment is evaluated. The expected count stays three, checking that an inherited threshold suppresses additional collections.

The count assertion observes collection. It does not directly count candidates inspected.

**Compared paths** · TopScoreDocCollector.java:133–167, ConstantScoreScorer.java:144–151, exec/tests.rs:1878–1896

**Commits** · `a3e670e82`

- tests.rs L1878 (`crates/lucene-search/src/exec/tests.rs#L1878`) · M75634

<a id="execfirst-exec_test_iterators"></a>
## Exec test iterators

A three-element scored DocList checks initial ID, cost, maximum, next, target skip, terminal behavior and an unscored fallback. A three-document AllDocs case checks the range, exhaustion, zero score and zero ceiling.

Explicit Rust behavior on another next call after exhaustion exceeds the normal Java iteration contract.

**Compared paths** · DocIdSetIterator.java:36–98,108–184, Scorer.java:65–79, exec/tests.rs:1899–1924

**Commits** · `a3e670e82`

- tests.rs L1899 (`crates/lucene-search/src/exec/tests.rs#L1899`) · M75635, M75636

<a id="execfirst-exec_test_wand_scale"></a>
## Exec test wand scale

Selected scaling factors check ordinary exponents and the offsets used for zero and infinity. Maximum conversion cases check exact powers, upward rounding and saturation at the 24-bit limit.

Fixed numeric examples only. This source does not exercise the entire WAND traversal.

**Compared paths** · WANDScorer.java:69–105, exec/tests.rs:1927–1939

**Commits** · `a3e670e82`

- tests.rs L1927 (`crates/lucene-search/src/exec/tests.rs#L1927`) · M75637

<a id="execfirst-exec_test_fixture_parser"></a>
## Exec test fixture parser

A fixture directory helper and recursive token parser build terms, ranges, prefixes, wildcard or regex clauses, sets, phrases with optional slop, boosts, constant wrappers, dismax and nested Boolean clauses. Occurrence markers and the optional minimum feed the Boolean builder. A bare root is wrapped as required.

Local test grammar assumes well-formed fixtures. The Java comparison concerns query structure rather than user query syntax.

**Compared paths** · BooleanQuery.java:56–90, BooleanWeight.java:289–342, exec/tests.rs:1952–1958,2295–2404

**Commits** · `a3e670e82`, `94663b11d`, `2a4b81b4a`, `6c3eb8f69`

- tests.rs L1952 (`crates/lucene-search/src/exec/tests.rs#L1952`) · M75638, M75644, M75645

<a id="execfirst-exec_test_exclusions"></a>
## Exec test exclusions

Seven repeated dense prohibited-term runs compare cached and uncached resume IDs, cost, score bits and totals across thresholds and live masks. The source expects a transition to cached exclusion bits. Two sparse variants repeat construction and expect no term-mask admission.

Cache admission and named bulk kinds are Rust-specific expectations. The sparse checks inspect construction and cache state only.

**Compared paths** · ReqExclScorer.java:58–121, ReqOptSumScorer.java:72–154, exec/tests.rs:1961–2010,2191–2214

**Commits** · `f9296f058`

- tests.rs L1961 (`crates/lucene-search/src/exec/tests.rs#L1961`) · M75639, M75642

<a id="execfirst-exec_test_req_opt"></a>
## Exec test req opt

Six required-plus-optional shapes vary term exclusions and range filters. Available specialized bulks are compared to the scorer tree over successive windows at three thresholds. Assertions cover resume IDs, cost, ordered score bits, total hits and the set of selected bulk kinds.

The comparison is between Rust implementations and skips cases without an own bulk scorer.

**Compared paths** · ReqExclScorer.java:74–91, ReqOptSumScorer.java:72–154, Weight.java:252–314, exec/tests.rs:2016–2110

**Commits** · `0bd17818a`

- tests.rs L2016 (`crates/lucene-search/src/exec/tests.rs#L2016`) · M75640

<a id="execfirst-exec_test_combined"></a>
## Exec test combined

The source compares a combined-field window to an explicit live-doc walk with the current competitive minimum checked before collection. It compares top score bits and totals for three terms and thresholds and asks for at least one reduced count relative to cost.

All fields name body, including a repeated name with two weights. This does not exercise distinct fields or different norm policies.

**Compared paths** · CombinedFieldQuery.java:395–403,455–471, BatchScoreBulkScorer.java:37–60, exec/tests.rs:2118–2188

**Commits** · `0bd17818a`

- tests.rs L2118 (`crates/lucene-search/src/exec/tests.rs#L2118`) · M75641

<a id="execfirst-exec_test_filtered_term"></a>
## Exec test filtered term

Three term and point-filter combinations including a negative-zero boost compare specialized construction with batches disabled during reference construction. The harness compares repeated window resumes, cost, ordered score bits and totals across thresholds and asks for both relative cost orderings.

The fixture uses the first leaf with deletions. The lead flag compares costs, not actual cursor movement counts.

**Compared paths** · ConjunctionDISI.java:107–132,242–264, TopScoreDocCollector.java:94–167, exec/tests.rs:2217–2291

**Commits** · `caf0113ff`

- tests.rs L2217 (`crates/lucene-search/src/exec/tests.rs#L2217`) · M75643

