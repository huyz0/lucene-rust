# Query visitors, similarity models and fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qmodels-qmodels_replay_fixture"></a>
## Qmodels replay fixture

The replay fixture visitor accepts f, records decoded terms or a leaf marker and optionally discards prohibited children. The event stream uses field guards, unguarded callbacks and a nested clause.

Only these fixture methods are credited. Test source read only.

**Compared paths** · query_visitor/tests.rs:10–29 ↔ QueryVisitor.java:39–84

**Commits** · `2170028a2`, `cf85e49ba`

- tests.rs L10 (`crates/lucene-search/src/query_visitor/tests.rs#L10`) · M79412, M79413, M79414, M79415

<a id="qmodels-qmodels_span_fixture"></a>
## Qmodels span fixture

Check acceptance on f, term and matcher callbacks against quick, leaf events for a join term set and delegation through payload score and check queries. Includes range, prefix and generic automaton cases.

Fixture expectations only. No execution or generalization to other wrappers.

**Compared paths** · query_visitor/tests.rs:68–170 ↔ SpanMultiTermQueryWrapper.java:125–129, SpanPayloadCheckQuery.java:130–134, PayloadScoreQuery.java:100–102

**Commits** · `2e0ed42ae`, `b9f8ad9a0`, `cf85e49ba`

- tests.rs L68 (`crates/lucene-search/src/query_visitor/tests.rs#L68`) · M79416, M79417, M79418, M79419, M79420

<a id="qmodels-qmodels_point_fixture"></a>
## Qmodels point fixture

Collect leaf labels for a chosen field. Check index branch before values branch, suppression on body and independent numeric range filtering.

Intent only, no index access.

**Compared paths** · query_visitor/tests.rs:173–219 ↔ IndexOrDocValuesQuery.java:141–145, PointRangeQuery.java:119–123, SortedNumericDocValuesRangeQuery.java:69–73

**Commits** · `30e11744e`, `cf85e49ba`

- tests.rs L173 (`crates/lucene-search/src/query_visitor/tests.rs#L173`) · M79421, M79422, M79423

<a id="qmodels-qmodels_phrase_prefix_fixture"></a>
## Qmodels phrase prefix fixture

Expect exact terms from completed slots, no leaf signal and no callbacks on another field. Constructor checks target empty shapes.

Only unexpanded prefix behavior is asserted. No tests run.

**Compared paths** · query_visitor/tests.rs:222–271 ↔ MultiPhraseQuery.java:197–206, prefix wrapper is an extension

**Commits** · `830b4e421`, `cf85e49ba`

- tests.rs L222 (`crates/lucene-search/src/query_visitor/tests.rs#L222`) · M79424, M79425, M79426, M79427

<a id="qmodels-qmodels_phrase_prefix_rewrite"></a>
## Qmodels phrase prefix rewrite

Fixture checks successful completions with positions and slop, multi-prefix boundary behavior and no-completion rewrites both alone and after an exact prefix slot.

Handwritten term dictionary. Test intent only.

**Compared paths** · query_visitor/tests.rs:274–327 ↔ MultiPhraseQuery.java:124–159,181–195, prefix expansion is an extension

**Commits** · `830b4e421`, `cf85e49ba`

- tests.rs L274 (`crates/lucene-search/src/query_visitor/tests.rs#L274`) · M79428

<a id="qmodels-qmodels_empty_fixture"></a>
## Qmodels empty fixture

Expect positive terms only from default collection. Exercise explicit empty visitor acceptance, direct leaf and required child behavior.

Test source only.

**Compared paths** · query_visitor/tests.rs:330–350 ↔ QueryVisitor.java:80–108, BooleanQuery.java:660–676

**Commits** · `01ac19e45`, `cf85e49ba`

- tests.rs L330 (`crates/lucene-search/src/query_visitor/tests.rs#L330`) · M79429

<a id="qmodels-qmodels_automata_fixture"></a>
## Qmodels automata fixture

Check literal escaped wildcard and trailing escape, universal empty prefix, non-deterministic alternatives on three probes, rejected fields and empty language.

Fixture distinguishes matcher and term callbacks. Test source only.

**Compared paths** · query_visitor/tests.rs:353–419 ↔ WildcardQuery.java:84–113, PrefixQuery.java:41–57, CompiledAutomaton.java:365–381

**Commits** · `a2d493b08`, `cf85e49ba`

- tests.rs L353 (`crates/lucene-search/src/query_visitor/tests.rs#L353`) · M79430, M79431, M79432, M79433, M79434

<a id="qmodels-qmodels_owned_fixture"></a>
## Qmodels owned fixture

Retain matchers from prefix, regex, fuzzy and set visits, checking original and re-owned acceptance on a few values. Expect no owned copy for the selected NFA or closure.

Rust ownership checks, not an exhaustive language comparison. No tests run.

**Compared paths** · query_visitor/tests.rs:424–472 ↔ QueryVisitor.java:49–52, CompiledAutomaton.java:365–381

**Commits** · `17879c70d`, `cf85e49ba`

- tests.rs L424 (`crates/lucene-search/src/query_visitor/tests.rs#L424`) · M79435, M79436, M79437, M79438

<a id="qmodels-qmodels_term_matcher"></a>
## Qmodels term matcher

Construct an owned field and bytes. A byte predicate is the match interface with optional conversion to a retained matcher. A closure implements the borrowed variant. Java exposes an automaton supplier.

Copy expense depends on the input representation. Retention is optional for Rust implementations.

**Compared paths** · query_visitor.rs:47–65,156–158 ↔ Term.java:52–75, QueryVisitor.java:39–52

**Commits** · `01ac19e45`, `17879c70d`

- query_visitor.rs L47 (`crates/lucene-search/src/query_visitor.rs#L47`) · M79439, M79440, M79441, M79455

<a id="qmodels-qmodels_run_matcher"></a>
## Qmodels run matcher

Universal matcher always accepts. Normal matcher runs the available byte engine. Retention clones a deterministic runner only when the NFA runner is absent. Re-owning a retained runner clones it again.

Running scales with bytes and automaton representation. Retention can involve runner-size copying.

**Compared paths** · query_visitor.rs:72–105 ↔ CompiledAutomaton.java:365–381

**Commits** · `17879c70d`, `360f4e3ba`

- query_visitor.rs L72 (`crates/lucene-search/src/query_visitor.rs#L72`) · M79442, M79443, M79444, M79445, M79446, M79447

<a id="qmodels-qmodels_fuzzy_matcher"></a>
## Qmodels fuzzy matcher

Build a matcher from term, maximum edits, exact prefix and transposition setting. Borrow for direct use or convert to owned state behind an Arc for subsequent cheap sharing. Java supplies its automaton.

Tests of the matcher do not imply competitive expansion selection or reader-wide scoring.

**Compared paths** · query_visitor.rs:112–140 ↔ FuzzyQuery.java:197–208

**Commits** · `17879c70d`

- query_visitor.rs L112 (`crates/lucene-search/src/query_visitor.rs#L112`) · M79448, M79449, M79450, M79451, M79452

<a id="qmodels-qmodels_set_matcher"></a>
## Qmodels set matcher

Use ordered byte-key lookup and deep clone the set for an owned matcher. Java can supply a byte runner from a binary string union.

Logarithmic key comparisons per lookup, linear key payload per owned copy.

**Compared paths** · query_visitor.rs:147–152 ↔ TermInSetQuery.java:171–193

**Commits** · `17879c70d`

- query_visitor.rs L147 (`crates/lucene-search/src/query_visitor.rs#L147`) · M79453, M79454

<a id="qmodels-qmodels_visitor_defaults"></a>
## Qmodels visitor defaults

Default traversal accepts fields, ignores terms and leaves, maps matchers to leaves and suppresses prohibited children. Empty visitor rejects fields. Rust additionally permits consuming a whole subtree before normal dispatch.

Constant default hook cost. Custom hooks can alter traversal.

**Compared paths** · query_visitor.rs:175–209 ↔ QueryVisitor.java:39–84,102–108

**Commits** · `01ac19e45`, `774c47c43`

- query_visitor.rs L175 (`crates/lucene-search/src/query_visitor.rs#L175`) · M79456, M79457, M79458, M79459, M79460, M79461, M79462

<a id="qmodels-qmodels_collect"></a>
## Qmodels collect

Create a collector, visit once and return a BTreeSet of cloned exact terms. Java appends supplied term references to the caller's set.

Storage follows distinct fields and bytes. Traversing matcher clauses remains a separate cost.

**Compared paths** · query_visitor.rs:220–222,733–737 ↔ QueryVisitor.java:92–99

**Commits** · `01ac19e45`

- query_visitor.rs L220 (`crates/lucene-search/src/query_visitor.rs#L220`) · M79463, M79478

<a id="qmodels-qmodels_replay"></a>
## Qmodels replay

Check guards before term or leaf events, recurse into subrecords with occurrence-specific visitors and process embedded nodes through ordinary dispatch. Same, empty and owned subvisitors have distinct bindings.

Work follows traversed events and embedded queries. Stack grows with nesting depth.

**Compared paths** · query_visitor.rs:226–274 ↔ QueryVisitor.java:39–84, recorded replay is a Rust adapter

**Commits** · `01ac19e45`, `30e11744e`, `2170028a2`

- query_visitor.rs L226 (`crates/lucene-search/src/query_visitor.rs#L226`) · M79464, M79465, M79466

<a id="qmodels-qmodels_compiled"></a>
## Qmodels compiled

If compilation was unavailable report a leaf. Otherwise check field acceptance and distinguish no callbacks, one exact term, universal matcher or ordinary runnable.

Single-term copying depends on term size. Compiled classification does not describe the enumeration cost.

**Compared paths** · query_visitor.rs:278–289,335–353 ↔ AutomatonQuery.java:150–153, CompiledAutomaton.java:365–381

**Commits** · `01ac19e45`, `a2d493b08`, `17879c70d`

- query_visitor.rs L278 (`crates/lucene-search/src/query_visitor.rs#L278`) · M79467, M79469

<a id="qmodels-qmodels_sources"></a>
## Qmodels sources

On accepted fields compile prefix, wildcard, default regex, binary interval or explicit automaton representations and use common dispatch. The join term set reports a leaf. Java visits its compiled query.

Costs depend on automaton complexity and determinization. Check configured syntax independently from defaults.

**Compared paths** · query_visitor.rs:295–328 ↔ PrefixQuery.java:41–57, WildcardQuery.java:84–113, RegexpQuery.java:168–185, AutomatonQuery.java:150–153

**Commits** · `b9f8ad9a0`

- query_visitor.rs L295 (`crates/lucene-search/src/query_visitor.rs#L295`) · M79468

<a id="qmodels-qmodels_prefix"></a>
## Qmodels prefix

Build one deterministic state per prefix byte after the initial state, then accept and loop on the full byte range.

Linear construction in prefix bytes, including the empty-prefix accepting state.

**Compared paths** · query_visitor.rs:356–368 ↔ PrefixQuery.java:41–57

**Commits** · `01ac19e45`

- query_visitor.rs L356 (`crates/lucene-search/src/query_visitor.rs#L356`) · M79470

<a id="qmodels-qmodels_wildcard"></a>
## Qmodels wildcard

Read Unicode characters, map star and question mark to any string and any character, consume escapes or retain a terminal escape, concatenate and determinize. Rust exposes default, checked and explicit work-limit adapters.

Linear tokenization before automaton processing. Rust input undergoes lossy UTF-8 conversion.

**Compared paths** · query_visitor.rs:372–409 ↔ WildcardQuery.java:84–113

**Commits** · `01ac19e45`, `d9ebb7885`, `2ce56b67f`, `4c5e67d72`

- query_visitor.rs L372 (`crates/lucene-search/src/query_visitor.rs#L372`) · M79471, M79472, M79473

<a id="qmodels-qmodels_visit_dispatch"></a>
## Qmodels visit dispatch

Honor subtree consumption before variant dispatch. Group phrase slots, Boolean occurrences, dismax, score wrappers, document and range leaves, both index and values children and matcher sources separately. Extended variants use selected handlers and a leaf fallback. Completed phrase-prefix slots omit the final prefix.

Time follows visited nodes plus term copies and matcher preparation. Visitor policy, wrapper type and rewrite stage determine the emitted events.

**Compared paths** · query_visitor.rs:412–602 ↔ BooleanQuery.java:660–676, PhraseQuery.java:321–327, MultiPhraseQuery.java:197–206, SynonymQuery.java:173–180, IntervalQuery.java:128–132, IndexOrDocValuesQuery.java:141–145

**Commits** · `01ac19e45`, `2e0ed42ae`, `b9f8ad9a0`, `30e11744e`, `830b4e421`, `2170028a2`, `774c47c43`

- query_visitor.rs L412 (`crates/lucene-search/src/query_visitor.rs#L412`) · M79474

<a id="qmodels-qmodels_compact_span"></a>
## Qmodels compact span

Resolve the first available branch field via the first child, guard the field, consume terms and descend through required near or optional OR children using a cloned child as callback parent.

Nested cost includes cloning child payloads and resolving fields. An empty composite has no derived field.

**Compared paths** · query_visitor.rs:605–641 ↔ SpanTermQuery.java:98–102, SpanNearQuery.java:278–286, SpanOrQuery.java:85–93

**Commits** · `01ac19e45`

- query_visitor.rs L605 (`crates/lucene-search/src/query_visitor.rs#L605`) · M79475, M79476

<a id="qmodels-qmodels_extended_span"></a>
## Qmodels extended span

Dispatch span terms, positional wrappers, near and OR groups, exclusion and containment, field masking, multi-term and payload wrappers and synthetic leaves. Rust adapts each child to a clause via a cloned node. Masking directly visits the enclosed node.

Visitor acceptance and occurrence policy matter at each level. Copy volume depends on sizes of descendant trees.

**Compared paths** · query_visitor.rs:646–730 ↔ SpanPositionCheckQuery.java:131–135, SpanNotQuery.java:236–241, SpanContainQuery.java:128–134, FieldMaskingSpanQuery.java:105–109, SpanMultiTermQueryWrapper.java:125–129, PayloadScoreQuery.java:100–102

**Commits** · `2e0ed42ae`, `b9f8ad9a0`, `3d126e452`

- query_visitor.rs L646 (`crates/lucene-search/src/query_visitor.rs#L646`) · M79477

<a id="qmodels-qmodels_tfl_fixture"></a>
## Qmodels tfl fixture

Fixture helpers encode a signed one-byte norm, attach exact term bytes, supply four-document collection counts and make a long-valued frequency explanation.

Only preparation for test cases is credited.

**Compared paths** · similarities/stable_tfl/tests.rs:4–18 ↔ Similarity.java:153–162, StableTflSimilarity.java:147–167,231–242

**Commits** · `847767c22`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/similarities/stable_tfl/tests.rs#L4`) · M80920, M80921, M80922, M80923

<a id="qmodels-qmodels_tfl_config_tests"></a>
## Qmodels tfl config tests

Check rejection of nonfinite and negative parameters, legal zero, getters, defaults, sharing and rendered class name with parameters.

Source assertions only.

**Compared paths** · similarities/stable_tfl/tests.rs:21–59 ↔ StableTflSimilarity.java:96–118,303–319

**Commits** · `847767c22`, `cf85e49ba`

- tests.rs L21 (`crates/lucene-search/src/similarities/stable_tfl/tests.rs#L21`) · M80924, M80925, M80926, M80927

<a id="qmodels-qmodels_tfl_trace_tests"></a>
## Qmodels tfl trace tests

Expect a specific score and explanation for one long term and a summed rarity label with score agreement on two terms.

Selected examples only. No tests run.

**Compared paths** · similarities/stable_tfl/tests.rs:64–110 ↔ StableTflSimilarity.java:231–294

**Commits** · `847767c22`, `cf85e49ba`

- tests.rs L64 (`crates/lucene-search/src/similarities/stable_tfl/tests.rs#L64`) · M80928, M80929

<a id="qmodels-qmodels_tfl_inputs_tests"></a>
## Qmodels tfl inputs tests

Check length-five fallback for invalid headers, truncation or absent bytes, Unicode character counting, independence from corpus statistics and approximate additivity across terms.

Source intent only. Examples cover selected malformed input patterns.

**Compared paths** · similarities/stable_tfl/tests.rs:115–183 ↔ StableTflSimilarity.java:125–167,195–203, UnicodeUtil.java:430–465

**Commits** · `847767c22`, `cf85e49ba`

- tests.rs L115 (`crates/lucene-search/src/similarities/stable_tfl/tests.rs#L115`) · M80930, M80931, M80932

<a id="qmodels-qmodels_tfl_grid"></a>
## Qmodels tfl grid

Fixture hashes 6,656 combinations of parameters, terms, boosts, sampled norms and frequencies against a reference, checks a rendered multi-term explanation and compares bulk and scalar results.

Read expected values and iteration bounds only. No runtime reproduction.

**Compared paths** · similarities/stable_tfl/tests.rs:190–263 ↔ StableTflSimilarity.java:147–167,195–294

**Commits** · `847767c22`, `cf85e49ba`

- tests.rs L190 (`crates/lucene-search/src/similarities/stable_tfl/tests.rs#L190`) · M80933, M80934

<a id="qmodels-qmodels_tfl_parameters"></a>
## Qmodels tfl parameters

Check finite nonnegative k1 and c, default to 1.2 and 0.917, expose getters and render Java-style floats. Rust shares the small configuration through an Arc.

Constant state. A zero parameter is permitted.

**Compared paths** · similarities/stable_tfl.rs:55–79,92–109,146–148,181–183 ↔ StableTflSimilarity.java:59–71,96–118,303–319

**Commits** · `847767c22`

- stable_tfl.rs L55 (`crates/lucene-search/src/similarities/stable_tfl.rs#L55`) · M80935, M80936, M80937, M80939, M80940, M80944, M80946

<a id="qmodels-qmodels_tfl_length"></a>
## Qmodels tfl length

Count code points by header widths one through four, detect invalid headers and overrun and use five on failure. Rust uses that fallback for absent term bytes as well.

Linear scan with skipped continuation bytes. Neither routine performs full UTF-8 validation.

**Compared paths** · similarities/stable_tfl.rs:84–87,113–129 ↔ StableTflSimilarity.java:136–143, UnicodeUtil.java:430–465

**Commits** · `847767c22`

- stable_tfl.rs L84 (`crates/lucene-search/src/similarities/stable_tfl.rs#L84`) · M80938, M80941

<a id="qmodels-qmodels_tfl_weight"></a>
## Qmodels tfl weight

Compute appearance probability from document and term lengths via exponential decay, add smoothed log rarity into each of 256 float slots and scale the completed table by boost. Retain term lengths for explanation.

Per construction O(term bytes + 256 × terms) and O(256 + terms) storage. Reuse depends on scorer lifetime.

**Compared paths** · similarities/stable_tfl.rs:133–141,152–179 ↔ StableTflSimilarity.java:125–167

**Commits** · `847767c22`

- stable_tfl.rs L133 (`crates/lucene-search/src/similarities/stable_tfl.rs#L133`) · M80942, M80943, M80945

<a id="qmodels-qmodels_tfl_score"></a>
## Qmodels tfl score

Select cached weight by low norm byte and subtract weight divided by one plus frequency over k1. Java bulk scoring gathers weights separately, Rust inherits scalar iteration.

Constant scalar arithmetic. No throughput inference from the staging difference.

**Compared paths** · similarities/stable_tfl.rs:244–247 ↔ StableTflSimilarity.java:195–226

**Commits** · `847767c22`

- stable_tfl.rs L244 (`crates/lucene-search/src/similarities/stable_tfl.rs#L244`) · M80949

<a id="qmodels-qmodels_tfl_trace"></a>
## Qmodels tfl trace

Reconstruct probability and rarity details from norm and retained term lengths. Sum multiple float rarities in double for display while the total uses cached weight and the ordinary saturation formula.

O(terms) explanation work and nodes. Intermediate displayed values have mixed precision.

**Compared paths** · similarities/stable_tfl.rs:199–238,249–270 ↔ StableTflSimilarity.java:231–294

**Commits** · `847767c22`

- stable_tfl.rs L199 (`crates/lucene-search/src/similarities/stable_tfl.rs#L199`) · M80947, M80948, M80950

<a id="qmodels-qmodels_echo_tests"></a>
## Qmodels echo tests

Identity statistics fixture echoes inputs, including absent fields. Checks that configuring a source changes default BM25 optimization eligibility.

Rust routing policy tested in source only.

**Compared paths** · similarities/tests.rs:8–33,312–320 ↔ IndexSearcher.java:1142–1173, BM25Similarity.java:97–109

**Commits** · `ad8a0d572`, `cf85e49ba`, `8d85cb797`

- tests.rs L8 (`crates/lucene-search/src/similarities/tests.rs#L8`) · M80951, M80952, M80953, M80964

<a id="qmodels-qmodels_stats_fixture"></a>
## Qmodels stats fixture

Build synthetic collection and term counts satisfying the positive ordered-count checks.

Fixed fixture without attached term bytes. No tests run.

**Compared paths** · similarities/tests.rs:35–41 ↔ CollectionStatistics.java:80–112, TermStatistics.java:73–88

**Commits** · `cf85e49ba`

- tests.rs L35 (`crates/lucene-search/src/similarities/tests.rs#L35`) · M80954, M80955

<a id="qmodels-qmodels_composite_tests"></a>
## Qmodels composite tests

Check score and explanation totals over mixed scorers and multiple DFI terms. Compare the legacy wrapper with boost scaled by one plus k1.

Selected inputs and labels only. Legacy adapter is outside Java core.

**Compared paths** · similarities/tests.rs:47–91 ↔ MultiSimilarity.java:47–78, SimilarityBase.java:55–66, BM25Similarity.java:173–185

**Commits** · `7a5854b32`, `cf85e49ba`

- tests.rs L47 (`crates/lucene-search/src/similarities/tests.rs#L47`) · M80956, M80957

<a id="qmodels-qmodels_config_tests"></a>
## Qmodels config tests

Check simple class names for configured families and selected invalid statistic and model parameters, including empty MultiSimilarity.

Source intent only. Java MultiSimilarity construction does not itself reject an empty array.

**Compared paths** · similarities/tests.rs:96–189 ↔ Similarity.java:93–125, CollectionStatistics.java:80–112, NormalizationZ.java:40–45, LMJelinekMercerSimilarity.java:50–64

**Commits** · `cf85e49ba`

- tests.rs L96 (`crates/lucene-search/src/similarities/tests.rs#L96`) · M80958, M80959

<a id="qmodels-qmodels_dispatch_tests"></a>
## Qmodels dispatch tests

Check default and overridden field scoring, overlap-dependent norms, BM25 eligibility, DFI bulk versus scalar output and Java-like maximum for NaN and signed zeros.

Test expectations for selected fields and inputs. No tests run.

**Compared paths** · similarities/tests.rs:194–250 ↔ PerFieldSimilarityWrapper.java:37–48, Similarity.java:153–162,256–268, BM25Similarity.java:97–99

**Commits** · `cf85e49ba`

- tests.rs L194 (`crates/lucene-search/src/similarities/tests.rs#L194`) · M80960, M80961

<a id="qmodels-qmodels_spl_tests"></a>
## Qmodels spl tests

Probe near-unit lambda and varied normalized frequencies. Expect nonnegative current scores, explicitly compare previous unclamped and current behavior, preserve NaN and exercise negative rounding.

Grid in test source only. Compatibility mode depends on host version.

**Compared paths** · similarities/tests.rs:255–309 ↔ DistributionSPL.java:37–62

**Commits** · `8f84e60f4`, `765f4159c`

- tests.rs L255 (`crates/lucene-search/src/similarities/tests.rs#L255`) · M80962, M80963

<a id="qmodels-qmodels_statistics"></a>
## Qmodels statistics

Enforce positive counts ordered by collection and term invariants. Rust passes field separately and allows omitted term bytes, or copies bytes into an Arc. Java requires field or term in its records.

Constant validation plus optional linear term copy. Constructor checks do not validate consistency between separate records.

**Compared paths** · similarities.rs:61–129 ↔ CollectionStatistics.java:69–112, TermStatistics.java:65–88

**Commits** · `e732cd178`, `847767c22`

- similarities.rs L61 (`crates/lucene-search/src/similarities.rs#L61`) · M80965, M80966, M80967

<a id="qmodels-qmodels_scorer_trait"></a>
## Qmodels scorer trait

Scalar scoring is the core contract. The default bulk implementation zips frequency and norm slices into cleared output. Default explanation wraps the computed score and frequency. BM25 parts are optional.

O(batch) default work. Rust consumes only paired elements, Java uses an explicit size.

**Compared paths** · similarities.rs:137–163 ↔ Similarity.java:184–268

**Commits** · `e732cd178`, `e9bee5e6a`, `bd10e7071`

- similarities.rs L137 (`crates/lucene-search/src/similarities.rs#L137`) · M80968, M80969, M80970, M80971

<a id="qmodels-qmodels_sim_trait"></a>
## Qmodels sim trait

Scorer construction takes field, boost and statistics. Defaults provide no external statistics source, default-model shortcut, typed view or shared handle. A simple name supplies an explanation label.

Hooks are Rust dispatch and lifetime adaptations. Custom similarity behavior depends on overrides.

**Compared paths** · similarities.rs:176–222 ↔ Similarity.java:93–177, PerFieldSimilarityWrapper.java:37–48

**Commits** · `e732cd178`, `ad8a0d572`, `951494268`, `795bdfd5d`, `81a2a4bbb`

- similarities.rs L176 (`crates/lucene-search/src/similarities.rs#L176`) · M80972, M80973, M80974, M80975, M80976, M80977, M80978

<a id="qmodels-qmodels_failure_trait"></a>
## Qmodels failure trait

Default score-error retrieval and failure ordering report no pending error. Implementations can expose delayed failures despite a float-returning scoring interface.

Default cost is constant. Scripted error handling requires the surrounding lookup and scorer overrides.

**Compared paths** · similarities.rs:228–236 ↔ Similarity.java:176–210, no matching deferred error API

**Commits** · `7addd2d04`, `5201a8093`

- similarities.rs L228 (`crates/lucene-search/src/similarities.rs#L228`) · M80979, M80980

<a id="qmodels-qmodels_tf_contract"></a>
## Qmodels tf contract

Expose term-frequency, inverse document-frequency and one-byte norm table interfaces for dynamic use. Java declares scalar length normalization and builds the table internally.

Signatures only. Table has 256 entries.

**Compared paths** · similarities.rs:243–249 ↔ TFIDFSimilarity.java:349–424,436–448

**Commits** · `951494268`, `795bdfd5d`

- similarities.rs L243 (`crates/lucene-search/src/similarities.rs#L243`) · M80981, M80982, M80983

<a id="qmodels-qmodels_math"></a>
## Qmodels math

Decode all norm bytes to floats, divide natural log by log two and reproduce NaN propagation and positive zero tie-breaking for maximum. Java uses a static length table.

Fixed-size decode and constant scalar work. No bit-level runtime comparison.

**Compared paths** · similarities.rs:254–277 ↔ SimilarityBase.java:153–166, DistributionSPL.java:60–62

**Commits** · `e732cd178`

- similarities.rs L254 (`crates/lucene-search/src/similarities.rs#L254`) · M80984, M80985, M80986

<a id="qmodels-qmodels_bm_config"></a>
## Qmodels bm config

Check finite nonnegative k1 and b within zero through one, default 1.2 and 0.75 with overlap discount. Expose parameters, overlap setting, identity, typed and shared views. Default eligibility compares the whole configuration.

Constant configuration work. Nondefault parameters affect routing.

**Compared paths** · similarities.rs:292–325,387–395,419–429 ↔ BM25Similarity.java:46–99,318–329, Similarity.java:105–125

**Commits** · `e732cd178`, `81a2a4bbb`, `795bdfd5d`

- similarities.rs L292 (`crates/lucene-search/src/similarities.rs#L292`) · M80987, M80988, M80989, M80990, M80996, M80997, M80999, M81000, M81001

<a id="qmodels-qmodels_bm_weight"></a>
## Qmodels bm weight

Use a direct single IDF or sum float IDFs in double, compute average length and cache 256 inverse denominators. Rust retains term statistics for later explanations. Java constructs IDF explanation eagerly.

O(terms + 256) preparation. Stored statistics include shared references to term bytes.

**Compared paths** · similarities.rs:379–384,397–417 ↔ BM25Similarity.java:107–117,161–185

**Commits** · `e732cd178`, `bd10e7071`, `4c5e67d72`

- similarities.rs L379 (`crates/lucene-search/src/similarities.rs#L379`) · M80995, M80998

<a id="qmodels-qmodels_bm_score"></a>
## Qmodels bm score

Read norm inverse by low byte and subtract the saturated fraction from weight. Expose weight and table for optimized consumers. Recreate IDF details and reuse score when explaining.

Constant scalar scoring and O(terms) IDF reconstruction. Java also provides a staged bulk implementation.

**Compared paths** · similarities.rs:345–374 ↔ BM25Similarity.java:221–304

**Commits** · `e732cd178`, `e9bee5e6a`, `bd10e7071`

- similarities.rs L345 (`crates/lucene-search/src/similarities.rs#L345`) · M80992, M80993, M80994

<a id="qmodels-qmodels_legacy"></a>
## Qmodels legacy

Reuse BM25 parameter checks and norms. Multiply query boost by one plus k1 before scorer construction and retain an independent legacy label and sharing method.

Same scoring complexity as BM25. No LegacyBM25Similarity counterpart in pinned Java core.

**Compared paths** · similarities.rs:442–473 ↔ BM25Similarity.java:46–56,173–185, OpenSearch extension

**Commits** · `7a5854b32`

- similarities.rs L442 (`crates/lucene-search/src/similarities.rs#L442`) · M81002, M81003, M81004, M81005, M81006

<a id="qmodels-qmodels_classic_config"></a>
## Qmodels classic config

Define overlap setting, square-root term frequency, smoothed log IDF and inverse square-root length. Trait methods forward these primitives and the norm table. Expose typed and shared instances.

Constant scalar formulas. Normalization assumes valid field lengths.

**Compared paths** · similarities.rs:488–513,564–572,590–596,614–622 ↔ ClassicSimilarity.java:30–75, TFIDFSimilarity.java:325–349,415–424

**Commits** · `e732cd178`, `81a2a4bbb`, `951494268`, `795bdfd5d`

- similarities.rs L488 (`crates/lucene-search/src/similarities.rs#L488`) · M81007, M81008, M81009, M81010, M81011, M81016, M81017, M81019, M81020, M81022, M81023, M81024

<a id="qmodels-qmodels_classic_weight"></a>
## Qmodels classic weight

Scale summed IDF by boost, decode norms one through 255 and make zero the reciprocal of the final entry. Multiply term frequency weight, query weight and the selected norm in order.

O(terms + 256) setup, constant scalar scoring. Norm lookup uses only the low byte.

**Compared paths** · similarities.rs:524–527,574–588,603–610 ↔ TFIDFSimilarity.java:392–400,427–475

**Commits** · `e732cd178`, `fc18e364b`, `bd10e7071`

- similarities.rs L524 (`crates/lucene-search/src/similarities.rs#L524`) · M81012, M81018, M81021

<a id="qmodels-qmodels_classic_trace"></a>
## Qmodels classic trace

Store boost, document count and a copy of the term-statistic list. Build IDF children and delegate TF-IDF factor reconstruction at explanation time.

O(terms) retained records and trace nodes. Java retains its prepared IDF explanation.

**Compared paths** · similarities.rs:528–560 ↔ TFIDFSimilarity.java:371–400,479–504, ClassicSimilarity.java:56–64

**Commits** · `bd10e7071`, `4c5e67d72`

- similarities.rs L528 (`crates/lucene-search/src/similarities.rs#L528`) · M81013, M81014, M81015

<a id="qmodels-qmodels_boolean"></a>
## Qmodels boolean

Constant scorer returns the query boost regardless of norm or frequency and explains it through a boost detail. Rust supplies the class label and shared configuration.

Constant preparation and scoring for an already matched document.

**Compared paths** · similarities.rs:632–662 ↔ BooleanSimilarity.java:31–60

**Commits** · `e732cd178`, `bd10e7071`, `81a2a4bbb`, `795bdfd5d`

- similarities.rs L632 (`crates/lucene-search/src/similarities.rs#L632`) · M81025, M81026, M81027, M81028, M81029

<a id="qmodels-qmodels_raw"></a>
## Qmodels raw

Configure overlap discount for indexing. Return frequency times boost independent of the input norm and term statistics, with Rust naming and ownership hooks.

Constant scoring. The norm policy can still affect indexed data.

**Compared paths** · similarities.rs:672–716 ↔ RawTFSimilarity.java:23–43

**Commits** · `e732cd178`, `81a2a4bbb`, `795bdfd5d`

- similarities.rs L672 (`crates/lucene-search/src/similarities.rs#L672`) · M81030, M81031, M81032, M81033, M81034, M81035, M81036

<a id="qmodels-qmodels_base_trace"></a>
## Qmodels base trace

Abstract model computes scores and supplies a name. Default explanation collects model details, including optional collection probability. Formula-specific helper uses double frequency and adds a boost detail when required.

Constant overhead aside from model computation and child explanation construction.

**Compared paths** · similarities.rs:739–808 ↔ SimilarityBase.java:104–140, LMSimilarity.java:69–80, DFRSimilarity.java:134–160

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L739 (`crates/lucene-search/src/similarities.rs#L739`) · M81037, M81038, M81039, M81040, M81041, M81042, M81043

<a id="qmodels-qmodels_basic_weight"></a>
## Qmodels basic weight

Build term-specific basic statistics with double average field length and optional language-model probability. Return a scalar scorer for one term or a sum for multiple. Decode low norm byte from the owned table when scoring or explaining.

One Rust table field per child. Java uses a shared static table.

**Compared paths** · similarities.rs:817–824,850–885 ↔ SimilarityBase.java:55–91,153–157,176–194

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L817 (`crates/lucene-search/src/similarities.rs#L817`) · M81044, M81045, M81048

<a id="qmodels-qmodels_sum"></a>
## Qmodels sum

Accumulate child floats in double and narrow at the end. Explanations compute the score and gather each subtrace, cloning the Rust frequency argument.

Linear child visits. Trace cost also depends on frequency tree size.

**Compared paths** · similarities.rs:831–845 ↔ MultiSimilarity.java:56–78

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L831 (`crates/lucene-search/src/similarities.rs#L831`) · M81046, M81047

<a id="qmodels-qmodels_dfr_basic"></a>
## Qmodels dfr basic

Dispatch four models by enum. G combines log coefficients via normalized frequency. IF, In and Ine use total frequency, document frequency or estimated document frequency, folding aftereffect into a monotone multiplier. Explanations separate it again.

Fixed arithmetic per term, including a power for Ine. Trace details follow each statistic's numeric representation.

**Compared paths** · similarities.rs:902–1014 ↔ BasicModelG.java:36–72, BasicModelIF.java:34–56, BasicModelIn.java:34–54, BasicModelIne.java:34–64

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L902 (`crates/lucene-search/src/similarities.rs#L902`) · M81049, M81050, M81051

<a id="qmodels-qmodels_dfr_aftereffect"></a>
## Qmodels dfr aftereffect

Compute the factor already multiplied by one plus normalized frequency. B uses total frequency plus two over document frequency plus one, L uses unity. Trace divides back out and retains Java's repeated B frequency detail.

Constant model work and fixed detail count.

**Compared paths** · similarities.rs:1028–1065 ↔ AfterEffectB.java:32–48, AfterEffectL.java:32–41

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1028 (`crates/lucene-search/src/similarities.rs#L1028`) · M81052, M81053

<a id="qmodels-qmodels_normalization"></a>
## Qmodels normalization

Check nonnegative finite H parameters and strict zero-to-half Z. Apply identity, scaled length ratio, logarithmic, smoothed or powered transforms. H3 retains float ratio multiplication before widening. Explanations name factors and preserve the identity detail of one.

Constant formulas for valid inputs. Checked constructors and direct enum creation differ.

**Compared paths** · similarities.rs:1094–1195 ↔ Normalization.java:59–71, NormalizationH1.java:41–70, NormalizationH2.java:42–71, NormalizationH3.java:39–68, NormalizationZ.java:40–63

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1094 (`crates/lucene-search/src/similarities.rs#L1094`) · M81054, M81055, M81056

<a id="qmodels-qmodels_dfr"></a>
## Qmodels dfr

Construct validated normalization with basic model, aftereffect and overlap policy. Evaluate normalized frequency and folded aftereffect before applying boosted model score. Explain normalization, model and aftereffect separately.

Constant composition per term. Rust types exclude null components.

**Compared paths** · similarities.rs:1208–1259 ↔ DFRSimilarity.java:95–160

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1208 (`crates/lucene-search/src/similarities.rs#L1208`) · M81057, M81058, M81059, M81060, M81061

<a id="qmodels-qmodels_distribution"></a>
## Qmodels distribution

LL computes negative log of a ratio. SPL moves a rounded exponent off unity, adjusts a rounded power away from lambda and clamps nonpositive scores on 10.6 or later while preserving NaN. Trace labels identify the distribution.

Constant arithmetic. Earlier host behavior is intentionally selectable.

**Compared paths** · similarities.rs:1265–1315 ↔ Distribution.java:33–40, DistributionLL.java:33–34, DistributionSPL.java:37–62

**Commits** · `e732cd178`, `8f84e60f4`, `765f4159c`, `bd10e7071`

- similarities.rs L1265 (`crates/lucene-search/src/similarities.rs#L1265`) · M81062, M81063, M81064

<a id="qmodels-qmodels_lambda"></a>
## Qmodels lambda

Smooth the chosen frequency and document count with one, divide in double and narrow. Move an exactly unit result down for DF and up for TTF. Include the exact source counts in the explanation.

Constant computation. Adjustment is after float rounding.

**Compared paths** · similarities.rs:1329–1372 ↔ LambdaDF.java:32–47, LambdaTTF.java:32–50

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1329 (`crates/lucene-search/src/similarities.rs#L1329`) · M81065, M81066

<a id="qmodels-qmodels_ib"></a>
## Qmodels ib

Configure distribution, lambda, checked normalization and overlap policy. Boost the distribution on normalized frequency and lambda. Distribution detail consumes the displayed float components while total uses full scoring logic.

Fixed work per term. Intermediate explanation precision can differ from score arithmetic.

**Compared paths** · similarities.rs:1385–1442 ↔ IBSimilarity.java:88–148

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1385 (`crates/lucene-search/src/similarities.rs#L1385`) · M81067, M81068, M81069, M81070, M81071

<a id="qmodels-qmodels_dfi"></a>
## Qmodels dfi

Compute expected frequency from smoothed corpus counts and document length. Return zero at or below expected, otherwise apply boosted log base two to one plus standardized, saturated or chi-squared deviation. Trace distinguishes zero and positive paths.

Constant arithmetic and bounded factor count for each term.

**Compared paths** · similarities.rs:1458–1548 ↔ IndependenceStandardized.java:33–34, IndependenceSaturated.java:32–33, IndependenceChiSquared.java:33–34, DFISimilarity.java:54–123

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1458 (`crates/lucene-search/src/similarities.rs#L1458`) · M81072, M81073, M81074, M81075, M81076, M81077

<a id="qmodels-qmodels_lm_probability"></a>
## Qmodels lm probability

Default probability smooths total term and token counts with one. Indri computes their raw ratio. Trace helpers supply float-valued collection probability, frequency and P labels.

Constant work. Both models depend on collection statistics describing the same field.

**Compared paths** · similarities.rs:1562–1571,1665–1686 ↔ LMSimilarity.java:69–80,145–153, IndriDirichletSimilarity.java:105–113, LMDirichletSimilarity.java:89–103

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1562 (`crates/lucene-search/src/similarities.rs#L1562`) · M81078, M81085, M81086, M81087

<a id="qmodels-qmodels_dirichlet"></a>
## Qmodels dirichlet

Default mu 2000 with overlap discount. Reject negative or nonfinite mu. Boost the sum of log term weight and log length normalization and return zero unless positive. Expose model, name, probability and factor details.

Constant per term. Zero mu passes validation.

**Compared paths** · similarities.rs:1583–1661 ↔ LMDirichletSimilarity.java:41–125

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1583 (`crates/lucene-search/src/similarities.rs#L1583`) · M81079, M81080, M81081, M81082, M81083, M81084

<a id="qmodels-qmodels_jelinek"></a>
## Qmodels jelinek

Accept lambda above zero through one. Compute one minus lambda in float before promotion, then compare the document frequency fraction to weighted collection probability in a boosted natural logarithm. Trace includes both probability labels.

Constant per term. Precision of the initial subtraction is intentional.

**Compared paths** · similarities.rs:1698–1750 ↔ LMJelinekMercerSimilarity.java:45–107

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1698 (`crates/lucene-search/src/similarities.rs#L1698`) · M81088, M81089, M81090, M81091, M81092

<a id="qmodels-qmodels_indri_default"></a>
## Qmodels indri default

Select the unsmoothed Indri collection model, mu 2000 and overlap discount enabled.

Default construction only. Other overloads and scoring fall outside this group.

**Compared paths** · similarities.rs:1763–1769 ↔ IndriDirichletSimilarity.java:48–65, Similarity.java:110–125

**Commits** · `e732cd178`

- similarities.rs L1763 (`crates/lucene-search/src/similarities.rs#L1763`) · M81093

