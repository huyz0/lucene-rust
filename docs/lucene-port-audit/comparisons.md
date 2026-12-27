# Checked algorithm comparisons

[Overview](README.md) · [Module coverage](modules.md) · [Findings](findings.md) · [Comparisons](comparisons.md) · [Commit history](history.md)

The examples are static traces. Each source link points to an entry or a nearby branch in the pinned checkout. Reviewer names identify separate code-reading passes. A cited revision supplies context. It may predate a move or touch only one part of the path.

## Search decisions

<a id="s01"></a>
### S01 · Dispatch

**core** · Reviewed by `search_challenge`

Java goes through its collector manager. Rust fast-tracks default BM25 and uses the generic path for timeout, statistics overrides or custom similarity.

**Limits and tradeoffs**  
An isolated top-K win may disappear under host overrides. Compare the same query through both entry points. A scorer-only diagnostic override can also divert dispatch.

**Java** · IndexSearcher.java L593 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L593`) · IndexSearcher.java L759 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L759`)

**Rust** · index_searcher.rs L350 (`crates/lucene-search/src/index_searcher.rs#L350`) · index_searcher.rs L673 (`crates/lucene-search/src/index_searcher.rs#L673`)

**History** · [bd10e7071](history.md#rev-bd10e7071)

---

<a id="s02"></a>
### S02 · Timeout

**core** · Reviewed by `search_challenge`

The generic path checks before scoring an interval, starting at 100 doc IDs and growing by half. The searcher records partial results.

**Limits and tradeoffs**  
Checks scale logarithmically in document space. A single expensive interval or setup can still delay cancellation. The normal interval progression agrees. Java freezes growth on overflow and Rust saturates.

**Java** · TimeLimitingBulkScorer.java L70 (`java/core/src/java/org/apache/lucene/search/TimeLimitingBulkScorer.java#L70`) · IndexSearcher.java L854 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L854`)

**Rust** · bulk.rs L2763 (`crates/lucene-search/src/exec/bulk.rs#L2763`) · index_searcher.rs L702 (`crates/lucene-search/src/index_searcher.rs#L702`)

**History** · [d3f326980](history.md#rev-d3f326980)

---

<a id="s04"></a>
### S04 · Boolean identity

**core** · Reviewed by `search_challenge`

Both treat filters and prohibitions as sets and scoring occurrences as multisets. Rust preserves execution order and uses separate lookup structures.

**Limits and tradeoffs**  
Avoids pairwise membership on many ordinary wide groups. Partial equality and collision buckets still merit adversarial review.

**Java** · BooleanQuery.java L127 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L127`) · BooleanQuery.java L734 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L734`)

**Rust** · equality.rs L87 (`crates/lucene-search/src/query/equality.rs#L87`) · query.rs L1194 (`crates/lucene-search/src/query.rs#L1194`) · query.rs L1266 (`crates/lucene-search/src/query.rs#L1266`)

**History** · [3f59e1f06](history.md#rev-3f59e1f06) · Working tree (local inventory)

---

<a id="s05"></a>
### S05 · No-score rewrite

**core** · Reviewed by `search_challenge`

Required positives make optional votes unnecessary at minimum zero without scores. Rust now omits these before leaf construction. Remaining SHOULDs can become required when their count equals the minimum.

**Limits and tradeoffs**  
Reduces cursor creation. Earlier reader-wide preparation can still pay for eliminated terms. Preserve votes when the minimum is positive.

**Java** · BooleanQuery.java L268 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L268`) · BooleanWeight.java L312 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L312`) · IndexSearcher.java L894 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L894`)

**Rust** · query.rs L2448 (`crates/lucene-search/src/query.rs#L2448`) · build.rs L1057 (`crates/lucene-search/src/exec/build.rs#L1057`) · bulk.rs L1836 (`crates/lucene-search/src/exec/bulk.rs#L1836`)

**History** · [3f59e1f06](history.md#rev-3f59e1f06) · Working tree (local inventory)

---

<a id="s06"></a>
### S06 · Cold term access

**core** · Reviewed by `search_challenge`

Java stages leaf term lookups. Rust also issues range hints for terms and positions before structural rewrite on common entry paths.

**Limits and tradeoffs**  
Cold remote reads may overlap. The cold matrix grows with occurrence count times leaves, including clauses later removed.

**Java** · TermStates.java L98 (`java/core/src/java/org/apache/lucene/index/TermStates.java#L98`)

**Rust** · prefetch.rs L21 (`crates/lucene-search/src/prefetch.rs#L21`) · prefetch.rs L62 (`crates/lucene-search/src/prefetch.rs#L62`) · index_searcher.rs L352 (`crates/lucene-search/src/index_searcher.rs#L352`)

**History** · [8d3b4de12](history.md#rev-8d3b4de12)

---

<a id="s07"></a>
### S07 · Global term state

**core** · Reviewed by `search_challenge`

Java indexes states by leaf ordinal. Rust records field addresses, searches small vectors and indexes at 16 states. It checks the stored field address.

**Limits and tradeoffs**  
Avoids an unbounded scan per lookup. Reserved capacity still scales with all segments for each retained term, even if the field is sparse. Slot validation uses field-address equality. The index requires at least 16 entries with the field.

**Java** · TermStates.java L175 (`java/core/src/java/org/apache/lucene/index/TermStates.java#L175`) · TermQuery.java L298 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L298`)

**Rust** · multi_segment.rs L625 (`crates/lucene-search/src/multi_segment.rs#L625`) · global_stats.rs L164 (`crates/lucene-search/src/global_stats.rs#L164`) · global_stats.rs L209 (`crates/lucene-search/src/global_stats.rs#L209`)

**History** · [d58091e01](history.md#rev-d58091e01) · Working tree (local inventory)

---

<a id="s09"></a>
### S09 · Missing suppliers

**core** · Reviewed by `search_challenge`

Java asks for suppliers before building the scorer. Rust prechecks required plain terms and a specific optional-term minimum with one point filter.

**Limits and tradeoffs**  
Helps impossible leaves. General expensive children can still be built before a later absent nonterm or impossible minimum. Required plain-term preflight needs a non-plain required sibling and excludes prefix-run entries.

**Java** · BooleanWeight.java L289 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L289`)

**Rust** · build.rs L1112 (`crates/lucene-search/src/exec/build.rs#L1112`) · build.rs L1140 (`crates/lucene-search/src/exec/build.rs#L1140`) · build.rs L1217 (`crates/lucene-search/src/exec/build.rs#L1217`)

**History** · [f2aa49404](history.md#rev-f2aa49404) · [d58091e01](history.md#rev-d58091e01)

---

<a id="s10"></a>
### S10 · Index or DV

**core** · Reviewed by `search_challenge`

Rust defers the choice for recognized children. Known nonnegative cost shifted right by three selects the index at or below lead cost, otherwise doc values.

**Limits and tradeoffs**  
Preserves selective verification. An unknown estimate takes the index, so a missing estimate can dominate latency.

**Java** · IndexOrDocValuesQuery.java L183 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L183`) · BooleanScorerSupplier.java L130 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L130`)

**Rust** · build.rs L1202 (`crates/lucene-search/src/exec/build.rs#L1202`) · extended.rs L386 (`crates/lucene-search/src/exec/extended.rs#L386`) · doc_value_query.rs L955 (`crates/lucene-search/src/doc_value_query.rs#L955`)

**History** · [1ed26e29b](history.md#rev-1ed26e29b) · [eb76a889c](history.md#rev-eb76a889c)

---

<a id="s11"></a>
### S11 · Term postings

**core** · Reviewed by `search_challenge`

No-score and constant terms can use docs-only cursors. Ranked terms can use impacts. Full scoring needs frequencies.

**Limits and tradeoffs**  
Avoids positions and unnecessary frequency decoding. This checks requested features, not the underlying codec. Request flags only. See PST01 for what the codec actually loads.

**Java** · TermQuery.java L155 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L155`)

**Rust** · build.rs L825 (`crates/lucene-search/src/exec/build.rs#L825`) · build.rs L855 (`crates/lucene-search/src/exec/build.rs#L855`) · bulk_scorer.rs L847 (`crates/lucene-search/src/bulk_scorer.rs#L847`)

**History** · [a3e670e82](history.md#rev-a3e670e82)

---

<a id="s12"></a>
### S12 · Conjunction

**core** · Reviewed by `search_challenge`

Stable cost ordering drives leapfrog advancement. Rust separates non-scoring membership checks and orders two-phase confirmations by cost.

**Limits and tradeoffs**  
Strong when the cheapest posting list is rare. A misestimated lead can cause expensive probes into many filters.

**Java** · ConjunctionDISI.java L107 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L107`) · ConjunctionDISI.java L171 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L171`)

**Rust** · conjunction.rs L38 (`crates/lucene-search/src/exec/conjunction.rs#L38`) · conjunction.rs L77 (`crates/lucene-search/src/exec/conjunction.rs#L77`)

**History** · [a3e670e82](history.md#rev-a3e670e82)

---

<a id="s13"></a>
### S13 · Dense intersection

**core** · Reviewed by `search_challenge`

For eligible no-score term legs Rust uses a 4096-doc window and a minimum cost of maxDoc divided by 32, with shortcuts for common runs.

**Limits and tradeoffs**  
Fixed scratch and word operations favor dense runs. Clustering and deletions affect usefulness even at equal frequency. Java supports broader two-phase inputs. Restrict this comparison to the no-score all-term branch.

**Java** · DenseConjunctionBulkScorer.java L66 (`java/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java#L66`) · BooleanScorerSupplier.java L431 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L431`)

**Rust** · bulk.rs L522 (`crates/lucene-search/src/exec/bulk.rs#L522`) · bulk.rs L2006 (`crates/lucene-search/src/exec/bulk.rs#L2006`)

**History** · [ed0f96664](history.md#rev-ed0f96664) · [4bc4af6b8](history.md#rev-4bc4af6b8)

---

<a id="s14"></a>
### S14 · Block-max AND

**core** · Reviewed by `search_challenge`

Rust starts doc-first while no threshold exists, then uses the cheapest leg’s shallow boundary and suffix score bounds. Compatible terms can share a norm read.

**Limits and tradeoffs**  
Strong with tight bounds and small K. Exact collectors may never reach the pruning phase. The shared norm optimization applies on the doc-first path.

**Java** · BlockMaxConjunctionBulkScorer.java L71 (`java/core/src/java/org/apache/lucene/search/BlockMaxConjunctionBulkScorer.java#L71`) · BooleanScorerSupplier.java L414 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L414`)

**Rust** · bulk.rs L1991 (`crates/lucene-search/src/exec/bulk.rs#L1991`) · conjunction.rs L36 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L36`) · conjunction.rs L170 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L170`)

**History** · [9f5c469df](history.md#rev-9f5c469df)

---

<a id="s16"></a>
### S16 · Raw term OR

**core** · Reviewed by `search_challenge`

The raw API sorts pulsed IDs and a bounded tail. More than eight cursors with fewer than half active trigger a heap. A sparse minimum can use the mth current ID.

**Limits and tradeoffs**  
This improvement does not cover all segment collectors. Switching to the heap is one-way for this call and drops the sparse pivot logic. The 256-doc tail allowance excludes pulsed singletons. Heap dispatch takes precedence over the sparse pivot. Current local changes have no commit.

**Java** · BooleanScorer.java L299 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L299`)

**Rust** · lib.rs L1172 (`crates/lucene-search/src/lib.rs#L1172`) · direct_terms.rs L45 (`crates/lucene-search/src/direct_terms.rs#L45`) · direct_terms.rs L139 (`crates/lucene-search/src/direct_terms.rs#L139`) · direct_terms.rs L226 (`crates/lucene-search/src/direct_terms.rs#L226`)

**History** · Working tree (local inventory)

---

<a id="s17"></a>
### S17 · Scored OR

**core** · Reviewed by `search_challenge`

Top scores use MaxScore with cost-normalized upper bounds. Rust also routes exhaustive all-term OR through this machinery where Java can use BooleanScorer.

**Limits and tradeoffs**  
Direct term batching may help. No competitive threshold means little pruning, especially with exact facets or large K. Complete all-term fast path at eight or more terms. A more general all-leg path follows grouping.

**Java** · BooleanScorerSupplier.java L297 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L297`) · MaxScoreBulkScorer.java L474 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L474`)

**Rust** · bulk.rs L1800 (`crates/lucene-search/src/exec/bulk.rs#L1800`) · bulk.rs L1865 (`crates/lucene-search/src/exec/bulk.rs#L1865`) · bulk_scorer.rs L2697 (`crates/lucene-search/src/bulk_scorer.rs#L2697`)

**History** · [a3e670e82](history.md#rev-a3e670e82) · [0d36feb99](history.md#rev-0d36feb99) · [7aa95ff72](history.md#rev-7aa95ff72)

---

<a id="s18"></a>
### S18 · Filtered OR

**core** · Reviewed by `search_challenge`

Both can mask at 4096 docs when minimum clause cost covers filter cost or width exceeds four and total cost covers it.

**Limits and tradeoffs**  
Matches the main density heuristic. Inspect selectivity after live-doc filtering and overlap, neither implied by summed costs.

**Java** · MaxScoreBulkScorer.java L73 (`java/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java#L73`) · BooleanScorerSupplier.java L329 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L329`)

**Rust** · bulk_scorer.rs L2241 (`crates/lucene-search/src/bulk_scorer.rs#L2241`) · bulk.rs L1919 (`crates/lucene-search/src/exec/bulk.rs#L1919`)

**History** · [66e3af80c](history.md#rev-66e3af80c)

---

<a id="s19"></a>
### S19 · Extra range mask

**core** · Reviewed by `search_challenge`

A lone point range already exposing bits can force a mask when total optional cost reaches maxDoc divided by 64 and at least two postings blocks. Complete scoring is eligible here too.

**Limits and tradeoffs**  
Useful for repeated probes. Correlated clauses can inflate summed frequency while distinct candidates stay sparse. The Complete lone-point route requires minimum one.

**Java** · BooleanScorerSupplier.java L329 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L329`)

**Rust** · bulk.rs L1896 (`crates/lucene-search/src/exec/bulk.rs#L1896`) · bulk.rs L1931 (`crates/lucene-search/src/exec/bulk.rs#L1931`)

**History** · [1d63ce32b](history.md#rev-1d63ce32b)

---

<a id="s20"></a>
### S20 · Minimum votes

**core** · Reviewed by `search_challenge`

Java top scores falls back to WAND for a minimum above one. Rust scored term legs use MsmBulk with n minus m plus one cheapest leads and a tail.

**Limits and tradeoffs**  
Candidate coverage follows from the vote count. Once a positive bar exists even dense overlap can require many tail probes. Equality of minimum and width first becomes a conjunction. Lead-tail probing depends on skew or a positive competitive threshold.

**Java** · BooleanScorerSupplier.java L304 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L304`) · WANDScorer.java L329 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L329`)

**Rust** · bulk.rs L1872 (`crates/lucene-search/src/exec/bulk.rs#L1872`) · bulk_scorer.rs L1705 (`crates/lucene-search/src/bulk_scorer.rs#L1705`) · bulk_scorer.rs L1892 (`crates/lucene-search/src/bulk_scorer.rs#L1892`)

**History** · [bc63fc6ad](history.md#rev-bc63fc6ad) · [0551e5061](history.md#rev-0551e5061)

---

<a id="s21"></a>
### S21 · Fallback WAND

**core** · Reviewed by `search_challenge`

The generic tree uses WAND for competitive top-level OR or multiple votes. Rust scales maxima up and minima down at 24-bit precision, retaining a head, leads and tail.

**Limits and tradeoffs**  
Conservative rounding protects candidates. This is not a proof of every floating-point bound or custom similarity.

**Java** · BooleanScorerSupplier.java L576 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L576`) · WANDScorer.java L90 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L90`) · WANDScorer.java L111 (`java/core/src/java/org/apache/lucene/search/WANDScorer.java#L111`)

**Rust** · build.rs L1750 (`crates/lucene-search/src/exec/build.rs#L1750`) · wand.rs L54 (`crates/lucene-search/src/exec/wand.rs#L54`) · wand.rs L301 (`crates/lucene-search/src/exec/wand.rs#L301`) · wand.rs L411 (`crates/lucene-search/src/exec/wand.rs#L411`)

**History** · [a3e670e82](history.md#rev-a3e670e82)

---

<a id="s23"></a>
### S23 · Optional scoring

**core** · Reviewed by `search_challenge`

Rust has the generic optional-required transition plus concrete term pairs and an exhaustive bulk path.

**Limits and tradeoffs**  
Potentially fewer calls per hit. Presence of a filter or exclusion changes specialization. Preserve the difference between zero and one required vote.

**Java** · ReqOptSumScorer.java L78 (`java/core/src/java/org/apache/lucene/search/ReqOptSumScorer.java#L78`) · BooleanScorerSupplier.java L150 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L150`)

**Rust** · req.rs L210 (`crates/lucene-search/src/exec/req.rs#L210`) · req.rs L234 (`crates/lucene-search/src/exec/req.rs#L234`) · bulk.rs L2147 (`crates/lucene-search/src/exec/bulk.rs#L2147`) · bulk.rs L2343 (`crates/lucene-search/src/exec/bulk.rs#L2343`)

**History** · [2181828bc](history.md#rev-2181828bc) · [a3e670e82](history.md#rev-a3e670e82)

---

<a id="s26"></a>
### S26 · Phrase confirmation

**core** · Reviewed by `search_challenge`

Both reject candidates using maximum frequency before position matching and defer remaining work to scoring. Rust sloppy matching first fills reusable position buffers.

**Limits and tradeoffs**  
Good for rejected candidates. Very frequent terms can leave large position capacities alive for the scorer lifetime. Sloppy matching loads positions before its first hit and uses a separate slice vector past eight terms.

**Java** · PhraseScorer.java L54 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L54`) · PhraseScorer.java L84 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L84`)

**Rust** · phrase.rs L563 (`crates/lucene-search/src/exec/phrase.rs#L563`) · phrase.rs L610 (`crates/lucene-search/src/exec/phrase.rs#L610`) · phrase.rs L418 (`crates/lucene-search/src/exec/phrase.rs#L418`)

**History** · [2c5bdad1c](history.md#rev-2c5bdad1c) · [4bc4af6b8](history.md#rev-4bc4af6b8) · [e35aa0fcb](history.md#rev-e35aa0fcb)

---

<a id="s27"></a>
### S27 · Pattern rewrite

**core** · Reviewed by `search_challenge`

Eligible prefix, regexp and wildcard scorer paths stream into the blended rewrite, using a 16-term threshold and 512 posting cutoff.

**Limits and tradeoffs**  
Bounds retained term states where union inputs exist. Document-set memory still grows with matches or maxDoc. Java caps the threshold by maxClauseCount. Rust fixes 16. Missing stream inputs can send all terms to the head.

**Java** · AbstractMultiTermQueryConstantScoreWrapper.java L43 (`java/core/src/java/org/apache/lucene/search/AbstractMultiTermQueryConstantScoreWrapper.java#L43`) · MultiTermQueryConstantScoreBlendedWrapper.java L60 (`java/core/src/java/org/apache/lucene/search/MultiTermQueryConstantScoreBlendedWrapper.java#L60`)

**Rust** · multi_term.rs L78 (`crates/lucene-search/src/exec/multi_term.rs#L78`) · multi_term.rs L121 (`crates/lucene-search/src/exec/multi_term.rs#L121`) · multi_term.rs L231 (`crates/lucene-search/src/exec/multi_term.rs#L231`) · multi_term.rs L239 (`crates/lucene-search/src/exec/multi_term.rs#L239`)

**History** · [956084f52](history.md#rev-956084f52) · [2c2c56f54](history.md#rev-2c2c56f54)

---

<a id="s30"></a>
### S30 · Count entry

**core** · Reviewed by `search_challenge`

Rust tries per-leaf shortcuts, query cache, specialized count and finally unscored bulk. The public path preflights shortcuts and can reach them again.

**Limits and tradeoffs**  
Metadata-only hits are cheap. Cold repeated planning and a hot cached result have different work profiles.

**Java** · IndexSearcher.java L501 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L501`) · TermQuery.java L298 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L298`)

**Rust** · index_searcher.rs L897 (`crates/lucene-search/src/index_searcher.rs#L897`) · lib.rs L2366 (`crates/lucene-search/src/lib.rs#L2366`) · lib.rs L2395 (`crates/lucene-search/src/lib.rs#L2395`)

**History** · [0ed2584b6](history.md#rev-0ed2584b6) · [dbb3e19d3](history.md#rev-dbb3e19d3)

---

<a id="s31"></a>
### S31 · Sparse pair

**core** · Reviewed by `search_challenge`

Without deletions Rust intersects by advance when the smaller frequency is under maxDoc divided by 32 and derives OR or difference. Java’s special two-term OR uses reader-wide ratio below 0.1.

**Limits and tradeoffs**  
Can help with skew. A balanced sparse pair may spend more on seeking than a union, depending on layout.

**Java** · IndexSearcher.java L513 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L513`) · ConjunctionDISI.java L171 (`java/core/src/java/org/apache/lucene/search/ConjunctionDISI.java#L171`)

**Rust** · weight_count.rs L766 (`crates/lucene-search/src/weight_count.rs#L766`) · weight_count.rs L806 (`crates/lucene-search/src/weight_count.rs#L806`)

**History** · [170fa36f9](history.md#rev-170fa36f9)

---

<a id="s33"></a>
### S33 · Threshold bitmaps

**core** · Reviewed by `search_challenge`

Rust adds matching bits into binary count planes and compares against the minimum. It checks a 16 MiB bitmap estimate before this plan.

**Limits and tradeoffs**  
Predictable scaling in log width times maxDoc for planes. This cap excludes expanded term lists, allocator costs and other simultaneous requests. Byte estimate excludes rounding and scratch.

**Java** · BooleanScorer.java L95 (`java/core/src/java/org/apache/lucene/search/BooleanScorer.java#L95`)

**Rust** · weight_count.rs L342 (`crates/lucene-search/src/weight_count.rs#L342`) · weight_count.rs L388 (`crates/lucene-search/src/weight_count.rs#L388`) · weight_count.rs L510 (`crates/lucene-search/src/weight_count.rs#L510`)

**History** · [0ed2584b6](history.md#rev-0ed2584b6)

---

<a id="s35"></a>
### S35 · Cache admission

**core** · Reviewed by `search_challenge`

Rust uses frequencies 2, 4 and 5 by class, a segment size guard and a relative leaf gate. Usage is recorded per eligible cache, including before the cacheability decision.

**Limits and tradeoffs**  
Protects small leaves, but per-segment histories and key creation can be expensive under churn. Minimum 10000 plus twice leaf maxDoc greater than integer mean where reader information is supplied. The doubled signed size deserves review at extreme sizes.

**Java** · UsageTrackingQueryCachingPolicy.java L122 (`java/core/src/java/org/apache/lucene/search/UsageTrackingQueryCachingPolicy.java#L122`) · LRUQueryCache.java L779 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L779`)

**Rust** · query_cache.rs L505 (`crates/lucene-search/src/query_cache.rs#L505`) · cache.rs L592 (`crates/lucene-search/src/exec/cache.rs#L592`) · cache.rs L763 (`crates/lucene-search/src/exec/cache.rs#L763`) · build.rs L79 (`crates/lucene-search/src/exec/build.rs#L79`)

**History** · [2f9c6853d](history.md#rev-2f9c6853d) · [7995cf37d](history.md#rev-7995cf37d)

---

<a id="s39"></a>
### S39 · Exclusion cache

**core** · Reviewed by `search_challenge`

Rust makes exceptions to the ordinary no-term policy for very dense exclusions and selected mixed pairs. It checks bytes before constructing the mask.

**Limits and tradeoffs**  
Useful for repeated broad exclusions. Can evict other filters from the same budget. One-off prohibited terms should not pay the full cost. Ordinary exclusion cost at least 7/8, mixed at least 1/4, subject to byte and policy gates.

**Java** · ReqExclBulkScorer.java L61 (`java/core/src/java/org/apache/lucene/search/ReqExclBulkScorer.java#L61`)

**Rust** · cache.rs L707 (`crates/lucene-search/src/exec/cache.rs#L707`) · cache.rs L721 (`crates/lucene-search/src/exec/cache.rs#L721`) · bulk.rs L2263 (`crates/lucene-search/src/exec/bulk.rs#L2263`)

**History** · [eafce08e1](history.md#rev-eafce08e1) · [f9296f058](history.md#rev-f9296f058)

---

<a id="s40"></a>
### S40 · Top-K storage

**core** · Reviewed by `search_challenge`

Rust starts sorted through K of 64. Above 16 it can convert a full queue to a heap after a shift over eight. Larger K starts on a heap.

**Limits and tradeoffs**  
Small shifts trade well against heap maintenance. Reversed ranking increases moves, bounded by the small queue cutoff. Conversion requires the queue already full, K above 16 and shift above eight.

**Java** · TopScoreDocCollector.java L42 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L42`)

**Rust** · collector.rs L559 (`crates/lucene-search/src/collector.rs#L559`) · collector.rs L808 (`crates/lucene-search/src/collector.rs#L808`) · collector.rs L1012 (`crates/lucene-search/src/collector.rs#L1012`)

**History** · [ed0f96664](history.md#rev-ed0f96664) · [d58091e01](history.md#rev-d58091e01)

---

<a id="s41"></a>
### S41 · Ties and thresholds

**core** · Reviewed by `search_challenge`

The collector exposes a bottom score and the bulk helper moves it one float up. Earlier segments may need equal scores and use a predecessor adjustment.

**Limits and tradeoffs**  
The boundary protects smaller global document IDs. Check all other consumers before changing the shared threshold representation. Exhaustive mode suppresses pruning.

**Java** · TopScoreDocCollector.java L145 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L145`) · TopScoreDocCollector.java L155 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L155`)

**Rust** · collector.rs L536 (`crates/lucene-search/src/collector.rs#L536`) · collector.rs L908 (`crates/lucene-search/src/collector.rs#L908`) · collector.rs L930 (`crates/lucene-search/src/collector.rs#L930`) · bulk_scorer.rs L165 (`crates/lucene-search/src/bulk_scorer.rs#L165`)

**History** · [074781688](history.md#rev-074781688) · [ed0f96664](history.md#rev-ed0f96664)

---

<a id="s42"></a>
### S42 · Exact total with ranks

**core** · Reviewed by `search_challenge`

The explicit split API can separate scoring from counting, use a known total, or reuse an unpruned complete result. Balanced wide OR, dominant terms and lone phrases get special treatment.

**Limits and tradeoffs**  
Two passes can save scoring or duplicate traversal. Marginal frequencies cannot predict intersection, score distribution or tail locality. Explicit API. Dominant known totals require known document counts and no live mask. Check uncached lone phrases separately.

**Java** · TopScoreDocCollector.java L58 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L58`) · IndexSearcher.java L501 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L501`)

**Rust** · multi_segment.rs L1083 (`crates/lucene-search/src/multi_segment.rs#L1083`) · multi_segment.rs L1289 (`crates/lucene-search/src/multi_segment.rs#L1289`) · multi_segment.rs L1649 (`crates/lucene-search/src/multi_segment.rs#L1649`) · multi_segment.rs L1669 (`crates/lucene-search/src/multi_segment.rs#L1669`) · multi_segment.rs L1725 (`crates/lucene-search/src/multi_segment.rs#L1725`) · multi_segment.rs L1765 (`crates/lucene-search/src/multi_segment.rs#L1765`) · multi_segment.rs L2205 (`crates/lucene-search/src/multi_segment.rs#L2205`)

**History** · [3a473bd00](history.md#rev-3a473bd00) · [d6a4659ac](history.md#rev-d6a4659ac) · [422457351](history.md#rev-422457351) · [e33fb6064](history.md#rev-e33fb6064)

---

<a id="s43"></a>
### S43 · Parallel leaves

**core** · Reviewed by `search_challenge`

The positional route requires enough estimated candidates and at least two threads and leaves. It balances by maxDoc.

**Limits and tradeoffs**  
May improve large phrase queries. Long documents and position density can skew equal-size slices. Per-slice queues and scratch multiply. Production threshold 100000 positional candidates with no active profiler. Greedy balance by maxDoc.

**Java** · IndexSearcher.java L400 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L400`) · IndexSearcher.java L759 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L759`)

**Rust** · multi_segment.rs L1787 (`crates/lucene-search/src/multi_segment.rs#L1787`) · multi_segment.rs L1797 (`crates/lucene-search/src/multi_segment.rs#L1797`) · multi_segment.rs L1895 (`crates/lucene-search/src/multi_segment.rs#L1895`)

**History** · [019d7d589](history.md#rev-019d7d589)

---

<a id="s44"></a>
### S44 · Combined facets

**core** · Reviewed by `search_challenge`

Facets alone can omit scores. Rust top hits plus facets uses Complete, a shared top queue and prepared slices.

**Limits and tradeoffs**  
Shares setup and keeps exact membership. The batch exclusion gap now affects both outputs even if the user only requests ten hits. Prepared slices here run serially against a shared queue.

**Java** · FacetsCollector.java L96 (`java/facet/src/java/org/apache/lucene/facet/FacetsCollector.java#L96`) · IndexSearcher.java L759 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L759`)

**Rust** · facets_collector.rs L809 (`crates/lucene-facet/src/facets_collector.rs#L809`) · facets_collector.rs L861 (`crates/lucene-facet/src/facets_collector.rs#L861`) · leaf_collector.rs L240 (`crates/lucene-search/src/leaf_collector.rs#L240`) · index_searcher.rs L673 (`crates/lucene-search/src/index_searcher.rs#L673`) · facets_collector.rs L871 (`crates/lucene-facet/src/facets_collector.rs#L871`)

**History** · [0c4506da7](history.md#rev-0c4506da7) · Working tree (local inventory)

---

<a id="s45"></a>
### S45 · Sorted collection

**core** · Reviewed by `search_challenge`

The Rust field collector chooses a bulk path for score-first ordering or when tracking maximum score or enforcing a score floor. Other sorts have separate execution.

**Limits and tradeoffs**  
These routes cannot inherit a speed or correctness verdict from default relevance search. Complete tracking can reach the same two-phase filter branch. This path can also construct a second scoring tree.

**Java** · IndexSearcher.java L735 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L735`) · TopScoreDocCollector.java L58 (`java/core/src/java/org/apache/lucene/search/TopScoreDocCollector.java#L58`)

**Rust** · top_field.rs L5243 (`crates/lucene-search/src/top_field.rs#L5243`) · top_field.rs L5328 (`crates/lucene-search/src/top_field.rs#L5328`) · top_field.rs L5355 (`crates/lucene-search/src/top_field.rs#L5355`) · top_field.rs L5381 (`crates/lucene-search/src/top_field.rs#L5381`)

**History** · [72afa2036](history.md#rev-72afa2036)

---

## Earlier algorithm gaps

<a id="r01"></a>
### R01 · Filtered graph visit budget

**core** · Reviewed by `index_review`

Java can charge a full accepted neighbor batch past the budget. Rust deliberately trims the batch. With one visit left the second, better neighbor may enter Java partial hits only.

**Limits and tradeoffs**  
Exact retry often masks the difference. Entry seeds can exceed the nominal limit. Restrict to filtered graph traversal and partial or timed-out results.

**Java** · FilteredHnswGraphSearcher.java L129 (`java/core/src/java/org/apache/lucene/util/hnsw/FilteredHnswGraphSearcher.java#L129`) · FilteredHnswGraphSearcher.java L190 (`java/core/src/java/org/apache/lucene/util/hnsw/FilteredHnswGraphSearcher.java#L190`) · HnswGraphSearcher.java L339 (`java/core/src/java/org/apache/lucene/util/hnsw/HnswGraphSearcher.java#L339`) · AbstractKnnVectorQuery.java L278 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L278`)

**Rust** · hnsw.rs L1400 (`crates/lucene-codecs/src/hnsw.rs#L1400`) · hnsw.rs L1494 (`crates/lucene-codecs/src/hnsw.rs#L1494`) · hnsw.rs L1766 (`crates/lucene-codecs/src/hnsw.rs#L1766`) · hnsw_vectors.rs L1504 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1504`) · vector_query.rs L1481 (`crates/lucene-search/src/vector_query.rs#L1481`) · vector_query.rs L1535 (`crates/lucene-search/src/vector_query.rs#L1535`)

**History** · [eda59257b](history.md#rev-eda59257b) · [9f565b464](history.md#rev-9f565b464)

---

<a id="r02"></a>
### R02 · Repeated supplier request

**join** · Reviewed by `analysis_review`

Java guards repeated supplier requests on one weight and leaf. Rust creates independent cursor and count state per scorer.

**Limits and tradeoffs**  
Each new construction has its own cost. Separate searches are not this case. No evidence of an incorrect parent limit in an ordinary invocation.

**Java** · ParentsChildrenBlockJoinQuery.java L151 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L151`) · ParentsChildrenBlockJoinQuery.java L191 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L191`)

**Rust** · extended.rs L226 (`crates/lucene-search/src/exec/extended.rs#L226`) · join.rs L804 (`crates/lucene-search/src/exec/join.rs#L804`) · join.rs L912 (`crates/lucene-search/src/exec/join.rs#L912`)

**History** · [e54b44e37](history.md#rev-e54b44e37)

---

<a id="r03"></a>
### R03 · Result cache eviction scope

**core** · Reviewed by `search_challenge`

Java defaults to 1000 queries and min(32 MiB, heap/20) and can evict across leaves by query. Rust caps each segment at 1000 entries and 16 MiB with a shared configurable default 256 MiB and entry safeguards.

**Limits and tradeoffs**  
Budget pressure can require scanning registered caches for older entries. Local hot queries and many leaves compete differently. Compare equivalent budgets and active segment counts.

**Java** · IndexSearcher.java L95 (`java/core/src/java/org/apache/lucene/search/IndexSearcher.java#L95`) · LRUQueryCache.java L283 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L283`) · LRUQueryCache.java L346 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L346`) · LRUQueryCache.java L406 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L406`)

**Rust** · cache.rs L47 (`crates/lucene-search/src/exec/cache.rs#L47`) · cache.rs L171 (`crates/lucene-search/src/exec/cache.rs#L171`) · cache.rs L269 (`crates/lucene-search/src/exec/cache.rs#L269`) · cache.rs L935 (`crates/lucene-search/src/exec/cache.rs#L935`) · memory.rs L211 (`crates/lucene-ffi/src/memory.rs#L211`)

**History** · [77f7a8545](history.md#rev-77f7a8545) · [67c1ee8b7](history.md#rev-67c1ee8b7) · [eafce08e1](history.md#rev-eafce08e1)

---

<a id="r04"></a>
### R04 · Debug preselection

**monitor** · Reviewed by `search_challenge`

Java forces a default scorer and calls weight matches. Rust reconstructs field hits recursively and can check wanted terms for each indexed value, copying display text per hit.

**Limits and tradeoffs**  
Debug scope only. Cost grows with selected candidates, values and requested term width. No general presearcher mismatch established.

**Java** · Monitor.java L317 (`java/monitor/src/java/org/apache/lucene/monitor/Monitor.java#L317`) · Monitor.java L366 (`java/monitor/src/java/org/apache/lucene/monitor/Monitor.java#L366`) · ForceNoBulkScoringQuery.java L43 (`java/monitor/src/java/org/apache/lucene/monitor/ForceNoBulkScoringQuery.java#L43`) · ForceNoBulkScoringQuery.java L73 (`java/monitor/src/java/org/apache/lucene/monitor/ForceNoBulkScoringQuery.java#L73`)

**Rust** · facade.rs L441 (`crates/lucene-monitor/src/facade.rs#L441`) · index.rs L729 (`crates/lucene-monitor/src/index.rs#L729`) · index.rs L801 (`crates/lucene-monitor/src/index.rs#L801`)

**History** · [c8b5a0392](history.md#rev-c8b5a0392) · [a0861906e](history.md#rev-a0861906e)

---

<a id="r05"></a>
### R05 · Named matches

**core** · Reviewed by `search_challenge`

Java carries names through rewrite. Rust supports wrappers on constructed trees, while its explicit helper reevaluates supplied clauses per document.

**Limits and tradeoffs**  
Work follows requested names and clause cost. No production call site established for the public helper. Distinguish tree traversal from clause reevaluation.

**Java** · NamedMatches.java L69 (`java/core/src/java/org/apache/lucene/search/NamedMatches.java#L69`) · NamedMatches.java L99 (`java/core/src/java/org/apache/lucene/search/NamedMatches.java#L99`)

**Rust** · matches.rs L256 (`crates/lucene-search/src/matches.rs#L256`) · matches.rs L1068 (`crates/lucene-search/src/matches.rs#L1068`) · matches.rs L1161 (`crates/lucene-search/src/matches.rs#L1161`)

**History** · [4f0de322b](history.md#rev-4f0de322b)

---

<a id="r06"></a>
### R06 · Query profiling

**sandbox** · Reviewed by `search_challenge`

Java profiles rewrite and weight creation. Rust prepares statistics before the session and samples scorer timers. Both can use generic bulk scoring during profiling.

**Limits and tradeoffs**  
Neither profile necessarily exercises the accelerated production bulk path. Timing boundaries matter. This corrects an overly broad Rust-only interpretation.

**Java** · QueryProfilerIndexSearcher.java L42 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerIndexSearcher.java#L42`) · QueryProfilerWeight.java L53 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerWeight.java#L53`)

**Rust** · profile_search.rs L73 (`crates/lucene-search/src/profile_search.rs#L73`) · profile_search.rs L129 (`crates/lucene-search/src/profile_search.rs#L129`) · profile.rs L35 (`crates/lucene-search/src/exec/profile.rs#L35`) · profile.rs L88 (`crates/lucene-search/src/exec/profile.rs#L88`) · profile.rs L480 (`crates/lucene-search/src/exec/profile.rs#L480`)

**History** · [24f584a52](history.md#rev-24f584a52)

---

<a id="r07"></a>
### R07 · Scale extrema preparation

**queries** · Reviewed by `analysis_review`

Java defers extrema. Ordinary Rust shared reader snapshots also defer under a mutex with retryable publication. Synthetic or mismatched views, explicit similarity or custom scoring inputs can require eager preparation to preserve the supplied view.

**Limits and tradeoffs**  
An unused eager source can still scan the corpus. Numeric windows hold 256 documents and include deleted values. Query-source behavior depends on the scorer. The earlier cost classification is conditional.

**Java** · ScaleFloatFunction.java L61 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ScaleFloatFunction.java#L61`) · ScaleFloatFunction.java L149 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ScaleFloatFunction.java#L149`)

**Rust** · functions.rs L923 (`crates/lucene-search/src/function/valuesource/functions.rs#L923`) · functions.rs L982 (`crates/lucene-search/src/function/valuesource/functions.rs#L982`) · functions.rs L1072 (`crates/lucene-search/src/function/valuesource/functions.rs#L1072`) · fields.rs L522 (`crates/lucene-search/src/function/valuesource/fields.rs#L522`) · query.rs L52 (`crates/lucene-search/src/function/valuesource/query.rs#L52`)

**History** · [951494268](history.md#rev-951494268) · [fdcbd8d08](history.md#rev-fdcbd8d08) · [c49f72709](history.md#rev-c49f72709) · [daf328d9e](history.md#rev-daf328d9e)

---

<a id="r08"></a>
### R08 · Standalone cache lifecycle

**core** · Reviewed by `search_challenge`

Java listens to core close and can gate by lead cost. Standalone Rust keys and invalidation belong to the caller. Hits precede policy and the interface has no lead cost.

**Limits and tradeoffs**  
Reusing keys across changed postings without invalidation risks stale sets. The helper reapplies live bits, so deletions alone do not imply stale answers. Separate from the segment cache.

**Java** · LRUQueryCache.java L317 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L317`) · LRUQueryCache.java L374 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L374`) · LRUQueryCache.java L841 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L841`)

**Rust** · query_cache.rs L261 (`crates/lucene-search/src/query_cache.rs#L261`) · query_cache.rs L351 (`crates/lucene-search/src/query_cache.rs#L351`) · query_cache.rs L620 (`crates/lucene-search/src/query_cache.rs#L620`)

**History** · [243baf4b8](history.md#rev-243baf4b8) · [eb76a889c](history.md#rev-eb76a889c)

---

<a id="r09"></a>
### R09 · Direct SimpleText vector search

**codecs** · Reviewed by `analysis_review`

Accepted ordinals, termination and visit accounting drive a flat scan. Rust checks for zero cosine and nonfinite results and can return early on a missing field. Direct Java access can dereference a missing reader result.

**Limits and tradeoffs**  
Higher layers may validate first. Cost follows ordinals visited and dimension. Keep this comparison separate from TXT01.

**Java** · SimpleTextKnnVectorsReader.java L118 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L118`) · SimpleTextKnnVectorsReader.java L151 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L151`) · SimpleTextKnnVectorsReader.java L187 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L187`) · SimpleTextKnnVectorsReader.java L217 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L217`)

**Rust** · knn_vectors_reader.rs L97 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L97`) · knn_vectors_reader.rs L283 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L283`)

**History** · [b8122d02d](history.md#rev-b8122d02d)

---

<a id="r10"></a>
### R10 · Candidate selection

**monitor** · Reviewed by `search_challenge`

The native selector uses postings and slot sets for generated term, term set and Boolean forms. Each bitmap combination can visit ceil(slots/64) words plus posting work. Java uses its searcher.

**Limits and tradeoffs**  
Nondefault minimum votes are not generally interpreted here. The generated forms examined use the supported subset. See MON01 for delete history.

**Java** · ReadonlyQueryIndex.java L73 (`java/monitor/src/java/org/apache/lucene/monitor/ReadonlyQueryIndex.java#L73`) · WritableQueryIndex.java L206 (`java/monitor/src/java/org/apache/lucene/monitor/WritableQueryIndex.java#L206`)

**Rust** · index.rs L220 (`crates/lucene-monitor/src/index.rs#L220`) · index.rs L519 (`crates/lucene-monitor/src/index.rs#L519`) · index.rs L648 (`crates/lucene-monitor/src/index.rs#L648`) · presearcher.rs L183 (`crates/lucene-monitor/src/presearcher.rs#L183`) · presearcher.rs L267 (`crates/lucene-monitor/src/presearcher.rs#L267`)

**History** · [1025c02cf](history.md#rev-1025c02cf) · [a0861906e](history.md#rev-a0861906e) · [c8b5a0392](history.md#rev-c8b5a0392)

---

## analysis/common

<a id="a01"></a>
### A01 · Morphological lattice

**analysis/common** · Reviewed by `analysis_review`, `search_challenge`

Both minimize predecessor cost plus connection cost with strict first-minimum ties, then apply word and applicable non-user penalties. Rust hoists a connection row and space cost.

**Limits and tradeoffs**  
Linear work over predecessor alternatives per candidate. Assumes valid dictionary IDs. Hoisting reduces repeated operations but cannot bound ambiguous lattices.

**Java** · Viterbi.java L449 (`java/analysis/common/src/java/org/apache/lucene/analysis/morph/Viterbi.java#L449`)

**Rust** · viterbi.rs L791 (`crates/lucene-analysis/src/morph/viterbi.rs#L791`)

**History** · [b5be9403a](history.md#rev-b5be9403a)

---

## analysis/icu

<a id="a04"></a>
### A04 · Refill and safe boundary

**analysis/icu** · Reviewed by `analysis_review`, `search_challenge`

Both carry the suffix after the last whitespace in a 4096 UTF-16 unit buffer and consume a full buffer if no whitespace occurs.

**Limits and tradeoffs**  
Refill storage is bounded and very long uninterrupted tokens may be split in either implementation. This does not verify locale rules or external data.

**Java** · ICUTokenizer.java L41 (`java/analysis/icu/src/java/org/apache/lucene/analysis/icu/segmentation/ICUTokenizer.java#L41`) · ICUTokenizer.java L143 (`java/analysis/icu/src/java/org/apache/lucene/analysis/icu/segmentation/ICUTokenizer.java#L143`)

**Rust** · tokenizer.rs L17 (`crates/lucene-analysis-icu/src/segmentation/tokenizer.rs#L17`) · tokenizer.rs L63 (`crates/lucene-analysis-icu/src/segmentation/tokenizer.rs#L63`)

**History** · [55ee830f9](history.md#rev-55ee830f9)

---

## analysis/kuromoji

<a id="a02"></a>
### A02 · Unknown run length

**analysis/kuromoji** · Reviewed by `analysis_review`, `search_challenge`

Both extend by character class and punctuation. Rust reuses a known suffix strictly inside a previously scanned run shorter than 1024, resetting with the input.

**Limits and tradeoffs**  
Avoids repeated scans at overlapping starts. Capped runs are excluded since later starts may extend farther. No claim about all N-best paths.

**Java** · ViterbiNBest.java L122 (`java/analysis/kuromoji/src/java/org/apache/lucene/analysis/ja/ViterbiNBest.java#L122`)

**Rust** · viterbi.rs L300 (`crates/lucene-analysis-kuromoji/src/viterbi.rs#L300`) · tokenizer.rs L308 (`crates/lucene-analysis-kuromoji/src/tokenizer.rs#L308`)

**History** · [985a03e72](history.md#rev-985a03e72)

---

## analysis/morfologik

<a id="a05"></a>
### A05 · Lemma lookup

**analysis/morfologik** · Reviewed by `analysis_review`, `search_challenge`

After a miss Rust still computes lowercase but skips a duplicate lookup when unchanged. Additional forms stack at position increment zero.

**Limits and tradeoffs**  
Saves a dictionary probe on unchanged misses. Cost still includes case conversion and the count and length of emitted lemmas.

**Java** · MorfologikFilter.java L113 (`java/analysis/morfologik/src/java/org/apache/lucene/analysis/morfologik/MorfologikFilter.java#L113`)

**Rust** · filter.rs L142 (`crates/lucene-analysis-morfologik/src/filter.rs#L142`) · filter.rs L158 (`crates/lucene-analysis-morfologik/src/filter.rs#L158`)

**History** · [735a002ee](history.md#rev-735a002ee)

---

## analysis/nori

<a id="a03"></a>
### A03 · Unknown grouping

**analysis/nori** · Reviewed by `analysis_review`, `search_challenge`

Both allow Common or Inherited script adoption, update the class and handle nonspacing marks, digit and punctuation boundaries while grouping.

**Limits and tradeoffs**  
Cost follows examined run length per start, capped at 1024. Context-dependent adoption limits transferring the Japanese suffix optimization. Unicode table parity remains open.

**Java** · Viterbi.java L91 (`java/analysis/nori/src/java/org/apache/lucene/analysis/ko/Viterbi.java#L91`) · Viterbi.java L420 (`java/analysis/nori/src/java/org/apache/lucene/analysis/ko/Viterbi.java#L420`)

**Rust** · viterbi.rs L56 (`crates/lucene-analysis-nori/src/viterbi.rs#L56`) · viterbi.rs L204 (`crates/lucene-analysis-nori/src/viterbi.rs#L204`)

**History** · [1d917358b](history.md#rev-1d917358b)

---

## analysis/opennlp

<a id="a06"></a>
### A06 · Sentence snapshots

**analysis/opennlp** · Reviewed by `analysis_review`, `search_challenge`

Sentence lookahead buffers token state before tagging. Rust recycles spare snapshots with clone_from and can retain spare entries across resets.

**Limits and tradeoffs**  
Long sentences raise high-water storage. Active entries drop on reset. Term, type and custom attributes can still allocate. Model equivalence is outside this check.

**Java** · SentenceAttributeExtractor.java L51 (`java/analysis/opennlp/src/java/org/apache/lucene/analysis/opennlp/SentenceAttributeExtractor.java#L51`) · OpenNLPPOSFilter.java L48 (`java/analysis/opennlp/src/java/org/apache/lucene/analysis/opennlp/OpenNLPPOSFilter.java#L48`)

**Rust** · filters.rs L18 (`crates/lucene-analysis-opennlp/src/filters.rs#L18`) · filters.rs L37 (`crates/lucene-analysis-opennlp/src/filters.rs#L37`) · filters.rs L145 (`crates/lucene-analysis-opennlp/src/filters.rs#L145`) · attributes.rs L514 (`crates/lucene-analysis/src/attributes.rs#L514`)

**History** · [432d118c6](history.md#rev-432d118c6) · [0a78569ff](history.md#rev-0a78569ff)

---

## analysis/phonetic

<a id="a07"></a>
### A07 · Phonetic injection

**analysis/phonetic** · Reviewed by `analysis_review`, `search_challenge`

For inject=true and distinct nonempty output both emit the encoding, then the original token at increment zero. Other cases can pass through.

**Limits and tradeoffs**  
One deferred state per active filter. Output may double, affecting postings and downstream graph size. Applies to PhoneticFilter only.

**Java** · PhoneticFilter.java L57 (`java/analysis/phonetic/src/java/org/apache/lucene/analysis/phonetic/PhoneticFilter.java#L57`)

**Rust** · filters.rs L59 (`crates/lucene-analysis-phonetic/src/filters.rs#L59`)

**History** · [64aa77c7a](history.md#rev-64aa77c7a) · [1d917358b](history.md#rev-1d917358b)

---

## analysis/smartcn

<a id="a08"></a>
### A08 · Bigram shortest path

**analysis/smartcn** · Reviewed by `analysis_review`, `search_challenge`

Same smoothed transition formula and strict minimum. Rust uses numeric edges and extends hashes computed once for the left term and delimiter.

**Limits and tradeoffs**  
Avoids repeated prefix copies. Edge count still controls graph storage and path work. No bitwise floating-point equivalence claim.

**Java** · BiSegGraph.java L91 (`java/analysis/smartcn/src/java/org/apache/lucene/analysis/cn/smart/hhmm/BiSegGraph.java#L91`) · BiSegGraph.java L179 (`java/analysis/smartcn/src/java/org/apache/lucene/analysis/cn/smart/hhmm/BiSegGraph.java#L179`)

**Rust** · bi_seg_graph.rs L24 (`crates/lucene-analysis-smartcn/src/hhmm/bi_seg_graph.rs#L24`) · bi_seg_graph.rs L93 (`crates/lucene-analysis-smartcn/src/hhmm/bi_seg_graph.rs#L93`) · bi_seg_graph.rs L158 (`crates/lucene-analysis-smartcn/src/hhmm/bi_seg_graph.rs#L158`)

**History** · [793568938](history.md#rev-793568938) · [0a78569ff](history.md#rev-0a78569ff)

---

## analysis/stempel

<a id="a09"></a>
### A09 · Stem command

**analysis/stempel** · Reviewed by `analysis_review`, `search_challenge`

Both gate on keyword and minimum UTF-16 length, default three. They obtain a last-path trie command and apply a diff with nonempty replacement.

**Limits and tradeoffs**  
Work follows word and command lengths. Reuse helps allocation. Does not verify every table, language exception or offset.

**Java** · StempelFilter.java L63 (`java/analysis/stempel/src/java/org/apache/lucene/analysis/stempel/StempelFilter.java#L63`) · StempelStemmer.java L79 (`java/analysis/stempel/src/java/org/apache/lucene/analysis/stempel/StempelStemmer.java#L79`)

**Rust** · filter.rs L67 (`crates/lucene-analysis-stempel/src/filter.rs#L67`) · stemmer.rs L57 (`crates/lucene-analysis-stempel/src/stemmer.rs#L57`)

**History** · [fbfc3641a](history.md#rev-fbfc3641a) · [0a78569ff](history.md#rev-0a78569ff)

---

## backward-codecs

<a id="b01"></a>
### B01 · Lucene101 patched frame

**backward-codecs** · Reviewed by `analysis_review`

For valid 128-value int blocks both use low five width bits, exception patches and a zero-width constant case. Rust uses word scratch. Skipping a valid int constant with a variable long reader consumes the same encoding.

**Limits and tradeoffs**  
Bounded per-block space and work plus exceptions. Corrupt encodings, other versions and other word modes need separate checks.

**Java** · PForUtil.java L106 (`java/backward-codecs/src/java/org/apache/lucene/backward_codecs/lucene101/PForUtil.java#L106`) · PForUtil.java L131 (`java/backward-codecs/src/java/org/apache/lucene/backward_codecs/lucene101/PForUtil.java#L131`)

**Rust** · for_util.rs L318 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L318`) · for_util.rs L350 (`crates/lucene-codecs/src/backward_codecs/for_util.rs#L350`)

**History** · [ee9ad583c](history.md#rev-ee9ad583c)

---

## benchmark

<a id="t04"></a>
### T04 · Quality statistics

**benchmark** · Reviewed by `index_review`

Sequential rank checks, precision through 20, reciprocal rank for a first relevant hit through five and recall fallback align. Rust saturates timing addition.

**Limits and tradeoffs**  
Amortized constant update with a recall list growing by relevant hits. ByTask execution lies outside this quality subset.

**Java** · QualityStats.java L28 (`java/benchmark/src/java/org/apache/lucene/benchmark/quality/QualityStats.java#L28`) · QualityStats.java L81 (`java/benchmark/src/java/org/apache/lucene/benchmark/quality/QualityStats.java#L81`) · Benchmark.java L72 (`java/benchmark/src/java/org/apache/lucene/benchmark/byTask/Benchmark.java#L72`)

**Rust** · mod.rs L1 (`crates/lucene-tools/src/benchmark/mod.rs#L1`) · quality.rs L134 (`crates/lucene-tools/src/benchmark/quality.rs#L134`) · quality.rs L180 (`crates/lucene-tools/src/benchmark/quality.rs#L180`)

**History** · [bf7f37638](history.md#rev-bf7f37638)

---

## benchmark-jmh

<a id="t05"></a>
### T05 · JMH launcher

**benchmark-jmh** · Reviewed by `index_review`

The launcher delegates to JMH. No paired Rust launcher in this source scope.

**Limits and tradeoffs**  
Harness only. No benchmark run or inference about runtime.

**Java** · Main.java L23 (`java/benchmark-jmh/src/java/org/apache/lucene/benchmark/jmh/Main.java#L23`)

---

## codecs

<a id="v01"></a>
### V01 · Binary similarity

**codecs** · Reviewed by `analysis_review`

Both score via normalized XOR bit count. Rust owns the byte target.

**Limits and tradeoffs**  
Linear work per candidate in dimension bytes. Copy cost amortizes across many candidates. This does not cover graph recall or all vector formats.

**Java** · FlatBitVectorsScorer.java L66 (`java/codecs/src/java/org/apache/lucene/codecs/bitvectors/FlatBitVectorsScorer.java#L66`) · FlatBitVectorsScorer.java L73 (`java/codecs/src/java/org/apache/lucene/codecs/bitvectors/FlatBitVectorsScorer.java#L73`)

**Rust** · mod.rs L85 (`crates/lucene-codecs/src/bitvectors/mod.rs#L85`) · mod.rs L123 (`crates/lucene-codecs/src/bitvectors/mod.rs#L123`) · mod.rs L144 (`crates/lucene-codecs/src/bitvectors/mod.rs#L144`)

**History** · [caee20625](history.md#rev-caee20625)

---

## core

<a id="c01"></a>
### C01 · Postings block skips

**core** · Reviewed by `index_review`, `search_challenge`

Both use the Lucene104 block hierarchy. A full level-one span covers 32 blocks of 256 docs. Shallow movement can inspect skip data and defer decoding the selected body.

**Limits and tradeoffs**  
Large jumps can bypass 8192-doc groups. Consecutive access amortizes headers differently. See PST01 for work after a refill.

**Java** · Lucene104PostingsReader.java L676 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L676`) · Lucene104PostingsReader.java L820 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L820`) · Lucene104PostingsReader.java L881 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L881`) · Lucene104PostingsFormat.java L348 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsFormat.java#L348`)

**Rust** · postings.rs L5536 (`crates/lucene-codecs/src/postings.rs#L5536`) · postings.rs L5881 (`crates/lucene-codecs/src/postings.rs#L5881`) · postings.rs L6070 (`crates/lucene-codecs/src/postings.rs#L6070`)

**History** · [698673886](history.md#rev-698673886)

---

<a id="c02"></a>
### C02 · BlockTree seek

**core** · Reviewed by `index_review`, `search_challenge`

Trie navigation narrows to a block before a local scan. Rust can reuse scratch via eight locked slots per FieldTerms and allocate on a failed try_lock.

**Limits and tradeoffs**  
Reuse saves allocation for repeated seeks. Slots bound this pool only. Simultaneous misses can require independent scratch. Shared prefixes and floor blocks matter.

**Java** · SegmentTermsEnum.java L253 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/SegmentTermsEnum.java#L253`) · SegmentTermsEnum.java L486 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/SegmentTermsEnum.java#L486`) · FieldReader.java L140 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/FieldReader.java#L140`)

**Rust** · blocktree.rs L1605 (`crates/lucene-codecs/src/blocktree.rs#L1605`) · blocktree.rs L1925 (`crates/lucene-codecs/src/blocktree.rs#L1925`) · blocktree.rs L2867 (`crates/lucene-codecs/src/blocktree.rs#L2867`) · blocktree.rs L2966 (`crates/lucene-codecs/src/blocktree.rs#L2966`)

**History** · [e0f00a118](history.md#rev-e0f00a118)

---

<a id="c03"></a>
### C03 · BKD intersection

**core** · Reviewed by `index_review`, `search_challenge`

Outside nodes are pruned, inside nodes can emit IDs without individual value tests, and crossing leaves require point checks. Rust also recognizes whole nodes.

**Limits and tradeoffs**  
Work follows visited cells and emitted points. Broad or boundary-heavy inputs can reach most points. Separate the cost of collecting or deduplicating IDs.

**Java** · PointValues.java L354 (`java/core/src/java/org/apache/lucene/index/PointValues.java#L354`)

**Rust** · points.rs L1431 (`crates/lucene-codecs/src/points.rs#L1431`) · points.rs L1484 (`crates/lucene-codecs/src/points.rs#L1484`) · ranges.rs L1192 (`crates/lucene-search/src/exec/ranges.rs#L1192`)

**History** · [4defc30d8](history.md#rev-4defc30d8)

---

<a id="c04"></a>
### C04 · Stored field visits

**core** · Reviewed by `index_review`, `search_challenge`

Both support selective visits and sliced data. Rust can retain one decompressed nonsliced chunk per thread after nearby misses on the same serial, distance 1 through 8 and up to 1 MiB.

**Limits and tradeoffs**  
Clustered hits benefit. Random visits and large chunks can miss. The limit does not cover all per-run scratch or all workers.

**Java** · Lucene90CompressingStoredFieldsReader.java L591 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L591`) · Lucene90CompressingStoredFieldsReader.java L647 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L647`) · Lucene90CompressingStoredFieldsReader.java L673 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L673`)

**Rust** · stored_fields.rs L801 (`crates/lucene-codecs/src/stored_fields.rs#L801`) · stored_fields.rs L1186 (`crates/lucene-codecs/src/stored_fields.rs#L1186`) · directory_reader.rs L1683 (`crates/lucene-search/src/directory_reader.rs#L1683`) · stored_files.rs L95 (`crates/lucene-search/src/directory_reader/stored_files.rs#L95`)

**History** · [ac27a5e88](history.md#rev-ac27a5e88) · [411701a26](history.md#rev-411701a26)

---

<a id="c05"></a>
### C05 · Natural tiered merge choice

**core** · Reviewed by `index_review`

Both normally reject candidates below 1.5 times the largest live-weighted segment, with deletion and size exceptions. Default score minimizes floored skew × live bytes^0.05 × (live/raw)^2 and uses ideal skew for capped merges.

**Limits and tradeoffs**  
Linear scoring per candidate, constant extra score space. Protects against repeatedly rewriting one large segment. Rust exponent configuration and zero guards limit exact numeric parity. Distinguish policy from IDX01.

**Java** · TieredMergePolicy.java L622 (`java/core/src/java/org/apache/lucene/index/TieredMergePolicy.java#L622`) · TieredMergePolicy.java L718 (`java/core/src/java/org/apache/lucene/index/TieredMergePolicy.java#L718`)

**Rust** · index_writer.rs L5287 (`crates/lucene-index/src/index_writer.rs#L5287`) · merge_policy.rs L292 (`crates/lucene-index/src/merge_policy.rs#L292`) · merge_policy.rs L804 (`crates/lucene-index/src/merge_policy.rs#L804`) · merge_policy.rs L872 (`crates/lucene-index/src/merge_policy.rs#L872`)

**History** · [eb76a889c](history.md#rev-eb76a889c)

---

<a id="c06"></a>
### C06 · Intersection population count

**core** · Reviewed by `index_review`

Both AND and count over the shorter word prefix. Rust uses AVX512 VPOPCNTDQ for at least 32 shared words on supported CPUs, with four accumulators on the scalar route.

**Limits and tradeoffs**  
Constant extra space, linear words even if bits are sparse. Dense cached sets with deletions and filtered vectors can benefit. Assumes cleared trailing bits. Java may vectorize too.

**Java** · FixedBitSet.java L98 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L98`)

**Rust** · fixed_bit_set.rs L427 (`crates/lucene-util/src/fixed_bit_set.rs#L427`) · popcount.rs L40 (`crates/lucene-util/src/popcount.rs#L40`) · popcount.rs L75 (`crates/lucene-util/src/popcount.rs#L75`) · popcount.rs L139 (`crates/lucene-util/src/popcount.rs#L139`) · cache.rs L89 (`crates/lucene-search/src/exec/cache.rs#L89`) · vector_query.rs L2467 (`crates/lucene-search/src/vector_query.rs#L2467`)

**History** · [090002f14](history.md#rev-090002f14)

---

<a id="c07"></a>
### C07 · Buffered term deletes

**core** · Reviewed by `index_review`

Both keep the greatest document boundary per repeated term. Java prefix-codes sorted global terms. Rust shares Arc terms between buffers and freezes into a sorted vector.

**Limits and tradeoffs**  
Expected constant hash operations per key plus hashing bytes. U distinct terms require O(U) entries and up to O(U log U) comparisons on freeze. Sharing and prefix compression save different bytes.

**Java** · BufferedUpdates.java L115 (`java/core/src/java/org/apache/lucene/index/BufferedUpdates.java#L115`) · BufferedUpdates.java L184 (`java/core/src/java/org/apache/lucene/index/BufferedUpdates.java#L184`) · FrozenBufferedUpdates.java L85 (`java/core/src/java/org/apache/lucene/index/FrozenBufferedUpdates.java#L85`)

**Rust** · buffered_updates.rs L288 (`crates/lucene-index/src/buffered_updates.rs#L288`) · buffered_updates.rs L317 (`crates/lucene-index/src/buffered_updates.rs#L317`) · buffered_updates.rs L461 (`crates/lucene-index/src/buffered_updates.rs#L461`) · buffered_updates.rs L765 (`crates/lucene-index/src/buffered_updates.rs#L765`)

**History** · [2e3e0ed44](history.md#rev-2e3e0ed44)

---

<a id="c08"></a>
### C08 · BM25 score arithmetic

**core** · Reviewed by `search_challenge`

Both use double log ratios and phrase sums converted to float, boost × IDF and the monotone weight − weight/(1 + frequency × inverse norm) with default k1 1.2 and b 0.75. Rust can share inverse tables keyed by average bits under a mutex.

**Limits and tradeoffs**  
256 floats per table and constant posting arithmetic. Generic scorer can own its table. Statistics, logarithm rounding, extreme parameters and the frequency supplied by the matcher are separate questions.

**Java** · BM25Similarity.java L98 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L98`) · BM25Similarity.java L161 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L161`) · BM25Similarity.java L218 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L218`)

**Rust** · similarity.rs L83 (`crates/lucene-search/src/similarity.rs#L83`) · similarity.rs L196 (`crates/lucene-search/src/similarity.rs#L196`) · similarity.rs L254 (`crates/lucene-search/src/similarity.rs#L254`) · field_norms.rs L143 (`crates/lucene-search/src/field_norms.rs#L143`) · build.rs L567 (`crates/lucene-search/src/exec/build.rs#L567`) · bulk_scorer.rs L1035 (`crates/lucene-search/src/bulk_scorer.rs#L1035`) · similarities.rs L328 (`crates/lucene-search/src/similarities.rs#L328`) · directory_reader.rs L3265 (`crates/lucene-search/src/directory_reader.rs#L3265`)

**History** · [eb76a889c](history.md#rev-eb76a889c) · [39b53be1a](history.md#rev-39b53be1a) · [4cc060492](history.md#rev-4cc060492) · [e732cd178](history.md#rev-e732cd178)

---

<a id="c09"></a>
### C09 · Early sorted termination

**core** · Reviewed by `search_challenge`

Both can stop after the threshold and a noncompetitive hit in eligible ordered inputs, or keep counting. Rust can count document runs. Native index-sort prefix information is caller supplied and defaults false in the cited reader path.

**Limits and tradeoffs**  
Queue space scales with K and sort keys, replacements with log K plus key costs. Host-supplied prefix evidence matters. Check ascending document order separately from field-prefix eligibility.

**Java** · TopFieldCollector.java L58 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L58`) · TopFieldCollector.java L151 (`java/core/src/java/org/apache/lucene/search/TopFieldCollector.java#L151`)

**Rust** · top_field.rs L1280 (`crates/lucene-search/src/top_field.rs#L1280`) · top_field.rs L4042 (`crates/lucene-search/src/top_field.rs#L4042`) · top_field.rs L4563 (`crates/lucene-search/src/top_field.rs#L4563`) · walk.rs L342 (`crates/lucene-search/src/top_field/walk.rs#L342`) · directory_reader.rs L3469 (`crates/lucene-search/src/directory_reader.rs#L3469`) · directory_reader.rs L3544 (`crates/lucene-search/src/directory_reader.rs#L3544`) · reader_search.rs L1536 (`crates/lucene-engine/src/reader_search.rs#L1536`) · sort_prefix.rs L413 (`crates/lucene-search/src/exec/sort_prefix.rs#L413`)

**History** · [3b34ab5be](history.md#rev-3b34ab5be) · [e6d623afb](history.md#rev-e6d623afb)

---

## core.tests

<a id="t06"></a>
### T06 · Module reference stub

**core.tests** · Reviewed by `index_review`

Module test and empty reference class. No production operator to compare.

**Limits and tradeoffs**  
Java module-system fixture only. No throughput or memory verdict.

**Java** · EmptyReference.java L20 (`java/core.tests/src/java/org/apache/lucene/core/tests/main/EmptyReference.java#L20`)

---

## demo

<a id="t01"></a>
### T01 · Interactive paging

**demo** · Reviewed by `index_review`

Both initially request five pages and can rerun with the reported total on demand.

**Limits and tradeoffs**  
Queue size can jump with the reported count. A lower-bound total is not an exact page count. Demo scope.

**Java** · SearchFiles.java L178 (`java/demo/src/java/org/apache/lucene/demo/SearchFiles.java#L178`) · SearchFiles.java L202 (`java/demo/src/java/org/apache/lucene/demo/SearchFiles.java#L202`)

**Rust** · search_files.rs L437 (`crates/lucene-tools/src/demo/search_files.rs#L437`) · search_files.rs L458 (`crates/lucene-tools/src/demo/search_files.rs#L458`)

**History** · [9aa2888e8](history.md#rev-9aa2888e8)

---

## expressions

<a id="x04"></a>
### X04 · Expression compilation

**expressions** · Reviewed by `index_review`

Java emits a class via ASM. Rust constructs evaluators and can run a column program for supported operators with a fallback.

**Limits and tradeoffs**  
Batching can amortize dispatch over many rows. Unsupported programs and short runs may pay setup without reuse. Check floating edge cases separately.

**Java** · JavascriptCompiler.java L288 (`java/expressions/src/java/org/apache/lucene/expressions/js/JavascriptCompiler.java#L288`)

**Rust** · js.rs L1231 (`crates/lucene-expressions/src/js.rs#L1231`) · js.rs L1904 (`crates/lucene-expressions/src/js.rs#L1904`) · js.rs L2170 (`crates/lucene-expressions/src/js.rs#L2170`) · vector.rs L407 (`crates/lucene-expressions/src/vector.rs#L407`) · vector.rs L569 (`crates/lucene-expressions/src/vector.rs#L569`)

**History** · [9622ab516](history.md#rev-9622ab516) · [eafb02994](history.md#rev-eafb02994) · [9335b7a4e](history.md#rev-9335b7a4e)

---

## facet

<a id="f01"></a>
### F01 · Long values

**facet** · Reviewed by `analysis_review`

Both count values from 0 through 1023 in an array and others in a hash table, skipping adjacent duplicates within a sorted document.

**Limits and tradeoffs**  
Linear visits with expected constant increments. Distinct out-of-range values drive extra space. A skewed distribution can make the array especially effective.

**Java** · LongValueFacetCounts.java L166 (`java/facet/src/java/org/apache/lucene/facet/LongValueFacetCounts.java#L166`) · LongValueFacetCounts.java L263 (`java/facet/src/java/org/apache/lucene/facet/LongValueFacetCounts.java#L263`) · LongValueFacetCounts.java L370 (`java/facet/src/java/org/apache/lucene/facet/LongValueFacetCounts.java#L370`)

**Rust** · long_value_facet_counts.rs L33 (`crates/lucene-facet/src/long_value_facet_counts.rs#L33`) · long_value_facet_counts.rs L290 (`crates/lucene-facet/src/long_value_facet_counts.rs#L290`) · long_value_facet_counts.rs L356 (`crates/lucene-facet/src/long_value_facet_counts.rs#L356`)

**History** · [281bac611](history.md#rev-281bac611)

---

## luke

<a id="t02"></a>
### T02 · Overview top terms

**luke** · Reviewed by `index_review`

Both reuse per-field results when enough are cached and otherwise rescan. Rust can clone a vector with owned strings where Java hands back a reference.

**Limits and tradeoffs**  
Copy cost follows returned term bytes. Cold requests scan the field. Only the overview model was sampled.

**Java** · TopTerms.java L47 (`java/luke/src/java/org/apache/lucene/luke/models/overview/TopTerms.java#L47`) · TopTerms.java L56 (`java/luke/src/java/org/apache/lucene/luke/models/overview/TopTerms.java#L56`)

**Rust** · overview.rs L190 (`crates/lucene-tools/src/luke/overview.rs#L190`) · overview.rs L210 (`crates/lucene-tools/src/luke/overview.rs#L210`)

**History** · [4fd807b77](history.md#rev-4fd807b77)

---

## misc

<a id="x02"></a>
### X02 · High-frequency terms

**misc** · Reviewed by `index_review`

Both enumerate terms with a bounded priority queue, retaining the best K. Rust copies term data on this path.

**Limits and tradeoffs**  
O(K) entries plus retained bytes. At most logarithmic queue work per term after enumeration. Large vocabularies still require a scan.

**Java** · HighFreqTerms.java L99 (`java/misc/src/java/org/apache/lucene/misc/HighFreqTerms.java#L99`) · HighFreqTerms.java L171 (`java/misc/src/java/org/apache/lucene/misc/HighFreqTerms.java#L171`)

**Rust** · high_freq.rs L73 (`crates/lucene-misc/src/high_freq.rs#L73`) · high_freq.rs L109 (`crates/lucene-misc/src/high_freq.rs#L109`)

**History** · [b633db614](history.md#rev-b633db614)

---

## queries

<a id="q01"></a>
### Q01 · Common term rewrite

**queries** · Reviewed by `analysis_review`

Both split by document frequency and round relative thresholds up. Java can pass collected TermStates to term queries while Rust creates ordinary term queries.

**Limits and tradeoffs**  
Later seeks depend on state reuse elsewhere. Inspect many leaves, many medium-frequency terms and threshold boundaries. No unconditional repeated-seek claim.

**Java** · CommonTermsQuery.java L152 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L152`) · CommonTermsQuery.java L226 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L226`) · CommonTermsQuery.java L387 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L387`)

**Rust** · common_terms.rs L121 (`crates/lucene-search/src/common_terms.rs#L121`) · common_terms.rs L140 (`crates/lucene-search/src/common_terms.rs#L140`) · common_terms.rs L175 (`crates/lucene-search/src/common_terms.rs#L175`)

**History** · [59f2e9b84](history.md#rev-59f2e9b84)

---

## replicator

<a id="x03"></a>
### X03 · Incremental file transfer

**replicator** · Reviewed by `index_review`

Both copy up to ten buffers in a step then verify the footer at completion. An exact ten-buffer body can require another visit.

**Limits and tradeoffs**  
Linear bytes and bounded transfer scratch per copier. Scheduling fairness depends on buffer size and concurrent copies. No crash-recovery claim.

**Java** · CopyOneFile.java L94 (`java/replicator/src/java/org/apache/lucene/replicator/nrt/CopyOneFile.java#L94`) · CopyOneFile.java L144 (`java/replicator/src/java/org/apache/lucene/replicator/nrt/CopyOneFile.java#L144`)

**Rust** · copy.rs L206 (`crates/lucene-replicator/src/nrt/copy.rs#L206`) · copy.rs L253 (`crates/lucene-replicator/src/nrt/copy.rs#L253`) · copy.rs L294 (`crates/lucene-replicator/src/nrt/copy.rs#L294`)

**History** · [16a888a68](history.md#rev-16a888a68)

---

## sandbox

<a id="x01"></a>
### X01 · Multi-range tree construction

**sandbox** · Reviewed by `index_review`

Both cycle dimensions and partition around medians. Rust uses unstable median selection for the range tree where Java uses ArrayUtil.select.

**Limits and tradeoffs**  
Balanced construction has roughly log levels of partition work. Equal keys may reorder. Traversal depends on overlap. See SBX01 for collecting hits.

**Java** · MultiRangeQuery.java L650 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/MultiRangeQuery.java#L650`) · MultiRangeQuery.java L676 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/MultiRangeQuery.java#L676`)

**Rust** · multi_range_query.rs L456 (`crates/lucene-sandbox/src/search/multi_range_query.rs#L456`)

**History** · [1eaa1b154](history.md#rev-1eaa1b154)

---

<a id="x05"></a>
### X05 · Versioned ID encoding

**sandbox** · Reviewed by `index_review`

Both write a variable-length doc ID, an absolute version or a ZigZag delta and update previous version. The valid range from zero through 2^62 minus one makes subtraction representable.

**Limits and tradeoffs**  
Constant state and linear term count. Close adjacent versions can compress well. Only the encoding rule was checked.

**Java** · IDVersionPostingsWriter.java L174 (`java/sandbox/src/java/org/apache/lucene/sandbox/codecs/idversion/IDVersionPostingsWriter.java#L174`) · IDVersionPostingsFormat.java L57 (`java/sandbox/src/java/org/apache/lucene/sandbox/codecs/idversion/IDVersionPostingsFormat.java#L57`)

**Rust** · writer.rs L205 (`crates/lucene-codecs/src/idversion/writer.rs#L205`) · writer.rs L548 (`crates/lucene-codecs/src/idversion/writer.rs#L548`) · mod.rs L50 (`crates/lucene-codecs/src/idversion/mod.rs#L50`)

**History** · [f7ed85112](history.md#rev-f7ed85112)

---

## spatial-extras

<a id="g02"></a>
### G02 · Prefix tree visit

**spatial-extras** · Reviewed by `analysis_review`

Both clamp the scan level and handle prefix and leaf cells. Rust retains the threshold in a specialized quad traversal.

**Limits and tradeoffs**  
Tradeoff between seeks and scanning descendant terms depends on resolution and shape. Broad shapes can still touch most cells.

**Java** · AbstractVisitingPrefixTreeQuery.java L61 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/AbstractVisitingPrefixTreeQuery.java#L61`) · AbstractVisitingPrefixTreeQuery.java L222 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/AbstractVisitingPrefixTreeQuery.java#L222`) · AbstractVisitingPrefixTreeQuery.java L253 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/AbstractVisitingPrefixTreeQuery.java#L253`)

**Rust** · query.rs L335 (`crates/lucene-spatial-extras/src/prefix/query.rs#L335`) · query.rs L562 (`crates/lucene-spatial-extras/src/prefix/query.rs#L562`) · query.rs L590 (`crates/lucene-spatial-extras/src/prefix/query.rs#L590`) · query.rs L880 (`crates/lucene-spatial-extras/src/prefix/query.rs#L880`)

**History** · [f242113db](history.md#rev-f242113db)

---

<a id="g03"></a>
### G03 · Geohash prefix traversal

**spatial-extras** · Reviewed by `analysis_review`

Both map zero distance to maximum depth and handle a singleton point or 32 ordered children. Rust uses static labels with valid UTF-8, reuses one scratch child and boxes accepted cells lazily. Java constructs a list before filtering.

**Limits and tradeoffs**  
At depth L, one temporary token of order L bytes versus up to 32 such children. Up to 32 relation checks remain per parent. Full traversal still allocates accepted cells. Non-UTF8 fallback can build a list.

**Java** · GeohashPrefixTree.java L76 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/tree/GeohashPrefixTree.java#L76`) · GeohashPrefixTree.java L130 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/tree/GeohashPrefixTree.java#L130`) · LegacyCell.java L134 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/tree/LegacyCell.java#L134`) · FilterCellIterator.java L40 (`java/spatial-extras/src/java/org/apache/lucene/spatial/prefix/tree/FilterCellIterator.java#L40`)

**Rust** · geohash.rs L69 (`crates/lucene-spatial4j/src/spatial_extras/prefix_tree/geohash.rs#L69`) · geohash.rs L123 (`crates/lucene-spatial4j/src/spatial_extras/prefix_tree/geohash.rs#L123`) · legacy.rs L184 (`crates/lucene-spatial4j/src/spatial_extras/prefix_tree/legacy.rs#L184`) · legacy.rs L271 (`crates/lucene-spatial4j/src/spatial_extras/prefix_tree/legacy.rs#L271`) · geohash.rs L12 (`crates/lucene-spatial4j/src/spatial4j/geohash.rs#L12`)

**History** · [e504d0b10](history.md#rev-e504d0b10) · [d76d25dc0](history.md#rev-d76d25dc0) · [d415f0cae](history.md#rev-d415f0cae)

---

## spatial-test-fixtures

<a id="t07"></a>
### T07 · Random shape construction

**spatial-test-fixtures** · Reviewed by `index_review`

Generates constrained random geometry for tests. No namesake production counterpart identified.

**Limits and tradeoffs**  
Fixture scope. Shape generator coverage and production geometry correctness are distinct questions.

**Java** · RandomGeo3dShapeGenerator.java L85 (`java/spatial-test-fixtures/src/java/org/apache/lucene/spatial3d/tests/RandomGeo3dShapeGenerator.java#L85`)

---

## spatial3d

<a id="g01"></a>
### G01 · Polygon interval tree

**spatial3d** · Reviewed by `analysis_review`

Both sort interval endpoints, balance the tree and prune using subtree maxima. Rust uses u32 indices.

**Limits and tradeoffs**  
Linear tree storage and sorting during construction. Strong overlap can still make a query linear. Numeric edge cases and containment degeneracies remain open.

**Java** · GeoComplexPolygon.java L1172 (`java/spatial3d/src/java/org/apache/lucene/spatial3d/geom/GeoComplexPolygon.java#L1172`) · GeoComplexPolygon.java L1212 (`java/spatial3d/src/java/org/apache/lucene/spatial3d/geom/GeoComplexPolygon.java#L1212`)

**Rust** · geo_complex_polygon.rs L164 (`crates/lucene-spatial3d/src/geo_complex_polygon.rs#L164`) · geo_complex_polygon.rs L244 (`crates/lucene-spatial3d/src/geo_complex_polygon.rs#L244`)

**History** · [994176abe](history.md#rev-994176abe)

---

## test-framework

<a id="t03"></a>
### T03 · Analysis factory setup

**test-framework** · Reviewed by `index_review`

Both gather argument pairs and inform resource-aware factories. Rust uses a registry and an odd argument count can panic where Java throws IllegalArgumentException.

**Limits and tradeoffs**  
Linear argument setup plus factory work. Test helper behavior only.

**Java** · BaseTokenStreamFactoryTestCase.java L47 (`java/test-framework/src/java/org/apache/lucene/tests/analysis/BaseTokenStreamFactoryTestCase.java#L47`) · BaseTokenStreamFactoryTestCase.java L77 (`java/test-framework/src/java/org/apache/lucene/tests/analysis/BaseTokenStreamFactoryTestCase.java#L77`) · BaseTokenStreamFactoryTestCase.java L106 (`java/test-framework/src/java/org/apache/lucene/tests/analysis/BaseTokenStreamFactoryTestCase.java#L106`)

**Rust** · base_token_stream_factory.rs L25 (`crates/lucene-test-framework/src/analysis/base_token_stream_factory.rs#L25`) · base_token_stream_factory.rs L45 (`crates/lucene-test-framework/src/analysis/base_token_stream_factory.rs#L45`) · base_token_stream_factory.rs L76 (`crates/lucene-test-framework/src/analysis/base_token_stream_factory.rs#L76`)

**History** · [e5188d731](history.md#rev-e5188d731)

---

