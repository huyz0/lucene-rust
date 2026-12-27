# Java collectors, combined fields and constant scoring

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jcore-jcore_byte_vec_query"></a>
## Jcore byte vec query

Java asks the manager for a visit-limited collector and calls the leaf reader. Rust selects an adaptive or explicit collector within the generic leaf walk, applies ordinal acceptance, restores doc IDs and can retry exactly on filtered exhaustion. Owned target bytes participate in structural comparison.

Graph visits and exact fallback depend on acceptance. Java class-specific hash codes have no direct equivalent on this generic PartialEq type.

**Compared paths** · ByteVectorSimilarityQuery.java:250–276 ↔ vector_query.rs:2932–2945,3045–3078,3165–3269

**Commits** · `e795e7001`, `aca8c648f`

- ByteVectorSimilarityQuery.java L250 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L250`) · M19379, M19380, M19381

<a id="jcore-jcore_byte_vec_source"></a>
## Jcore byte vec source

Field and target initialize a source. Absence gives no values after field checks. Rust validates dimension, owns a target clone per values view and maps vector ordinals to docs for similarity evaluation.

Per-view allocation scales with dimension. Score arithmetic is delegated.

**Compared paths** · ByteVectorSimilarityValuesSource.java:33–46 ↔ values_source.rs:1272–1305,1323–1329

**Commits** · `b50ad70cb`, `774c47c43`

- ByteVectorSimilarityValuesSource.java L33 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityValuesSource.java#L33`) · M19382, M19383

<a id="jcore-jcore_byte_vec_identity"></a>
## Jcore byte vec identity

Java compares field and query bytes and hashes them. Rust uses the source description for its equality key, spelling query bytes as signed decimal numbers.

Description generation and the temporary signed-byte vector are linear in dimension. Hash format differs by API.

**Compared paths** · ByteVectorSimilarityValuesSource.java:48–69 ↔ values_source.rs:300–308,1313–1319

**Commits** · `b50ad70cb`, `9622ab516`

- ByteVectorSimilarityValuesSource.java L48 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityValuesSource.java#L48`) · M19384, M19385, M19386

<a id="jcore-jcore_cache_factory"></a>
## Jcore cache factory

No-op collection defaults to complete. Constructors wrap a supplied or no-op collector, choose docs alone or paired scores, convert MiB to a count at 4 or 8 payload bytes per hit and start cached with capacity at most 128. Replay is conditional on retained validity.

Budget bounds logical entries. It excludes allocator overhead. Rust normalizes negative or NaN RAM to zero.

**Compared paths** · CachingCollector.java:282–354 ↔ collectors.rs:253–322,333–356, collector.rs:150–152

**Commits** · `c0ac74bf5`, `eb76a889c`

- CachingCollector.java L282 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L282`) · M19414, M19415, M19416, M19417, M19418, M19419, M19420, M19421

<a id="jcore-jcore_cache_doc_context"></a>
## Jcore cache doc context

Java wraps a leaf while it has budget, saving context and IDs and clearing those structures on invalidation. Rust buffers global IDs in one collector and replaces both vectors on overflow while continuing to pass through.

Budget scope is the collector across leaves. Rust replay has no separate per-leaf context.

**Compared paths** · CachingCollector.java:64–96 ↔ collectors.rs:21–25,266–276,301–316,358–378

**Commits** · `c0ac74bf5`

- CachingCollector.java L64 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L64`) · M19388, M19389, M19390, M19391

<a id="jcore-jcore_cache_doc_buffer"></a>
## Jcore cache doc buffer

Java grows capped arrays and copies the used prefix on leaf finish, decreasing remaining budget. A failed leaf invalidates the cache. Rust appends IDs directly to the shared Vec until the next hit exceeds the count. Every hit reaches the delegate.

Amortized constant append. Java finalization copies by leaf, Rust retains Vec capacity.

**Compared paths** · CachingCollector.java:165–229 ↔ collectors.rs:301–316,358–378

**Commits** · `c0ac74bf5`

- CachingCollector.java L165 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L165`) · M19398, M19399, M19400, M19401, M19402, M19403, M19404, M19405, M19406

<a id="jcore-jcore_cache_doc_replay"></a>
## Jcore cache doc replay

Invalid replay fails. Java opens and finishes a collector per stored leaf in order. Rust iterates the saved global IDs with a zero score placeholder when uncached.

Linear replay in cached hits. Direct Rust replay expects a target that can ignore scores in this mode.

**Compared paths** · CachingCollector.java:98–118 ↔ collectors.rs:333–356

**Commits** · `c0ac74bf5`

- CachingCollector.java L98 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L98`) · M19392, M19393

<a id="jcore-jcore_cache_score_buffer"></a>
## Jcore cache score buffer

Score caching requests exhaustive complete mode. Java installs a scorer, grows paired arrays, pulls one score per buffered doc and copies populated prefixes. Rust receives the score by value, appending and invalidating parallel vectors together.

One extra float per retained hit. Exhaustive mode blocks threshold pruning.

**Compared paths** · CachingCollector.java:125–142,237–275 ↔ collectors.rs:301–316,358–392, collector.rs:155–171

**Commits** · `c0ac74bf5`, `eb76a889c`

- CachingCollector.java L125 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L125`) · M19394, M19395, M19396, M19407, M19408, M19409, M19410, M19411, M19412, M19413

<a id="jcore-jcore_cache_score_replay"></a>
## Jcore cache score replay

The Java replay scorable exposes a mutable float updated before each doc. Rust zips the two contiguous sequences and passes each pair directly to the target.

Linear work with synchronized lengths established during recording.

**Compared paths** · CachingCollector.java:52–55,144–155 ↔ collectors.rs:340–355

**Commits** · `c0ac74bf5`

- CachingCollector.java L52 (`java/core/src/java/org/apache/lucene/search/CachingCollector.java#L52`) · M19387, M19397

<a id="jcore-jcore_cache_manager_build"></a>
## Jcore cache manager build

Exactly one of document and RAM limits applies independently per created collector. Reduction sends the originals to the delegate and keeps replay state. Rust moves vectors to a no-op-backed snapshot after successful reduction. Java stores the created cache wrappers.

Total retained budget scales with slices. Rust documents a fresh manager per search.

**Compared paths** · CachingCollectorManager.java:68–101 ↔ collectors.rs:395–427,463–493

**Commits** · `b105b771a`

- CachingCollectorManager.java L68 (`java/core/src/java/org/apache/lucene/search/CachingCollectorManager.java#L68`) · M19422, M19423, M19424

<a id="jcore-jcore_cache_manager_replay"></a>
## Jcore cache manager replay

Checks for at least one slice and validity of every cache. Creates one second-pass collector per slice, replays each and delegates reduction. Rust shares an Arc snapshot outside the lock and checks score requirements for nonempty slices.

Linear checks plus total replay work. Failure may occur before the second reduction.

**Compared paths** · CachingCollectorManager.java:108–130 ↔ collectors.rs:429–460

**Commits** · `b105b771a`

- CachingCollectorManager.java L108 (`java/core/src/java/org/apache/lucene/search/CachingCollectorManager.java#L108`) · M19425, M19426

<a id="jcore-jcore_checked_consumer"></a>
## Jcore checked consumer

Java accepts one int with a declared exception. Rust uses fallible closures or collector callbacks over IDs with additional value or score arguments, propagating Result from traversal.

Functional counterpart only. No standalone checked-int interface is assumed.

**Compared paths** · CheckedIntConsumer.java:30, DocIdStream.java:36–46 ↔ reader/segment.rs:1104–1114, leaf_collector.rs:37–48

**Commits** · `df6ad5a8a`, `5c90b6bee`

- CheckedIntConsumer.java L30 (`java/core/src/java/org/apache/lucene/search/CheckedIntConsumer.java#L30`) · M19427

<a id="jcore-jcore_collection_stats"></a>
## Jcore collection stats

Both validated constructors require positive maxDoc and docCount, docCount at most maxDoc and ordered docCount, sumDocFreq, sumTotalTermFreq. The last two imply positivity. Java also requires a non-null field name.

Constant checks. Rust carries the field separately and public struct literals can bypass construction.

**Compared paths** · CollectionStatistics.java:80–113 ↔ similarities.rs:47–93

**Commits** · `e732cd178`

- CollectionStatistics.java L80 (`java/core/src/java/org/apache/lucene/search/CollectionStatistics.java#L80`) · M19428

<a id="jcore-jcore_collector_lifecycle"></a>
## Jcore collector lifecycle

Java uses a leaf factory, score mode, optional weight and an exception suppressing stack creation for early exit. Rust SegmentCollector switches readers explicitly, handles Result and finish and reports mode. General scoring collectors receive global IDs.

No direct weight setter or independent per-child termination exception on ScoringCollector.

**Compared paths** · CollectionTerminatedException.java:31–39, Collector.java:53–63 ↔ leaf_collector.rs:28–51, collectors.rs:21–29, collector.rs:131–166

**Commits** · `5c90b6bee`, `c0ac74bf5`, `eb76a889c`

- CollectionTerminatedException.java L31 (`java/core/src/java/org/apache/lucene/search/CollectionTerminatedException.java#L31`) · M19429, M19430
- Collector.java L53 (`java/core/src/java/org/apache/lucene/search/Collector.java#L53`) · M19431, M19432, M19433

<a id="jcore-jcore_collector_manager"></a>
## Jcore collector manager

Both interfaces require fresh collectors and a reduction over them. Rust distinguishes global scoring and segment-aware managers with associated types and fallible methods.

Actual reduction cost and compatibility requirements belong to implementations.

**Compared paths** · CollectorManager.java:47–55 ↔ collectors.rs:495–504, leaf_collector.rs:331–347

**Commits** · `c0ac74bf5`, `39d12f5ed`

- CollectorManager.java L47 (`java/core/src/java/org/apache/lucene/search/CollectorManager.java#L47`) · M19434, M19435

<a id="jcore-jcore_combined_builder"></a>
## Jcore combined builder

Java copies term data and builds a sorted field map. Rust takes owned bytes and inserts directly into a BTreeMap. Last field weight wins, values below one are rejected and distinct fields are capped. Rust iterates field-term pairs lazily.

Ordered construction costs O(F log F). Java cap is configurable. Rust defaults to a fixed 1024 and also supports a separate multi-term variant.

**Compared paths** · CombinedFieldQuery.java:89–158 ↔ extended_query.rs:379–449

**Commits** · `b1446c567`, `42b0f900b`

- CombinedFieldQuery.java L89 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L89`) · M19436, M19437, M19438, M19439, M19440, M19441

<a id="jcore-jcore_combined_identity"></a>
## Jcore combined identity

Java prints ordered field weights and term, compares field map plus bytes, hashes both and returns precomputed RAM accounting. Rust derives comparison on owned vectors and structurally fingerprints terms and ordered field-weight pairs.

Linear identity work over represented data. Description and per-query RAM APIs differ.

**Compared paths** · CombinedFieldQuery.java:160–199 ↔ extended_query.rs:217,383–391, query/partial.rs:111–116, explain.rs:385–399

**Commits** · `b1446c567`, `3f59e1f06`

- CombinedFieldQuery.java L160 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L160`) · M19442, M19443, M19444, M19445

<a id="jcore-jcore_combined_rewrite"></a>
## Jcore combined rewrite

Empty fields lead to no scorer. Unscored execution creates SHOULD terms and scored execution uses combined statistics. Java checks field norm consistency across leaves at weight creation. Rust assembles available cursors during scored leaf construction.

Java metadata inspection scales with leaves times fields. Norms and missing-field cases need separate assessment.

**Compared paths** · CombinedFieldQuery.java:201–207,219–262 ↔ exec/extended.rs:1845–1868,1946–1957

**Commits** · `b1446c567`

- CombinedFieldQuery.java L201 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L201`) · M19446, M19448, M19449, M19450

<a id="jcore-jcore_combined_visit"></a>
## Jcore combined visit

Java gathers accepted field terms before a SHOULD subvisitor callback. Rust has separate public clause visitation and field-term enumeration for statistics, with a general leaf fallback for extended variants.

Statistics traversal and user callbacks have distinct call sites. Field filtering depends on dispatch.

**Compared paths** · CombinedFieldQuery.java:209–217 ↔ query_visitor.rs:171–222,509–585, exec/extended.rs:147–151

**Commits** · `01ac19e45`, `2e0ed42ae`, `b1446c567`

- CombinedFieldQuery.java L209 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L209`) · M19447

<a id="jcore-jcore_combined_stats"></a>
## Jcore combined stats

Collects maximum document frequencies, field document counts, maxDoc and sumDocFreq. Weighted term totals and collection token sums truncate to a long each step. Positive matching df enables a synthetic pseudo-term and pseudo-field similarity scorer.

Java builds search-wide states. Rust reconstructs the combination per leaf using global entries where available.

**Compared paths** · CombinedFieldQuery.java:269–317 ↔ exec/extended.rs:57–82,1879–1931

**Commits** · `b1446c567`, `e9bee5e6a`

- CombinedFieldQuery.java L269 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L269`) · M19451, M19452

<a id="jcore-jcore_combined_details"></a>
## Jcore combined details

Java asks the rewritten Boolean terms for matches and advances a combined scorer to one doc for its norm explanation. Rust has an exact no-score default match path and an extended resolver that materializes scored hits for lookup.

Match metadata depends on the specific extended-query dispatch. Resolver storage scales with retained hits.

**Compared paths** · CombinedFieldQuery.java:319–346 ↔ matches.rs:590–629,665–672,1101–1129, explain.rs:662–676, exec/extended.rs:2772–2823

**Commits** · `17879c70d`, `e54b44e37`, `b1446c567`

- CombinedFieldQuery.java L319 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L319`) · M19453, M19454

<a id="jcore-jcore_combined_supplier"></a>
## Jcore combined supplier

Opens frequency postings for present terms, sums costs, keeps weights aligned and returns no scorer when empty. Java supplies a lead-sensitive disjunction and batch scorer, declaring the scored weight uncacheable. Rust builds a maximum-lead approximation or a specialized scored window for up to two members.

Cost depends on active postings. Unscored Boolean and cache decisions follow their own path.

**Compared paths** · CombinedFieldQuery.java:348–409 ↔ exec/extended.rs:1499–1538,1932–1988,2030–2055, exec/build.rs:1387–1416, segment_cacheable.rs:57–94

**Commits** · `b1446c567`, `e9bee5e6a`, `7995cf37d`

- CombinedFieldQuery.java L348 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L348`) · M19455, M19456, M19457, M19458, M19459

<a id="jcore-jcore_combined_scoring"></a>
## Jcore combined scoring

Disjunction supplies doc ID and advance. Weighted posting frequencies are added in top-list order with negative overflow fallback. Rust specializes a pair. Similarity uses the combined norm and a global bound from infinite frequency at norm one.

Work scales with participating postings and norm access. Rust substitutes infinity for a NaN bound.

**Compared paths** · CombinedFieldQuery.java:417–453 ↔ exec/extended.rs:1499–1538,1715–1808

**Commits** · `b1446c567`

- CombinedFieldQuery.java L417 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L417`) · M19460, M19461, M19462, M19463, M19464, M19465

<a id="jcore-jcore_combined_batch"></a>
## Jcore combined batch

The scorer gathers at most 64 live docs and frequencies below the boundary, then scores the batch. Specialized Rust top-level windows gather weighted slots, live docs and norms before scoring up to a 4096-ID span.

Window shortcut limited to one or two active members to preserve float addition order.

**Compared paths** · CombinedFieldQuery.java:455–471 ↔ exec/extended.rs:1811–1838,1988–1999,2056–2165, exec/mod.rs:352

**Commits** · `b1446c567`, `e9bee5e6a`

- CombinedFieldQuery.java L455 (`java/core/src/java/org/apache/lucene/search/CombinedFieldQuery.java#L455`) · M19466

<a id="jcore-jcore_conjunction_facade"></a>
## Jcore conjunction facade

Java requires two or more scorer or iterator inputs and delegates iterator and two-phase flattening to ConjunctionDISI. Rust construction branches around a singleton and sorts scorer inputs by cost, splitting direct membership and leapfrog checks and ordering confirmations by match cost.

General construction O(K log K). Direct iterator utility overloads and flattening are not separate public Rust methods.

**Compared paths** · ConjunctionUtils.java:34–99 ↔ exec/build.rs:1682–1730, exec/conjunction.rs:30–74,78–147

**Commits** · `a3e670e82`

- ConjunctionUtils.java L34 (`java/core/src/java/org/apache/lucene/search/ConjunctionUtils.java#L34`) · M19501, M19502, M19503, M19504, M19505

<a id="jcore-jcore_constant_identity"></a>
## Jcore constant identity

Java wraps one required query with identity and hash derived from it. Rust owns a boxed clause and explicit score, includes score bits and inner structure in fingerprints and describes the wrapper around the inner query.

Rust also supports non-unit constants. Identity comparisons can walk the full subtree.

**Compared paths** · ConstantScoreQuery.java:32–39,207–220 ↔ query.rs:1139–1143,2390–2406, explain.rs:473

**Commits** · `27dcac4d7`, `774c47c43`, `3f59e1f06`, `eb76a889c`

- ConstantScoreQuery.java L32 (`java/core/src/java/org/apache/lucene/search/ConstantScoreQuery.java#L32`) · M19513, M19514, M19533, M19534, M19535

<a id="jcore-jcore_constant_rewrite"></a>
## Jcore constant rewrite

Strips boosts and nested constants, propagates match-none and simplifies no-score Boolean children by removing optional clauses when legal and moving required scoring clauses to filters. Rust iterates the local rewrite to a fixed point. Visitors see FILTER.

Cost follows subtree size and repeated rewrites.

**Compared paths** · ConstantScoreQuery.java:41–79 ↔ query.rs:815–848,2448–2480, query_visitor.rs:480–482

**Commits** · `73cf8c23e`, `3f59e1f06`, `01ac19e45`

- ConstantScoreQuery.java L41 (`java/core/src/java/org/apache/lucene/search/ConstantScoreQuery.java#L41`) · M19515, M19516

<a id="jcore-jcore_constant_bulk"></a>
## Jcore constant bulk

Java delegates bulk bounds, acceptance and cost and replaces scorer score while forwarding streams and ranges. Rust retains the underlying matches and cost with constant score and uses bits, qualifying dense ranges or individual collection in its default loop.

Range acceleration depends on live masks, two-phase state and thresholds. Java wrapper can retain inner specialized bulk dispatch.

**Compared paths** · ConstantScoreQuery.java:90–131 ↔ exec/leaf.rs:176–266, exec/bulk.rs:913–975,1063–1084

**Commits** · `a3e670e82`, `27765482a`, `2181828bc`

- ConstantScoreQuery.java L90 (`java/core/src/java/org/apache/lucene/search/ConstantScoreQuery.java#L90`) · M19517, M19518, M19519, M19520, M19521, M19522, M19523, M19524

<a id="jcore-jcore_constant_weight"></a>
## Jcore constant weight

The inner query receives unit boost without scores. Java selects complete-no-scores or top-docs and chooses an exhaustive bulk wrapper or default scorer. Rust uses NoScores, bypasses the wrapper for unscored callers, preserves confirmation and cost and multiplies explicit constant by outer boost.

Threshold above the constant can exhaust the Rust top-score scorer. Inner mode representation differs.

**Compared paths** · ConstantScoreQuery.java:134–185 ↔ exec/build.rs:258–276, exec/leaf.rs:155–266, exec/bulk.rs:913–975

**Commits** · `a3e670e82`, `27765482a`

- ConstantScoreQuery.java L134 (`java/core/src/java/org/apache/lucene/search/ConstantScoreQuery.java#L134`) · M19525, M19526, M19527, M19528, M19529

<a id="jcore-jcore_constant_delegation"></a>
## Jcore constant delegation

The match and cacheability checks follow the inner clause. Unscored count analysis peels constant and boost wrappers before checking the operand.

Wrapper traversal depends on nesting. Fast count availability is decided by the inner shape.

**Compared paths** · ConstantScoreQuery.java:187–200 ↔ matches.rs:1095, segment_cacheable.rs:54, weight_count.rs:318–333

**Commits** · `17879c70d`, `7995cf37d`, `6d59695a0`

- ConstantScoreQuery.java L187 (`java/core/src/java/org/apache/lucene/search/ConstantScoreQuery.java#L187`) · M19530, M19531, M19532

