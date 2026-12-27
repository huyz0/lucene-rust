# Searcher and direct query entry points

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="entry-escalating_manager"></a>
## Escalating manager

Rust prepares once, orders leaves by document base, starts with a single collector and estimates remaining time by documents covered. With known sizes, sufficient observed time, projected work and idle lanes it shares remaining leaves through an atomic index. It checks additional collectors for mode agreement and reduces once.

The extrapolation assumes similar cost per document. Highly skewed term frequencies, cache misses or late large segments can make it inaccurate. Missing sizes disable escalation.

**Compared paths** · IndexSearcher.search with CollectorManager ↔ index_searcher.rs:802–871

**Commits** · `2265a8f4b`

- index_searcher.rs L802 (`crates/lucene-search/src/index_searcher.rs#L802`) · M77040

<a id="entry-count_collector"></a>
## Count collector

Both internal collectors request complete unscored matching and accept individual hits, whole counts and half-open ranges. The segment implementation saturates its additions. The searcher also combines leaf shortcuts.

Count collection alone cannot skip a score-dependent match condition. Collection mode and preparation are separate.

**Compared paths** · IndexSearcher.java:501–534, TotalHitCountCollector ↔ index_searcher.rs:877–889, lib.rs:2326–2340

**Commits** · `c0ac74bf5`, `eadc7c786`

- index_searcher.rs L877 (`crates/lucene-search/src/index_searcher.rs#L877`) · M77042, M77043, M77044, M77045
- lib.rs L2326 (`crates/lucene-search/src/lib.rs#L2326`) · M78063, M78064, M78065, M78066

<a id="entry-explain_entry"></a>
## Explain entry

Both translate global to leaf IDs and reject deleted targets. Rust prepares statistics and a rewritten clause, revises MatchAll bounds in Boolean, dismax, constant, boost and certain extended wrappers, then installs the leaf environment for explanation.

Do not infer that every extended explanation consumes the installed reader. EX52 follows one loss of context. Nested setup includes query cloning.

**Compared paths** · IndexSearcher.java:953–979 ↔ index_searcher.rs:945–986,1217–1250

**Commits** · `7a12cb212`, `59f2e9b84`

- index_searcher.rs L945 (`crates/lucene-search/src/index_searcher.rs#L945`) · M77046, M77057

<a id="entry-leaf_score_vectors"></a>
## Leaf score vectors

The public wrapper prepares once. The internal helper validates the leaf, optionally suppresses live filtering, selects the similarity branch, pushes every matching pair and sorts by local ID.

A caller requesting the entire vector pays for all hits and ordering, even when a normal top-hit query would retain a smaller result.

**Compared paths** · IndexSearcher.createWeight and Weight.bulkScorer ↔ index_searcher.rs:993–1006,1064–1106

**Commits** · `db6423472`, `b50ad70cb`

- index_searcher.rs L993 (`crates/lucene-search/src/index_searcher.rs#L993`) · M77047, M77049, M77050

<a id="entry-candidate_scores"></a>
## Candidate scores

The restricted path builds one complete scorer with no deletion mask. For each ascending local target it advances exactly if behind, scores equality and reports absence otherwise, preserving empty results and duplicate targets.

Requires ascending IDs and caller-managed live semantics. The output vector is proportional to requested IDs. Child setup can still materialize postings.

**Compared paths** · QueryRescorer.rescore ↔ index_searcher.rs:1013–1058, rescorer.rs:191

**Commits** · `db6423472`

- index_searcher.rs L1013 (`crates/lucene-search/src/index_searcher.rs#L1013`) · M77048

<a id="entry-rewrite_and_count"></a>
## Rewrite and count

The structural wrapper places a non-Boolean rewrite in one required slot. The visitor counts ordinary leaf events, shortcuts recognized subtrees and retries with detailed multi-term visitation only if estimates may have caused rejection. The effective nested limit permits max plus one because Java checks before incrementing.

This check counts visited clauses after rewriting. A distinct flat Boolean limit can reject earlier. Estimated automata require the second pass in the overflow case.

**Compared paths** · IndexSearcher.java:883–941 ↔ index_searcher.rs:1121–1212

**Commits** · `c44d95fed`, `774c47c43`

- index_searcher.rs L1121 (`crates/lucene-search/src/index_searcher.rs#L1121`) · M77051, M77052, M77053, M77054, M77055, M77056

<a id="entry-rewrite_test_intent"></a>
## Rewrite test intent

The fixtures ask for bounded visitor work as width grows, exact recount for an empty automaton, negative-group limits after deduplication, propagation of leaf sizes across wrappers, collapse of boosted duplicates and flattening of nested disjunctions.

Static review of expected assertions. The inputs do not exercise every extension or cross-leaf rewrite.

**Compared paths** · IndexSearcher.getNumClausesCheckVisitor and BooleanQuery.rewrite ↔ index_searcher.rs:1261–1365

**Commits** · `774c47c43`, `7a12cb212`, `c44d95fed`

- index_searcher.rs L1261 (`crates/lucene-search/src/index_searcher.rs#L1261`) · M77058, M77059, M77060, M77061, M77062

<a id="entry-diagnostic_display"></a>
## Diagnostic display

The Display implementation delegates to the stored context. This is a native error presentation contract.

No Java scoring algorithm is implicated. The scope is string formatting only.

**Compared paths** · Native NodeCommunicationError ↔ lib.rs:198–200

**Commits** · `4c5e67d72`

- lib.rs L198 (`crates/lucene-search/src/lib.rs#L198`) · M78006

<a id="entry-term_id_collection"></a>
## Term id collection

With document input the current direct unscored API seeks one term state, uses a singleton shortcut or visits document-only batches, checking live bits before collection. Without input the fallback materializes postings through the docs-only helper and filters the vector.

Streaming avoids a full document vector on compatible input. The captured changes are part of this disposition. The scored helper is separate.

**Compared paths** · TermQuery.TermWeight ↔ lib.rs:428–530 and captured local changes

**Commits** · `eb76a889c`, `cda79655a`

- lib.rs L428 (`crates/lucene-search/src/lib.rs#L428`) · M78007, M78008, M78009

<a id="entry-constant_dispatch"></a>
## Constant dispatch

Rust preserves eligible small term-set cache reuse. The direct constant path expands terms, detects field-wide coverage, compares summed frequency to maxDoc divided by 128 and chooses sparse, small union, bitset, cutoff or cursor merge by collector need and density. A single universal term can collect or count the remaining live range directly.

The final cursor merge holds a cursor per term and scans heads repeatedly. It requires sufficient average posting length and bypasses earlier branches. The method name alone does not guarantee incremental term expansion.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:59–122 ↔ lib.rs:638–882,2679–2697

**Commits** · `27765482a`, `2c2c56f54`, `0ed2584b6`

- lib.rs L638 (`crates/lucene-search/src/lib.rs#L638`) · M78012, M78013, M78014

<a id="entry-cutoff_set"></a>
## Cutoff set

The cutoff keeps live IDs in growable absolute words. On reaching twice the requested count it retains the lowest requested IDs and lowers an exclusive cutoff. A singleton shortcut and an initial-ID probe skip ineligible work. Final enumeration visits words and emits ascending IDs.

Cardinality and allocated words differ. Truncation changes length without guaranteeing capacity release. A low cutoff can save most subsequent postings work.

**Compared paths** · DocIdSetBuilder, MultiTermQueryConstantScoreBlendedWrapper ↔ lib.rs:915–1081

**Commits** · `7867edc49`, `d58091e01`

- lib.rs L915 (`crates/lucene-search/src/lib.rs#L915`) · M78015, M78016, M78017, M78018, M78019

<a id="entry-direct_bitset"></a>
## Direct bitset

Rust ignores negative IDs, grows absolute words for late documents, sets bits idempotently, and extracts hits in ascending order with trailing-zero scans and clearing the lowest set bit.

Space tracks highest accepted ID plus returned IDs. This helper has no sparse-to-dense transition of its own.

**Compared paths** · FixedBitSet and DocIdSetBuilder ↔ lib.rs:1105–1134

**Commits** · `941e38395`

- lib.rs L1105 (`crates/lucene-search/src/lib.rs#L1105`) · M78020, M78021

<a id="entry-direct_context"></a>
## Direct context

The ID collector suppresses scores. Direct context omits reader, global stats, maxDoc and cache. Resolution routes leaves to specific helpers, recursively strips score-only wrappers, delegates compound scoring forms, and signals missing reader context for existence queries.

These helper APIs can return full ID vectors. Capabilities differ from segment-backed execution. An extended clause may require a reader.

**Compared paths** · Weight.scorer and BooleanWeight ↔ lib.rs:1205–1309 and captured local changes

**Commits** · `f9002cd3f`, `48cc63b1f`

- lib.rs L1205 (`crates/lucene-search/src/lib.rs#L1205`) · M78023, M78024, M78025, M78026

<a id="entry-materialized_membership"></a>
## Materialized membership

The range adapter requires points input and packs long endpoints. Missing fields return empty. Match-all enumerates the supplied bound and live mask. Boolean and dismax adapters collect through the direct unscored APIs into ID vectors.

One ID per retained hit. The match-all helper uses its explicit bound, and a missing points source differs from an absent field.

**Compared paths** · PointRangeQuery, MatchAllDocsQuery, BooleanWeight, DisjunctionMaxQuery ↔ lib.rs:1327–1402

**Commits** · `680a82a37`, `48cc63b1f`

- lib.rs L1327 (`crates/lucene-search/src/lib.rs#L1327`) · M78027, M78028, M78029, M78030

<a id="entry-direct_term_scores"></a>
## Direct term scores

The frequency helper zips posting documents and frequencies, filters live documents and stores pairs. Ordinary scoring resolves supplied global statistics or uses local counters. The parameterized BM25 path uses local statistics. Both build score vectors before invoking the collector.

Omitting the optional norm argument is explicitly documented to approximate both lengths by one. A supplied synthetic norm can retain the actual collection average. This is distinct from Java reader-managed norm selection.

**Compared paths** · TermQuery.java:148–176, BM25Similarity ↔ lib.rs:1409–1645

**Commits** · `e75511dd2`, `eb76a889c`, `2773132c6`

- lib.rs L1409 (`crates/lucene-search/src/lib.rs#L1409`) · M78031, M78032, M78033, M78034, M78035, M78036, M78037, M78038

<a id="entry-competitive_term"></a>
## Competitive term

The competitive helper seeks term state, falls back for missing input, singleton or unsupported lazy postings, and otherwise builds a frequency leg with a total-frequency upper bound. The separate saved-state helper returns known presence or absence and seeks only for unknown state.

The helper supporting reuse is not invoked by every term API. Reader-wide statistics must be preserved through fallback.

**Compared paths** · TermStates.get, TermQuery.scorerSupplier ↔ lib.rs:1677–1776,2890–2903

**Commits** · `09ddbf506`, `0f0bb57fb`, `1d63ce32b`

- lib.rs L1677 (`crates/lucene-search/src/lib.rs#L1677`) · M78039, M78040, M78076

<a id="entry-counter_test_intent"></a>
## Counter test intent

Thread-local cells count scoring work and skipped blocks independently. Each has an increment, reset and read path.

Source counters measure selected events on one thread. They give no execution result in this audit.

**Compared paths** · Native test instrumentation ↔ lib.rs:1819–1854

**Commits** · `e58b3636b`, `09ddbf506`

- lib.rs L1819 (`crates/lucene-search/src/lib.rs#L1819`) · M78041, M78042, M78043, M78044, M78045, M78046

<a id="entry-score_maps"></a>
## Score maps

The resolver maps IDs to scores, sums callbacks from phrase helpers, uses complete bulk scoring for nested Boolean or dismax, recursively scales boosts and attaches a constant to membership-only results. Fuzzy and span clauses have separate scoring branches.

Storage scales with unique hits plus any contributing vectors. Fuzzy scoring retains weighted contributions. Direct multi-phrase scoring can take the path discussed in EX24.

**Compared paths** · Weight.scorer, DisjunctionMaxQuery, PhraseQuery ↔ lib.rs:1879–2077

**Commits** · `48cc63b1f`, `f9002cd3f`, `eb76a889c`

- lib.rs L1879 (`crates/lucene-search/src/lib.rs#L1879`) · M78047, M78048, M78049, M78050

<a id="entry-scored_entry_points"></a>
## Scored entry points

Direct wrappers delegate without reader metadata. Segment scoring forwards cache and reader and selects the similarity branch when supplied with global stats. Custom and time-limited branches build the Boolean bulk tree and respect collector mode. The MaxScore wrappers converge on ordinary scored dispatch.

Calling a MaxScore-named helper does not alone establish competitive pruning. Timeout polling is in the timed scoring loop, after construction.

**Compared paths** · IndexSearcher.search, TimeLimitingBulkScorer ↔ lib.rs:2103–2250,2754–2792

**Commits** · `1a6330064`, `65887edd6`, `72afa2036`, `f81832f19`

- lib.rs L2103 (`crates/lucene-search/src/lib.rs#L2103`) · M78052, M78053, M78054, M78055, M78056, M78071, M78072

<a id="entry-count_preparation"></a>
## Count preparation

Segment count delegates without precomputed statistics. Function preparation can instead collect reader-wide inputs. For a minimum-score query the no-score rewrite removes surrounding Boolean boosts recursively, cloning each visited Boolean and retaining other clause types.

A function may still evaluate the wrapped score. The helper does not strip arbitrary extension internals. The clone cost depends on nested structure.

**Compared paths** · IndexSearcher.java:501–534, BooleanQuery.rewriteNoScoring ↔ lib.rs:2257–2314

**Commits** · `8b9f839a0`, `3fc5f8940`

- lib.rs L2257 (`crates/lucene-search/src/lib.rs#L2257`) · M78057, M78059, M78060, M78061

<a id="entry-count_shortcuts"></a>
## Count shortcuts

Only a lone required or filter leaf with no optional, prohibited or positive minimum is unwrapped through nested Booleans and score wrappers. Metadata shortcuts cover existence, match-all and term cases. Points distinguish a compatible live mask for long ranges from unmasked generic ranges. Index-or-doc-values selects its index side here.

Unknown counts return control for later plans. Eligibility depends on reader metadata, dimensions, live-mask length and deletion state. See S34 for a related cost tradeoff.

**Compared paths** · Weight.count, IndexOrDocValuesQuery.count ↔ lib.rs:2416–2545

**Commits** · `476e4c72a`, `0ed2584b6`

- lib.rs L2416 (`crates/lucene-search/src/lib.rs#L2416`) · M78067, M78068, M78069

<a id="entry-direct_dismax"></a>
## Direct dismax

The unscored direct API tries a term-only collector before general bulk dispatch. The scored form first tries singleton scoring and otherwise requests Complete mode. The common helper uses a specialized all-term bulk route when possible and clones the query for generic clause construction.

No reader-backed cache or explicit segment bound is installed in the direct context. The specialized direct path includes captured local changes and should be distinguished from competitive searcher execution.

**Compared paths** · DisjunctionMaxQuery.createWeight ↔ lib.rs:2801–2869 and captured local changes

**Commits** · `eadc7c786`, `dbb3e19d3`

- lib.rs L2801 (`crates/lucene-search/src/lib.rs#L2801`) · M78073, M78074, M78075

