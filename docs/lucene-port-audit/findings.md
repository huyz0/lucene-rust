# Confirmed findings

**Continuing review** · [Current coverage](sweep/README.md) · [Additional findings](sweep/findings.md). The counts below preserve the original sweep. Use the SQLite views `sweep_remaining` and `all_findings` for current totals.

[Overview](README.md) · [Module coverage](modules.md) · [Findings](findings.md) · [Comparisons](comparisons.md) · [Commit history](history.md)

The examples are static traces. Each source link points to an entry or a nearby branch in the pinned checkout. Reviewer names identify separate code-reading passes. A cited revision supplies context. It may predate a move or touch only one part of the path.

## P0

<a id="s25"></a>
### S25 · Complete scoring can lose a prohibited clause

**core** · **P0** · Reviewed by `search_challenge`, `index_review`

Use ordinary non-profiled search with prepared global statistics on an uncached unsorted binary leaf with three live documents. MUST A on 0,1,2, MUST_NOT a distinct B on 1, no SHOULD and minimum zero. Add one FILTER FunctionMatch(constant(1), always true). Complete scoring selects TwoPhaseTerm and returns before wrapping with ReqExcl. Neither the batch scorer nor live docs carries B. IDs 0,2 are expected, but 1 can enter scores, total hits and facet counts from this collector. Java wraps the positive or builds a tree with the exclusion.

**Limits and tradeoffs**  
The earlier TopScores branch and the nonbatch fallback avoid this exact defect. A bare unprepared leaf may reject the value source. This witness does not establish a standalone count() error. A hot set or profiling can alter dispatch. Combined top hits and facets requests Complete even for small K. No claim about external plugin reachability.

**History and rationale**  
fdcbd8d08 sought fewer virtual calls per value-source batch. 24bb281ae preserved already built children in the fallback. No reason found to bypass exclusions.

**Follow-up**  
Return the positive scorer to the common wrapper or gate on no prohibitions. Compare cold and warm, two prohibited terms, score modes, facet buckets and live deletions.

**Java** · BooleanScorerSupplier.java L241 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L241`) · BooleanScorerSupplier.java L136 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L136`)

**Rust** · bulk.rs L2017 (`crates/lucene-search/src/exec/bulk.rs#L2017`) · bulk.rs L2038 (`crates/lucene-search/src/exec/bulk.rs#L2038`) · bulk.rs L2370 (`crates/lucene-search/src/exec/bulk.rs#L2370`) · function.rs L356 (`crates/lucene-search/src/exec/function.rs#L356`) · leaf.rs L252 (`crates/lucene-search/src/exec/leaf.rs#L252`) · mod.rs L359 (`crates/lucene-search/src/exec/mod.rs#L359`) · bulk_scorer.rs L1456 (`crates/lucene-search/src/bulk_scorer.rs#L1456`) · facets_collector.rs L809 (`crates/lucene-facet/src/facets_collector.rs#L809`) · index_searcher.rs L673 (`crates/lucene-search/src/index_searcher.rs#L673`) · lib.rs L2734 (`crates/lucene-search/src/lib.rs#L2734`) · bulk.rs L1967 (`crates/lucene-search/src/exec/bulk.rs#L1967`) · function.rs L58 (`crates/lucene-search/src/exec/function.rs#L58`) · mod.rs L1419 (`crates/lucene-search/src/function/mod.rs#L1419`) · multi_segment.rs L1010 (`crates/lucene-search/src/multi_segment.rs#L1010`) · values_source.rs L656 (`crates/lucene-search/src/values_source.rs#L656`) · query.rs L1801 (`crates/lucene-search/src/query.rs#L1801`) · build.rs L1309 (`crates/lucene-search/src/exec/build.rs#L1309`) · bulk.rs L2483 (`crates/lucene-search/src/exec/bulk.rs#L2483`) · bulk_scorer.rs L1511 (`crates/lucene-search/src/bulk_scorer.rs#L1511`) · facets_collector.rs L871 (`crates/lucene-facet/src/facets_collector.rs#L871`) · collector.rs L271 (`crates/lucene-search/src/collector.rs#L271`)

**History** · [fdcbd8d08](history.md#rev-fdcbd8d08) · [24bb281ae](history.md#rev-24bb281ae)

---

<a id="s36"></a>
### S36 · Distinct function filters can reuse the same result

**core** · **P0** · Reviewed by `search_challenge`, `analysis_review`

Use a scored Boolean root on the same open reader, one eligible 20000-doc segment, no deletions, default cache budget, MUST A on 100 docs and at least 100 requested hits. Warm FILTER FunctionMatch(constant(1), x > 0) for five eligible policy uses, then use x < 0 before eviction. Java includes the predicate in equality. Rust's memo checks predicate identity, but on a memo miss formats only the source. Both serialized keys are identical. The segment map can return the old 100 hits instead of zero, or cache an empty result in the reverse order.

**Limits and tradeoffs**  
Five policy uses need not mean five public calls. The lead-cost admission check for IndexOrDocValues does not exclude this ordinary function child. The cached child contains all 20000 documents or none before the conjunction. A non-cacheable source avoids the collision. In particular the engine PainlessScoreSource disables caching. Do not claim a general OpenSearch failure. A separate whole-Boolean count cache can omit the predicate with a four-use composite policy if all children are eligible and the cache path is reached.

**History and rationale**  
2f9c6853d targeted repeated non-scoring filters. 951494268 added function queries. c3a675c0d amortized hashing. ed0f96664 records analogous debug-key corrections for other query types. No rationale for losing identity.

**Follow-up**  
Disable result caching transitively for opaque predicates until keys retain exact semantic identity. Compare both orders across child and whole-query caches, disabled caching and reopen. Avoid reusable pointer addresses as persistent keys.

**Java** · FunctionMatchQuery.java L119 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L119`) · LRUQueryCache.java L727 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L727`)

**Rust** · queries.rs L252 (`crates/lucene-search/src/function/queries.rs#L252`) · values_source.rs L656 (`crates/lucene-search/src/values_source.rs#L656`) · segment_cacheable.rs L72 (`crates/lucene-search/src/segment_cacheable.rs#L72`) · cache.rs L492 (`crates/lucene-search/src/exec/cache.rs#L492`) · cache.rs L553 (`crates/lucene-search/src/exec/cache.rs#L553`) · cache.rs L788 (`crates/lucene-search/src/exec/cache.rs#L788`) · painless_score.rs L1600 (`crates/lucene-engine/src/painless_score.rs#L1600`) · mod.rs L1626 (`crates/lucene-search/src/function/mod.rs#L1626`) · query_cache.rs L505 (`crates/lucene-search/src/query_cache.rs#L505`) · values_source.rs L668 (`crates/lucene-search/src/values_source.rs#L668`) · build.rs L1414 (`crates/lucene-search/src/exec/build.rs#L1414`) · build.rs L1404 (`crates/lucene-search/src/exec/build.rs#L1404`) · cache.rs L592 (`crates/lucene-search/src/exec/cache.rs#L592`) · cache.rs L1041 (`crates/lucene-search/src/exec/cache.rs#L1041`) · directory_reader.rs L3529 (`crates/lucene-search/src/directory_reader.rs#L3529`) · open_postings.rs L140 (`crates/lucene-search/src/directory_reader/open_postings.rs#L140`) · query_cache.rs L530 (`crates/lucene-search/src/query_cache.rs#L530`) · queries.rs L258 (`crates/lucene-search/src/function/queries.rs#L258`) · build.rs L1068 (`crates/lucene-search/src/exec/build.rs#L1068`) · lib.rs L2371 (`crates/lucene-search/src/lib.rs#L2371`) · segment_cacheable.rs L40 (`crates/lucene-search/src/segment_cacheable.rs#L40`)

**History** · [2f9c6853d](history.md#rev-2f9c6853d) · [951494268](history.md#rev-951494268) · [c3a675c0d](history.md#rev-c3a675c0d) · [ed0f96664](history.md#rev-ed0f96664)

---

## P1

<a id="ana01"></a>
### ANA01 · Analyzer pools can retain remote worker components after close

**core** · **P1** · Reviewed by `analysis_review`, `search_challenge`

Java close releases cross-thread hard references. Rust removes the closing thread's entry. Other workers retain strong components under weak owner identities. They linearly search owners on take and return. After owner death, pruning happens on inserting a new owner, not reusing an existing one.

**Limits and tradeoffs**  
Workers exiting release their storage. A still-owned closed analyzer may survive pruning. Java object reclamation is also deferred. No data race or unbounded leak is asserted. The per-field map itself is hashed. Long-lived workers with many analyzers and large component buffers are the concern.

**History and rationale**  
9f8d58c59 replaced shared synchronization with local pools. Lower contention trades against cleanup and searches through owners.

**Follow-up**  
Preserve the uncontended common case. Consider periodic stale-owner checks and byte limits. Inspect workers after cross-thread close, drop and continued use of a different existing analyzer.

**Java** · Analyzer.java L153 (`java/core/src/java/org/apache/lucene/analysis/Analyzer.java#L153`) · Analyzer.java L332 (`java/core/src/java/org/apache/lucene/analysis/Analyzer.java#L332`) · CloseableThreadLocal.java L122 (`java/core/src/java/org/apache/lucene/util/CloseableThreadLocal.java#L122`)

**Rust** · analyzer.rs L300 (`crates/lucene-analysis/src/analyzer.rs#L300`) · analyzer.rs L485 (`crates/lucene-analysis/src/analyzer.rs#L485`) · analyzer.rs L517 (`crates/lucene-analysis/src/analyzer.rs#L517`) · analyzer.rs L537 (`crates/lucene-analysis/src/analyzer.rs#L537`) · analyzer.rs L897 (`crates/lucene-analysis/src/analyzer.rs#L897`)

**History** · [9f8d58c59](history.md#rev-9f8d58c59)

---

<a id="dv01"></a>
### DV01 · First disk skipper lookup initializes unrelated fields

**core** · **P1** · Reviewed by `index_review`, `search_challenge`

Java slices a requested skipper and advances incrementally. The Rust first eligible request loops format sources and field infos, decoding every matching skipper, interval and level into a shared map. Work includes sources × fields plus all decoded records. The get, build, set sequence permits overlapping first builds.

**Limits and tradeoffs**  
Warm reuse can help repeated sorts and ranges. Hidden, updated and already encoded fields have earlier paths. Missing requested metadata can still trigger the cold scan. Reopen and concurrent cold access amplify peaks. This is duplicate work, not a data race.

**History and rationale**  
3900ee231 describes lazy opening. Current implementation defers the map as a unit. 34ccc1c63 reorganized this code. Parser simplicity explains a full decode more clearly than all-field initialization.

**Follow-up**  
Use per-field initialization and metadata-first bounds. Check absent and globally disjoint ranges, many unused indexed fields and first-touch concurrency.

**Java** · Lucene90DocValuesProducer.java L2611 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L2611`) · Lucene90DocValuesProducer.java L2635 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L2635`)

**Rust** · ranges.rs L477 (`crates/lucene-search/src/exec/ranges.rs#L477`) · doc_values_access.rs L263 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L263`) · doc_values_access.rs L304 (`crates/lucene-search/src/directory_reader/doc_values_access.rs#L304`) · doc_values.rs L1081 (`crates/lucene-codecs/src/doc_values.rs#L1081`) · directory_reader.rs L197 (`crates/lucene-search/src/directory_reader.rs#L197`)

**History** · [3900ee231](history.md#rev-3900ee231) · [34ccc1c63](history.md#rev-34ccc1c63)

---

<a id="idx01"></a>
### IDX01 · Sorted merge rescans every input for each live output

**core** · **P1** · Reviewed by `index_review`, `search_challenge`

Java uses a priority queue and monotonic packed mappings. Rust walks S source slots per live doc plus a final pass, including exhausted sources, and emits an explicit source-ID pair list. A same-partition force merge to one can exceed normal fan-in. For 100M live docs and 100 sources the loop examines about ten billion slots. Comparison counts depend on active heads.

**Limits and tradeoffs**  
A small fixed fan-in can favor the simple scan. Rust skips deleted inputs while Java maps all D docs. Compare Θ(live × S) slot checks with O(D log S) queue work, without claiming a measured regression. Only sorted merges pay this mechanism. Concurrent searches can compete for bandwidth.

**History and rationale**  
The initial port and later alignment comments motivate the scan by small ordinary merges. That assumption is not a hard force-merge limit.

**Follow-up**  
Retain a small-S path and consider a heap or ordered runs above it. Verify stable ties, deleted docs, parent blocks and already-sorted segments at S=2,10,64,128.

**Java** · MultiSorter.java L87 (`java/core/src/java/org/apache/lucene/index/MultiSorter.java#L87`) · MultiSorter.java L121 (`java/core/src/java/org/apache/lucene/index/MultiSorter.java#L121`)

**Rust** · merge.rs L2186 (`crates/lucene-index/src/merge.rs#L2186`) · merge.rs L2205 (`crates/lucene-index/src/merge.rs#L2205`) · write_merged.rs L1193 (`crates/lucene-index/src/merge/write_merged.rs#L1193`) · merge_policy.rs L1074 (`crates/lucene-index/src/merge_policy.rs#L1074`) · index_writer.rs L10429 (`crates/lucene-index/src/index_writer.rs#L10429`)

**History** · [2e0a4a51e](history.md#rev-2e0a4a51e) · [eb76a889c](history.md#rev-eb76a889c)

---

<a id="phr01"></a>
### PHR01 · Rare-lead exact phrase scoring changes duplicate frequency

**core** · **P1** · Reviewed by `index_review`, `search_challenge`

Use one segment, zero slop, phrase a b and complete scoring. Index (a,a,b) with position increments (1,0,1), then (a), then (a,b). Both writers allow the zero delta. Java's comparator sorts by query position despite its docFreq comment. Matching advances a twice and reuses aligned b, giving frequency 2 on the first doc. Rust orders by local cost, leads with b at DF 2 versus 3, and exhausts its only position after one match. Frequency 1 can change BM25 and rank.

**Limits and tradeoffs**  
Both still match the document. The scored lazy tree and direct eligible exact pair both use a cost-ordered lead. No pruning is needed to see this. Segment layout and singleton fallback can change dispatch. Do not extend to sloppy matching, no-score filters or every phrase API.

**History and rationale**  
Cost ordering helps sparse intersections and deferral avoids unused work. These changes couple the document lead to positional multiplicity. No evidence that different duplicate semantics were intended.

**Follow-up**  
Retain the cheap document lead and use the Java lead for position multiplicity. Review frequency upper bounds before changing pruning. Compare stacked tokens on either slot, inverted DFs, singleton fallback, equal costs and ties.

**Java** · PhraseQuery.java L380 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L380`) · PhraseQuery.java L541 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L541`) · ExactPhraseMatcher.java L62 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L62`) · ExactPhraseMatcher.java L148 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L148`) · PhraseScorer.java L54 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L54`) · PhraseScorer.java L84 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L84`) · IndexingChain.java L1932 (`java/core/src/java/org/apache/lucene/index/IndexingChain.java#L1932`) · FreqProxTermsWriterPerField.java L196 (`java/core/src/java/org/apache/lucene/index/FreqProxTermsWriterPerField.java#L196`) · Lucene104PostingsWriter.java L304 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsWriter.java#L304`)

**Rust** · inverter.rs L398 (`crates/lucene-index/src/inverter.rs#L398`) · postings_writer.rs L2284 (`crates/lucene-codecs/src/postings_writer.rs#L2284`) · postings_writer.rs L3029 (`crates/lucene-codecs/src/postings_writer.rs#L3029`) · build.rs L554 (`crates/lucene-search/src/exec/build.rs#L554`) · phrase.rs L215 (`crates/lucene-search/src/exec/phrase.rs#L215`) · phrase.rs L429 (`crates/lucene-search/src/exec/phrase.rs#L429`) · phrase.rs L610 (`crates/lucene-search/src/exec/phrase.rs#L610`) · phrase_scorer.rs L393 (`crates/lucene-search/src/phrase_scorer.rs#L393`) · phrase_scorer.rs L423 (`crates/lucene-search/src/phrase_scorer.rs#L423`) · lib.rs L2604 (`crates/lucene-search/src/lib.rs#L2604`) · phrase_search.rs L584 (`crates/lucene-search/src/phrase_search.rs#L584`) · phrase_scorer.rs L58 (`crates/lucene-search/src/phrase_scorer.rs#L58`) · phrase_scorer.rs L175 (`crates/lucene-search/src/phrase_scorer.rs#L175`)

**History** · [94663b11d](history.md#rev-94663b11d) · [a7119ad47](history.md#rev-a7119ad47) · [4bc4af6b8](history.md#rev-4bc4af6b8) · [4e5d6dbe3](history.md#rev-4e5d6dbe3) · [e35aa0fcb](history.md#rev-e35aa0fcb)

---

<a id="s03"></a>
### S03 · Configured timeout bypassed by sorted entry points

**core** · **P1** · Reviewed by `search_challenge`

With a nonempty query and an always-expired IndexSearcher timeout, ordinary collection consults the wrapper. search_sorted and search_sorted_counting_all reach the field driver with no such context. search_with_statistics also skips the normal timeout test. Java sorted collection goes through search(manager) and the wrapper.

**Limits and tradeoffs**  
The reviewer traced timeout state into the ordinary path and checked its absence from each named driver. Explicit statistics is a Rust API. An independent host deadline could intervene. Continued expensive work can occupy workers used by other requests.

**History and rationale**  
378ce9539 added sorted execution. d3f326980 describes a general timeout contract. No exception for these routes was found.

**Follow-up**  
Carry cancellation and partial-result state into each driver. Compare already-expired and mid-leaf cancellation, retained hits and the no-timeout fast path.

**Java** · IndexSearcher.java L725 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L725`) · IndexSearcher.java L854 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L854`)

**Rust** · index_searcher.rs L480 (`crates/lucene-search/src/index_searcher.rs#L480`) · index_searcher.rs L521 (`crates/lucene-search/src/index_searcher.rs#L521`) · index_searcher.rs L401 (`crates/lucene-search/src/index_searcher.rs#L401`) · top_field.rs L4908 (`crates/lucene-search/src/top_field.rs#L4908`)

**History** · [378ce9539](history.md#rev-378ce9539) · [d3f326980](history.md#rev-d3f326980)

---

<a id="s29"></a>
### S29 · Counting materializes expanded term lists

**core** · **P1** · Reviewed by `search_challenge`

A broad prefix, wildcard or regexp in an eligible count plan can retain every expanded term and seek state, sometimes for several legs, before the density test. A rejected plan can enumerate again. One million 20-byte keys require at least 19.1 MiB just for content. Java and the ordinary Rust blended path can stream.

**Limits and tradeoffs**  
Reviewer confirmed the bitmap gate precedes collection. A field-covering term stops early. Inputs with few expansions do not show this growth. Matches and explanation APIs can require more information.

**History and rationale**  
956084f52 had already addressed retaining terms on the regular path. 0ed2584b6 targeted dense count unions. 2c2c56f54 introduced the covering-term stop.

**Follow-up**  
Bound sampling and stream into the selected plan. Preserve reporting APIs. Compare distinct vocabulary at fixed matched-doc count and record peak live expansion bytes.

**Java** · MultiTermQueryConstantScoreBlendedWrapper.java L75 (`java/core/src/java/org/apache/lucene/search/MultiTermQueryConstantScoreBlendedWrapper.java#L75`)

**Rust** · weight_count.rs L424 (`crates/lucene-search/src/weight_count.rs#L424`) · weight_count.rs L610 (`crates/lucene-search/src/weight_count.rs#L610`) · lib.rs L613 (`crates/lucene-search/src/lib.rs#L613`)

**History** · [0ed2584b6](history.md#rev-0ed2584b6) · [2c2c56f54](history.md#rev-2c2c56f54)

---

<a id="s32"></a>
### S32 · Live mask defeats sparse pair counting

**core** · **P1** · Reviewed by `search_challenge`

On a cold 100M-doc binary leaf with A on ten docs and B on 50M, compare count(A AND B) with and without one unrelated deletion. Without a mask the smaller DF controls skipping. With a mask the larger DF controls the switch. The window loop traverses 24,415 windows even after rare candidates end. Both sparse lists instead merge through exhaustion.

**Limits and tradeoffs**  
Reviewer confirmed the earlier dense planner declines plain two-term pairs. Requires known maxDoc at least 1024, valid mask and a miss or disabled cache. Java can use a rare lead. OR genuinely needs both sides. Ranked top hits take other paths.

**History and rationale**  
170fa36f9 introduced direct pair counting to avoid scorer overhead. The shared masked switch is a poor fit for skewed intersections.

**Follow-up**  
Select by operation. Probe only live A candidates for A minus B, and the cheaper side for AND. Preserve dense and OR paths. Check visited windows and cursor advances at maxDoc/32.

**Java** · ConjunctionDISI.java L171 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L171`) · DenseConjunctionBulkScorer.java L66 (`java/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java#L66`)

**Rust** · weight_count.rs L777 (`crates/lucene-search/src/weight_count.rs#L777`) · weight_count.rs L894 (`crates/lucene-search/src/weight_count.rs#L894`) · weight_count.rs L531 (`crates/lucene-search/src/weight_count.rs#L531`)

**History** · [170fa36f9](history.md#rev-170fa36f9)

---

<a id="s34"></a>
### S34 · Range count can discard a cheap doc-values alternative

**core** · **P1** · Reviewed by `search_challenge`

For rare A AND IndexOrDocValues(broad long point range, equivalent DV range), the count helper unwraps to the index. When the range is non-universal and bitmap admission succeeds, it can materialize all range bits before probing A. Java can choose DV if index cost shifted by three exceeds lead cost.

**Limits and tradeoffs**  
The reviewer distinguished a direct point query, which can also materialize in Java. Both index and DV suppliers must exist. Narrow ranges above 262144 docs may decline. Full bitsets can still help dense terms.

**History and rationale**  
170fa36f9 explicitly reached through wrappers to catch host range forms. 0ed2584b6 broadened bitmap eligibility.

**Follow-up**  
Preserve the wrapper cost choice through count planning. Compare rare and common terms under a broad range with and without DV and a valid live mask.

**Java** · IndexOrDocValuesQuery.java L183 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L183`)

**Rust** · weight_count.rs L841 (`crates/lucene-search/src/weight_count.rs#L841`) · weight_count.rs L866 (`crates/lucene-search/src/weight_count.rs#L866`) · ranges.rs L1218 (`crates/lucene-search/src/exec/ranges.rs#L1218`) · weight_count.rs L318 (`crates/lucene-search/src/weight_count.rs#L318`)

**History** · [170fa36f9](history.md#rev-170fa36f9) · [0ed2584b6](history.md#rev-0ed2584b6)

---

<a id="s37"></a>
### S37 · Uncacheable wide keys can outlive requests

**core** · **P1** · Reviewed by `search_challenge`

On eligible leaves the thread-local memo retains up to eight cloned clauses and formatted strings. Formatting and usage recording precede the cacheability return. A wide Boolean or a large nested term set may occupy substantial memory without a result ever being admitted.

**Limits and tradeoffs**  
Reviewer checked cache-disabled, never-cache and small-leaf exits. The count path also clones the whole query. Retention is bounded in entries, not bytes, and independent of the node result budget.

**History and rationale**  
c3a675c0d reduced repeated hashing. dbb3e19d3 enabled cached counts. Thread-local reuse is beneficial for small repeated clauses.

**Follow-up**  
Budget memo bytes and bypass oversized keys before formatting. Preserve desired policy sampling. Check long-lived workers after switching from wide to tiny requests.

**Java** · LRUQueryCache.java L727 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L727`)

**Rust** · cache.rs L527 (`crates/lucene-search/src/exec/cache.rs#L527`) · cache.rs L542 (`crates/lucene-search/src/exec/cache.rs#L542`) · cache.rs L774 (`crates/lucene-search/src/exec/cache.rs#L774`) · lib.rs L2375 (`crates/lucene-search/src/lib.rs#L2375`) · bit_set_pool.rs L31 (`crates/lucene-search/src/bit_set_pool.rs#L31`)

**History** · [c3a675c0d](history.md#rev-c3a675c0d) · [dbb3e19d3](history.md#rev-dbb3e19d3) · [cc90801a9](history.md#rev-cc90801a9)

---

<a id="s38"></a>
### S38 · Oversized result can be built then rejected repeatedly

**core** · **P1** · Reviewed by `search_challenge`

The general cache miss path collects outside the lock before testing the entry charge. A dense 200M-doc set needs about 23.84 MiB of bits, above the 16 MiB segment cap. Repeated eligible misses may rebuild it. Concurrent builders can overlap and reduce available memory for other requests.

**Limits and tradeoffs**  
Reviewer checked Java preflight uses reader-wide maxDoc and its own budget. It does not always refuse this exact size. Exclusion masks have a separate precheck. Some scorers can reuse bits. This is a peak-allocation exposure, not a persistent leak.

**History and rationale**  
ed0f96664 revised cache behavior. eafce08e1 added a guarded mask path. No justification found for charging only after general collection.

**Follow-up**  
Reserve before dense promotion, with a bounded sparse alternative. Check rejected insertions, concurrent cold misses and active bytes separately from retained bytes.

**Java** · LRUQueryCache.java L526 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L526`) · LRUQueryCache.java L779 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L779`)

**Rust** · cache.rs L683 (`crates/lucene-search/src/exec/cache.rs#L683`) · cache.rs L802 (`crates/lucene-search/src/exec/cache.rs#L802`) · cache.rs L943 (`crates/lucene-search/src/exec/cache.rs#L943`) · cache.rs L1010 (`crates/lucene-search/src/exec/cache.rs#L1010`)

**History** · [ed0f96664](history.md#rev-ed0f96664) · [eafce08e1](history.md#rev-eafce08e1)

---

<a id="sbx01"></a>
### SBX01 · Point multi-range queries retain duplicates until sorting

**sandbox** · **P1** · Reviewed by `index_review`, `analysis_review`

Java uses a DocIdSetBuilder that can switch to bits above maxDoc shifted by seven. On a partial unsaturated leaf Rust appends IDs per matching point, sorts, deduplicates and then checks live documents. Ten million matching occurrences on one million docs need at least 38.1 MiB of IDs versus about 122 KiB of dense bit payload.

**Limits and tradeoffs**  
These are component sizes, not total process memory. Both have an all-doc shortcut. Exclude doc-values variants. Reserve hints do not cap the final vector. Sparse single-valued inputs may favor vectors.

**History and rationale**  
1eaa1b154 ported multi-range queries. No recorded reason for retaining every duplicate was located. The median-based range tree itself follows Lucene.

**Follow-up**  
Promote to a bitset when occurrence bytes exceed an appropriate threshold. Compare sparse, dense, heavily multivalued, deleted and fully covered leaves.

**Java** · MultiRangeQuery.java L261 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/MultiRangeQuery.java#L261`) · MultiRangeQuery.java L353 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/MultiRangeQuery.java#L353`) · DocIdSetBuilder.java L187 (`java/core/src/java/org/apache/lucene/util/DocIdSetBuilder.java#L187`) · DocIdSetBuilder.java L222 (`java/core/src/java/org/apache/lucene/util/DocIdSetBuilder.java#L222`)

**Rust** · multi_range_query.rs L200 (`crates/lucene-sandbox/src/search/multi_range_query.rs#L200`) · multi_range_query.rs L254 (`crates/lucene-sandbox/src/search/multi_range_query.rs#L254`) · multi_range_query.rs L289 (`crates/lucene-sandbox/src/search/multi_range_query.rs#L289`) · mod.rs L271 (`crates/lucene-search/src/document/mod.rs#L271`)

**History** · [1eaa1b154](history.md#rev-1eaa1b154)

---

<a id="spn01"></a>
### SPN01 · Unordered compact span pairs advance a different clause on a tie

**queries** · **P1** · Reviewed by `analysis_review`, `search_challenge`

Unordered near, slop zero, A on positions 2 and 3, B on 1 and 2, A first. Java advances the previous heap head B on an equal start and end. It emits 1,3) and [2,3) then exhausts B. Compact Clause::Span advances A on the tie and adds [2,4). The summed frequency changes from 1/3 + 1/2 to 1/3 + 1/2 + 1/3. BM25 ordering can change.

**Limits and tradeoffs**  
Both match. The eligible SpanNode pair uses the other flag and preserves this Java behavior. An existing helper assertion distinguishes flags by inspection. No statement about ordered or nested paths. Both pair walks are linear in consumed positions. Rust also holds position buffers and result lists.

**History and rationale**  
The pair specialization and later SpanNode routing distinguish two tie policies. No general speed reason requires the compact policy.

**Follow-up**  
Share the heap-head rule where Java parity is intended. Check both input orders, duplicate positions, ordered and unordered paths, score and hit membership separately.

**Java** · [SpanNearQuery.java L219 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L219`) · NearSpansUnordered.java L54 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L54`) · NearSpansUnordered.java L102 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L102`) · NearSpansUnordered.java L127 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L127`) · PriorityQueue.java L317 (`java/core/src/java/org/apache/lucene/util/PriorityQueue.java#L317`) · SpanScorer.java L88 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanScorer.java#L88`) · TermSpans.java L99 (`java/queries/src/java/org/apache/lucene/queries/spans/TermSpans.java#L99`)

**Rust** · query.rs L946 (`crates/lucene-search/src/query.rs#L946`) · build.rs L373 (`crates/lucene-search/src/exec/build.rs#L373`) · span.rs L349 (`crates/lucene-search/src/exec/span.rs#L349`) · span.rs L495 (`crates/lucene-search/src/exec/span.rs#L495`) · span.rs L685 (`crates/lucene-search/src/exec/span.rs#L685`) · span.rs L711 (`crates/lucene-search/src/exec/span.rs#L711`) · span.rs L827 (`crates/lucene-search/src/exec/span.rs#L827`) · span.rs L959 (`crates/lucene-search/src/exec/span.rs#L959`) · spans.rs L336 (`crates/lucene-search/src/exec/spans.rs#L336`)

**History** · [536939dfa](history.md#rev-536939dfa) · [f272cb854](history.md#rev-f272cb854) · [35fed5e71](history.md#rev-35fed5e71)

---

<a id="sto01"></a>
### STO01 · Direct Arrow table open can read whole index files

**core** · **P1** · Reviewed by `index_review`, `search_challenge`

Java's 64-bit FSDirectory.open selects mmap. The direct Rust Arrow entry opens an FsDirectory-backed reader before column projection. Its file open uses fs::read. An opened compound file can therefore occupy its whole size in owned bytes and the snapshot holds the reader.

**Limits and tradeoffs**  
Arrow is a Rust extension. This is a storage comparison only. Slices share a single backing allocation per opened compound file. Independent opens can multiply it. The result does not describe all OpenSearch or paged paths, or every file on disk.

**History and rationale**  
The direct open appeared in f56a9ecf4. d061ff880 handles soft deletes. No explicit memory justification for this backend was located.

**Follow-up**  
Evaluate the existing mmap backend subject to immutable file lifetime guarantees. Compare narrow projections, compound and loose files, repeated opens and snapshot release.

**Java** · FSDirectory.java L156 (`java/core/src/java/org/apache/lucene/store/FSDirectory.java#L156`)

**Rust** · arrow_source.rs L174 (`crates/lucene-ffi/src/arrow_source.rs#L174`) · arrow_source.rs L261 (`crates/lucene-ffi/src/arrow_source.rs#L261`) · directory.rs L1491 (`crates/lucene-store/src/directory.rs#L1491`) · directory.rs L1628 (`crates/lucene-store/src/directory.rs#L1628`) · directory_reader.rs L2555 (`crates/lucene-search/src/directory_reader.rs#L2555`) · directory_reader.rs L2659 (`crates/lucene-search/src/directory_reader.rs#L2659`) · snapshot.rs L25 (`crates/lucene-sql/src/snapshot.rs#L25`)

**History** · [f56a9ecf4](history.md#rev-f56a9ecf4) · [d061ff880](history.md#rev-d061ff880)

---

<a id="sug01"></a>
### SUG01 · Dictionary delimiter and error timing differ

**suggest** · **P1** · Reviewed by `analysis_review`

Java splits each line using a regular expression. Rust treats a nonempty delimiter literally. With delimiter [,] and line apple,7, Java reads apple with weight 7 and Rust reads apple,7 with default weight 1. Rust prepares all entries before yielding the first. A malformed later line therefore fails earlier.

**Limits and tradeoffs**  
The default tab and ordinary literal delimiters agree. This concerns dictionary loading and affects downstream terms and ranking, not previously built lookups. Eager memory grows with the whole input.

**History and rationale**  
The port documents the literal delimiter and eager replay. History establishes the change, without demonstrating equivalence for custom regex delimiters.

**Follow-up**  
Offer an explicit compatible mode or reject unsupported syntax. Check escaped delimiters, trailing empties, invalid second rows and peak load memory.

**Java** · FileDictionary.java L95 (`java/suggest/src/java/org/apache/lucene/search/suggest/FileDictionary.java#L95`) · FileDictionary.java L128 (`java/suggest/src/java/org/apache/lucene/search/suggest/FileDictionary.java#L128`) · FileDictionary.java L167 (`java/suggest/src/java/org/apache/lucene/search/suggest/FileDictionary.java#L167`)

**Rust** · dictionary.rs L111 (`crates/lucene-suggest/src/dictionary.rs#L111`) · dictionary.rs L177 (`crates/lucene-suggest/src/dictionary.rs#L177`) · dictionary.rs L240 (`crates/lucene-suggest/src/dictionary.rs#L240`) · dictionary.rs L268 (`crates/lucene-suggest/src/dictionary.rs#L268`)

**History** · [1dbed7c72](history.md#rev-1dbed7c72)

---

<a id="sug02"></a>
### SUG02 · Completion lookup construction requires in-memory sorts

**suggest** · **P1** · Reviewed by `analysis_review`

Java uses OfflineSorter and ExternalRefSorter through a configurable directory. Rust collects all score-prefixed entries and iterates that still-live vector into another in-memory sorter with bucket-prefixed bytes. At 10M keys of 20 bytes, the two byte payloads alone approach 450M bytes before headers and capacity.

**Limits and tradeoffs**  
The Java directory can be RAM-backed too. The separate Rust builder accepts a sorter, but this lookup constructs its own. Build or refresh affects neighbors under memory pressure. No steady-state lookup penalty follows.

**History and rationale**  
The initial port chose equal byte ordering in memory. Small inputs can avoid temporary-file overhead. No measured crossover for large vocabularies is asserted.

**Follow-up**  
Support replay or external runs with a memory bound. Compare equal-weight bucket ties and serialized outcomes, with temporary-space and heap limits.

**Java** · FSTCompletionLookup.java L165 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/FSTCompletionLookup.java#L165`) · FSTCompletionLookup.java L199 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/FSTCompletionLookup.java#L199`)

**Rust** · fst_completion.rs L77 (`crates/lucene-suggest/src/fst_completion.rs#L77`) · fst_completion.rs L411 (`crates/lucene-suggest/src/fst_completion.rs#L411`) · fst_completion.rs L529 (`crates/lucene-suggest/src/fst_completion.rs#L529`) · fst_completion.rs L544 (`crates/lucene-suggest/src/fst_completion.rs#L544`) · fst_completion.rs L558 (`crates/lucene-suggest/src/fst_completion.rs#L558`)

**History** · [1dbed7c72](history.md#rev-1dbed7c72)

---

<a id="vec01"></a>
### VEC01 · Ordinary HNSW graph walks reserve dense visited bits

**core** · **P1** · Reviewed by `index_review`, `search_challenge`

Java selects sparse storage when estimated visits fall below graph size shifted right by seven. The Rust graph walker creates a dense word array plus a touched-word log. At 100M ordinals and K=10 the dense payload alone is 11.92 MiB per active search, about 381 MiB for 32 such walks.

**Limits and tradeoffs**  
Java sparse blocks still have a directory. A zeroed allocation need not be fully resident. Restrict to ordinary eligible graph search. Brute force, filtered strategies and graph construction have different economics. Dense sets may be faster with broad visits.

**History and rationale**  
56efe64f5 targeted efficient reuse and reset in the graph builder. Logging touched words reduces clearing but does not remove the initial reservation in the fresh searcher path.

**Follow-up**  
Separate build and query policies. Compare small K, broad K and concurrent leaves with allocated versus resident bytes. Preserve visited semantics and tie order.

**Java** · HnswGraphSearcher.java L68 (`java/core/src/java/org/apache/lucene/util/hnsw/HnswGraphSearcher.java#L68`) · HnswGraphSearcher.java L148 (`java/core/src/java/org/apache/lucene/util/hnsw/HnswGraphSearcher.java#L148`) · SparseFixedBitSet.java L45 (`java/core/src/java/org/apache/lucene/util/SparseFixedBitSet.java#L45`)

**Rust** · vector_query.rs L262 (`crates/lucene-search/src/vector_query.rs#L262`) · hnsw_vectors.rs L1490 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1490`) · hnsw_vectors.rs L1516 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1516`) · hnsw.rs L1139 (`crates/lucene-codecs/src/hnsw.rs#L1139`) · hnsw.rs L1179 (`crates/lucene-codecs/src/hnsw.rs#L1179`) · fixed_bit_set.rs L174 (`crates/lucene-util/src/fixed_bit_set.rs#L174`)

**History** · [56efe64f5](history.md#rev-56efe64f5)

---

<a id="vec02"></a>
### VEC02 · An exitable vector reader can switch graph search to an ordinal scan

**core** · **P1** · Reviewed by `analysis_review`

Java delegates through timeout-aware accepted docs. Rust's exitable filter uses wrapped values without segment delegation. A nearest-vector call without a segment reader scans ordinals and scores accepted values until its limit. Unlimited work can reach all vectors × dimension. With a small limit, accepted ordinal order and graph traversal can produce different candidates.

**Limits and tradeoffs**  
This is a route change. Exact exhaustive scanning can improve recall. Ordinary transparent filters can delegate. Sorted and composite wrappers have separate restrictions. No proof that a particular host activates the fallback or that all graph calls have fewer visits.

**History and rationale**  
Wrapper support protects transformed views. Blind delegation could skip timeout or filtering logic. A reason to disable graph traversal for every exitable reader was not established.

**Follow-up**  
Consider timeout-aware delegation preserving the accepted set. Compare small and unlimited limits, filtered late ordinals, identical values, timeout and transformed vector views.

**Java** · ExitableDirectoryReader.java L434 (`java/core/src/java/org/apache/lucene/index/ExitableDirectoryReader.java#L434`) · FilterLeafReader.java L368 (`java/core/src/java/org/apache/lucene/index/FilterLeafReader.java#L368`) · ParallelLeafReader.java L468 (`java/core/src/java/org/apache/lucene/index/ParallelLeafReader.java#L468`) · SortingCodecReader.java L585 (`java/core/src/java/org/apache/lucene/index/SortingCodecReader.java#L585`)

**Rust** · exitable.rs L155 (`crates/lucene-search/src/reader/exitable.rs#L155`) · exitable.rs L213 (`crates/lucene-search/src/reader/exitable.rs#L213`) · filter.rs L49 (`crates/lucene-search/src/reader/filter.rs#L49`) · filter.rs L175 (`crates/lucene-search/src/reader/filter.rs#L175`) · mod.rs L1138 (`crates/lucene-search/src/reader/mod.rs#L1138`) · knn_search.rs L430 (`crates/lucene-search/src/knn_search.rs#L430`) · knn_search.rs L449 (`crates/lucene-search/src/knn_search.rs#L449`)

**History** · [2066cf8ba](history.md#rev-2066cf8ba) · [774c47c43](history.md#rev-774c47c43) · [457465b92](history.md#rev-457465b92)

---

## P2

<a id="cache01"></a>
### CACHE01 · Standalone term cache builds dense bits even for sparse inputs

**core** · **P2** · Reviewed by `search_challenge`

Java chooses a representation from estimated cost before collection. Rust's standalone helper first collects matching IDs, fills a full bitset and only then can convert sparse entries below one percent to Roaring. One hit on 100M documents can require an 11.92 MiB intermediate bit payload.

**Limits and tradeoffs**  
The helper has caller-owned segment keys. Policy rejection can still leave a transient dense result. This is a distinct API from the main per-segment execution cache in S38. Dense sets benefit repeated membership checks.

**History and rationale**  
The initial representation exposes completed bitsets to the cache. No documented requirement to start dense for rare terms was found.

**Follow-up**  
Collect adaptively or choose from term metadata and live-mask semantics. Verify empty, sparse and dense results plus admission failures.

**Java** · LRUQueryCache.java L526 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L526`)

**Rust** · docid_set.rs L860 (`crates/lucene-search/src/docid_set.rs#L860`) · query_cache.rs L288 (`crates/lucene-search/src/query_cache.rs#L288`) · query_cache.rs L620 (`crates/lucene-search/src/query_cache.rs#L620`) · query_cache.rs L633 (`crates/lucene-search/src/query_cache.rs#L633`) · query_cache.rs L652 (`crates/lucene-search/src/query_cache.rs#L652`)

**History** · [eb76a889c](history.md#rev-eb76a889c)

---

<a id="cls01"></a>
### CLS01 · Cached word counts reserve space for all classes

**classification** · **P2** · Reviewed by `analysis_review`

Java stores nonzero class counts. Rust clones a C-element i32 vector for each eligible word accessed, even for sparse distributions. W warmed eligible words need at least 4WC bytes of counts. 100k words and 10k classes imply about 3.73 GiB.

**Limits and tradeoffs**  
Only eligible warmed words have full vectors. Both retain vocabulary state and can repeat all-zero lookups. Dense class distributions favor contiguous Rust arrays. This concerns the caching classifier, not all classification.

**History and rationale**  
The initial classifier port establishes the representation. Avoiding map overhead is plausible but not documented as the reason.

**Follow-up**  
Consider sparse-to-dense conversion. Compare low-class and many-label corpora with identical priors, missing counts and tie ordering.

**Java** · CachingNaiveBayesClassifier.java L150 (`java/classification/src/java/org/apache/lucene/classification/CachingNaiveBayesClassifier.java#L150`) · CachingNaiveBayesClassifier.java L184 (`java/classification/src/java/org/apache/lucene/classification/CachingNaiveBayesClassifier.java#L184`)

**Rust** · naive_bayes.rs L252 (`crates/lucene-classification/src/naive_bayes.rs#L252`) · naive_bayes.rs L324 (`crates/lucene-classification/src/naive_bayes.rs#L324`) · naive_bayes.rs L363 (`crates/lucene-classification/src/naive_bayes.rs#L363`)

**History** · [843b2efd6](history.md#rev-843b2efd6)

---

<a id="fac01"></a>
### FAC01 · Sparse taxonomy counts sort all touched ordinals at finish

**facet** · **P2** · Reviewed by `analysis_review`

Both select sparse counting with a collector, taxonomy at least 1024 and hits below floor(maxDoc/10). Rust can use direct columns or iterators. After rollup it copies K sparse keys and sorts, then probes the map in ordinal order on child scans. Java can iterate entries directly. A single subsequent value lookup still paid the finish cost.

**Limits and tradeoffs**  
Additional 4K bytes of keys and up to O(K log K) sorting work. Deterministic iteration can be useful. Dense counting and top tie rules are separate. Few documents may still contribute many categories.

**History and rationale**  
The port provides ordered sparse iteration. History records facet work and direct counting. No reason found to require eager preparation for single-value consumers.

**Follow-up**  
Defer ordered enumeration until requested. Check many categories per document, repeated child scans, rollups, tie order and value-only consumers.

**Java** · FastTaxonomyFacetCounts.java L72 (`java/facet/src/java/org/apache/lucene/facet/taxonomy/FastTaxonomyFacetCounts.java#L72`) · TaxonomyFacets.java L103 (`java/facet/src/java/org/apache/lucene/facet/taxonomy/TaxonomyFacets.java#L103`) · TaxonomyFacets.java L360 (`java/facet/src/java/org/apache/lucene/facet/taxonomy/TaxonomyFacets.java#L360`) · TaxonomyFacets.java L478 (`java/facet/src/java/org/apache/lucene/facet/taxonomy/TaxonomyFacets.java#L478`)

**Rust** · fast_taxonomy_facet_counts.rs L34 (`crates/lucene-facet/src/taxonomy/fast_taxonomy_facet_counts.rs#L34`) · fast_taxonomy_facet_counts.rs L154 (`crates/lucene-facet/src/taxonomy/fast_taxonomy_facet_counts.rs#L154`) · taxonomy_facets.rs L304 (`crates/lucene-facet/src/taxonomy/taxonomy_facets.rs#L304`) · taxonomy_facets.rs L501 (`crates/lucene-facet/src/taxonomy/taxonomy_facets.rs#L501`) · taxonomy_facets.rs L756 (`crates/lucene-facet/src/taxonomy/taxonomy_facets.rs#L756`)

**History** · [688e584ff](history.md#rev-688e584ff) · [0c4506da7](history.md#rev-0c4506da7)

---

<a id="grp01"></a>
### GRP01 · A short first pass can intern an entire group dictionary

**grouping** · **P2** · Reviewed by `index_review`, `analysis_review`

On an unmasked direct sorted dictionary, after more than 32 misses the first pass may walk all values when 64×misses or 8×known covers the value count. At 2048 values, 33 distinct misses can trigger the walk. Both IDs and values then own bytes for every unknown term. Java preprobes known groups but interns hits.

**Limits and tradeoffs**  
This trades random lookups for forward reads. It creates dictionary state, not extra result groups. The generic fallback links known terms only. Second pass and masked dictionaries differ. Many disjoint leaves can amplify retained keys.

**History and rationale**  
d415f0cae targeted dense grouping. 01ce80dd9 tuned further. The planner cannot see that the hit stream might end just after the switch.

**Follow-up**  
Separate ordinal scanning from permanent interning or use a remaining-work estimate. Compare 32 vs 33 misses with a short tail and all-groups scans.

**Java** · TermGroupSelector.java L53 (`java/grouping/src/java/org/apache/lucene/search/grouping/TermGroupSelector.java#L53`) · TermGroupSelector.java L84 (`java/grouping/src/java/org/apache/lucene/search/grouping/TermGroupSelector.java#L84`)

**Rust** · selector.rs L154 (`crates/lucene-grouping/src/selector.rs#L154`) · selector.rs L196 (`crates/lucene-grouping/src/selector.rs#L196`) · selector.rs L212 (`crates/lucene-grouping/src/selector.rs#L212`) · selector.rs L233 (`crates/lucene-grouping/src/selector.rs#L233`) · collectors.rs L201 (`crates/lucene-grouping/src/collectors.rs#L201`)

**History** · [d415f0cae](history.md#rev-d415f0cae) · [01ce80dd9](history.md#rev-01ce80dd9)

---

<a id="hl01"></a>
### HL01 · Interleaved span streams can cause quadratic offset shifts

**highlighter** · **P2** · Reviewed by `analysis_review`, `index_review`

Java merges spans by start position. Rust exhausts each span query then inserts unique offset pairs into sorted per-term vectors. For n repeats of a b a c with positive phrases a b and a c, processing a b first can move n(n−1)/2 pairs for a. Binary search accelerates lookup, not insertion.

**Limits and tradeoffs**  
Requires span-based highlighting without the weight-matches route and no insensitive a. Java can also shift on other disorder. Retained pairs remain linear. No result mismatch claimed.

**History and rationale**  
b9f8ad9a0 introduced this path. No rationale for omitting the ordered merge was found.

**Follow-up**  
Compare a heap merge or append then sort and deduplicate. Preserve identical offset pairs, overlap and occurrence frequency. Include a single short phrase as a control.

**Java** · PhraseHelper.java L264 (`java/highlighter/src/java/org/apache/lucene/search/uhighlight/PhraseHelper.java#L264`) · PhraseHelper.java L390 (`java/highlighter/src/java/org/apache/lucene/search/uhighlight/PhraseHelper.java#L390`)

**Rust** · strategies.rs L433 (`crates/lucene-highlighter/src/unified/strategies.rs#L433`) · phrase_helper.rs L244 (`crates/lucene-highlighter/src/unified/phrase_helper.rs#L244`) · phrase_helper.rs L371 (`crates/lucene-highlighter/src/unified/phrase_helper.rs#L371`)

**History** · [b9f8ad9a0](history.md#rev-b9f8ad9a0)

---

<a id="idx02"></a>
### IDX02 · Common prefixes can defeat inversion sort keys

**core** · **P2** · Reviewed by `index_review`, `search_challenge`

Java's radix strategy can skip known common bytes. Rust sorts prefix-and-ID pairs, then compares complete terms inside equal eight-byte-prefix runs. A scrambled run of M keys sharing P bytes can entail order P × M log M byte comparisons plus linear tuple scratch.

**Limits and tradeoffs**  
An effective prefix, ordered suffixes and optimized comparisons weaken this estimate. Java has comparison fallbacks too. Zero-padding collisions resolve on full bytes. No ordering defect established. Concurrent flushes multiply scratch.

**History and rationale**  
17a19db63 introduced hashed inversion and 616674dec covers the filtered sort. The design favors cheaply differentiated keys. That last motivation is an inference.

**Follow-up**  
Compare long structured identifiers, random strings and already ordered input. Consider prefix-aware fallback only for large tie runs.

**Java** · TermsHashPerField.java L114 (`java/core/src/java/org/apache/lucene/index/TermsHashPerField.java#L114`) · BytesRefHash.java L198 (`java/core/src/java/org/apache/lucene/util/BytesRefHash.java#L198`) · StringSorter.java L52 (`java/core/src/java/org/apache/lucene/util/StringSorter.java#L52`) · MSBRadixSorter.java L132 (`java/core/src/java/org/apache/lucene/util/MSBRadixSorter.java#L132`)

**Rust** · inverter.rs L267 (`crates/lucene-index/src/inverter.rs#L267`) · inverter.rs L279 (`crates/lucene-index/src/inverter.rs#L279`) · inverter.rs L579 (`crates/lucene-index/src/inverter.rs#L579`) · inverter.rs L710 (`crates/lucene-index/src/inverter.rs#L710`) · pending_postings.rs L1346 (`crates/lucene-index/src/index_writer/pending_postings.rs#L1346`)

**History** · [17a19db63](history.md#rev-17a19db63) · [616674dec](history.md#rev-616674dec)

---

<a id="join01"></a>
### JOIN01 · Unscored joins pay per ordinal even on sparse hits

**join** · **P2** · Reviewed by `analysis_review`, `index_review`

Java resolves term values during collection. The no-score nonnumeric Rust path initializes a bitset sized by leaf value count V and scans all its words at finish. A single matching value among 100M can imply 11.92 MiB of bits and about 1.56M word visits.

**Limits and tradeoffs**  
Ordered once-per-distinct lookup can win with high repetition. Leaf initialization and data type matter. The scored implementation has a different representation. No claim about global-ordinal joins.

**History and rationale**  
The join changes target repeated dictionary lookups and memory. The unscored strategy trades random reads for fixed per-leaf work.

**Follow-up**  
Choose sparse seen ordinals before switching to dense. Compare one hit, heavy reuse, missing values, multiple leaves and broad joins.

**Java** · TermsCollector.java L64 (`java/join/src/java/org/apache/lucene/search/join/TermsCollector.java#L64`) · TermsCollector.java L85 (`java/join/src/java/org/apache/lucene/search/join/TermsCollector.java#L85`)

**Rust** · query_time.rs L398 (`crates/lucene-search/src/join/query_time.rs#L398`) · query_time.rs L435 (`crates/lucene-search/src/join/query_time.rs#L435`) · query_time.rs L967 (`crates/lucene-search/src/join/query_time.rs#L967`)

**History** · [faebd37bb](history.md#rev-faebd37bb) · [e36f1e0b8](history.md#rev-e36f1e0b8)

---

<a id="join02"></a>
### JOIN02 · Scored join batch threshold can be exceeded by one document

**join** · **P2** · Reviewed by `analysis_review`, `index_review`

The Rust scored multivalued collector appends all ordinals of the current document before checking 65536. Pending length can reach 65535 plus that document's value count. Stable sorting preserves per-ordinal contribution order. Java resolves values incrementally.

**Limits and tradeoffs**  
Threshold is soft rather than a semantic error. Extreme values per document are required for a large overrun. Vector capacity, ID blocks and distinct output terms are separate allocations.

**History and rationale**  
e36f1e0b8 aimed to avoid accumulating a whole segment of pairs. The change achieves this across ordinary documents, while a single large one remains special.

**Follow-up**  
Allow drains inside one document if required. Preserve order, per-value scoring and empty values. Check documents just before and far beyond the threshold.

**Java** · TermsWithScoreCollector.java L218 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L218`) · TermsWithScoreCollector.java L264 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L264`)

**Rust** · query_time.rs L234 (`crates/lucene-search/src/join/query_time.rs#L234`) · query_time.rs L288 (`crates/lucene-search/src/join/query_time.rs#L288`) · query_time.rs L302 (`crates/lucene-search/src/join/query_time.rs#L302`) · query_time.rs L642 (`crates/lucene-search/src/join/query_time.rs#L642`)

**History** · [e36f1e0b8](history.md#rev-e36f1e0b8) · [faebd37bb](history.md#rev-faebd37bb)

---

<a id="mem01"></a>
### MEM01 · A positions request copies all occurrences in the document

**memory** · **P2** · Reviewed by `analysis_review`

Java reuses a slice cursor and decodes on nextPosition. Rust LeafReader terms postings constructs an owned position list and copies available payloads before the caller consumes one occurrence. Work scales with within-document frequency plus payload bytes on each request.

**Limits and tradeoffs**  
Docs-only and frequencies-only requests avoid the occurrence copy. Limit the conclusion to this reader interface. Other MemoryIndex searches may follow different code. One very long document can matter more than overall index size.

**History and rationale**  
17879c70d added an in-heap reader for highlighting. Owned iterator lifetimes are a plausible design motivation, not a recorded requirement.

**Follow-up**  
Evaluate borrowed cursors or shared occurrence backing. Check first-position-only and all-position consumers with offsets and large payloads.

**Java** · MemoryIndex.java L1916 (`java/memory/src/java/org/apache/lucene/index/memory/MemoryIndex.java#L1916`) · MemoryIndex.java L1996 (`java/memory/src/java/org/apache/lucene/index/memory/MemoryIndex.java#L1996`)

**Rust** · mod.rs L686 (`crates/lucene-search/src/memory/mod.rs#L686`) · leaf.rs L44 (`crates/lucene-search/src/memory/leaf.rs#L44`) · leaf.rs L321 (`crates/lucene-search/src/memory/leaf.rs#L321`) · leaf.rs L678 (`crates/lucene-search/src/memory/leaf.rs#L678`)

**History** · [17879c70d](history.md#rev-17879c70d)

---

<a id="mon01"></a>
### MON01 · Delete-only workloads leave sparse slots and old postings

**monitor** · **P2** · Reviewed by `analysis_review`, `index_review`

Java delegates candidate retrieval to an IndexSearcher. Rust's in-memory postings select slot bitmaps. delete removes live entries but does not call maybe_compact. Successful lookups can still pay ceil(historical slots/64) words and visit stale postings after mass deletion. A slot counts a decomposed entry, not necessarily one query.

**Limits and tradeoffs**  
Holes are filtered, so this is a retention and CPU concern. Registration can compact, as can clear or a persistent rebuild. A missing field can short circuit. Java may use bitsets too. No per-term bitmap is claimed within one TermInSet.

**History and rationale**  
a0861906e replaced all-entry checks with direct postings. Compaction is conditional on update path and occupancy.

**Follow-up**  
Consider amortized compaction after significant delete batches. Preserve low delete latency and candidate order. Compare steady registration, delete-only churn and subsequent tiny matches.

**Java** · WritableQueryIndex.java L225 (`java/monitor/src/java/org/apache/lucene/monitor/WritableQueryIndex.java#L225`) · ReadonlyQueryIndex.java L84 (`java/monitor/src/java/org/apache/lucene/monitor/ReadonlyQueryIndex.java#L84`)

**Rust** · facade.rs L345 (`crates/lucene-monitor/src/facade.rs#L345`) · index.rs L220 (`crates/lucene-monitor/src/index.rs#L220`) · index.rs L487 (`crates/lucene-monitor/src/index.rs#L487`) · index.rs L517 (`crates/lucene-monitor/src/index.rs#L517`) · index.rs L550 (`crates/lucene-monitor/src/index.rs#L550`) · index.rs L662 (`crates/lucene-monitor/src/index.rs#L662`)

**History** · [a0861906e](history.md#rev-a0861906e)

---

<a id="pst01"></a>
### PST01 · Full postings blocks decode requested frequencies before use

**core** · **P2** · Reviewed by `search_challenge`, `index_review`

Java retains a frequency pointer and can skip until a frequency is requested. Rust's loaded full Lucene104 block decodes frequencies when the field has them and the caller asked for them. For example, two scoring MUST terms in Complete mode on even and odd IDs with large document frequencies and varying term frequencies can repeatedly refill blocks but never score a document. Both intersect first.

**Limits and tradeoffs**  
Exclude entirely skipped blocks, docs-only cursors, singletons and tails. Some Java bulk or position paths consume frequencies immediately. Constant fills are cheap. Deferral may hurt dense scoring and require extra seeks.

**History and rationale**  
The path is present in the earlier port. c2a6f29c5 optimized constant filling. No explicit reason was established for the exact eager boundary.

**Follow-up**  
Compare full blocks decoded versus frequencies consumed under sparse conjunctions, dense term ranking, skips, positions and block-boundary resumes.

**Java** · Lucene104PostingsReader.java L584 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L584`) · Lucene104PostingsReader.java L628 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L628`) · Lucene104PostingsReader.java L1056 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L1056`) · BooleanScorerSupplier.java L428 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L428`) · ConjunctionBulkScorer.java L103 (`java/core/src/java/org/apache/lucene/search/ConjunctionBulkScorer.java#L103`) · TermScorer.java L96 (`java/core/src/java/org/apache/lucene/search/TermScorer.java#L96`)

**Rust** · build.rs L847 (`crates/lucene-search/src/exec/build.rs#L847`) · postings.rs L5881 (`crates/lucene-codecs/src/postings.rs#L5881`) · postings.rs L4148 (`crates/lucene-codecs/src/postings.rs#L4148`) · postings.rs L4777 (`crates/lucene-codecs/src/postings.rs#L4777`) · for_util.rs L1011 (`crates/lucene-codecs/src/for_util.rs#L1011`) · bulk.rs L1991 (`crates/lucene-search/src/exec/bulk.rs#L1991`) · conjunction.rs L170 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L170`)

**History** · [698673886](history.md#rev-698673886) · [935b3d46e](history.md#rev-935b3d46e) · [eb76a889c](history.md#rev-eb76a889c) · [c2a6f29c5](history.md#rev-c2a6f29c5)

---

<a id="qp01"></a>
### QP01 · Simple parser intentionally limits balanced nesting

**queryparser** · **P2** · Reviewed by `analysis_review`, `index_review`

With precedence enabled the Rust parser rejects descent into a 129th nonempty balanced group. The corresponding Java method lacks this explicit cutoff. Rust reuses its vector for flat same-operator chains where Java repeatedly rebuilds prior clauses.

**Limits and tradeoffs**  
Only SimpleQueryParser. Do not promise Java accepts arbitrary depth. Empty and unmatched openings do not follow the same guard. Both can repeatedly scan unmatched openings. The flat-chain improvement is about clause assembly only.

**History and rationale**  
The implementation explicitly cites stack-overflow abort avoidance. This is a deliberate compatibility limit and a sound reason to keep a guard.

**Follow-up**  
Document the limit. Preserve stack safety if broader behavior is required, using iterative parsing. Compare depths 128 and 129, unmatched groups and flat chains.

**Java** · SimpleQueryParser.java L237 (`java/queryparser/src/java/org/apache/lucene/queryparser/simple/SimpleQueryParser.java#L237`) · SimpleQueryParser.java L434 (`java/queryparser/src/java/org/apache/lucene/queryparser/simple/SimpleQueryParser.java#L434`)

**Rust** · simple.rs L87 (`crates/lucene-queryparser/src/simple.rs#L87`) · simple.rs L201 (`crates/lucene-queryparser/src/simple.rs#L201`) · simple.rs L233 (`crates/lucene-queryparser/src/simple.rs#L233`) · simple.rs L362 (`crates/lucene-queryparser/src/simple.rs#L362`)

**History** · [9ebce8055](history.md#rev-9ebce8055) · [db6423472](history.md#rev-db6423472)

---

<a id="qp02"></a>
### QP02 · Classic parser clones the first subtree at each group

**queryparser** · **P2** · Reviewed by `analysis_review`

Both update the preceding occurrence before dropping an empty analyzed clause and keep a singleton shortcut. Java retains a reference. Rust clones the first parsed query into its clause list. D redundant parentheses around a K-clause Boolean subtree can copy order D × K nodes cumulatively.

**Limits and tradeoffs**  
O(K) temporary nodes for the example. Flat explicit OR assembly remains linear. Depth is limited to 128 and clause limits also constrain the example. This is a bounded parse-time cost, independent of document count.

**History and rationale**  
The original port follows Java control flow with owned nodes. The recursion guard explicitly protects the stack. No separate rationale for deep copying was found.

**Follow-up**  
Move the singleton out of the list where possible. Preserve modifier, empty-analysis and conjunction handling. Compare flat and nested inputs at fixed node count.

**Java** · QueryParser.java L238 (`java/queryparser/src/java/org/apache/lucene/queryparser/classic/QueryParser.java#L238`) · QueryParser.java L323 (`java/queryparser/src/java/org/apache/lucene/queryparser/classic/QueryParser.java#L323`) · QueryParserBase.java L365 (`java/queryparser/src/java/org/apache/lucene/queryparser/classic/QueryParserBase.java#L365`) · QueryParserBase.java L618 (`java/queryparser/src/java/org/apache/lucene/queryparser/classic/QueryParserBase.java#L618`)

**Rust** · parser.rs L349 (`crates/lucene-queryparser/src/classic/parser.rs#L349`) · parser.rs L359 (`crates/lucene-queryparser/src/classic/parser.rs#L359`) · parser.rs L418 (`crates/lucene-queryparser/src/classic/parser.rs#L418`) · parser.rs L650 (`crates/lucene-queryparser/src/classic/parser.rs#L650`) · parser.rs L805 (`crates/lucene-queryparser/src/classic/parser.rs#L805`) · lib.rs L37 (`crates/lucene-queryparser/src/lib.rs#L37`)

**History** · [d9ebb7885](history.md#rev-d9ebb7885) · [db6423472](history.md#rev-db6423472)

---

<a id="s08"></a>
### S08 · Reader-wide statistics can precede no-score elimination

**core** · **P2** · Reviewed by `search_challenge`

The count path may call prepare before dropping unnecessary optional clauses during leaf construction. The statistics walk visits MUST_NOT and scoring occurrences and gathers per-segment states. Java passes no-score modes to non-scoring weights.

**Limits and tradeoffs**  
Reviewer found that without_scores_rewrite normally borrows unchanged unless min_score is present. The later build_clauses guard is the relevant drop. Some gathered states avoid a second seek. Shortcuts can return before preparation.

**History and rationale**  
f81832f19 corrected reader-wide scores. 0ed2584b6 routed more counts through segment plans. Local build changes skip unused optional children.

**Follow-up**  
Separate matching dependencies from score-only terms before preparation. Preserve reader-wide fuzzy rewrites and embedded scoring functions. Compare total seeks by leaf and term.

**Java** · BooleanWeight.java L56 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L56`) · TermQuery.java L63 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L63`) · IndexSearcher.java L894 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L894`)

**Rust** · multi_segment.rs L934 (`crates/lucene-search/src/multi_segment.rs#L934`) · multi_segment.rs L993 (`crates/lucene-search/src/multi_segment.rs#L993`) · index_searcher.rs L915 (`crates/lucene-search/src/index_searcher.rs#L915`) · lib.rs L2323 (`crates/lucene-search/src/lib.rs#L2323`) · lib.rs L2270 (`crates/lucene-search/src/lib.rs#L2270`) · build.rs L1057 (`crates/lucene-search/src/exec/build.rs#L1057`)

**History** · [f81832f19](history.md#rev-f81832f19) · [0ed2584b6](history.md#rev-0ed2584b6)

---

<a id="s15"></a>
### S15 · Unscored bulk OR scans every cursor per window

**core** · **P2** · Reviewed by `search_challenge`

With C term legs, W occupied windows and P postings the union loop includes P + C×W + 64×W work. Place 5120 distinct postings at least 4096 doc IDs apart across 512 terms. Two scans imply about 5.24M leg inspections. Java queues active scorers.

**Limits and tradeoffs**  
Reviewer checked the complete cursor passes. Dense overlap can favor the fixed window. Raw direct_terms has a different adaptive heap. Count shortcuts can bypass this path.

**History and rationale**  
3f34d6eed avoided scoring term unions for aggregation and count. Local direct_terms changes have no committed rationale.

**Follow-up**  
Keep dense windows and consider switching on active heads for sparse leaves. Check suspend/resume, hit-only collectors and changed density late in a segment.

**Java** · BooleanScorer.java L104 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L104`) · BooleanScorer.java L299 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L299`)

**Rust** · bulk.rs L1858 (`crates/lucene-search/src/exec/bulk.rs#L1858`) · bulk.rs L646 (`crates/lucene-search/src/exec/bulk.rs#L646`)

**History** · [3f34d6eed](history.md#rev-3f34d6eed)

---

<a id="s22"></a>
### S22 · Generic nested OR lacks Java's outer lead-cost split

**core** · **P2** · Reviewed by `search_challenge`

Java partitions by approximation cost relative to the outer lead. The generic Rust disjunction constructor lacks this parameter and uses a heap above eight clauses. A rare outer AND advancing across many common alternatives can cause repeated heap updates.

**Limits and tradeoffs**  
Reviewer traced the sum scorer separately from DisiApprox, which exists elsewhere. Small linear queues and specialized windowed routes can avoid the cost. No universal timing claim.

**History and rationale**  
2a4b81b4a and cea55bc79 cover alternate term and window paths. No recorded explanation for this exact omission.

**Follow-up**  
Compare sparse outer leads with wide dense OR and the same OR alone. Preserve two-phase matching and score accumulation order.

**Java** · DisjunctionScorer.java L34 (`java/core/src/java/org/apache/lucene/search/DisjunctionScorer.java#L34`) · DisjunctionDISIApproximation.java L55 (`java/core/src/java/org/apache/lucene/search/DisjunctionDISIApproximation.java#L55`)

**Rust** · build.rs L1768 (`crates/lucene-search/src/exec/build.rs#L1768`) · disjunction.rs L402 (`crates/lucene-search/src/exec/disjunction.rs#L402`) · disjunction.rs L634 (`crates/lucene-search/src/exec/disjunction.rs#L634`) · disi_approx.rs L53 (`crates/lucene-search/src/exec/disi_approx.rs#L53`) · disjunction.rs L75 (`crates/lucene-search/src/exec/disjunction.rs#L75`)

**History** · [2a4b81b4a](history.md#rev-2a4b81b4a) · [cea55bc79](history.md#rev-cea55bc79)

---

<a id="s24"></a>
### S24 · Sparse exclusion fallback rebuilds positive children

**core** · **P2** · Reviewed by `search_challenge`

With prohibited clauses and cost at most 0.3 percent of maxDoc, Rust can first construct a positive bulk scorer then invoke bulk_boolean_tree and construct children again. Java tests the threshold after supplier creation but before positive bulk construction.

**Limits and tradeoffs**  
Reviewer followed the fallback to build_clauses. Only positive specializations reaching the shared check pay this cost. A repeated build may reuse caches, and work spent creating Java suppliers is not zero.

**History and rationale**  
539a5dcf3 adopted the upstream threshold. The threshold is aligned while its placement differs.

**Follow-up**  
Consider deciding earlier or composing existing children. Count builds, supplier calls and cache accesses on each side of the 0.3 percent boundary.

**Java** · BooleanScorerSupplier.java L194 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L194`) · ReqExclBulkScorer.java L61 (`java/core/src/java/org/apache/lucene/search/ReqExclBulkScorer.java#L61`)

**Rust** · bulk.rs L2370 (`crates/lucene-search/src/exec/bulk.rs#L2370`) · bulk.rs L1450 (`crates/lucene-search/src/exec/bulk.rs#L1450`) · req.rs L75 (`crates/lucene-search/src/exec/req.rs#L75`) · bulk.rs L2455 (`crates/lucene-search/src/exec/bulk.rs#L2455`)

**History** · [539a5dcf3](history.md#rev-539a5dcf3)

---

<a id="s28"></a>
### S28 · Term-set setup reserves for every input

**core** · **P2** · Reviewed by `search_challenge`

Rust constructs references to all input terms, sorts and deduplicates if needed, reserves output for the full input and clones each found term before feeding the stream. Java SetEnum can advance its sorted set against the term dictionary.

**Limits and tradeoffs**  
Reviewer checked absent terms still cost capacity and that sorted input avoids sorting. Java also retains the query's set. This concerns additional per-leaf setup, not total construction cost.

**History and rationale**  
2a4b81b4a brought term-set execution into nested trees. No proof of an advantage for mostly absent sets.

**Follow-up**  
Stream matches directly or size output by bounded samples. Compare few and many leaves, reordered input, absent terms and duplicate terms.

**Java** · TermInSetQuery.java L251 (`java/core/src/java/org/apache/lucene/search/TermInSetQuery.java#L251`)

**Rust** · lib.rs L556 (`crates/lucene-search/src/lib.rs#L556`) · multi_term.rs L101 (`crates/lucene-search/src/exec/multi_term.rs#L101`)

**History** · [2a4b81b4a](history.md#rev-2a4b81b4a)

---

<a id="sort01"></a>
### SORT01 · Competitive missing values can cause repeated full bitmap copies

**core** · **P2** · Reviewed by `search_challenge`

Java returns when missing values compete. Rust can skip more using points with a full queue after the threshold, at most half missing, a changed range, an estimate below pointDocCount shifted right three and a DISI value mask. It builds missing bits once then clones them, adds competitive values and counts on each successful rebuild. Two 100M-bit maps occupy about 23.84 MiB before transients.

**Limits and tradeoffs**  
Word work per rebuild is proportional to maxDoc/64 even for few point matches. Sampling after 256 updates and unchanged bounds reduce repetition. The skipper route exits. Savings can dominate for broad queries with many rejectable values. Narrow other filters reduce that upside.

**History and rationale**  
ad3c1ac9f extends pruning to competitive missing values. e06475fd6 samples rebuilds. Neither establishes a universal crossover.

**Follow-up**  
Compare a shared missing set plus sparse candidate iterator with the combined mask under rare filters and broad queries. Preserve missing-first ordering, equality and search-after semantics.

**Java** · NumericComparator.java L241 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L241`) · NumericComparator.java L462 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L462`) · NumericComparator.java L524 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L524`)

**Rust** · top_field.rs L2399 (`crates/lucene-search/src/top_field.rs#L2399`) · top_field.rs L2433 (`crates/lucene-search/src/top_field.rs#L2433`) · top_field.rs L2500 (`crates/lucene-search/src/top_field.rs#L2500`) · top_field.rs L2523 (`crates/lucene-search/src/top_field.rs#L2523`) · fixed_bit_set.rs L138 (`crates/lucene-util/src/fixed_bit_set.rs#L138`) · walk.rs L280 (`crates/lucene-search/src/top_field/walk.rs#L280`)

**History** · [ad3c1ac9f](history.md#rev-ad3c1ac9f) · [e06475fd6](history.md#rev-e06475fd6) · [e6d623afb](history.md#rev-e6d623afb)

---

<a id="sto02"></a>
### STO02 · Unsized in-memory files copy their body at publication

**core** · **P2** · Reviewed by `index_review`

The default Java path publishes buffer views. Rust unsized output converts an owned vector into a shared slice at close, copying B bytes before taking the publication lock. The cached NRT branch can use this route. Multiple concurrent closes add transient byte pressure.

**Limits and tradeoffs**  
Java ONE_BUFFER also copies. Rust sized output can fill in place. Both can share subsequent opens. Large files may be ineligible for NRT caching and a contiguous view can aid reads.

**History and rationale**  
Both commits explicitly introduced alternatives when the final size is known. The unsized path still needs a representation choice.

**Follow-up**  
Propagate known lengths where available. Compare small and large concurrent closes and measured reader lifetimes before introducing segmented backing.

**Java** · ByteBuffersDirectory.java L51 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDirectory.java#L51`) · ByteBuffersDirectory.java L241 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDirectory.java#L241`) · ByteBuffersDataOutput.java L236 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDataOutput.java#L236`) · NRTCachingDirectory.java L71 (`java/core/src/java/org/apache/lucene/store/NRTCachingDirectory.java#L71`)

**Rust** · byte_buffers_directory.rs L116 (`crates/lucene-store/src/byte_buffers_directory.rs#L116`) · byte_buffers_directory.rs L136 (`crates/lucene-store/src/byte_buffers_directory.rs#L136`) · byte_buffers_directory.rs L213 (`crates/lucene-store/src/byte_buffers_directory.rs#L213`) · nrt_caching_directory.rs L202 (`crates/lucene-store/src/nrt_caching_directory.rs#L202`)

**History** · [0156a3d3d](history.md#rev-0156a3d3d) · [b58186045](history.md#rev-b58186045)

---

<a id="txt01"></a>
### TXT01 · SimpleText search can expand every vector field on first use

**codecs** · **P2** · Reviewed by `analysis_review`

The Java vector reader scores a requested field directly. Rust's SimpleText search adapter can materialize flat bytes for all vector fields on the first request and publish the result per core. Conversion scales with the sum of vector payloads, including unrelated fields.

**Limits and tradeoffs**  
Warm requests can reuse the representation. Concurrent cold calls can build before publication. The direct SimpleText vector API differs from this adapter. This is a specialized text codec, not an estimate for binary HNSW.

**History and rationale**  
d261ab038 provides a bridge into common execution. Reuse explains amortization, without establishing why all fields must be prepared together.

**Follow-up**  
Measure individual field initialization separately if this format matters. Check two large fields, cold concurrency and repeated access.

**Java** · SimpleTextKnnVectorsReader.java L183 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L183`) · SimpleTextKnnVectorsReader.java L217 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L217`)

**Rust** · directory_reader.rs L1232 (`crates/lucene-search/src/directory_reader.rs#L1232`) · directory_reader.rs L1256 (`crates/lucene-search/src/directory_reader.rs#L1256`) · directory_reader.rs L1313 (`crates/lucene-search/src/directory_reader.rs#L1313`) · simpletext_search.rs L155 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L155`) · simpletext_search.rs L449 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L449`) · simpletext_search.rs L565 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L565`)

**History** · [d261ab038](history.md#rev-d261ab038)

---

